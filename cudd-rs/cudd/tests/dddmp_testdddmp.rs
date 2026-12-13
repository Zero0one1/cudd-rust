//! Port of `src_c/dddmp/testdddmp.c` (the dddmp interactive test program)
//! and of the scripted tests `src_c/dddmp/exp/test1.sh.in` ...
//! `test7.sh.in` run by `test_dddmp.test.in`.
//!
//! The command interpreter is a faithful translation of `testdddmp.c`; its
//! standard input is the here-document of the shell script and its standard
//! output (including what CUDD prints on the manager's `out`) is captured.
//! Each test then performs the `diff --strip-trailing-cr --brief` checks of
//! the shell script and, in addition:
//!
//! * compares the captured transcript with the one of the C program
//!   (`tests/data/dddmp/testN.stdout`, recorded with the C build, paths
//!   replaced by `@WHERE@` / `@DEST@`);
//! * compares every file written by the script with the file written by the
//!   C program (`tests/data/dddmp/c_out/`), including `4b.bdd.tmp`, which is
//!   stored after a sifting reordering.
//!
//! Scratch files go to `CARGO_TARGET_TMPDIR`. Like the C scripts (`dest=.`),
//! the scripts run from a working directory, `CARGO_TARGET_TMPDIR/dddmp_cwd`,
//! with short relative paths (`WHERE.d` = a copy of `src_c/dddmp/exp`,
//! `DEST<n>.d`), so the 79-character input lines of testdddmp do not depend
//! on where the repository or the target directory are.

mod common;

use std::cell::RefCell;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use cudd::dddmp::*;
use cudd::{CuddReorderingType, DdManager, DdNode, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};

const DDDMPTEST_MAX_OPERAND: usize = 20;
const DDDMPTEST_MAX_STRING_LENGTH: usize = 80;
const DDDMP_MAX_BDDARRAY_LEN: i32 = 1000;

/// The captured standard output (shared with the manager's `out`).
#[derive(Clone, Default)]
struct SharedBuf(Rc<RefCell<Vec<u8>>>);

impl Write for SharedBuf {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

macro_rules! out {
    ($t:expr, $($arg:tt)*) => {{
        let _ = write!($t.stdout, $($arg)*);
    }};
}

/// `Dddmp_MessageType`.
#[derive(Clone, Copy)]
enum Msg {
    ManagerVar,
    Bdd,
    BddArray,
    Source1,
    Source2,
    Destination,
    Cube,
    Index,
    IId,
    EdgeMax,
    LenghtMax,
    Reordering,
    Prompt,
    File,
    Op,
    Format,
}

/// `dddmpVarInfo_t`.
struct VarInfo {
    n_dd_vars: i32,
    root_names: Option<Vec<Option<String>>>,
    dd_type: DddmpDecompType,
    n_vars: i32,
    n_supp_vars: i32,
    var_names_flag_update: i32,
    supp_var_names: Option<Vec<Option<String>>>,
    ordered_var_names: Option<Vec<Option<String>>>,
    var_ids_flag_update: i32,
    var_ids: Option<Vec<i32>>,
    var_ids_all: Option<Vec<i32>>,
    var_compose_ids_flag_update: i32,
    var_compose_ids: Option<Vec<i32>>,
    var_compose_ids_all: Option<Vec<i32>>,
    var_aux_ids_flag_update: i32,
    var_aux_ids: Option<Vec<i32>>,
    var_aux_ids_all: Option<Vec<i32>>,
    n_roots: i32,
}

impl VarInfo {
    fn reset(n_dd_vars: i32) -> VarInfo {
        VarInfo {
            n_dd_vars,
            root_names: None,
            dd_type: DDDMP_NONE,
            n_vars: -1,
            n_supp_vars: -1,
            var_names_flag_update: 1,
            supp_var_names: None,
            ordered_var_names: None,
            var_ids_flag_update: 1,
            var_ids: None,
            var_ids_all: None,
            var_compose_ids_flag_update: 1,
            var_compose_ids: None,
            var_compose_ids_all: None,
            var_aux_ids_flag_update: 1,
            var_aux_ids: None,
            var_aux_ids_all: None,
            n_roots: -1,
        }
    }
}

/// glibc `rand()` with the default seed (used by `bc`).
struct GlibcRand {
    r: Vec<i32>,
}

impl GlibcRand {
    fn new() -> GlibcRand {
        let mut r = vec![0i32; 34];
        r[0] = 1;
        for i in 1..31 {
            let hi = r[i - 1] as i64 / 127773;
            let lo = r[i - 1] as i64 % 127773;
            let mut word = 16807 * lo - 2836 * hi;
            if word < 0 {
                word += 2147483647;
            }
            r[i] = word as i32;
        }
        for i in 31..34 {
            r[i] = r[i - 31];
        }
        let mut g = GlibcRand { r };
        for _ in 34..344 {
            g.step();
        }
        g
    }
    fn step(&mut self) -> u32 {
        let n = self.r.len();
        let v = (self.r[n - 31] as u32).wrapping_add(self.r[n - 3] as u32);
        self.r.push(v as i32);
        v
    }
    fn rand(&mut self) -> i32 {
        (self.step() >> 1) as i32
    }
}

/// The state of `testdddmp.c` (`main` locals and globals).
struct Tester {
    input: Vec<String>,
    pos: usize,
    stdout: SharedBuf,
    dd_mgr: Option<DdManager>,
    operand_bdd: Vec<Option<DdNode>>,
    operand_bdd_array: Vec<Option<Vec<DdNode>>>,
    operand_bdd_array_size: Vec<i32>,
    var_info: VarInfo,
    rootmatchmode: DddmpRootMatchType,
    varmatchmode: DddmpVarMatchType,
    varoutinfo: DddmpVarInfoType,
    rng: GlibcRand,
    /// `(Cudd_DebugCheck != 0, Cudd_CheckKeys != 0)` at each `ManagerQuit`.
    verdicts: Vec<(bool, bool)>,
}

/// `strncmp(row, pat, n) == 0` on NUL-terminated strings.
fn strncmp_eq(row: &str, pat: &str, n: usize) -> bool {
    let a: Vec<u8> = row.bytes().chain(std::iter::once(0)).collect();
    let b: Vec<u8> = pat.bytes().chain(std::iter::once(0)).collect();
    for i in 0..n {
        let ca = *a.get(i).unwrap_or(&0);
        let cb = *b.get(i).unwrap_or(&0);
        if ca != cb {
            return false;
        }
        if ca == 0 {
            return true;
        }
    }
    true
}

/// `sscanf(s, "%d", &x)`: the leading integer of `s`, if any.
fn sscanf_d(s: &str) -> Option<i32> {
    let t = s.trim_start();
    let b = t.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let st = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == st {
        return None;
    }
    let v: i64 = t[..i].parse::<i64>().unwrap_or(if b[0] == b'-' { i64::MIN } else { i64::MAX });
    Some(v.clamp(i32::MIN as i64, i32::MAX as i64) as i32)
}

/// `sscanf(s, "%s", buf)`: the first white-space delimited token.
fn sscanf_s(s: &str) -> Option<String> {
    s.split_ascii_whitespace().next().map(|x| x.to_string())
}

fn names_mut(v: &mut Option<Vec<Option<String>>>) -> Option<&mut [Option<String>]> {
    v.as_deref_mut()
}

fn to_names(v: Option<Vec<String>>) -> Option<Vec<Option<String>>> {
    v.map(|v| v.into_iter().map(Some).collect())
}

impl Tester {
    fn new(script: &str) -> Tester {
        Tester {
            input: script.lines().map(|l| format!("{}\n", l)).collect(),
            pos: 0,
            stdout: SharedBuf::default(),
            dd_mgr: None,
            operand_bdd: vec![None; DDDMPTEST_MAX_OPERAND],
            operand_bdd_array: vec![None; DDDMPTEST_MAX_OPERAND],
            operand_bdd_array_size: vec![0; DDDMPTEST_MAX_OPERAND],
            var_info: VarInfo::reset(-1),
            rootmatchmode: DDDMP_ROOT_MATCHLIST,
            varmatchmode: DDDMP_VAR_MATCHIDS,
            varoutinfo: DDDMP_VARIDS,
            rng: GlibcRand::new(),
            verdicts: Vec::new(),
        }
    }

