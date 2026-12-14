//! Adapters and checks for `spec::io`: printing (minterms, covers, debug output,
//! two-literal clauses) and dumping (dot, BLIF, DDcal, factored forms). Outputs are read
//! back and compared semantically with the models; names and addresses are never compared.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};

use spec::io as s;
use spec::{AddFn, Family, Tt};

use crate::cfile::MemFile;
use crate::cimpl::{CImpl, CNode};
use crate::ffi::*;
use crate::gen::{self, Rng};
use crate::harness::{for_cases, Cfg, Check, Stats};
use crate::imp::DdImpl;

/// A dump function of `Cudd_Dump*` shape (`n`, `f`, `inames`, `onames`, `fp`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dump {
    /// `Cudd_DumpDot` (BDDs or ADDs).
    Dot,
    /// `Cudd_DumpBlif` (`mname = NULL`, `mv = 0`).
    Blif,
    /// `Cudd_DumpBlifBody` (`mv = 0`).
    BlifBody,
    /// `Cudd_DumpDDcal`.
    DDcal,
    /// `Cudd_DumpFactoredForm`.
    FactoredForm,
}

/// Operations of `spec::io` an implementation provides. Text results are what was printed
/// (to the manager's stdout, or to the dump stream), with the return value.
pub trait IoOps: DdImpl {
    /// `Cudd_PrintMinterm` on a BDD.
    fn print_minterm(&mut self, f: Self::Bdd) -> (i32, String);
    /// `Cudd_PrintMinterm` on an ADD.
    fn print_minterm_add(&mut self, f: Self::Add) -> (i32, String);
    /// `Cudd_bddPrintCover`.
    fn print_cover(&mut self, l: Self::Bdd, u: Self::Bdd) -> (i32, String);
    /// `Cudd_PrintDebug` on a BDD.
    fn print_debug(&mut self, f: Self::Bdd, n: i32, pr: i32) -> (i32, String);
    /// `Cudd_PrintDebug` on an ADD.
    fn print_debug_add(&mut self, f: Self::Add, n: i32, pr: i32) -> (i32, String);
    /// `Cudd_zddPrintMinterm`.
    fn zdd_print_minterm(&mut self, z: Self::Zdd) -> (i32, String);
    /// `Cudd_PrintTwoLiteralClauses(f, names = NULL, fp = NULL)`.
    fn print_two_literal_clauses(&mut self, f: Self::Bdd) -> (i32, String);
    /// A `Cudd_Dump*` function on BDDs.
    fn dump(&mut self, which: Dump, fs: &[Self::Bdd], inames: Option<&[String]>, onames: Option<&[String]>) -> (i32, String);
    /// `Cudd_DumpDot` on ADDs.
    fn dump_dot_add(&mut self, fs: &[Self::Add], inames: Option<&[String]>, onames: Option<&[String]>) -> (i32, String);
    /// `Cudd_zddDumpDot`.
    fn zdd_dump_dot(&mut self, fs: &[Self::Zdd], inames: Option<&[String]>, onames: Option<&[String]>) -> (i32, String);
    /// `Cudd_FactoredFormString`.
    fn factored_form_string(&mut self, f: Self::Bdd, inames: Option<&[String]>) -> Option<String>;
}

// ---------------------------------------------------------------------------
// C adapter
// ---------------------------------------------------------------------------

