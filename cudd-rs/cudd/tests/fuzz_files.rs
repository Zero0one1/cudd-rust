//! V-panic: seeded fuzzer of the file readers on malformed input.
//!
//! Valid files (the dddmp dumps of the C test suite, binary dumps made here,
//! a sparse matrix for `Cudd_addRead`/`Cudd_bddRead` and a Harwell-Boeing
//! matrix) are mutated: numbers replaced by hostile values (negative, zero,
//! `INT_MAX`, huge), lines deleted, duplicated or swapped, keywords inserted,
//! bytes overwritten, the file truncated. Each mutant goes through
//!
//! - `cudd_bdd_array_load` / `cudd_add_array_load` (all variable-matching
//!   modes), `cudd_header_load` and `cudd_bdd_load_cnf` (C-style dddmp);
//! - `Cudd::bdd_array_load_from` / `Cudd::add_array_load_from` (obj layer);
//! - `DdManager::add_read`, `bdd_read` and `add_harwell`.
//!
//! The contract: no abort, and no panic in the obj layer (`Err` instead);
//! a successful load leaves the manager consistent (`Cudd_DebugCheck`,
//! except after ADD and CNF loads, see `release_and_check`). In the
//! C-style layer, malformed input gives the C failure result (`DDDMP_FAILURE`
//! / `NULL` / 0); bounds and overflow panics are allowed only where C reads
//! out of bounds on the same input (`c_ub`). `Cudd_addRead` and
//! `Cudd_bddRead` check their input in C and must never panic.
//!
//! CI mode (default): `CUDD_FUZZ_SEEDS` mutants per sample (default 40),
//! run in a child process limited to 4 GB of address space (Linux).
//! `CUDD_DIFFTEST_SALT` gives fresh mutants, `CUDD_FUZZ_REPORT=1` prints
//! every panic site, `CUDD_FUZZ_DUMP=<dir>` writes the panicking mutants,
//! `CUDD_FUZZ_TRACE=1` prints each mutant before it is read,
//! `CUDD_FUZZ_ONLY=<sample>:<mutant>` reads one mutant only.
mod common;

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Once;

use common::Rng;
use cudd::cudd::read::CFile;
use cudd::dddmp::*;
use cudd::obj::{Cudd, DddmpMode, LoadOptions, StoreOptions, VarMatch};
use cudd::{DdManager, DdNode};

thread_local! {
    static CAPTURE: Cell<bool> = const { Cell::new(false) };
    static LAST: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
}

fn install_hook() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if CAPTURE.with(|c| c.get()) {
                let loc = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
                let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
                    s.to_string()
                } else if let Some(s) = info.payload().downcast_ref::<String>() {
                    s.clone()
                } else {
                    String::from("<non-string payload>")
                };
                LAST.with(|l| *l.borrow_mut() = Some((loc, msg)));
            } else {
                prev(info);
            }
        }));
    });
}

fn guarded<R>(f: impl FnOnce() -> R) -> Result<R, (String, String)> {
    install_hook();
    let saved = CAPTURE.with(|c| c.replace(true));
    LAST.with(|l| *l.borrow_mut() = None);
    let r = catch_unwind(AssertUnwindSafe(f));
    CAPTURE.with(|c| c.set(saved));
    r.map_err(|_| LAST.with(|l| l.borrow_mut().take()).unwrap_or_default())
}

fn env_usize(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(default)
}

/// Whether a panic of the C-style layer is one C turns into undefined
/// behaviour on the same input: the dddmp loaders and `Cudd_addHarwell`
/// index their arrays with values of the file (or of the caller's
/// matching arrays) without bounds checks, take `abs(INT_MIN)`, and pass
/// `NULL` results of CUDD calls on in the CNF loader. Such panics are
/// allowed in the C-style layer only, and only as bounds or overflow
/// panics; the obj layer must return `Err`.
fn c_ub(loc: &str, msg: &str) -> bool {
    let reader = loc.starts_with("cudd/src/dddmp/") || loc.starts_with("cudd/src/cudd/harwell.rs") || loc.contains("/library/core/src/num/");
    let kind = msg.starts_with("index out of bounds") || msg.starts_with("attempt to") || msg.contains("(C would crash)");
    reader && kind
}

// ---------------------------------------------------------------------
// Samples
// ---------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Bdd,
    Add,
    Cnf,
    Matrix,
    Harwell,
}