    fn transcript(&self) -> String {
        String::from_utf8_lossy(&self.stdout.0.borrow()).into_owned()
    }

    fn dd(&mut self) -> &mut DdManager {
        self.dd_mgr.as_mut().expect("no DD manager (C would crash)")
    }

    /// `fgets(row, DDDMPTEST_MAX_STRING_LENGTH, stdin)`.
    fn fgets(&mut self) -> Option<String> {
        let line = self.input.get(self.pos)?;
        let n = DDDMPTEST_MAX_STRING_LENGTH - 1;
        if line.len() > n {
            let (a, b) = line.split_at(n);
            let (a, b) = (a.to_string(), b.to_string());
            self.input[self.pos] = b;
            return Some(a);
        }
        self.pos += 1;
        Some(line.clone())
    }

    /// `ReadInt`.
    fn read_int(&mut self, message: Msg, i: &mut i32) {
        match message {
            Msg::ManagerVar => out!(self, "Number of Variables: "),
            Msg::Bdd => out!(self, "Which BDDs [0..{}]: ", DDDMPTEST_MAX_OPERAND - 1),
            Msg::BddArray => out!(self, "Which Array of BDDs [0..{}]: ", DDDMPTEST_MAX_OPERAND - 1),
            Msg::Cube => out!(self, "How many cubes [1..]: "),
            Msg::Index => out!(self, "Index: "),
            Msg::Source1 => out!(self, "Source1 [0..{}]: ", DDDMPTEST_MAX_OPERAND - 1),
            Msg::Source2 => out!(self, "Source2 [0..{}]: ", DDDMPTEST_MAX_OPERAND - 1),
            Msg::Destination => out!(self, "Destination [0..{}]: ", DDDMPTEST_MAX_OPERAND - 1),
            Msg::IId => out!(self, "Initial ID : "),
            Msg::EdgeMax => out!(self, "Max Number of Edges (Insert cut-point from there on) : "),
            Msg::LenghtMax => out!(self, "Max BDD-Path Length (Insert cut-point from there on) : "),
            Msg::Reordering => out!(self, "Reordering Approach (1..17): "),
            _ => out!(self, "Input Generic Integer: "),
        }
        let row = match self.fgets() {
            Some(r) => r,
            None => return,
        };
        if let Some(v) = sscanf_d(&row) {
            *i = v;
        }
    }

    /// `ReadString`: returns `"\n"` when no token is read.
    fn read_string(&mut self, message: Msg) -> String {
        match message {
            Msg::Prompt => out!(self, "TestDddmp> "),
            Msg::File => out!(self, "File : "),
            Msg::Op => out!(self, "Operation [or,and,xor,!,buf(=)] : "),
            Msg::Format => out!(self, "Format (Node=N, Maxterm=M, Best=B) : "),
            _ => out!(self, "Input Generic String : "),
        }
        match self.fgets() {
            None => "\n".to_string(),
            Some(l) => sscanf_s(&l).unwrap_or_else(|| "\n".to_string()),
        }
    }