extern "C" {
    fn Cudd_PrintMinterm(dd: *mut DdManager, f: *mut DdNode) -> c_int;
    fn Cudd_bddPrintCover(dd: *mut DdManager, l: *mut DdNode, u: *mut DdNode) -> c_int;
    fn Cudd_PrintDebug(dd: *mut DdManager, f: *mut DdNode, n: c_int, pr: c_int) -> c_int;
    fn Cudd_zddPrintMinterm(dd: *mut DdManager, f: *mut DdNode) -> c_int;
    fn Cudd_PrintTwoLiteralClauses(dd: *mut DdManager, f: *mut DdNode, names: *mut *mut c_char, fp: *mut c_void) -> c_int;
    fn Cudd_DumpDot(dd: *mut DdManager, n: c_int, f: *mut *mut DdNode, i: *const *const c_char, o: *const *const c_char, fp: *mut c_void) -> c_int;
    fn Cudd_zddDumpDot(dd: *mut DdManager, n: c_int, f: *mut *mut DdNode, i: *const *const c_char, o: *const *const c_char, fp: *mut c_void) -> c_int;
    fn Cudd_DumpBlif(
        dd: *mut DdManager,
        n: c_int,
        f: *mut *mut DdNode,
        i: *const *const c_char,
        o: *const *const c_char,
        mname: *mut c_char,
        fp: *mut c_void,
        mv: c_int,
    ) -> c_int;
    fn Cudd_DumpBlifBody(dd: *mut DdManager, n: c_int, f: *mut *mut DdNode, i: *const *const c_char, o: *const *const c_char, fp: *mut c_void, mv: c_int) -> c_int;
    fn Cudd_DumpDDcal(dd: *mut DdManager, n: c_int, f: *mut *mut DdNode, i: *const *const c_char, o: *const *const c_char, fp: *mut c_void) -> c_int;
    fn Cudd_DumpFactoredForm(dd: *mut DdManager, n: c_int, f: *mut *mut DdNode, i: *const *const c_char, o: *const *const c_char, fp: *mut c_void) -> c_int;
    fn Cudd_FactoredFormString(dd: *mut DdManager, f: *mut DdNode, i: *const *const c_char) -> *mut c_char;
    fn free(p: *mut c_void);
}

/// Owned C strings and a `char const * const *` over them (NULL for `None`).
struct Names {
    _owned: Vec<CString>,
    ptrs: Vec<*const c_char>,
}

impl Names {
    fn new(v: Option<&[String]>) -> Option<Names> {
        let v = v?;
        let owned: Vec<CString> = v.iter().map(|s| CString::new(s.as_str()).expect("no NUL")).collect();
        let ptrs = owned.iter().map(|c| c.as_ptr()).collect();
        Some(Names { _owned: owned, ptrs })
    }
}

fn names_ptr(n: &Option<Names>) -> *const *const c_char {
    n.as_ref().map_or(std::ptr::null(), |n| n.ptrs.as_ptr())
}

impl CImpl {
    /// Runs `f` with the manager's stdout redirected to a memory stream.
    fn c_capture(&mut self, f: impl FnOnce(*mut DdManager) -> c_int) -> (i32, String) {
        let out = MemFile::writer();
        // SAFETY: valid manager and stream; restored before the stream is closed.
        unsafe { Cudd_SetStdout(self.dd, out.fp) };
        let r = f(self.dd);
        let text = out.text();
        // SAFETY: as above.
        unsafe { Cudd_SetStdout(self.dd, self.devnull()) };
        (r, text)
    }
    fn c_dump(
        &mut self,
        zdd: bool,
        which: Dump,
        fs: &[CNode],
        inames: Option<&[String]>,
        onames: Option<&[String]>,
    ) -> (i32, String) {
        let out = MemFile::writer();
        let (i, o) = (Names::new(inames), Names::new(onames));
        let (ip, op) = (names_ptr(&i), names_ptr(&o));
        let mut v: Vec<*mut DdNode> = fs.iter().map(|h| h.0).collect();
        let (dd, n, fp) = (self.dd, v.len() as c_int, out.fp);
        let fv = v.as_mut_ptr();
        // SAFETY: live manager and nodes; name arrays cover the variables / outputs or are
        // NULL; open stream.
        let r = unsafe {
            match (zdd, which) {
                (true, _) => Cudd_zddDumpDot(dd, n, fv, ip, op, fp),
                (false, Dump::Dot) => Cudd_DumpDot(dd, n, fv, ip, op, fp),
                (false, Dump::Blif) => Cudd_DumpBlif(dd, n, fv, ip, op, std::ptr::null_mut(), fp, 0),
                (false, Dump::BlifBody) => Cudd_DumpBlifBody(dd, n, fv, ip, op, fp, 0),
                (false, Dump::DDcal) => Cudd_DumpDDcal(dd, n, fv, ip, op, fp),
                (false, Dump::FactoredForm) => Cudd_DumpFactoredForm(dd, n, fv, ip, op, fp),
            }
        };
        (r, out.text())
    }
}