struct Sample {
    name: String,
    kind: Kind,
    bytes: Vec<u8>,
}

const MATRIX: &str = "7 9\n0 0 1\n0 1 1\n0 2 1\n0 3 4\n0 4 3\n0 5 3\n0 6 3\n0 8 3\n1 0 4\n1 1 3\n2 6 2\n3 7 1\n4 5 2\n5 4 1\n6 3 3\n";

fn harwell() -> String {
    format!("{:<72}{:<8}\n", "Test matrix", "KEY12345")
        + "\
             8             1             2             4             1
RUA                        3             4             5             0
(10I8)          (10I8)          (3E26.16)           (3E26.16)
F                          1             0
1 2 4 5 6
1 3 2 1 3
1.0 2.0 3.0 4.0 5.0
7.0 0.0 9.0
"
}

fn samples() -> Vec<Sample> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/dddmp/c_out");
    let mut names: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    names.sort();
    let mut v = Vec::new();
    for p in names {
        let bytes = std::fs::read(&p).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        let kind = if text.lines().any(|l| l.starts_with("p cnf")) {
            Kind::Cnf
        } else if text.lines().any(|l| l == ".add") {
            Kind::Add
        } else {
            Kind::Bdd
        };
        v.push(Sample { name: p.file_name().unwrap().to_string_lossy().into_owned(), kind, bytes });
    }
    // Binary dumps (BDDs only), one with complemented edges and names.
    let mgr = Cudd::new();
    let x: Vec<_> = (0..5).map(|i| mgr.bdd_var(i).unwrap()).collect();
    let f = (&x[0] & !&x[2]) | (&x[1] ^ &x[4]);
    let g = !&(&x[3] | &x[0]);
    for (i, h) in [f, g].iter().enumerate() {
        let mut buf = Vec::new();
        let opts = StoreOptions {
            mode: DddmpMode::Binary,
            var_names: if i == 1 { Some((0..5).map(|j| format!("v{j}")).collect()) } else { None },
            ..Default::default()
        };
        h.store_to(&mut buf, &opts).unwrap();
        v.push(Sample { name: format!("binary{i}"), kind: Kind::Bdd, bytes: buf });
    }
    v.push(Sample { name: "matrix".into(), kind: Kind::Matrix, bytes: MATRIX.as_bytes().to_vec() });
    v.push(Sample { name: "harwell".into(), kind: Kind::Harwell, bytes: harwell().into_bytes() });
    v
}

// ---------------------------------------------------------------------
// Mutations
// ---------------------------------------------------------------------

const NUMBERS: &[&str] = &[
    "-1", "0", "1", "2", "3", "7", "-7", "64", "65536", "2147483647", "-2147483648", "2147483648", "4294967295",
    "99999999999", "1e309", "nan", "-0",
];
const TOKENS: &[&str] = &[
    ".nodes", ".end", ".nroots 3", ".nvars 0", ".nnodes 1", ".mode B", ".mode A", ".add", ".varinfo 3", "T", "-",
    "p cnf 3 2", "c", "1 T 1 0 0", "x",
];

fn lines(b: &[u8]) -> Vec<Vec<u8>> {
    b.split_inclusive(|&c| c == b'\n').map(|l| l.to_vec()).collect()
}

/// Byte ranges of the decimal numbers in `b`.
fn numbers(b: &[u8]) -> Vec<(usize, usize)> {
    let mut v = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let s = if i > 0 && b[i - 1] == b'-' { i - 1 } else { i };
            let mut e = i;
            while e < b.len() && (b[e].is_ascii_digit() || b[e] == b'.') {
                e += 1;
            }
            v.push((s, e));
            i = e;
        } else {
            i += 1;
        }
    }
    v
}