    /// `main` (without the command line echo).
    fn run(&mut self) -> i32 {
        loop {
            if self.pos >= self.input.len() {
                panic!("end of input: testdddmp.c would loop forever on the prompt");
            }
            let row = self.read_string(Msg::Prompt);
            if row.starts_with('\n') {
                continue;
            }
            let r = row.as_str();
            if strncmp_eq(r, "help", 4) {
                self.help();
            } else if strncmp_eq(r, "mi", 2) {
                self.manager_init();
            } else if strncmp_eq(r, "mq", 2) {
                self.manager_quit();
            } else if strncmp_eq(r, "onl", 3) {
                self.order_names_load();
            } else if strncmp_eq(r, "oil", 3) {
                self.int_array_load("oil");
            } else if strncmp_eq(r, "cil", 3) {
                self.int_array_load("cil");
            } else if strncmp_eq(r, "slm", 3) {
                self.set_load_matchmode();
            } else if strncmp_eq(r, "op", 2) {
                self.operation();
            } else if strncmp_eq(r, "oc", 2) {
                self.one_create();
            } else if strncmp_eq(r, "zc", 2) {
                self.bdd_zero_create();
            } else if strncmp_eq(r, "lc", 2) {
                self.leaf_create();
            } else if strncmp_eq(r, "bc", 2) {
                self.bdd_create();
            } else if strncmp_eq(r, "a2b", 3) || strncmp_eq(r, "b2a", 3) {
                eprintln!("Not yet Implemented!!!");
            } else if strncmp_eq(r, "hlb", 3) {
                self.header_load_bdd();
            } else if strncmp_eq(r, "hlc", 3) {
                self.header_load_cnf();
            } else if strncmp_eq(r, "bl", 3) {
                self.bdd_load();
            } else if strncmp_eq(r, "bal", 3) {
                self.bdd_array_load(false);
            } else if strncmp_eq(r, "al", 2) {
                self.add_load();
            } else if strncmp_eq(r, "aal", 3) {
                self.bdd_array_load(true);
            } else if strncmp_eq(r, "cl", 2) {
                self.bdd_load_cnf();
            } else if strncmp_eq(r, "cal", 3) {
                self.bdd_array_load_cnf();
            } else if strncmp_eq(r, "hw", 2) {
                self.header_write();
            } else if strncmp_eq(r, "bs", 2) {
                self.bdd_store(false);
            } else if strncmp_eq(r, "bas", 3) {
                self.bdd_array_store(false);
            } else if strncmp_eq(r, "as", 2) {
                self.bdd_store(true);
            } else if strncmp_eq(r, "aas", 2) {
                self.bdd_array_store(true);
            } else if strncmp_eq(r, "cs", 2) {
                self.bdd_store_cnf();
            } else if strncmp_eq(r, "cas", 2) {
                self.bdd_array_store_cnf();
            } else if strncmp_eq(r, "dr", 2) {
                self.dynamic_reordering();
            } else if strncmp_eq(r, "quit", 4) {
                break;
            } else {
                eprintln!("Command not found: {}", r);
            }
        }
        self.manager_quit();
        out!(self, "End of test.\n");
        DDDMP_SUCCESS
    }

    fn help(&mut self) {
        out!(self, "Commands:\nMAIN\n\thelp : Print this set of messages.\n\tquit : Quit the test program.\n");
        out!(self, "MANAGER OPERATIONs\n\thmi  : Manager Init (To do BEFORE any BDD/ADD operation).\n\thmq  : Manager Quit.\n");
        out!(self, "LOAD\n\thlb  : Load the header from a BDD/ADD file.\n\thlc  : Load the header from a CNF file.\n");
        out!(self, "\tbl   : Load a BDD from a file.\n\tbal  : Load an Array-BDD from a file.\n");
        out!(self, "\tal   : Load an ADD from a file.\n\taal  : Load an Array-ADD from a file.\n");
        out!(self, "\tcl   : Load a CNF Formula from a file.\n\tcal  : Load an Array of CNF Formulas from a file.\n");
        out!(self, "STORE\n\thw   : (Header) Write variable information on stdout.\n\tbs   : Store a BDD into a file.\n");
        out!(self, "\tbas  : Store an Array-BDD from a file.\n\tas   : Store an ADD into a file.\n");
        out!(self, "\taas  : Store an Array-ADD into a file.\n\tcs   : Store BDD as a CNF formula.\n");
        out!(self, "\tcas  : Store and Array of BDDs as a CNF formula.\n");
        out!(self, "MISC\n\tdr   : Activate Dynamic Reordering.\n\tonl  : Load the order from a file (varNames).\n");
        out!(self, "\toil  : Load the order from a file (varAuxIds).\n\tcil  : Load compose IDs from a file.\n");
        out!(self, "\tslm  : Set Load matchmode for variables.\n\top   : Operation (or, and, xor, not, =) between BDDs.\n");
        out!(self, "\toc   : Create a terminal-one BDD.\n\tzc   : Create a terminal-zero BDD.\n");
        out!(self, "\tlc   : Create a single variable BDD (1 node).\n\tbc   : Create a random BDD.\n");
        out!(self, "NOT YET IMPLEMENTED\n\ta2b  : Convert a file from the ASCII format to the binary one.\n");
        out!(self, "\tb2a  : Convert a file from the binary format to the ASCII one.\n");
        out!(self, "HINT\n  Command 'mi' has to be the first instruction to build:\n  a) The CUDD manager.\n");
        out!(self, "  b) The internal manager (containing name and variable IDs).\n");
        out!(self, "  After that load an header file with 'hlb' or 'hlc' to have proper\n");
        out!(self, "  names and ids for each subsequent load/store operation.\n");
    }

    /// `ManagerInit`.
    fn manager_init(&mut self) {
        let mut n_vars = 0;
        self.read_int(Msg::ManagerVar, &mut n_vars);
        self.var_info = VarInfo::reset(n_vars);
        let mut dd = DdManager::init(n_vars as u32, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0)
            .expect("DdManager NOT inizializated.");
        dd.set_stdout(Box::new(self.stdout.clone()));
        self.dd_mgr = Some(dd);
    }

    /// `ManagerQuit`. Before quitting, the verdicts of `Cudd_DebugCheck`
    /// and `Cudd_CheckKeys` are recorded (not in C).
    fn manager_quit(&mut self) {
        let dd = match self.dd_mgr.take() {
            Some(dd) => dd,
            None => return,
        };
        out!(self, "Quitting CUDD Manager.\n");
        let mut dd = dd;
        let old = dd.set_stdout(Box::new(std::io::sink()));
        let ck = dd.check_keys();
        dd.set_stdout(old);
        self.verdicts.push((dd.debug_check() != 0, ck != 0));
        dd.quit();
        self.var_info = VarInfo::reset(-1);
    }

    fn one_create(&mut self) {
        let mut i = 0;
        self.read_int(Msg::Bdd, &mut i);
        self.operand_bdd[i as usize] = Some(self.dd().read_one());
    }

    fn bdd_zero_create(&mut self) {
        let mut i = 0;
        self.read_int(Msg::Bdd, &mut i);
        let one = self.dd().read_one();
        self.operand_bdd[i as usize] = Some(one.not());
    }

    fn leaf_create(&mut self) {
        let (mut i, mut j) = (0, 0);
        self.read_int(Msg::Bdd, &mut i);
        self.read_int(Msg::Index, &mut j);
        let f = self.dd().bdd_ith_var(j).unwrap();
        self.dd().ref_(f);
        self.operand_bdd[i as usize] = Some(f);
    }