impl IoOps for CImpl {
    fn print_minterm(&mut self, f: CNode) -> (i32, String) {
        // SAFETY: live node.
        self.c_capture(|dd| unsafe { Cudd_PrintMinterm(dd, f.0) })
    }
    fn print_minterm_add(&mut self, f: CNode) -> (i32, String) {
        // SAFETY: live node.
        self.c_capture(|dd| unsafe { Cudd_PrintMinterm(dd, f.0) })
    }
    fn print_cover(&mut self, l: CNode, u: CNode) -> (i32, String) {
        // SAFETY: live nodes.
        self.c_capture(|dd| unsafe { Cudd_bddPrintCover(dd, l.0, u.0) })
    }
    fn print_debug(&mut self, f: CNode, n: i32, pr: i32) -> (i32, String) {
        // SAFETY: live node.
        self.c_capture(|dd| unsafe { Cudd_PrintDebug(dd, f.0, n, pr) })
    }
    fn print_debug_add(&mut self, f: CNode, n: i32, pr: i32) -> (i32, String) {
        // SAFETY: live node.
        self.c_capture(|dd| unsafe { Cudd_PrintDebug(dd, f.0, n, pr) })
    }
    fn zdd_print_minterm(&mut self, z: CNode) -> (i32, String) {
        // SAFETY: live node.
        self.c_capture(|dd| unsafe { Cudd_zddPrintMinterm(dd, z.0) })
    }
    fn print_two_literal_clauses(&mut self, f: CNode) -> (i32, String) {
        // SAFETY: live node; NULL names and stream select the defaults.
        self.c_capture(|dd| unsafe { Cudd_PrintTwoLiteralClauses(dd, f.0, std::ptr::null_mut(), std::ptr::null_mut()) })
    }
    fn dump(&mut self, which: Dump, fs: &[CNode], inames: Option<&[String]>, onames: Option<&[String]>) -> (i32, String) {
        self.c_dump(false, which, fs, inames, onames)
    }
    fn dump_dot_add(&mut self, fs: &[CNode], inames: Option<&[String]>, onames: Option<&[String]>) -> (i32, String) {
        self.c_dump(false, Dump::Dot, fs, inames, onames)
    }
    fn zdd_dump_dot(&mut self, fs: &[CNode], inames: Option<&[String]>, onames: Option<&[String]>) -> (i32, String) {
        self.c_dump(true, Dump::Dot, fs, inames, onames)
    }
    fn factored_form_string(&mut self, f: CNode, inames: Option<&[String]>) -> Option<String> {
        let i = Names::new(inames);
        // SAFETY: live node; names cover the variables or NULL.
        let p = unsafe { Cudd_FactoredFormString(self.dd, f.0, names_ptr(&i)) };
        if p.is_null() {
            return None;
        }
        // SAFETY: NUL-terminated string allocated by CUDD with malloc.
        let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
        // SAFETY: as above.
        unsafe { free(p as *mut c_void) };
        Some(s)
    }
}

// ---------------------------------------------------------------------------
// Checks
// ---------------------------------------------------------------------------

/// The checks of this category.
pub fn checks<I: IoOps>() -> Vec<Check> {
    vec![
        ("print_minterm", check_print_minterm::<I>),
        ("print_minterm@add", check_print_minterm_add::<I>),
        ("bdd_print_cover", check_print_cover::<I>),
        ("print_debug", check_print_debug::<I>),
        ("print_debug@add", check_print_debug_add::<I>),
        ("print_debug@zero", check_print_debug_zero::<I>),
        ("zdd_print_minterm", check_zdd_print_minterm::<I>),
        ("print_two_literal_clauses", check_tlc::<I>),
        ("dump_dot", check_dump_dot::<I>),
        ("dump_dot@add", check_dump_dot_add::<I>),
        ("zdd_dump_dot", check_zdd_dump_dot::<I>),
        ("dump_blif", |c, s| check_dump_bool::<I>(c, s, Dump::Blif)),
        ("dump_blif_body", |c, s| check_dump_bool::<I>(c, s, Dump::BlifBody)),
        ("dump_ddcal", |c, s| check_dump_bool::<I>(c, s, Dump::DDcal)),
        ("dump_factored_form", |c, s| check_dump_bool::<I>(c, s, Dump::FactoredForm)),
        ("factored_form_string", check_factored_form_string::<I>),
    ]
}