fn mutate(rng: &mut Rng, src: &[u8], binary: bool) -> Vec<u8> {
    let mut b = src.to_vec();
    for _ in 0..1 + rng.below(3) {
        if b.is_empty() {
            break;
        }
        match rng.below(if binary { 9 } else { 8 }) {
            0 | 1 | 2 => {
                // A number (in the text part) becomes a hostile one.
                let nums = numbers(&b);
                if nums.is_empty() {
                    continue;
                }
                let (s, e) = nums[rng.below(nums.len())];
                let n = NUMBERS[rng.below(NUMBERS.len())].as_bytes();
                b.splice(s..e, n.iter().copied());
            }
            3 => {
                let mut l = lines(&b);
                let i = rng.below(l.len());
                l.remove(i);
                b = l.concat();
            }
            4 => {
                let mut l = lines(&b);
                let i = rng.below(l.len());
                let x = l[i].clone();
                l.insert(rng.below(l.len() + 1), x);
                b = l.concat();
            }
            5 => {
                let mut l = lines(&b);
                let (i, j) = (rng.below(l.len()), rng.below(l.len()));
                l.swap(i, j);
                b = l.concat();
            }
            6 => {
                let mut l = lines(&b);
                let t = format!("{}\n", TOKENS[rng.below(TOKENS.len())]);
                l.insert(rng.below(l.len() + 1), t.into_bytes());
                b = l.concat();
            }
            7 => {
                let n = rng.below(b.len() + 1);
                b.truncate(n);
            }
            _ => {
                // Binary payload: random bytes.
                for _ in 0..1 + rng.below(4) {
                    let i = rng.below(b.len());
                    b[i] = rng.below(256) as u8;
                }
            }
        }
    }
    b
}

// ---------------------------------------------------------------------
// Targets
// ---------------------------------------------------------------------

fn manager(nvars: u32) -> DdManager {
    let mut dd = DdManager::init(nvars, 0, 256, 1024, 0).unwrap();
    dd.set_stdout(Box::new(std::io::sink()));
    dd.set_stderr(Box::new(std::io::sink()));
    dd
}

/// Variable names of the original sample (for `DDDMP_VAR_MATCHNAMES`).
fn var_names(src: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(src);
    for l in text.lines() {
        let l = l.trim_start_matches("c ");
        if let Some(r) = l.strip_prefix(".orderedvarnames") {
            return r.split_whitespace().map(String::from).collect();
        }
    }
    (0..8).map(|i| format!("v{i}")).collect()
}

/// Checks after a successful load: the roots are referenced and the
/// manager is consistent.
///
/// A root id 0 gives a `NULL` root (C references it and crashes). ADD
/// loads can break the dead-node counts (C bug kept in `cudd::dddmp`, see
/// `Cudd::add_load`): `check` is false for them.
fn release_and_check(dd: &mut DdManager, roots: &[DdNode], check: bool) -> Result<(), String> {
    let roots: Vec<DdNode> = roots.iter().copied().filter(|&r| r != DdNode::default()).collect();
    let roots = &roots[..];
    for &r in roots {
        if dd.node_ref_count(r) == 0 {
            return Err(format!("root {r:?} is not referenced"));
        }
    }
    for &r in roots {
        dd.recursive_deref(r);
    }
    if check && dd.debug_check() != 0 {
        return Err("debug_check fails after the load".into());
    }
    Ok(())
}