    fn bdd_create(&mut self) {
        let mut nb = 0;
        self.read_int(Msg::Bdd, &mut nb);
        out!(self, "Variables Index [n-m] (m-n = number of variables): ");
        let row = match self.fgets() {
            Some(r) => r,
            None => return,
        };
        let mut it = row.splitn(2, '-');
        let vi0 = it.next().and_then(sscanf_d).unwrap_or(0);
        let vi1 = it.next().and_then(sscanf_d).unwrap_or(0);
        let nv = vi1 - vi0 + 1;
        let mut nc = 0;
        self.read_int(Msg::Cube, &mut nc);
        let vet: Vec<DdNode> = (0..nv).map(|i| self.dd().bdd_ith_var(vi0 + i).unwrap()).collect();
        let mut f = self.dd().read_one().not();
        for _ in 0..nc {
            let mut g = self.dd().read_one();
            for &v in &vet {
                let r = self.rng.rand();
                let h = if (r as f32) / (2147483647f32) > 0.5 {
                    self.dd().bdd_and(g, v).unwrap()
                } else {
                    self.dd().bdd_and(g, v.not()).unwrap()
                };
                self.dd().ref_(h);
                self.dd().recursive_deref(g);
                g = h;
            }
            let h = self.dd().bdd_or(f, g).unwrap();
            self.dd().ref_(h);
            self.dd().recursive_deref(f);
            self.dd().recursive_deref(g);
            f = h;
        }
        self.operand_bdd[nb as usize] = Some(f);
    }

    fn header_load_bdd(&mut self) {
        let file_name = self.read_string(Msg::File);
        if let Some(h) = cudd_header_load(Some(&file_name), None) {
            self.complete_info_struct(h.dd_type, h);
        }
    }

    fn header_load_cnf(&mut self) {
        let file_name = self.read_string(Msg::File);
        if let Some(h) = cudd_header_load_cnf(Some(&file_name), None) {
            self.complete_info_struct(DDDMP_CNF, h);
        }
    }

    /// `HeaderWrite`.
    fn header_write(&mut self) {
        let vi = &self.var_info;
        let mut s = String::new();
        s += match vi.dd_type {
            DddmpDecompType::Bdd => "DD TYPE: DDDMP_BDD\n",
            DddmpDecompType::Add => "DD TYPE: DDDMP_ADD\n",
            DddmpDecompType::Cnf => "DD TYPE: DDDMP_CNF\n",
            DddmpDecompType::None => "DD TYPE: NONE - Error\n",
        };
        s += &format!("Number of variables: {}\n", vi.n_vars);
        s += &format!("Number of support variables: {}\n", vi.n_supp_vars);
        let names = |s: &mut String, title: &str, v: &Option<Vec<Option<String>>>, n: i32| {
            if let Some(v) = v {
                *s += title;
                for x in v.iter().take(n.max(0) as usize).flatten() {
                    *s += &format!("{} ", x);
                }
                *s += "\n";
            }
        };
        let ints = |s: &mut String, title: &str, v: &Option<Vec<i32>>, n: i32| {
            if let Some(v) = v {
                *s += title;
                for x in v.iter().take(n.max(0) as usize) {
                    *s += &format!("{} ", x);
                }
                *s += "\n";
            }
        };
        names(&mut s, "suppVarNames: ", &vi.supp_var_names, vi.n_supp_vars);
        names(&mut s, "orderedVarNames: ", &vi.ordered_var_names, vi.n_vars);
        ints(&mut s, "varIds: ", &vi.var_ids, vi.n_supp_vars);
        ints(&mut s, "varIds for ALL Manager Variables: ", &vi.var_ids_all, vi.n_vars);
        ints(&mut s, "varComposeIds: ", &vi.var_compose_ids, vi.n_supp_vars);
        ints(&mut s, "varComposeIds for ALL Manager Variables: ", &vi.var_compose_ids_all, vi.n_vars);
        ints(&mut s, "varAuxIds: ", &vi.var_aux_ids, vi.n_supp_vars);
        ints(&mut s, "varAuxIds for ALL Manager Variables: ", &vi.var_aux_ids_all, vi.n_vars);
        s += &format!("Number of roots: {}\n", vi.n_roots);
        out!(self, "{}", s);
    }

    /// `OrderNamesLoad`.
    fn order_names_load(&mut self) {
        let file_name = self.read_string(Msg::File);
        let text = match std::fs::read(&file_name) {
            Ok(t) => t,
            Err(_) => {
                eprintln!("FATAL ERROR: Cannot open file.");
                return;
            }
        };
        self.varoutinfo = DDDMP_VARNAMES;
        let n = self.var_info.n_dd_vars.max(0) as usize;
        let mut names: Vec<Option<String>> = vec![None; n];
        let mut i = 0;
        for line in fgets_lines(&text, DDDMPTEST_MAX_STRING_LENGTH) {
            if line.starts_with('#') {
                continue;
            }
            if i >= n {
                out!(self, "Number of variables in files higher than DD manager vars ({})\n", n);
                out!(self, "Exceeding variables ignored\n");
                out!(self, "You might increase the DDDMPTEST_MAX_VARIABLE constant\n");
                break;
            }
            names[i] = sscanf_s(&line);
            i += 1;
        }
        self.var_info.ordered_var_names = Some(names);
        self.var_info.n_vars = self.var_info.n_dd_vars;
        self.var_info.var_names_flag_update = 0;
    }

    /// `IntArrayLoad`.
    fn int_array_load(&mut self, mode: &str) {
        let file_name = self.read_string(Msg::File);
        let text = match std::fs::read(&file_name) {
            Ok(t) => t,
            Err(_) => {
                eprintln!("FATAL ERROR: Cannot open file.");
                return;
            }
        };
        let n = self.var_info.n_dd_vars.max(0) as usize;
        let mut a1 = vec![-1i32; n];
        let mut i = 0;
        for line in fgets_lines(&text, DDDMPTEST_MAX_STRING_LENGTH) {
            if line.starts_with('#') {
                continue;
            }
            if i >= n {
                out!(self, "Number of variables in files higher than DD manager vars ({})\n", n);
                out!(self, "Exceeding variables ignored.\n");
                out!(self, "(Increase the DDDMPTEST_MAX_VARIABLE constant.)\n");
                break;
            }
            a1[i] = sscanf_d(&line).unwrap_or(0);
            i += 1;
        }
        let a2 = a1.clone();
        if mode == "oil" {
            self.var_info.var_aux_ids = Some(a1);
            self.var_info.var_aux_ids_all = Some(a2);
            self.var_info.var_aux_ids_flag_update = 0;
        } else if mode == "cil" {
            self.var_info.var_compose_ids = Some(a1);
            self.var_info.var_compose_ids_all = Some(a2);
            self.var_info.var_compose_ids_flag_update = 0;
        }
        self.var_info.n_vars = self.var_info.n_dd_vars;
        self.var_info.n_supp_vars = self.var_info.n_dd_vars;
    }