/// Input names `v<i>_` (distinct from every output name used below), or `None`.
fn maybe_inames(r: &mut Rng, n: usize) -> Option<Vec<String>> {
    r.chance(0.5).then(|| (0..n).map(|i| format!("v{i}_")).collect())
}

fn maybe_onames(r: &mut Rng, k: usize) -> Option<Vec<String>> {
    r.chance(0.5).then(|| (0..k).map(|i| format!("out{i}")).collect())
}

/// Maps an input name back to its index: the given names, or the default spellings of a
/// variable index when no names were given (`i` in dot and BLIF, `x<i>` in factored
/// forms, `v<i>` in DDcal; `I-1`).
fn input_index(inames: &Option<Vec<String>>, n: usize, s: &str) -> Option<usize> {
    let i = match inames {
        Some(v) => v.iter().position(|x| x == s)?,
        None => s.strip_prefix('x').or_else(|| s.strip_prefix('v')).unwrap_or(s).parse().ok()?,
    };
    (i < n).then_some(i)
}

fn check_print_minterm<I: IoOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "print_minterm", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let n = d.nvars();
        let f = gen::tt(r, n);
        let h = d.bdd_from_tt(&f);
        let (ret, text) = d.print_minterm(h);
        let ps = s::parse_products(&text, n);
        let ok = ret == 1 && ps.as_ref().is_some_and(|p| s::print_minterm_ok(&f, p));
        st.record("print_minterm", ok, || format!("{tag} f={f:?} ret={ret}: {text:?}"));
    });
}

fn check_print_minterm_add<I: IoOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "print_minterm@add", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let n = d.nvars();
        let f = gen::add(r, n);
        let h = d.add_from_fn(&f);
        let (ret, text) = d.print_minterm_add(h);
        let ps = s::parse_products(&text, n);
        // the background of a fresh manager is the constant 0
        let ok = ret == 1 && ps.as_ref().is_some_and(|p| s::print_minterm_add_ok(&f, 0.0, p));
        st.record("print_minterm@add", ok, || format!("{tag} f={f:?} ret={ret}: {text:?}"));
    });
}

fn check_print_cover<I: IoOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_print_cover", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let n = d.nvars();
        let l = gen::tt(r, n);
        let u = l.or(&gen::tt(r, n));
        let (hl, hu) = (d.bdd_from_tt(&l), d.bdd_from_tt(&u));
        let (ret, text) = d.print_cover(hl, hu);
        let ps = s::parse_products(&text, n);
        let ok = ret == 1 && ps.as_ref().is_some_and(|p| s::print_cover_ok(&l, &u, p));
        st.record("bdd_print_cover", ok, || format!("{tag} l={l:?} u={u:?} ret={ret}: {text:?}"));
    });
}

/// Checks `Cudd_PrintDebug` output against the counts and, where printed, the products and
/// the node list.
fn debug_ok(text: &str, pr: i32, n: usize, dag: usize, leaves: usize, minterms: f64, prods_ok: &dyn Fn(&[s::Product]) -> bool) -> bool {
    let (want_counts, want_prods, want_nodes) = s::print_debug_parts(pr);
    let (counts, prods, nodes) = s::split_debug_output(text);
    if !want_counts {
        return text.trim().is_empty();
    }
    let counts_ok = counts.len() == 1 && {
        let (nd, lv, mt) = s::parse_counts(&counts[0]);
        nd == Some(dag as f64) && lv.is_none_or(|l| l == leaves as f64) && mt == Some(minterms)
    };
    let prods_ok = if want_prods {
        s::parse_products(&prods, n).is_some_and(|p| prods_ok(&p))
    } else {
        prods.trim().is_empty()
    };
    let nodes_ok = if want_nodes { nodes.len() == s::debug_node_lines(dag, leaves) } else { nodes.is_empty() };
    counts_ok && prods_ok && nodes_ok
}

/// A short description of `Cudd_PrintDebug` output for failure messages.
fn debug_summary(text: &str) -> String {
    let (counts, prods, nodes) = s::split_debug_output(text);
    format!("counts {counts:?}, {} product lines, {} node lines", prods.lines().count(), nodes.len())
}