/// Runs one target on `bytes`; `Err` for a contract violation (not a panic).
fn run(rng: &mut Rng, kind: Kind, src: &[u8], bytes: &[u8], target: usize, label: &mut String) -> Result<(), String> {
    match kind {
        Kind::Bdd | Kind::Add | Kind::Cnf => {
            let add = kind == Kind::Add;
            let nvars = [0u32, 3, 20, 200][rng.below(4)];
            let mut dd = manager(nvars);
            let size = dd.read_size() as usize;
            let names: Vec<Option<String>> = {
                let n = var_names(src);
                (0..size).map(|i| n.get(i).cloned()).collect()
            };
            let ids: Vec<i32> = (0..size as i32).map(|i| if rng.below(8) == 0 { -1 } else { i }).collect();
            let mode = [DDDMP_VAR_MATCHIDS, DDDMP_VAR_MATCHPERMIDS, DDDMP_VAR_MATCHAUXIDS, DDDMP_VAR_MATCHNAMES, DDDMP_VAR_COMPOSEIDS][rng.below(5)];
            let (vn, aux, comp) = match mode {
                DddmpVarMatchType::MatchNames => (Some(&names[..]), None, None),
                DddmpVarMatchType::MatchAuxIds => (None, Some(&ids[..]), None),
                DddmpVarMatchType::ComposeIds => (None, None, Some(&ids[..])),
                _ => (None, None, None),
            };
            *label = format!("target {target} nvars {nvars} {mode:?}");
            let mut fp = DddmpFile::from_bytes(bytes.to_vec());
            let r = match (kind, target) {
                (_, 0) => {
                    let _ = cudd_header_load(None, Some(&mut fp));
                    Ok(())
                }
                (Kind::Cnf, _) => {
                    // The roots are not always referenced, and Cudd_DebugCheck
                    // fails after loading the valid C dumps too: panics only.
                    let _ = cudd_bdd_load_cnf(&mut dd, mode, vn, aux, comp, DDDMP_MODE_DEFAULT, None, Some(&mut fp));
                    Ok(())
                }
                (_, 1) => {
                    let load = if add { cudd_add_array_load } else { cudd_bdd_array_load };
                    let (n, roots) = load(&mut dd, DDDMP_ROOT_MATCHLIST, None, mode, vn, aux, comp, DDDMP_MODE_DEFAULT, None, Some(&mut fp));
                    match roots {
                        Some(r) if n > 0 => release_and_check(&mut dd, &r[..(n as usize).min(r.len())], !add),
                        _ => Ok(()),
                    }
                }
                _ => {
                    // obj layer: Err or Ok, never a panic.
                    let mgr = Cudd::new();
                    for i in 0..nvars as usize {
                        let _ = mgr.bdd_var(i);
                    }
                    let opts = LoadOptions {
                        var_match: match rng.below(5) {
                            0 => VarMatch::Ids,
                            1 => VarMatch::PermIds,
                            2 => VarMatch::AuxIds(ids.clone()),
                            3 => VarMatch::Names(names.iter().map(|n| n.clone().unwrap_or_default()).collect()),
                            _ => VarMatch::ComposeIds(ids.iter().map(|&i| i as usize).collect()), // negative: too large
                        },
                    };
                    let mut rd = bytes;
                    if add {
                        let _ = mgr.add_array_load_from(&mut rd, &opts);
                    } else {
                        let _ = mgr.bdd_array_load_from(&mut rd, &opts);
                    }
                    if !add && mgr.debug_check().is_err() {
                        Err("obj: debug_check fails after the load".into())
                    } else {
                        Ok(())
                    }
                }
            };
            r
        }
        Kind::Matrix | Kind::Harwell => {
            let mut dd = manager(0);
            let (mut x, mut y, mut xn, mut yn) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            let (mut nx, mut ny, mut m, mut n) = (0, 0, 0, 0);
            let mut e = DdNode::default();
            let (bx, sx, by, sy) = (rng.below(3) as i32, 1 + rng.below(2) as i32, rng.below(3) as i32, 1 + rng.below(2) as i32);
            let mut rd = bytes;
            let mut fp = CFile::new(&mut rd);
            *label = format!("b/s {bx} {sx} {by} {sy}");
            let ok = match (kind, target % 2) {
                (Kind::Matrix, 0) => dd.add_read(&mut fp, &mut e, &mut x, &mut y, &mut xn, &mut yn, &mut nx, &mut ny, &mut m, &mut n, bx, sx, by, sy),
                (Kind::Matrix, _) => dd.bdd_read(&mut fp, &mut e, &mut x, &mut y, &mut nx, &mut ny, &mut m, &mut n, bx, sx, by, sy),
                _ => dd.add_harwell(&mut fp, &mut e, &mut x, &mut y, &mut xn, &mut yn, &mut nx, &mut ny, &mut m, &mut n, bx, sx, by, sy, 0),
            };
            if ok == 1 {
                release_and_check(&mut dd, &[e], true)
            } else {
                Ok(())
            }
        }
    }
}

#[derive(Default)]
struct Site {
    count: usize,
    sample: String,
}