    /// `BddLoad`.
    fn bdd_load(&mut self) {
        let file_name = self.read_string(Msg::File);
        let mut i = 0;
        self.read_int(Msg::Bdd, &mut i);
        out!(self, "Loading {} ...\n", file_name);
        let vm = self.varmatchmode;
        let names = self.var_info.ordered_var_names.clone();
        let ids = self.var_info.var_ids_all.clone();
        let cids = self.var_info.var_compose_ids_all.clone();
        let f = cudd_bdd_load(
            self.dd(),
            vm,
            names.as_deref(),
            ids.as_deref(),
            cids.as_deref(),
            DDDMP_MODE_DEFAULT,
            Some(&file_name),
            None,
        );
        match f {
            None => eprintln!("Dddmp Test Error : {} is not loaded from file", file_name),
            Some(f) => self.operand_bdd[i as usize] = Some(f),
        }
    }

    /// `BddArrayLoad` / `AddArrayLoad`.
    fn bdd_array_load(&mut self, add: bool) {
        let file_name = self.read_string(Msg::File);
        let mut i = 0;
        self.read_int(Msg::BddArray, &mut i);
        let (rm, vm) = (self.rootmatchmode, self.varmatchmode);
        let roots = self.var_info.root_names.clone();
        let names = self.var_info.ordered_var_names.clone();
        let ids = self.var_info.var_ids_all.clone();
        let cids = self.var_info.var_compose_ids_all.clone();
        let load = if add { cudd_add_array_load } else { cudd_bdd_array_load };
        let (n_roots, arr) = load(
            self.dd(),
            rm,
            roots.as_deref(),
            vm,
            names.as_deref(),
            ids.as_deref(),
            cids.as_deref(),
            DDDMP_MODE_DEFAULT,
            Some(&file_name),
            None,
        );
        if n_roots > DDDMP_MAX_BDDARRAY_LEN {
            eprintln!("FATAL ERROR: DDDMP_MAX_BDDARRAY_LEN exceeded by BDD array len (increase it).");
            return;
        }
        if n_roots <= 0 {
            return;
        }
        self.var_info.n_roots = n_roots;
        self.operand_bdd_array[i as usize] = Some(arr.unwrap()[..n_roots as usize].to_vec());
        self.operand_bdd_array_size[i as usize] = n_roots;
    }

    /// `AddLoad`.
    fn add_load(&mut self) {
        let file_name = self.read_string(Msg::File);
        let mut i = 0;
        self.read_int(Msg::Bdd, &mut i);
        out!(self, "Loading {} ...\n", file_name);
        let vm = self.varmatchmode;
        let names = self.var_info.ordered_var_names.clone();
        let ids = self.var_info.var_ids_all.clone();
        let cids = self.var_info.var_compose_ids_all.clone();
        let f = cudd_add_load(
            self.dd(),
            vm,
            names.as_deref(),
            ids.as_deref(),
            cids.as_deref(),
            DDDMP_MODE_DEFAULT,
            Some(&file_name),
            None,
        );
        match f {
            None => eprintln!("Dddmp Test Error : {} is not loaded from file", file_name),
            Some(f) => self.operand_bdd[i as usize] = Some(f),
        }
        out!(self, "Load:\n");
        let f = f.expect("Cudd_PrintMinterm(NULL) crashes in C");
        self.dd().print_minterm(f);
    }

    /// `BddLoadCnf`.
    fn bdd_load_cnf(&mut self) {
        let file_name = self.read_string(Msg::File);
        let mut i = 0;
        self.read_int(Msg::Bdd, &mut i);
        out!(self, "Loading {} ...\n", file_name);
        let vm = self.varmatchmode;
        let names = self.var_info.ordered_var_names.clone();
        let aux = self.var_info.var_aux_ids_all.clone();
        let cids = self.var_info.var_compose_ids_all.clone();
        let (ret, roots, _n) = cudd_bdd_load_cnf(
            self.dd(),
            vm,
            names.as_deref(),
            aux.as_deref(),
            cids.as_deref(),
            DDDMP_CNF_MODE_CONJ_QUANT as i32,
            Some(&file_name),
            None,
        );
        if ret == DDDMP_FAILURE {
            eprintln!("FATAL ERROR: Dddmp Test: Load From File Error.");
            return;
        }
        self.operand_bdd[i as usize] = Some(roots.unwrap()[0]);
    }

    /// `BddArrayLoadCnf`.
    fn bdd_array_load_cnf(&mut self) {
        let file_name = self.read_string(Msg::File);
        let mut i = 0;
        self.read_int(Msg::BddArray, &mut i);
        let (rm, vm) = (self.rootmatchmode, self.varmatchmode);
        let roots = self.var_info.root_names.clone();
        let names = self.var_info.ordered_var_names.clone();
        let ids = self.var_info.var_ids_all.clone();
        let cids = self.var_info.var_compose_ids_all.clone();
        let (_ret, arr, n_roots) = cudd_bdd_array_load_cnf(
            self.dd(),
            rm,
            roots.as_deref(),
            vm,
            names.as_deref(),
            ids.as_deref(),
            cids.as_deref(),
            DDDMP_CNF_MODE_CONJ_QUANT as i32,
            Some(&file_name),
            None,
        );
        if n_roots > DDDMP_MAX_BDDARRAY_LEN {
            eprintln!("FATAL ERROR: DDDMP_MAX_BDDARRAY_LEN exceeded by BDD array len (increase it).");
            return;
        }
        if n_roots <= 0 {
            return;
        }
        self.var_info.n_roots = n_roots;
        self.operand_bdd_array[i as usize] = Some(arr.unwrap()[..n_roots as usize].to_vec());
        self.operand_bdd_array_size[i as usize] = n_roots;
    }