fn check_print_debug<I: IoOps>(cfg: &Cfg, st: &mut Stats) {
    // a fresh manager per case: Cudd_CountMinterm (called by Cudd_PrintDebug) corrupts the
    // constant table of the manager it runs in (count_minterm_add@constant_table, already
    // reported), which later cases would inherit
    for_cases::<I>(cfg, st, "print_debug", 0, cfg.nmax, |_| 0, |_, r, st, tag| {
        let n = r.below(cfg.nmax as u64 + 1) as usize;
        let mut d = I::new(n, 0);
        let d = &mut d;
        // the zero function is `print_debug@zero`
        let f = gen::tt_nonzero(r, n);
        let h = d.bdd_from_tt(&f);
        let pr = r.below(5) as i32;
        let (ret, text) = d.print_debug(h, n as i32, pr);
        let dag = d.bdd_dag_size(h);
        let ok = ret == 1 && debug_ok(&text, pr, n, dag, 1, f.count() as f64, &|p| s::print_minterm_ok(&f, p));
        st.record("print_debug", ok, || format!("{tag} pr={pr} DagSize={dag} minterms={} ret={ret}: {} f={f:?}", f.count(), debug_summary(&text)));
    });
}

fn check_print_debug_add<I: IoOps>(cfg: &Cfg, st: &mut Stats) {
    // fresh managers, as in `print_debug`
    for_cases::<I>(cfg, st, "print_debug@add", 0, cfg.nmax, |_| 0, |_, r, st, tag| {
        let n = r.below(cfg.nmax as u64 + 1) as usize;
        let mut d = I::new(n, 0);
        let d = &mut d;
        let mut f = gen::add(r, n);
        if f.as_const() == Some(0.0) {
            f = AddFn::constant(n, 1.0); // the zero function is `print_debug@zero`
        }
        let h = d.add_from_fn(&f);
        let pr = r.below(5) as i32;
        let (ret, text) = d.print_debug_add(h, n as i32, pr);
        let dag = d.add_dag_size(h);
        let mut vals: Vec<f64> = f.values().to_vec();
        vals.sort_by(|a, b| a.partial_cmp(b).expect("no NaN"));
        vals.dedup_by(|a, b| spec::addfn::same_value(*a, *b));
        // Cudd_CountMinterm of an ADD counts the minterms with a non-zero value
        let minterms = f.values().iter().filter(|&&v| v != 0.0).count() as f64;
        let ok = ret == 1 && debug_ok(&text, pr, n, dag, vals.len(), minterms, &|p| s::print_minterm_add_ok(&f, 0.0, p));
        st.record("print_debug@add", ok, || format!("{tag} pr={pr} DagSize={dag} leaves={} minterms={minterms} ret={ret}: {} f={f:?}", vals.len(), debug_summary(&text)));
    });
}

/// `Cudd_PrintDebug` of the zero BDD / ADD with `pr > 0`: the documented statistics
/// (1 node, 1 leaf, 0 minterms).
fn check_print_debug_zero<I: IoOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "print_debug@zero", 0, cfg.nmax, |_| 0, |_, r, st, tag| {
        let n = r.below(cfg.nmax as u64 + 1) as usize;
        let mut d = I::new(n, 0);
        let d = &mut d;
        let pr = 1 + r.below(4) as i32;
        let add = r.chance(0.5);
        let (ret, text) = if add {
            let z = d.add_const(0.0);
            d.print_debug_add(z, n as i32, pr)
        } else {
            let z = d.bdd_zero();
            d.print_debug(z, n as i32, pr)
        };
        let zero = Tt::zero(n);
        let ok = ret == 1 && debug_ok(&text, pr, n, 1, 1, 0.0, &|p| s::print_minterm_ok(&zero, p));
        st.record("print_debug@zero", ok, || format!("{tag} {} pr={pr} ret={ret}: {text:?}", if add { "ADD" } else { "BDD" }));
    });
}