fn fuzz(seeds: usize, salt: u64, report: bool, dump: Option<&str>) -> (usize, BTreeMap<(String, String), Site>) {
    let samples = samples();
    let mut sites: BTreeMap<(String, String), Site> = BTreeMap::new();
    let mut total = 0;
    let trace = std::env::var("CUDD_FUZZ_TRACE").is_ok();
    // `CUDD_FUZZ_ONLY=<sample>:<mutant>` reads one mutant only.
    let only: Option<(String, usize)> = std::env::var("CUDD_FUZZ_ONLY")
        .ok()
        .and_then(|v| v.rsplit_once(':').and_then(|(n, m)| Some((n.to_string(), m.parse().ok()?))));
    let mut time: BTreeMap<String, f64> = BTreeMap::new();
    for (si, s) in samples.iter().enumerate() {
        let binary = s.name.starts_with("binary");
        let targets = match s.kind {
            Kind::Matrix => 2,
            Kind::Harwell => 1,
            Kind::Cnf => 2,
            _ => 3,
        };
        for k in 0..seeds {
            let seed = ((si as u64) << 32 | k as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ salt.wrapping_mul(0x2545_f491_4f6c_dd1d) | 1;
            let mut rng = Rng(seed);
            let bytes = mutate(&mut rng, &s.bytes, binary);
            if only.as_ref().is_some_and(|(n, m)| *n != s.name || *m != k) {
                continue;
            }
            for target in 0..targets {
                total += 1;
                if trace {
                    println!("TRY {} mutant {k} target {target}", s.name);
                    if let Some(dir) = dump {
                        std::fs::write(format!("{dir}/current.in"), &bytes).unwrap();
                    }
                }
                let mut label = String::new();
                let t0 = std::time::Instant::now();
                let r = guarded(|| run(&mut rng, s.kind, &s.bytes, &bytes, target, &mut label));
                *time.entry(format!("{:?} target {target}", s.kind)).or_insert(0.0) += t0.elapsed().as_secs_f64();
                let (loc, msg) = match r {
                    Ok(Ok(())) => continue,
                    Ok(Err(e)) => (String::from("(contract)"), e),
                    Err((loc, msg)) => (loc, msg),
                };
                let layer = if target == 2 && matches!(s.kind, Kind::Bdd | Kind::Add) { "obj" } else { "C-style" };
                if layer == "C-style" && c_ub(&loc, &msg) {
                    continue;
                }
                let e = sites.entry((loc.clone(), format!("{} {layer}", s.kind_name()))).or_default();
                e.count += 1;
                if e.sample.is_empty() {
                    e.sample = format!("{} mutant {k} [{label}]: {msg}", s.name);
                }
                if let Some(dir) = dump {
                    let f = format!("{dir}/{}-{k}-t{target}.in", s.name);
                    std::fs::write(&f, &bytes).unwrap();
                    if report {
                        println!("DUMP {f} {loc} [{label}] {msg}");
                    }
                }
            }
        }
    }
    if report {
        for (k, t) in &time {
            println!("TIME {t:8.2} s {k}");
        }
        for ((loc, kind), st) in &sites {
            println!("SITE {:5} {loc} [{kind}] {}", st.count, st.sample);
        }
    }
    (total, sites)
}

impl Sample {
    fn kind_name(&self) -> String {
        format!("{:?}", self.kind)
    }
}

#[test]
fn fuzz_file_readers() {
    // Mutants with huge sizes make the readers allocate gigabytes, which C
    // and the port fail cleanly only when the address space is limited:
    // on Linux the test runs itself again under `ulimit -v` (4 GB).
    if cfg!(target_os = "linux") && std::env::var("CUDD_FUZZ_CHILD").is_err() {
        let exe = std::env::current_exe().expect("test executable");
        let status = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg("ulimit -v 4000000 && ulimit -t 600 && exec \"$0\" fuzz_file_readers --exact --test-threads=1")
            .arg(&exe)
            .env("CUDD_FUZZ_CHILD", "1")
            .status()
            .expect("running /bin/sh");
        assert!(status.success(), "the file fuzzer failed under ulimit -v (see its output above)");
        return;
    }
    let seeds = env_usize("CUDD_FUZZ_SEEDS", 40);
    let salt = std::env::var("CUDD_DIFFTEST_SALT").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let report = std::env::var("CUDD_FUZZ_REPORT").is_ok();
    let dump = std::env::var("CUDD_FUZZ_DUMP").ok();
    // Allocations sized by the file fail under the address-space limit:
    // as a C program can, install a handler that returns (the default one
    // exits like C's MMout_of_memory) so that the readers report the error.
    cudd::cudd::api::install_out_of_memory_handler(cudd::cudd::util::out_of_mem_silent);
    let (total, sites) = fuzz(seeds, salt, report, dump.as_deref());
    let bad: usize = sites.values().map(|s| s.count).sum();
    if bad > 0 {
        let mut msg = format!("{bad} of {total} reads panicked or broke the manager:\n");
        for ((loc, kind), st) in &sites {
            msg += &format!("{loc} [{kind}] x{}: {}\n", st.count, st.sample);
        }
        panic!("{msg}");
    }
}