    /// `Operation`.
    fn operation(&mut self) {
        let buf = self.read_string(Msg::Op);
        let mut i = 0;
        self.read_int(Msg::Source1, &mut i);
        let fo = self.operand_bdd[i as usize];
        let f = || fo.expect("NULL operand (C would crash)");
        let h;
        match buf.as_str() {
            "or" | "OR" => {
                self.read_int(Msg::Source2, &mut i);
                let (f, g) = (f(), self.operand_bdd[i as usize].expect("NULL operand (C would crash)"));
                let r = self.dd().bdd_or(f, g).unwrap();
                self.dd().recursive_deref(f);
                self.dd().ref_(r);
                self.dd().recursive_deref(g);
                h = Some(r);
            }
            "and" | "AND" | "xor" | "XOR" => {
                self.read_int(Msg::Source2, &mut i);
                let (f, g) = (f(), self.operand_bdd[i as usize].expect("NULL operand (C would crash)"));
                let r = if buf.eq_ignore_ascii_case("and") {
                    self.dd().bdd_and(f, g).unwrap()
                } else {
                    self.dd().bdd_xor(f, g).unwrap()
                };
                self.dd().ref_(r);
                self.dd().recursive_deref(f);
                self.dd().recursive_deref(g);
                h = Some(r);
            }
            "!" => {
                let f = f();
                self.dd().ref_(f.not());
                self.dd().recursive_deref(f);
                h = Some(f.not());
            }
            "buf" | "BUF" => h = fo,
            _ => {
                eprintln!("Dddmp Test Error : Operation {} unknown", buf);
                h = None;
            }
        }
        self.read_int(Msg::Destination, &mut i);
        self.operand_bdd[i as usize] = h;
    }

    /// `BddStore` / `AddStore`.
    fn bdd_store(&mut self, add: bool) {
        let file_name = self.read_string(Msg::File);
        let mut i = 0;
        self.read_int(Msg::Bdd, &mut i);
        out!(self, "Storing {} ...\n", file_name);
        let f = self.operand_bdd[i as usize].expect("NULL operand (C would crash)");
        let mut names = self.var_info.ordered_var_names.take();
        let aux = self.var_info.var_aux_ids_all.clone();
        let voi = self.varoutinfo;
        let store = if add { cudd_add_store } else { cudd_bdd_store };
        let ret = store(
            self.dd_mgr.as_mut().unwrap(),
            None,
            f,
            names_mut(&mut names),
            aux.as_deref(),
            DDDMP_MODE_TEXT,
            voi,
            Some(&file_name),
            None,
        );
        self.var_info.ordered_var_names = names;
        if ret != DDDMP_SUCCESS {
            eprintln!("FATAL ERROR: BDD NOT stored.");
        }
    }

    /// `BddArrayStore` / `AddArrayStore`.
    fn bdd_array_store(&mut self, add: bool) {
        let file_name = self.read_string(Msg::File);
        let mut i = 0;
        self.read_int(Msg::BddArray, &mut i);
        let n_roots = self.operand_bdd_array_size[i as usize];
        out!(self, "Storing Array of BDDs in file {} ...\n", file_name);
        let arr = self.operand_bdd_array[i as usize].clone().unwrap_or_default();
        let mut names = self.var_info.ordered_var_names.take();
        let aux = self.var_info.var_aux_ids_all.clone();
        let store = if add { cudd_add_array_store } else { cudd_bdd_array_store };
        let ret = store(
            self.dd_mgr.as_mut().unwrap(),
            None,
            n_roots,
            &arr,
            None,
            names_mut(&mut names),
            aux.as_deref(),
            DDDMP_MODE_TEXT,
            DDDMP_VARIDS,
            Some(&file_name),
            None,
        );
        self.var_info.ordered_var_names = names;
        if ret != DDDMP_SUCCESS {
            eprintln!("FATAL ERROR: BDD NOT stored.");
            return;
        }
        out!(self, "done.\n");
    }

    /// The common operand reading of `BddStoreCnf` / `BddArrayStoreCnf`.
    fn read_cnf_mode(&mut self) -> (DddmpDecompCnfStoreType, i32, i32, i32) {
        let row = self.read_string(Msg::Format);
        let (mut edge_in_th, mut path_length_th) = (-1, -1);
        let mode = match row.as_bytes()[0] {
            b'N' => DDDMP_CNF_MODE_NODE,
            b'M' => DDDMP_CNF_MODE_MAXTERM,
            b'B' => {
                self.read_int(Msg::EdgeMax, &mut edge_in_th);
                self.read_int(Msg::LenghtMax, &mut path_length_th);
                DDDMP_CNF_MODE_BEST
            }
            _ => DDDMP_CNF_MODE_BEST,
        };
        let mut id_initial = 0;
        self.read_int(Msg::IId, &mut id_initial);
        (mode, edge_in_th, path_length_th, id_initial)
    }

    /// `BddStoreCnf`.
    fn bdd_store_cnf(&mut self) {
        let file_name = self.read_string(Msg::File);
        let mut i = 0;
        self.read_int(Msg::Bdd, &mut i);
        let (mode, edge_in_th, path_length_th, id_initial) = self.read_cnf_mode();
        out!(self, "Storing {} ...\n", file_name);
        let f = self.operand_bdd[i as usize].expect("NULL operand (C would crash)");
        let n_vars = self.var_info.n_dd_vars;
        let bdd_ids: Vec<i32> = (0..n_vars).collect();
        let cnf_ids: Vec<i32> = (0..n_vars).map(|i| i + 1).collect();
        let mut names = self.var_info.ordered_var_names.take();
        let (ret, clause_new_n, var_new_n) = cudd_bdd_store_cnf(
            self.dd_mgr.as_mut().unwrap(),
            f,
            mode,
            0,
            names_mut(&mut names),
            Some(&bdd_ids),
            None,
            Some(&cnf_ids),
            id_initial,
            edge_in_th,
            path_length_th,
            Some(&file_name),
            None,
        );
        self.var_info.ordered_var_names = names;
        if ret != DDDMP_SUCCESS {
            eprintln!("FATAL ERROR: BDD NOT stored.");
            return;
        }
        out!(self, "Number of Clauses Stored = {}\n", clause_new_n);
        out!(self, "Number of New Variable Created Storing = {}\n", var_new_n);
    }