fn check_zdd_print_minterm<I: IoOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_print_minterm", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let nz = d.nzvars();
        let fam = gen::family(r, nz);
        let z = d.zdd_from_family(&fam);
        let (ret, text) = d.zdd_print_minterm(z);
        let ps = s::parse_products(&text, nz);
        let ok = ret == 1 && ps.as_ref().is_some_and(|p| s::zdd_print_minterm_ok(&fam, p));
        st.record("zdd_print_minterm", ok, || format!("{tag} family={fam:?} ret={ret}: {text:?}"));
    });
}

fn check_tlc<I: IoOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "print_two_literal_clauses", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let n = d.nvars();
        // functions with many short clauses: conjunctions of random 1-2 literal clauses
        let mut f = Tt::one(n);
        if n > 0 {
            for _ in 0..r.below(4) {
                let (i, j) = (r.below(n as u64) as usize, r.below(n as u64) as usize);
                f = f.and(&Tt::literal(n, i, r.chance(0.5)).or(&Tt::literal(n, j, r.chance(0.5))));
            }
            if r.chance(0.3) {
                f = f.and(&gen::tt(r, n).or(&gen::tt(r, n)));
            }
        }
        let h = d.bdd_from_tt(&f);
        let (ret, text) = d.print_two_literal_clauses(h);
        let cl = s::parse_two_literal_clauses(&text);
        let ok = ret == 1 && cl.as_ref().is_some_and(|c| spec::bdd::find_two_literal_clauses_ok(&f, c));
        st.record("print_two_literal_clauses", ok, || format!("{tag} f={f:?} ret={ret}: {text:?} parsed {cl:?}"));
    });
}

fn random_bdds<I: IoOps>(d: &mut I, r: &mut Rng) -> (Vec<I::Bdd>, Vec<Tt>) {
    let n = d.nvars();
    let k = 1 + r.below(3) as usize;
    let fs: Vec<Tt> = (0..k).map(|_| gen::tt(r, n)).collect();
    let hs = fs.iter().map(|t| d.bdd_from_tt(t)).collect();
    (hs, fs)
}

/// Output names as written: the given ones, else any (checked by position).
fn names_ok(got: &[String], onames: &Option<Vec<String>>) -> bool {
    onames.as_ref().is_none_or(|o| got == o.as_slice())
}

fn check_dump_dot<I: IoOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "dump_dot", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let n = d.nvars();
        let (hs, fs) = random_bdds(d, r);
        let (inames, onames) = (maybe_inames(r, n), maybe_onames(r, fs.len()));
        let (ret, text) = d.dump(Dump::Dot, &hs, inames.as_deref(), onames.as_deref());
        let got = s::parse_dot(&text).and_then(|g| g.bdd_functions(n, &|l| input_index(&inames, n, l)));
        let ok = ret == 1
            && got.as_ref().is_some_and(|v| {
                v.iter().map(|(_, t)| t.clone()).collect::<Vec<_>>() == fs && names_ok(&v.iter().map(|(s, _)| s.clone()).collect::<Vec<_>>(), &onames)
            });
        st.record("dump_dot", ok, || format!("{tag} fs={fs:?} inames={inames:?} onames={onames:?} ret={ret}: read back {got:?}\n{text}"));
    });
}

fn check_dump_dot_add<I: IoOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "dump_dot@add", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let n = d.nvars();
        let k = 1 + r.below(3) as usize;
        let fs: Vec<AddFn> = (0..k).map(|_| gen::add(r, n)).collect();
        let hs: Vec<I::Add> = fs.iter().map(|a| d.add_from_fn(a)).collect();
        let (inames, onames) = (maybe_inames(r, n), maybe_onames(r, k));
        let (ret, text) = d.dump_dot_add(&hs, inames.as_deref(), onames.as_deref());
        let got = s::parse_dot(&text).and_then(|g| g.add_functions(n, &|l| input_index(&inames, n, l)));
        let ok = ret == 1
            && got.as_ref().is_some_and(|v| {
                v.len() == k && v.iter().zip(&fs).all(|((_, a), b)| a.approx_eq(b, 0.0)) && names_ok(&v.iter().map(|(s, _)| s.clone()).collect::<Vec<_>>(), &onames)
            });
        st.record("dump_dot@add", ok, || format!("{tag} fs={fs:?} ret={ret}: read back {got:?}\n{text}"));
    });
}