    /// `BddArrayStoreCnf` (C passes `&varNewN, &clauseNewN` in this order
    /// to `clauseNPtr, varNewNPtr`).
    fn bdd_array_store_cnf(&mut self) {
        let file_name = self.read_string(Msg::File);
        let mut bdd_n = 0;
        self.read_int(Msg::BddArray, &mut bdd_n);
        let (mode, edge_in_th, path_length_th, id_initial) = self.read_cnf_mode();
        let n_vars = self.var_info.n_dd_vars;
        let bdd_ids: Vec<i32> = (0..n_vars).collect();
        let cnf_ids: Vec<i32> = (0..n_vars).map(|i| i * 10 + 1).collect();
        out!(self, "Storing {} ...\n", file_name);
        let arr = self.operand_bdd_array[bdd_n as usize].clone().unwrap_or_default();
        let size = self.operand_bdd_array_size[bdd_n as usize];
        let mut names = self.var_info.ordered_var_names.take();
        let (ret, var_new_n, clause_new_n) = cudd_bdd_array_store_cnf(
            self.dd_mgr.as_mut().unwrap(),
            &arr,
            size,
            mode,
            0,
            names_mut(&mut names),
            Some(&bdd_ids),
            None,
            Some(&cnf_ids),
            id_initial,
            edge_in_th,
            path_length_th,
            Some(&file_name),
            None,
        );
        self.var_info.ordered_var_names = names;
        if ret != DDDMP_SUCCESS {
            eprintln!("FATAL ERROR: BDD NOT stored.");
            return;
        }
        out!(self, "Number of Clauses Stored = {}\n", clause_new_n);
        out!(self, "Number of New Variable Created Storing = {}\n", var_new_n);
    }

    /// `DynamicReordering`.
    fn dynamic_reordering(&mut self) {
        let mut method = 0;
        self.read_int(Msg::Reordering, &mut method);
        use CuddReorderingType::*;
        let all = [
            Same,
            None,
            Random,
            RandomPivot,
            Sift,
            SiftConverge,
            SymmSift,
            SymmSiftConv,
            Window2,
            Window3,
            Window4,
            Window2Conv,
            Window3Conv,
            Window4Conv,
            GroupSift,
            GroupSiftConv,
            Annealing,
            Genetic,
            Linear,
            LinearConverge,
            LazySift,
            Exact,
        ];
        let approach = all[method as usize];
        self.dd().reduce_heap(approach, 5);
    }

    /// `SetLoadMatchmode`.
    fn set_load_matchmode(&mut self) {
        out!(self, "Variable matchmode:\n");
        out!(self, "Match IDs                                (1)\n");
        out!(self, "Match permIDs                            (2)\n");
        out!(self, "Match names      (must have been loaded) (3)\n");
        out!(self, "Match auxids     (must have been loaded) (4)\n");
        out!(self, "Match composeids (must have been loaded) (5)\n");
        out!(self, "Your choice: ");
        let row = match self.fgets() {
            Some(r) => r,
            None => return,
        };
        match sscanf_d(&row).unwrap_or(0) {
            1 => self.varmatchmode = DDDMP_VAR_MATCHIDS,
            2 => self.varmatchmode = DDDMP_VAR_MATCHPERMIDS,
            3 => self.varmatchmode = DDDMP_VAR_MATCHNAMES,
            4 => self.varmatchmode = DDDMP_VAR_MATCHAUXIDS,
            5 => self.varmatchmode = DDDMP_VAR_COMPOSEIDS,
            _ => eprintln!("Wrong choice!"),
        }
    }

    /// `CompleteInfoStruct`.
    fn complete_info_struct(&mut self, dd_type: DddmpDecompType, h: DddmpHeaderInfo) {
        let vi = &mut self.var_info;
        let n_vars = h.n_vars;
        let n_supp_vars = h.nsuppvars;

        vi.supp_var_names = to_names(h.supp_var_names);
        if vi.var_names_flag_update == 1 {
            if let Some(o) = h.ordered_var_names {
                vi.ordered_var_names = to_names(Some(o));
            } else {
                let mut o: Vec<Option<String>> = vec![None; n_vars as usize];
                if let Some(s) = &vi.supp_var_names {
                    for i in 0..n_supp_vars as usize {
                        o[i] = s[i].clone();
                    }
                }
                for (i, x) in o.iter_mut().enumerate() {
                    if x.is_none() {
                        *x = Some(format!("DUMMY{}", i));
                    }
                }
                vi.ordered_var_names = Some(o);
            }
        }

        vi.var_ids = h.var_ids;
        if vi.var_ids_flag_update == 1 {
            let mut all = vec![-1i32; n_vars as usize];
            if let Some(ids) = &vi.var_ids {
                for i in 0..n_supp_vars as usize {
                    all[ids[i] as usize] = ids[i];
                }
            }
            vi.var_ids_all = Some(all);
        }

        vi.var_compose_ids = h.var_compose_ids;
        if vi.var_compose_ids_flag_update == 1 {
            let mut all = vec![-1i32; n_vars as usize];
            if let Some(c) = &vi.var_compose_ids {
                let ids = vi.var_ids.as_ref().unwrap();
                for i in 0..n_supp_vars as usize {
                    all[ids[i] as usize] = c[i];
                }
            }
            vi.var_compose_ids_all = Some(all);
        }

        vi.var_aux_ids = h.var_aux_ids;
        if vi.var_aux_ids_flag_update == 1 {
            let mut all = vec![-1i32; n_vars as usize];
            if let Some(c) = &vi.var_aux_ids {
                let ids = vi.var_ids.as_ref().unwrap();
                for i in 0..n_supp_vars as usize {
                    all[ids[i] as usize] = c[i];
                }
            }
            vi.var_aux_ids_all = Some(all);
        }

        vi.dd_type = dd_type;
        vi.n_vars = n_vars;
        vi.n_supp_vars = n_supp_vars;
        if vi.n_dd_vars < vi.n_vars {
            eprintln!("FATAL ERROR: Local Manager with Not Enough Variables.");
            return;
        }
        vi.n_roots = h.n_roots;
    }
}

/// The lines returned by repeated `fgets(buf, n, fp)` calls.
fn fgets_lines(text: &[u8], n: usize) -> Vec<String> {
    let mut v = Vec::new();
    let mut cur = Vec::new();
    for &c in text {
        cur.push(c);
        if c == b'\n' || cur.len() == n - 1 {
            v.push(String::from_utf8_lossy(&cur).into_owned());
            cur.clear();
        }
    }
    if !cur.is_empty() {
        v.push(String::from_utf8_lossy(&cur).into_owned());
    }
    v
}

/*---------------------------------------------------------------------------*/
/* The scripts                                                               */
/*---------------------------------------------------------------------------*/

fn exp_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src_c/dddmp/exp").canonicalize().unwrap()
}

fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/dddmp")
}

/// `${where}` in the scripts: relative to the working directory set by
/// [`enter_work_dir`].
const WHERE: &str = "WHERE.d";

/// `${dest}` of test `n`, relative to the working directory.
fn dest_name(n: u32) -> String {
    format!("DEST{}.d", n)
}