fn check_zdd_dump_dot<I: IoOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "zdd_dump_dot", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let nz = d.nzvars();
        let k = 1 + r.below(3) as usize;
        let fams: Vec<Family> = (0..k).map(|_| gen::family(r, nz)).collect();
        let hs: Vec<I::Zdd> = fams.iter().map(|f| d.zdd_from_family(f)).collect();
        let (inames, onames) = (maybe_inames(r, nz), maybe_onames(r, k));
        let (ret, text) = d.zdd_dump_dot(&hs, inames.as_deref(), onames.as_deref());
        let got = s::parse_dot(&text).and_then(|g| g.zdd_families(nz, &|l| input_index(&inames, nz, l)));
        let ok = ret == 1
            && got.as_ref().is_some_and(|v| {
                v.iter().map(|(_, f)| f.clone()).collect::<Vec<_>>() == fams && names_ok(&v.iter().map(|(s, _)| s.clone()).collect::<Vec<_>>(), &onames)
            });
        st.record("zdd_dump_dot", ok, || format!("{tag} families={fams:?} ret={ret}: read back {got:?}\n{text}"));
    });
}

/// BLIF / DDcal / factored-form dumps of BDD arrays, read back.
fn check_dump_bool<I: IoOps>(cfg: &Cfg, st: &mut Stats, which: Dump) {
    let name = match which {
        Dump::Blif => "dump_blif",
        Dump::BlifBody => "dump_blif_body",
        Dump::DDcal => "dump_ddcal",
        Dump::FactoredForm => "dump_factored_form",
        Dump::Dot => unreachable!("dot has its own check"),
    };
    for_cases::<I>(cfg, st, name, 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let n = d.nvars();
        let (hs, fs) = random_bdds(d, r);
        let k = fs.len();
        let (inames, onames) = (maybe_inames(r, n), maybe_onames(r, k));
        let (ret, text) = d.dump(which, &hs, inames.as_deref(), onames.as_deref());
        let inp = |s: &str| input_index(&inames, n, s);
        let got: Option<Vec<(String, Tt)>> = match which {
            Dump::Blif | Dump::BlifBody => s::parse_blif(&text).and_then(|b| {
                // outputs: the given names, else the `.outputs` line (Blif) or the last k
                // defined signals in output order are not documented: use `.outputs`
                let outs: Vec<String> = match (&onames, which) {
                    (Some(o), _) => o.clone(),
                    (None, Dump::Blif) => b.outputs.clone(),
                    (None, _) => (0..k).map(|i| format!("f{i}")).collect(),
                };
                outs.iter().map(|o| Some((o.clone(), b.function(o, n, &inp)?))).collect()
            }),
            Dump::DDcal => s::ddcal_functions(&text, n, &inp),
            _ => {
                let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
                lines
                    .iter()
                    .map(|l| {
                        let (lhs, rhs) = l.split_once('=')?;
                        let atom = |a: &str| s::const_atom(a, n).or_else(|| Some(Tt::var(n, inp(a)?)));
                        Some((lhs.trim().to_string(), s::eval_expr(rhs, s::GENLIB, n, &atom)?))
                    })
                    .collect()
            }
        };
        let ok = ret == 1
            && got.as_ref().is_some_and(|v| {
                v.len() == k
                    && v.iter().map(|(_, t)| t.clone()).collect::<Vec<_>>() == fs
                    && names_ok(&v.iter().map(|(s, _)| s.clone()).collect::<Vec<_>>(), &onames)
            });
        st.record(name, ok, || format!("{tag} fs={fs:?} inames={inames:?} onames={onames:?} ret={ret}: read back {got:?}\n{text}"));
    });
}

fn check_factored_form_string<I: IoOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "factored_form_string", 0, cfg.nmax, |n| n, |d, r, st, tag| {
        let n = d.nvars();
        let f = gen::tt(r, n);
        let h = d.bdd_from_tt(&f);
        let inames = maybe_inames(r, n);
        let got = d.factored_form_string(h, inames.as_deref());
        let ok = got.as_ref().is_some_and(|t| s::factored_form_ok(t, s::CSTYLE, &f, &|a| input_index(&inames, n, a)));
        st.record("factored_form_string", ok, || format!("{tag} f={f:?} inames={inames:?}: {got:?}"));
    });
}