/// Makes `CARGO_TARGET_TMPDIR/dddmp_cwd` the working directory of the test
/// process (once; every test uses the same one) and refreshes its copy of
/// `src_c/dddmp/exp` in [`WHERE`]. Returns the absolute working directory.
fn enter_work_dir() -> PathBuf {
    static SETUP: std::sync::Once = std::sync::Once::new();
    let base = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("dddmp_cwd");
    SETUP.call_once(|| {
        let w = base.join(WHERE);
        std::fs::create_dir_all(&w).unwrap();
        for e in std::fs::read_dir(exp_dir()).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_file() {
                std::fs::copy(e.path(), w.join(e.file_name())).unwrap();
            }
        }
        std::env::set_current_dir(&base).unwrap();
    });
    base
}

/// One `../testdddmp$EXE << END ... END` invocation or one
/// `diff --strip-trailing-cr --brief A B` of a test script.
enum Step {
    Run(String),
    Diff(String, String),
}

/// Parses `testN.sh.in`, substituting `${where}` and `${dest}`.
fn parse_script(n: u32, dest: &str) -> Vec<Step> {
    let text = std::fs::read_to_string(exp_dir().join(format!("test{}.sh.in", n))).unwrap();
    let subst = |s: &str| s.replace("${where}", WHERE).replace("${dest}", dest);
    let lines: Vec<&str> = text.lines().collect();
    let mut steps = Vec::new();
    let mut k = 0;
    while k < lines.len() {
        let l = lines[k].trim_end();
        if let Some(p) = l.find("<< ") {
            let term = l[p + 3..].trim().to_string();
            let mut body = String::new();
            k += 1;
            while lines[k].trim_end() != term {
                body += &subst(lines[k]);
                body += "\n";
                k += 1;
            }
            steps.push(Step::Run(body));
        } else if l.starts_with("diff --strip-trailing-cr --brief") {
            let mut parts: Vec<String> = l.split_whitespace().skip(3).map(|s| s.to_string()).collect();
            if parts.last().map(|s| s == "\\").unwrap_or(false) {
                parts.pop();
                k += 1;
                parts.extend(lines[k].split_whitespace().map(|s| s.to_string()));
            }
            steps.push(Step::Diff(subst(&parts[0]), subst(&parts[1])));
        }
        k += 1;
    }
    steps
}

/// `diff --strip-trailing-cr --brief a b` reports no difference.
fn same_file(a: &str, b: &str) -> bool {
    let norm = |p: &str| -> Option<String> {
        let t = std::fs::read(p).ok()?;
        Some(String::from_utf8_lossy(&t).split('\n').map(|l| l.trim_end_matches('\r')).collect::<Vec<_>>().join("\n"))
    };
    match (norm(a), norm(b)) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

/// `expected_verdicts`: the `(Cudd_DebugCheck != 0, Cudd_CheckKeys != 0)` verdicts
/// at each manager quit, as observed with the C library on the same
/// sequences (scratch probes linked with libcudd.a). The failures are
/// replicated C bugs: loading `1.add` leaves a wrong dead count in a
/// subtable, and the CNF loader (mode 2) returns unreferenced roots after
/// dereferencing some clauses twice.
fn run_test(n: u32, expected_verdicts: &[(bool, bool)]) {
    let base = enter_work_dir();
    let dest_rel = dest_name(n);
    let dest = base.join(&dest_rel);
    std::fs::create_dir_all(&dest).unwrap();
    let mut transcript = String::new();
    let mut written = Vec::new();
    let mut failures = Vec::new();
    let mut verdicts = Vec::new();
    for step in parse_script(n, &dest_rel) {
        match step {
            Step::Run(body) => {
                /* testdddmp.c reads its input with fgets(row, 80, stdin). */
                assert!(body.lines().all(|l| l.len() < DDDMPTEST_MAX_STRING_LENGTH - 1), "path too long for testdddmp");
                for l in body.lines() {
                    if l.ends_with(".tmp") {
                        written.push(PathBuf::from(l.trim()));
                    }
                }
                let mut t = Tester::new(&body);
                let ret = t.run();
                assert_eq!(ret, DDDMP_SUCCESS, "testdddmp exit status (script: test $? != 1)");
                transcript += &t.transcript();
                verdicts.extend(t.verdicts.iter().copied());
            }
            Step::Diff(a, b) => {
                if !same_file(&a, &b) {
                    failures.push(format!("diff {} {}", a, b));
                }
            }
        }
    }
    std::fs::write(dest.join("transcript.txt"), &transcript).unwrap();
    assert!(failures.is_empty(), "test{}: files differ: {:?}", n, failures);

    /* Transcript of the C program. */
    let t = transcript.replace(WHERE, "@WHERE@").replace(&dest_rel, "@DEST@");
    let expected = std::fs::read_to_string(data_dir().join(format!("test{}.stdout", n))).unwrap();
    assert_eq!(t, expected, "test{}: transcript differs from the C program", n);

    /* Files written by the C program. */
    let mut compared = 0;
    for w in written {
        let name = w.file_name().unwrap().to_str().unwrap().to_string();
        let c = data_dir().join("c_out").join(&name);
        assert!(same_file(c.to_str().unwrap(), w.to_str().unwrap()), "test{}: {} differs from the C output", n, name);
        let a = std::fs::read(&c).unwrap();
        let b = std::fs::read(&w).unwrap();
        assert_eq!(a, b, "test{}: {} is not byte-identical to the C output", n, name);
        compared += 1;
    }
    assert_eq!(verdicts, expected_verdicts, "test{}: DebugCheck/CheckKeys verdicts differ from C", n);
    eprintln!("test{}: ok ({} files byte-identical to C)", n, compared);
}

#[test]
fn test1_header_load_write() {
    run_test(1, &[(false, false)]);
}

#[test]
fn test2_load_dddmp1_bdd_array() {
    run_test(2, &[(false, false)]);
}

#[test]
fn test3_basic_load_store() {
    run_test(3, &[(false, false)]);
}

#[test]
fn test4_varnames_auxids_reorder() {
    run_test(4, &[(false, false), (false, false)]);
}

#[test]
fn test5_add_load_store() {
    run_test(5, &[(false, false), (true, false)]);
}

#[test]
fn test6_cnf_node_by_node() {
    run_test(6, &[(false, false), (true, false)]);
}

#[test]
fn test7_cnf_all_methods() {
    run_test(7, &[(false, false), (true, false), (true, false), (true, false), (true, false)]);
}
