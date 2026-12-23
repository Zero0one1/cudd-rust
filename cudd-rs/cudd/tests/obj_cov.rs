//! V-cov (`verif-cov/REPORT.md`). Coverage of the `cudd::obj` wrappers (port of `cplusplus/cuddObj.cc`) that no
//! other test executes.
//!
//! Every wrapper is compared with the C-style `DdManager` function it forwards
//! to, called on the same manager and the same nodes: canonicity makes node
//! equality exact, so a wrapper result must be the very node the C-style call
//! returns. Out-parameters, vectors and printed text are compared in full.
//! Setters are checked by reading back through both layers. Where cuddObj.cc
//! adds behaviour (error checks, handler calls, defaults), that behaviour is
//! asserted as the C++ source defines it. Each test ends with
//! `Cudd_CheckZeroRef`, `Cudd_DebugCheck` and `Cudd_CheckKeys` (no references
//! left once every wrapper is dropped).

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;

use cudd::cudd::apa;
use cudd::mtr::MTR_DEFAULT;
use cudd::obj::{Add, Bdd, Cudd, CuddError, DddmpError, DdHandle, LoadOptions, StoreOptions, Zdd};
use cudd::{
    CuddAggregationType, CuddErrorType, CuddHookType, CuddReorderingType, DdAop, DdManager, DdNode, CUDD_CACHE_SLOTS,
    CUDD_CONST_INDEX, CUDD_UNIQUE_SLOTS, DD_NON_CONSTANT,
};

// ----------------------------------------------------------------------
// Helpers
// ----------------------------------------------------------------------

#[derive(Clone, Default)]
struct Shared(Rc<RefCell<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Shared {
    fn text(&self) -> String {
        String::from_utf8(self.0.borrow().clone()).unwrap()
    }
}

/// Runs `f` on the C-style manager.
fn c<R>(mgr: &Cudd, f: impl FnOnce(&mut DdManager) -> R) -> R {
    let mut dd = mgr.manager();
    f(&mut dd)
}

/// Runs `f` with the manager's stdout captured: its result and what it printed.
fn captured<R>(mgr: &Cudd, f: impl FnOnce() -> R) -> (R, String) {
    let buf = Shared::default();
    let old = mgr.set_stdout(Box::new(buf.clone()));
    let r = f();
    mgr.set_stdout(old);
    (r, buf.text())
}

/// An index, count or size of the C-style layer as the object layer gives it.
fn u(n: i32) -> usize {
    usize::try_from(n).expect("not negative")
}

/// 0/1 inputs and phases of the C-style layer.
fn ints(v: &[bool]) -> Vec<i32> {
    v.iter().map(|&b| b as i32).collect()
}

/// The wrapper result is the node returned by the C-style call.
fn same<D: DdHandle>(w: &D, r: Option<DdNode>) {
    assert_eq!(Some(w.node()), r);
}

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static COUNTER: Cell<u32> = const { Cell::new(0) };
}

fn log_error(m: &str) {
    LOG.with(|l| l.borrow_mut().push(format!("error:{}", m)));
}
fn log_timeout(m: &str) {
    LOG.with(|l| l.borrow_mut().push(format!("timeout:{}", m)));
}
fn log_termination(m: &str) {
    LOG.with(|l| l.borrow_mut().push(format!("termination:{}", m)));
}
fn take_log() -> Vec<String> {
    LOG.with(|l| std::mem::take(&mut *l.borrow_mut()))
}
fn bump(_size: usize) {
    COUNTER.with(|c| c.set(c.get() + 1));
}
fn other_oom(_size: usize) {}
fn counter() -> u32 {
    COUNTER.with(|c| c.get())
}
fn hook(_dd: &mut DdManager, _s: &str, _p: usize) -> i32 {
    COUNTER.with(|c| c.set(c.get() + 1));
    1
}

/// All DDs of `mgr` are dropped: no references left, and the manager's
/// invariants hold (`Cudd_CheckZeroRef`, `Cudd_DebugCheck`, `Cudd_CheckKeys`).
fn assert_clean(mgr: &Cudd) {
    // A cache hit can revive a dead node without referencing it; collect such
    // nodes first. Leaked references survive the collection.
    mgr.manager().garbage_collect();
    assert_eq!(mgr.manager().check_zero_ref(), 0, "Cudd_CheckZeroRef: references left");
    let err = Shared::default();
    let old_err = mgr.set_stderr(Box::new(err.clone()));
    let old_out = mgr.set_stdout(Box::new(std::io::sink()));
    let (dbg, keys) = {
        let mut dd = mgr.manager();
        (dd.debug_check(), dd.check_keys())
    };
    mgr.set_stderr(old_err);
    mgr.set_stdout(old_out);
    assert_eq!((dbg, keys), (0, 0), "DebugCheck/CheckKeys: {}", err.text());
    assert!(err.text().is_empty(), "invariant checks printed: {}", err.text());
}

fn bdd_vars(mgr: &Cudd, n: usize) -> Vec<Bdd> {
    (0..n).map(|i| mgr.bdd_var(i).unwrap()).collect()
}

fn nodes<D: DdHandle>(v: &[D]) -> Vec<DdNode> {
    v.iter().map(|d| d.node()).collect()
}

fn scratch_dir() -> PathBuf {
    // Cargo gives integration tests a scratch dir inside the target dir.
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("obj_cov_files");
    std::fs::create_dir_all(&d).unwrap();
    d
}

// ----------------------------------------------------------------------
// abdd.rs: the members of DD and ABDD, for Bdd and Add
// ----------------------------------------------------------------------

macro_rules! abdd_checks {
    ($mgr:expr, $f:expr, $g:expr, $d:expr, $name:literal, $epd:expr) => {{
        let mgr: &Cudd = $mgr;
        let f = $f;
        let g = $g;
        let d = $d;
        let n = mgr.read_size();
        let cn = n as i32; // for the C-style calls

        // DD::getRegularNode, DD::NodeReadIndex, Debug, Hash.
        assert_eq!(f.regular_node(), f.node().regular());
        assert_eq!(f.node_read_index(), Some(c(mgr, |dd| dd.node_read_index(f.node())) as usize));
        assert_eq!(format!("{:?}", f), format!("{}({:?})", $name, f.node()));
        let set: HashSet<_> = [f.clone(), f.clone(), g.clone()].into_iter().collect();
        assert_eq!(set.len(), if f == g { 1 } else { 2 });
        assert!(set.contains(&f) && set.contains(&g));

        // ABDD::ApaPrintMinterm (fp), ApaPrintMintermExp (stdout and fp).
        let mut w = Vec::new();
        f.apa_print_minterm_to(n, &mut w).unwrap();
        let mut r = Vec::new();
        assert_eq!(c(mgr, |dd| dd.apa_print_minterm(&mut r, f.node(), cn)), 1);
        assert_eq!(w, r);
        let (res, out) = captured(mgr, || f.apa_print_minterm_exp(n, 6));
        res.unwrap();
        let mut r = Vec::new();
        assert_eq!(c(mgr, |dd| dd.apa_print_minterm_exp(&mut r, f.node(), cn, 6)), 1);
        assert_eq!(out.as_bytes(), &r[..]);
        let mut w = Vec::new();
        f.apa_print_minterm_exp_to(n, 6, &mut w).unwrap();
        assert_eq!(w, r);

        // ABDD::EpdPrintMinterm (fp): the text of Cudd_EpdPrintMinterm. Only
        // for DDs without a background leaf (see
        // `epd_count_of_an_add_with_a_zero_leaf_trips_the_epd_assertion`).
        if $epd {
            let mut w = Vec::new();
            f.epd_print_minterm_to(n, &mut w).unwrap();
            let (rr, out) = captured(mgr, || c(mgr, |dd| dd.epd_print_minterm(f.node(), cn)));
            assert_eq!(rr, 1);
            assert_eq!(String::from_utf8(w).unwrap(), out);
        }

        // ABDD::LdblCountMinterm.
        let l = f.ldbl_count_minterm(n).unwrap();
        assert_eq!(l, c(mgr, |dd| dd.ldbl_count_minterm(f.node(), cn)));
        assert_eq!(l.to_f64(), f.count_minterm(n).unwrap());

        // ABDD::FindEssential.
        let e = f.find_essential().unwrap();
        same(&e, c(mgr, |dd| dd.find_essential(f.node())));

        // ABDD::PrintTwoLiteralClauses (fp).
        let names: Vec<String> = (0..n).map(|i| format!("v{}", i)).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut w = Vec::new();
        f.print_two_literal_clauses_to(Some(&names), &mut w).unwrap();
        let mut r: Vec<u8> = Vec::new();
        let rr = c(mgr, |dd| dd.print_two_literal_clauses(f.node(), Some(&names), Some(&mut r as &mut dyn Write)));
        assert_eq!(rr, 1);
        assert_eq!(w, r);

        // ABDD::ShortestPath (all out-parameters), LargestCube, ShortestLength.
        let weight: Vec<i32> = (0..cn).map(|i| 1 + i % 3).collect();
        let mut ws = vec![false; n];
        let (p, len) = f.shortest_path(Some(&weight), Some(&mut ws)).unwrap();
        let mut rs = vec![0i32; n];
        let (rp, rlen) = c(mgr, |dd| dd.shortest_path(f.node(), Some(&weight), Some(&mut rs)));
        assert_eq!((Some(p.node()), len), (rp, Some(rlen)));
        assert_eq!(ints(&ws), rs);
        let (p0, len0) = f.shortest_path(None, None).unwrap();
        let (r0, rlen0) = c(mgr, |dd| dd.shortest_path(f.node(), None, None));
        assert_eq!((Some(p0.node()), len0), (r0, Some(rlen0)));
        let (lc, llen) = f.largest_cube().unwrap();
        let (rlc, rllen) = c(mgr, |dd| dd.largest_cube(f.node()));
        assert_eq!((Some(lc.node()), llen), (rlc, Some(u(rllen))));
        assert_eq!(f.shortest_length(Some(&weight)).unwrap(), Some(c(mgr, |dd| dd.shortest_length(f.node(), Some(&weight)))));
        assert_eq!(f.shortest_length(None).unwrap(), Some(c(mgr, |dd| dd.shortest_length(f.node(), None))));

        // ABDD::EquivDC.
        assert_eq!(f.equiv_dc(&g, &d), c(mgr, |dd| dd.equiv_dc(f.node(), g.node(), d.node())) != 0);
        assert!(f.equiv_dc(&f, &d));

        // ABDD::CofMinterm.
        assert_eq!(f.cof_minterm().unwrap(), c(mgr, |dd| dd.cof_minterm(f.node())).unwrap());

        // ABDD::PrintMinterm (stdout).
        let (res, w) = captured(mgr, || f.print_minterm());
        res.unwrap();
        let (rr, r) = captured(mgr, || c(mgr, |dd| dd.print_minterm(f.node())));
        assert_eq!(rr, 1);
        assert_eq!(w, r);
        assert!(!w.is_empty());

        // ABDD::CountPath, Support, ClassifySupport, CountLeaves, Density.
        assert_eq!(f.count_path().unwrap(), c(mgr, |dd| dd.count_path(f.node())));
        let s = f.support().unwrap();
        same(&s, c(mgr, |dd| dd.support(f.node())));
        let (cm, of, og) = f.classify_support(&g).unwrap();
        let (rc, rf, rg) = c(mgr, |dd| dd.classify_support(f.node(), g.node())).unwrap();
        assert_eq!((cm.node(), of.node(), og.node()), (rc, rf, rg));
        assert_eq!(f.count_leaves(), u(c(mgr, |dd| dd.count_leaves(f.node()))));
        assert_eq!(f.density(n).unwrap(), c(mgr, |dd| dd.density(f.node(), cn)));
    }};
}

#[test]
fn abdd_members_match_the_c_style_calls() {
    let mgr = Cudd::new();
    let v = bdd_vars(&mgr, 5);
    let f = (&v[0] & &v[1]) | (!&v[2] & &v[3]) | (&v[1] & &v[4]);
    let g = (&v[1] ^ &v[2]) & &v[3] | &v[4];
    let d = &v[0] & !&v[4];
    abdd_checks!(&mgr, f.clone(), g.clone(), d.clone(), "Bdd", true);
    abdd_checks!(&mgr, !&f, d.clone(), g.clone(), "Bdd", true);
    // The constants: NodeReadIndex is CUDD_CONST_INDEX, None here.
    assert_eq!(c(&mgr, |dd| dd.node_read_index(dd.read_one())), CUDD_CONST_INDEX);
    assert_eq!(mgr.bdd_one().node_read_index(), None);

    let (fa, ga, da) = (f.to_add().unwrap(), g.to_add().unwrap(), d.to_add().unwrap());
    abdd_checks!(&mgr, fa.clone(), ga.clone(), da.clone(), "Add", false);
    // An ADD without a zero leaf (leaves 1, 2, 4, 5).
    let h = &(&(&fa * &mgr.constant(3.0).unwrap()) + &ga) + &mgr.add_one();
    assert_eq!(h.find_min().unwrap().value(), Some(1.0));
    abdd_checks!(&mgr, h.clone(), fa.clone(), da.clone(), "Add", true);
    drop((v, f, g, d, fa, ga, da, h));
    assert_clean(&mgr);
}

/// `ABDD::EpdPrintMinterm` on an ADD with a background (zero) leaf.
///
/// C DEFECT (fixed in the port, V-cov): `ddEpdCountMintermAux`
/// (cuddUtil.c:3637-3660) turns a background leaf into an EPD zero
/// (`EpdMakeZero`) and then calls `EpdMultiply(&minT, 0.5)` and `EpdAdd3`,
/// whose `assert(epd1->type.bits.exponent == EPD_MAX_BIN)` (epd.c:172) does
/// not hold for zero: libcudd 3.0.0 aborts on any ADD with a zero leaf (for
/// example every 0-1 ADD). The port keeps a zero half as zero
/// (`dd_epd_count_minterm_aux`), so the count is exact; it used to panic
/// here in debug builds. BDDs are not affected (their only leaf is one).
#[test]
fn epd_count_of_an_add_with_a_zero_leaf() {
    let mgr = Cudd::new();
    let x = mgr.add_var(0).unwrap(); // leaves: then 1, else 0 (the background)
    let y = mgr.add_var(1).unwrap();
    let mut w = Vec::new();
    x.epd_print_minterm_to(1, &mut w).unwrap();
    let mut expect = Vec::new();
    c(&mgr, |dd| {
        let (r, e) = dd.epd_count_minterm(x.node(), 1);
        assert_eq!(r, 0);
        write!(expect, "{}", cudd::epd::epd_get_string(&e)).unwrap(); // no newline, as in C
    });
    assert_eq!(String::from_utf8(w).unwrap(), String::from_utf8(expect).unwrap());
    // Exact counts, the same as the double version: x: 1 of 2, x + y: 3 of 4,
    // x * y: 1 of 4 (over 2 variables: 2, 3, 1).
    let sum = &x + &y;
    let prod = &x * &y;
    c(&mgr, |dd| {
        for (f, n) in [(x.node(), 2.0), (sum.node(), 3.0), (prod.node(), 1.0)] {
            let (r, e) = dd.epd_count_minterm(f, 2);
            assert_eq!(r, 0);
            let (v, d) = cudd::epd::epd_get_value_and_decimal_exponent(&e);
            assert_eq!(v * 10f64.powi(d), n);
            assert_eq!(dd.count_minterm(f, 2), n);
        }
    });
}

// ----------------------------------------------------------------------
// add.rs and the ADD operators of ops.rs
// ----------------------------------------------------------------------

#[test]
fn add_members_match_the_c_style_calls() {
    let mgr = Cudd::new();
    let x: Vec<Add> = (0..4).map(|i| mgr.add_var(i).unwrap()).collect();
    let k = |v: f64| mgr.constant(v).unwrap();
    // f = 3 x0 + 5 x1 + 2 x2 x3 + 1, g = 4 x1 + 7 x3 + 2 (integer leaves, g > 0).
    let f = &(&(&(&x[0] * &k(3.0)) + &(&x[1] * &k(5.0))) + &(&(&x[2] * &x[3]) * &k(2.0))) + &k(1.0);
    let g = &(&(&x[1] * &k(4.0)) + &(&x[3] * &k(7.0))) + &k(2.0);
    let b0 = x[0].or(&x[2]).unwrap(); // 0-1 ADDs
    let b1 = &x[1] * &(!&x[3]);
    let cube = mgr.compute_cube(&[x[1].clone(), x[3].clone()]).unwrap();
    same(&cube, c(&mgr, |dd| dd.add_compute_cube(&[x[1].node(), x[3].node()], None, 2)));
    let (fn_, gn, b0n, b1n, cn) = (f.node(), g.node(), b0.node(), b1.node(), cube.node());

    // ADD::IsZero.
    assert!(mgr.add_zero().is_zero() && !f.is_zero() && !k(0.5).is_zero());
    assert_eq!(mgr.add_zero().node(), c(&mgr, |dd| dd.read_zero()));

    // Abstractions.
    same(&f.exist_abstract(&cube).unwrap(), c(&mgr, |dd| dd.add_exist_abstract(fn_, cn)));
    same(&f.univ_abstract(&cube).unwrap(), c(&mgr, |dd| dd.add_univ_abstract(fn_, cn)));
    same(&b1.or_abstract(&cube).unwrap(), c(&mgr, |dd| dd.add_or_abstract(b1n, cn)));

    // Binary apply operators.
    let ops: Vec<(DdAop, fn(&Add, &Add) -> cudd::obj::Result<Add>, &Add, &Add)> = vec![
        (DdAop::Threshold, Add::threshold, &f, &g),
        (DdAop::SetNZ, Add::set_nz, &f, &g),
        (DdAop::Divide, Add::divide, &f, &g),
        (DdAop::OneZeroMaximum, Add::one_zero_maximum, &f, &g),
        (DdAop::Diff, Add::diff, &f, &g),
        (DdAop::Agreement, Add::agreement, &f, &g),
        (DdAop::Nand, Add::nand, &b0, &b1),
        (DdAop::Nor, Add::nor, &b0, &b1),
        (DdAop::Xor, Add::xor, &b0, &b1),
        (DdAop::Xnor, Add::xnor, &b0, &b1),
    ];
    for (op, w, a, b) in ops {
        let r = w(a, b).unwrap();
        same(&r, c(&mgr, |dd| dd.add_apply(op, a.node(), b.node())));
    }

    // Monadic operators and leaf searches.
    same(&f.find_max().unwrap(), c(&mgr, |dd| dd.add_find_max(fn_)));
    same(&f.find_min().unwrap(), c(&mgr, |dd| dd.add_find_min(fn_)));
    assert_eq!(f.find_max().unwrap().value(), Some(11.0));
    assert_eq!(f.find_min().unwrap().value(), Some(1.0));
    same(&f.ith_bit(1).unwrap(), c(&mgr, |dd| dd.add_ith_bit(fn_, 1)));
    let eps = k(0.001);
    same(&f.scalar_inverse(&eps).unwrap(), c(&mgr, |dd| dd.add_scalar_inverse(fn_, eps.node())));
    same(&b0.cmpl().unwrap(), c(&mgr, |dd| dd.add_cmpl(b0n)));
    same(&f.negate().unwrap(), c(&mgr, |dd| dd.add_negate(fn_)));
    let third = f.divide(&k(3.0)).unwrap();
    same(&third.round_off(1).unwrap(), c(&mgr, |dd| dd.add_round_off(third.node(), 1)));

    // ITE, IteConstant, EvalConst (None for DD_NON_CONSTANT).
    same(&b0.ite(&f, &g).unwrap(), c(&mgr, |dd| dd.add_ite(b0n, fn_, gn)));
    let two = k(2.0);
    let ic = b0.ite_constant(&two, &two).unwrap();
    assert_eq!(ic.node(), c(&mgr, |dd| dd.add_ite_constant(b0n, two.node(), two.node())));
    assert_eq!(ic, two);
    assert!(b0.ite_constant(&f, &g).is_none());
    assert_eq!(c(&mgr, |dd| dd.add_ite_constant(b0n, fn_, gn)), DD_NON_CONSTANT);
    let minterm = mgr.add_compute_cube(&x, Some(&[true, false, true, true])).unwrap();
    same(&minterm, c(&mgr, |dd| dd.add_compute_cube(&nodes(&x), Some(&[1, 0, 1, 1]), 4)));
    // Cudd_addEvalConst(f, g): the value of g where the 0-1 ADD f is 1.
    let ec = minterm.eval_const(&f).unwrap();
    assert_eq!(ec.node(), c(&mgr, |dd| dd.add_eval_const(minterm.node(), fn_)));
    assert_eq!(ec.value(), Some(3.0 + 2.0 + 1.0));
    assert!(x[0].eval_const(&f).is_none());
    assert_eq!(c(&mgr, |dd| dd.add_eval_const(x[0].node(), fn_)), DD_NON_CONSTANT);

    // Conversions to BDDs.
    same(&f.bdd_threshold(5.0).unwrap(), c(&mgr, |dd| dd.add_bdd_threshold(fn_, 5.0)));
    same(&f.bdd_strict_threshold(5.0).unwrap(), c(&mgr, |dd| dd.add_bdd_strict_threshold(fn_, 5.0)));
    same(&f.bdd_interval(3.0, 8.0).unwrap(), c(&mgr, |dd| dd.add_bdd_interval(fn_, 3.0, 8.0)));
    same(&f.bdd_ith_bit(1).unwrap(), c(&mgr, |dd| dd.add_bdd_ith_bit(fn_, 1)));
    same(&b1.bdd_pattern().unwrap(), c(&mgr, |dd| dd.add_bdd_pattern(b1n)));

    // Cofactor, composition, renaming.
    same(&f.cofactor(&cube).unwrap(), c(&mgr, |dd| dd.cofactor(fn_, cn)));
    same(&f.compose(&b1, 0).unwrap(), c(&mgr, |dd| dd.add_compose(fn_, b1n, 0)));
    let perm = [1, 0, 3, 2];
    same(&f.permute(&perm).unwrap(), c(&mgr, |dd| dd.add_permute(fn_, &[1, 0, 3, 2])));
    let (xs, ys) = (vec![x[0].clone(), x[1].clone()], vec![x[2].clone(), x[3].clone()]);
    same(&f.swap_variables(&xs, &ys).unwrap(), c(&mgr, |dd| dd.add_swap_variables(fn_, &nodes(&xs), &nodes(&ys), 2)));
    let vector = vec![x[1].clone(), x[0].clone(), b1.clone(), x[3].clone()];
    same(&f.vector_compose(&vector).unwrap(), c(&mgr, |dd| dd.add_vector_compose(fn_, &nodes(&vector))));
    same(&f.non_sim_compose(&vector).unwrap(), c(&mgr, |dd| dd.add_non_sim_compose(fn_, &nodes(&vector))));

    // Constrain, Restrict, TimesPlus, Triangle.
    same(&f.constrain(&b0).unwrap(), c(&mgr, |dd| dd.add_constrain(fn_, b0n)));
    same(&f.restrict(&b0).unwrap(), c(&mgr, |dd| dd.add_restrict(fn_, b0n)));
    let z = vec![x[1].clone()];
    same(&f.times_plus(&g, &z).unwrap(), c(&mgr, |dd| dd.add_times_plus(fn_, gn, &nodes(&z), 1)));
    same(&f.triangle(&g, &z).unwrap(), c(&mgr, |dd| dd.add_triangle(fn_, gn, &nodes(&z), 1)));

    // Eval on every assignment.
    for a in 0..16 {
        let values: Vec<bool> = (0..4).map(|i| (a >> i) & 1 == 1).collect();
        let inputs = ints(&values);
        let w = f.eval(&values).unwrap();
        assert_eq!(w.node(), c(&mgr, |dd| dd.eval(fn_, &inputs)));
        let expect = 3 * inputs[0] + 5 * inputs[1] + 2 * inputs[2] * inputs[3] + 1;
        assert_eq!(w.value(), Some(expect as f64));
    }

    // EqualSupNorm.
    let close = &f + &k(0.1);
    assert!(f.equal_sup_norm(&close, 0.5, false));
    assert_eq!(c(&mgr, |dd| dd.equal_sup_norm(fn_, close.node(), 0.5, 0)), 1);
    assert!(!f.equal_sup_norm(&g, 0.5, false));
    assert_eq!(c(&mgr, |dd| dd.equal_sup_norm(fn_, gn, 0.5, 0)), 0);

    drop((x, f, g, b0, b1, cube, eps, third, two, ic, minterm, ec, xs, ys, vector, z, close));
    assert_clean(&mgr);
}

#[test]
fn add_operators_match_the_c_style_calls() {
    let mgr = Cudd::new();
    let x: Vec<Add> = (0..3).map(|i| mgr.add_var(i).unwrap()).collect();
    let a = &(&x[0] * &mgr.constant(2.0).unwrap()) + &x[1];
    let b = x[1].or(&x[2]).unwrap();
    // ADD::operator& is Cudd_addTimes.
    let t = &a & &b;
    same(&t, c(&mgr, |dd| dd.add_apply(DdAop::Times, a.node(), b.node())));
    assert!(t == a.times(&b).unwrap());
    // ADD::operator~ (Cudd_addCmpl), on a reference and on a value.
    let n1 = !&b;
    same(&n1, c(&mgr, |dd| dd.add_cmpl(b.node())));
    let n2 = !b.clone();
    assert!(n1 == n2);
    // Unary ADD::operator- (Cudd_addNegate), on a reference and on a value.
    let m1 = -a.clone();
    same(&m1, c(&mgr, |dd| dd.add_negate(a.node())));
    assert!(m1 == -&a);
    drop((x, a, b, t, n1, n2, m1));
    assert_clean(&mgr);
}

// ----------------------------------------------------------------------
// bdd.rs
// ----------------------------------------------------------------------

#[test]
fn bdd_members_match_the_c_style_calls() {
    take_log();
    let mgr = Cudd::new();
    mgr.set_handler(log_error);
    let v = bdd_vars(&mgr, 6);
    let one = mgr.bdd_one();
    let zero = mgr.bdd_zero();
    let f = (&v[0] & &v[1]) | (!&v[2] & &v[3]) | (&v[4] ^ &v[5]);
    let g = (&v[1] | &v[3]) & (!&v[0] | &v[5]);
    let h = &v[2] ^ &v[4];
    let cube = &v[1] & !&v[3];
    let (fn_, gn, hn) = (f.node(), g.node(), h.node());

    // BDD::IsVar, VarIsDependent.
    assert!(v[2].is_var() && !f.is_var() && !one.is_var());
    assert_eq!(c(&mgr, |dd| (dd.bdd_is_var(v[2].node()), dd.bdd_is_var(fn_))), (1, 0));
    for (i, var) in v.iter().enumerate() {
        let r = c(&mgr, |dd| dd.bdd_var_is_dependent(fn_, var.node())) != 0;
        assert_eq!(f.var_is_dependent(var), r, "var {}", i);
    }

    // BDD::Correlation, CorrelationWeights.
    assert_eq!(f.correlation(&g), c(&mgr, |dd| dd.bdd_correlation(fn_, gn)));
    let prob = [0.1, 0.2, 0.3, 0.4, 0.6, 0.9];
    assert_eq!(f.correlation_weights(&g, &prob), c(&mgr, |dd| dd.bdd_correlation_weights(fn_, gn, &prob)));

    // BDD::IteConstant: Some(constant) or None (DD_NON_CONSTANT).
    let r = f.ite_constant(&f, &one).unwrap();
    assert_eq!(r.node(), c(&mgr, |dd| dd.bdd_ite_constant(fn_, fn_, one.node())));
    assert!(r.is_one());
    assert!(f.ite_constant(&g, &h).is_none());
    assert_eq!(c(&mgr, |dd| dd.bdd_ite_constant(fn_, gn, hn)), DD_NON_CONSTANT);

    // BDD::Intersect, And.
    same(&f.intersect(&g).unwrap(), c(&mgr, |dd| dd.bdd_intersect(fn_, gn)));
    same(&f.and(&g).unwrap(), c(&mgr, |dd| dd.bdd_and(fn_, gn)));

    // BDD::ClippingAnd, ClippingAndAbstract.
    // The cube must be positive: `cube` (x1 & !x3) is a complemented node,
    // which the object layer rejects (V-panic: C reads a tagged pointer).
    let pos_cube = &v[1] & &v[3];
    for (depth, dir) in [(1, false), (2, true), (10, false)] {
        let (cdepth, cdir) = (depth as i32, dir as i32);
        same(&f.clipping_and(&g, depth, dir).unwrap(), c(&mgr, |dd| dd.bdd_clipping_and(fn_, gn, cdepth, cdir)));
        let w = f.clipping_and_abstract(&g, &pos_cube, depth, dir).unwrap();
        same(&w, c(&mgr, |dd| dd.bdd_clipping_and_abstract(fn_, gn, pos_cube.node(), cdepth, cdir)));
        assert_eq!(f.clipping_and_abstract(&g, &cube, depth, dir).err(), Some(CuddError::InvalidArg));
    }
    drop(pos_cube);
    take_log();

    // BDD::Cofactor; a non-cube is "Invalid argument." (handler, then Err).
    same(&f.cofactor(&cube).unwrap(), c(&mgr, |dd| dd.cofactor(fn_, cube.node())));
    take_log();
    assert_eq!(f.cofactor(&g), Err(CuddError::InvalidArg));
    assert_eq!(take_log(), vec!["error:Invalid argument.".to_string()]);
    assert_eq!(mgr.read_error_code(), CuddErrorType::InvalidArg);
    mgr.clear_error_code();

    // BDD::VarAreSymmetric, Compose, AdjPermuteX, VectorCompose, IsVarEssential.
    for (i, j) in [(0, 1), (4, 5), (2, 3)] {
        let r = c(&mgr, |dd| dd.vars_are_symmetric(fn_, i as i32, j as i32)) != 0;
        assert_eq!(f.var_are_symmetric(i, j), r);
    }
    same(&f.compose(&g, 2).unwrap(), c(&mgr, |dd| dd.bdd_compose(fn_, gn, 2)));
    let xs = v[..4].to_vec();
    same(&f.adj_permute_x(&xs).unwrap(), c(&mgr, |dd| dd.bdd_adj_permute_x(fn_, &nodes(&xs), 4)));
    let vector = vec![v[1].clone(), g.clone(), v[2].clone(), h.clone(), v[4].clone(), !&v[5]];
    same(&f.vector_compose(&vector).unwrap(), c(&mgr, |dd| dd.bdd_vector_compose(fn_, &nodes(&vector))));
    let ess = &v[0] & &f;
    for id in 0..6 {
        for phase in [false, true] {
            let r = c(&mgr, |dd| dd.bdd_is_var_essential(ess.node(), id as i32, phase as i32)) != 0;
            assert_eq!(ess.is_var_essential(id, phase), r);
        }
    }
    assert!(ess.is_var_essential(0, true));

    // Generalized cofactors and friends.
    same(&f.constrain(&g).unwrap(), c(&mgr, |dd| dd.bdd_constrain(fn_, gn)));
    same(&f.np_and(&g).unwrap(), c(&mgr, |dd| dd.bdd_np_and(fn_, gn)));
    same(&f.li_compaction(&g).unwrap(), c(&mgr, |dd| dd.bdd_li_compaction(fn_, gn)));
    let lower = &f & &g;
    let upper = &f | &g;
    same(&lower.squeeze(&upper).unwrap(), c(&mgr, |dd| dd.bdd_squeeze(lower.node(), upper.node())));
    same(&lower.interpolate(&upper).unwrap(), c(&mgr, |dd| dd.bdd_interpolate(lower.node(), upper.node())));
    let cube2 = &v[1] & &v[2] & !&v[3];
    let lsi = cube.literal_set_intersection(&cube2).unwrap();
    same(&lsi, c(&mgr, |dd| dd.bdd_literal_set_intersection(cube.node(), cube2.node())));
    assert!(lsi == cube); // the literals common to v1 !v3 and v1 v2 !v3

    // BDD::ConstrainDecomp: one factor per variable, same nodes as the C call.
    let parts = f.constrain_decomp().unwrap();
    let raw = c(&mgr, |dd| dd.bdd_constrain_decomp(fn_)).unwrap();
    assert_eq!(parts.len(), 6);
    assert_eq!(nodes(&parts), raw[..6].to_vec());
    c(&mgr, |dd| raw.iter().for_each(|&p| dd.recursive_deref(p))); // C returns them referenced
    let prod = parts.iter().fold(mgr.bdd_one(), |acc, p| &acc & p);
    assert!(prod == f);

    // BDD::MinHammingDist, Eval.
    let minterm = [true, false, true, true, false, false];
    for ub in [0, 1, 6] {
        assert_eq!(f.min_hamming_dist(&minterm, ub), Some(u(c(&mgr, |dd| dd.min_hamming_dist(fn_, &ints(&minterm), ub as i32)))));
    }
    for a in 0..64 {
        let inputs: Vec<bool> = (0..6).map(|i| (a >> i) & 1 == 1).collect();
        assert_eq!(f.eval(&inputs).unwrap().node(), c(&mgr, |dd| dd.eval(fn_, &ints(&inputs))));
    }

    // BDD::Decreasing, Increasing, LeqUnless.
    for i in 0..6 {
        same(&f.decreasing(i).unwrap(), c(&mgr, |dd| dd.decreasing(fn_, i as i32)));
        same(&f.increasing(i).unwrap(), c(&mgr, |dd| dd.increasing(fn_, i as i32)));
    }
    for d in [&h, &zero, &one, &cube] {
        let r = c(&mgr, |dd| dd.bdd_leq_unless(fn_, gn, d.node())) != 0;
        assert_eq!(f.leq_unless(&g, d), r);
    }

    // BDD::MakePrime (a non-cube is "Invalid argument."), MaximallyExpand.
    let m = f.pick_one_minterm(&v).unwrap();
    let prime = m.make_prime(&f).unwrap();
    same(&prime, c(&mgr, |dd| dd.bdd_make_prime(m.node(), fn_)));
    assert!(m.leq(&prime) && prime.leq(&f));
    take_log();
    assert_eq!(f.make_prime(&g), Err(CuddError::InvalidArg));
    assert_eq!(take_log(), vec!["error:Invalid argument.".to_string()]);
    let me = m.maximally_expand(&f, &f).unwrap();
    same(&me, c(&mgr, |dd| dd.bdd_maximally_expand(m.node(), fn_, fn_)));

    // BDD::EstimateCofactor, EstimateCofactorSimple.
    for i in 0..6 {
        for phase in [false, true] {
            assert_eq!(f.estimate_cofactor(i, phase).unwrap(), u(c(&mgr, |dd| dd.estimate_cofactor(fn_, i as i32, phase as i32))));
        }
        assert_eq!(f.estimate_cofactor_simple(i), u(c(&mgr, |dd| dd.estimate_cofactor_simple(fn_, i as i32))));
    }

    // BDD::PickOneCube: same random sequence, same cube; zero is an error.
    for seed in [1, 7, 42] {
        mgr.srandom(seed);
        let w = f.pick_one_cube().unwrap();
        let mut s = vec![0i8; 6];
        let r = c(&mgr, |dd| {
            dd.srandom(seed);
            dd.bdd_pick_one_cube(fn_, &mut s)
        });
        assert_eq!(r, 1);
        // C's 0, 1, 2 are Some(false), Some(true), None.
        assert_eq!(w.iter().map(|l| l.map_or(2, |b| b as i8)).collect::<Vec<_>>(), s);
    }
    take_log();
    assert_eq!(zero.pick_one_cube(), Err(CuddError::InvalidArg));
    assert_eq!(take_log(), vec!["error:Invalid argument.".to_string()]);
    mgr.clear_error_code();

    // A failing two-way decomposition: the termination callback stops it.
    // C returns 0, the pieces made so far are released (no references
    // left, see `assert_clean`), and the termination handler is called.
    mgr.set_termination_handler(log_termination);
    let mut seed = 12345u64;
    let mut next = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize
    };
    let gs: Vec<Bdd> = (0..600)
        .map(|_| {
            let mut g = v[next() % 6].clone();
            for _ in 0..8 {
                let w = &v[next() % 6];
                g = match next() % 3 {
                    0 => &g & w,
                    1 => &g | w,
                    _ => &g ^ w,
                };
                if next() % 2 == 0 {
                    g = !g;
                }
            }
            g
        })
        .collect();
    let decomps: [fn(&Bdd) -> cudd::obj::Result<(Bdd, Bdd)>; 5] =
        [Bdd::gen_conj_decomp, Bdd::gen_disj_decomp, Bdd::iter_conj_decomp, Bdd::approx_conj_decomp, Bdd::var_disj_decomp];
    mgr.register_termination_callback(Box::new(|| true));
    let mut stopped = false;
    'outer: for g in &gs {
        for d in decomps {
            if let Err(e) = d(g) {
                assert_eq!(e, CuddError::Termination);
                stopped = true;
                break 'outer;
            }
        }
    }
    mgr.unregister_termination_callback();
    mgr.clear_error_code();
    assert!(stopped, "no decomposition was terminated");
    assert_eq!(take_log(), vec!["termination:Terminated.\n"]);
    drop(gs);

    drop((v, one, zero, f, g, h, cube, r, xs, vector, ess, lower, upper, cube2, lsi, parts, prod, m, prime, me));
    assert_clean(&mgr);
}

#[test]
fn bdd_relations_and_equations_match_the_c_style_calls() {
    let mgr = Cudd::new();
    let v = bdd_vars(&mgr, 6);
    let (x, y, z) = (v[0..2].to_vec(), v[2..4].to_vec(), v[4..6].to_vec());
    let (xn, yn, zn) = (nodes(&x), nodes(&y), nodes(&z));
    let rel = (&x[0] ^ &y[0]) | (&x[1] & &y[1]) | (&x[0] & !&y[1]);

    // BDD::PrioritySelect with a priority function, then with the same
    // priority given as a BDD (Cudd_Dxygtdxz).
    let pifunc: cudd::cudd::priority::DdPrfp = DdManager::dxygtdxz;
    let ps = rel.priority_select(&x, &y, Some(&z), None, Some(pifunc)).unwrap();
    same(&ps, c(&mgr, |dd| dd.priority_select(rel.node(), &xn, &yn, Some(&zn), None, 2, Some(pifunc))));
    let pi = mgr.dxygtdxz(&x, &y, &z).unwrap();
    same(&pi, c(&mgr, |dd| dd.dxygtdxz(2, &xn, &yn, &zn)));
    let ps2 = rel.priority_select(&x, &y, Some(&z), Some(&pi), None).unwrap();
    same(&ps2, c(&mgr, |dd| dd.priority_select(rel.node(), &xn, &yn, Some(&zn), Some(pi.node()), 2, None)));
    assert!(ps2 == ps);
    assert!(ps.leq(&rel));

    // BDD::CProjection.
    let ycube = mgr.compute_cube(&y).unwrap();
    let cp = rel.c_projection(&ycube).unwrap();
    same(&cp, c(&mgr, |dd| dd.c_projection(rel.node(), ycube.node())));

    // BDD::SolveEqn (all results) and VerifySol.
    let eq = (&x[0] ^ &y[0]) | (&x[1] & !&y[1]);
    let (cons, sols, yidx) = eq.solve_eqn(&ycube, 2).unwrap();
    let mut g = vec![DdNode::default(); 2];
    let (r, ryidx) = c(&mgr, |dd| dd.solve_eqn(eq.node(), ycube.node(), &mut g, 2));
    assert_eq!(Some(cons.node()), r);
    assert_eq!(nodes(&sols), g);
    assert_eq!(yidx, ryidx.iter().map(|&i| u(i)).collect::<Vec<_>>());
    c(&mgr, |dd| g.iter().for_each(|&n| dd.recursive_deref(n))); // C returns the solutions referenced
    let check = eq.verify_sol(&sols, &yidx).unwrap();
    same(&check, c(&mgr, |dd| dd.verify_sol(eq.node(), &nodes(&sols), ryidx.clone(), 2)));
    // Substituting the solutions leaves exactly the consistency condition.
    assert!(check == cons);

    drop((v, x, y, z, rel, ps, pi, ps2, ycube, cp, eq, cons, sols, check));
    assert_clean(&mgr);
}

#[test]
fn bdd_printing_matches_the_c_style_calls() {
    let mgr = Cudd::new();
    let v = bdd_vars(&mgr, 4);
    let f = (&v[0] & &v[1]) | (!&v[2] & &v[3]);
    let u = &f | &(&v[0] & &v[2]);
    let names = ["a", "b", "c", "d"];

    // BDD::PrintCover() and PrintCover(u).
    let (res, w) = captured(&mgr, || f.print_cover());
    res.unwrap();
    let (r, out) = captured(&mgr, || c(&mgr, |dd| dd.bdd_print_cover(f.node(), f.node())));
    assert_eq!((r, w.clone()), (1, out));
    assert!(!w.is_empty());
    let (res, w) = captured(&mgr, || f.print_cover_with(&u));
    res.unwrap();
    let (r, out) = captured(&mgr, || c(&mgr, |dd| dd.bdd_print_cover(f.node(), u.node())));
    assert_eq!((r, w), (1, out));

    // BDD::PrintFactoredForm (stdout and fp), FactoredFormString.
    for inames in [None, Some(&names[..])] {
        let (res, w) = captured(&mgr, || f.print_factored_form(inames));
        res.unwrap();
        let mut raw = Vec::new();
        assert_eq!(c(&mgr, |dd| dd.dump_factored_form(0, &[f.node()], inames, None, &mut raw)), 1);
        assert_eq!(w.as_bytes(), &raw[..]);
        let mut w2 = Vec::new();
        f.print_factored_form_to(inames, &mut w2).unwrap();
        assert_eq!(w2, raw);
        let s = f.factored_form_string(inames).unwrap();
        assert_eq!(Some(s.clone()), c(&mgr, |dd| dd.factored_form_string(f.node(), inames)));
        // The string form uses `&`/`|`, the dump `*`/`+`. The dump also
        // closes an else-branch group with "(" (C: cuddExport.c:1387,
        // `fprintf(fp, "%s", Cudd_bddIsVar(dd, E) ? "" : "(")`), which the
        // port keeps; the string form has the right parenthesis.
        let x = |i: usize| inames.map_or(format!("x{}", i), |n| n[i].to_string());
        let (x0, x1, x2, x3) = (x(0), x(1), x(2), x(3));
        assert_eq!(s, format!("{x0} & ({x1} | !({x2} | !{x3})) | !{x0} & !({x2} | !{x3})"));
        assert_eq!(raw, format!("{x0} * ({x1} + !({x2} + !{x3}() + !{x0} * !({x2} + !{x3}(").into_bytes());
    }
    drop((v, f, u));
    assert_clean(&mgr);
}

/// `PartialOrd for Bdd`: `partial_cmp` and `>` follow `Cudd_bddLeq` (C++
/// `operator<=`, `operator>`).
#[test]
fn bdd_ordering_follows_bdd_leq() {
    let mgr = Cudd::new();
    let v = bdd_vars(&mgr, 3);
    let a = &v[0] & &v[1];
    let b = v[0].clone();
    let leq = |f: &Bdd, g: &Bdd| c(&mgr, |dd| dd.bdd_leq(f.node(), g.node())) != 0;
    use std::cmp::Ordering;
    for (f, g) in [(&a, &b), (&b, &a), (&a, &a), (&v[0], &v[2])] {
        let expect = if f == g {
            Some(Ordering::Equal)
        } else if leq(f, g) {
            Some(Ordering::Less)
        } else if leq(g, f) {
            Some(Ordering::Greater)
        } else {
            None
        };
        assert_eq!(f.partial_cmp(g), expect);
        assert_eq!(f > g, f != g && leq(g, f));
    }
    assert!(b > a && !(a > b) && !(a > a.clone()) && !(v[0] > v[2]));
    drop((v, a, b));
    assert_clean(&mgr);
}

// ----------------------------------------------------------------------
// zdd.rs
// ----------------------------------------------------------------------

#[test]
fn zdd_members_match_the_c_style_calls() {
    let mgr = Cudd::new();
    let v = bdd_vars(&mgr, 4);
    mgr.zdd_vars_from_bdd_vars(2).unwrap();
    let f = (&v[0] & &v[1]) | (!&v[2] & &v[3]) | (&v[1] & !&v[3]);
    let g = &v[1] | (&v[0] & &v[2]);
    let h = v[1].clone();
    let (_, cf) = f.zdd_isop(&f).unwrap();
    let (_, cg) = g.zdd_isop(&g).unwrap();
    let (_, ch) = h.zdd_isop(&h).unwrap();
    let (fz, gz, hz) = (cf.node(), cg.node(), ch.node());

    for path in [8, 10] {
        assert_eq!(cf.count_minterm(path).unwrap(), c(&mgr, |dd| dd.zdd_count_minterm(fz, path as i32)));
    }
    same(&cf.product(&cg).unwrap(), c(&mgr, |dd| dd.zdd_product(fz, gz)));
    same(&cf.unate_product(&cg).unwrap(), c(&mgr, |dd| dd.zdd_unate_product(fz, gz)));
    let prod = cf.product(&ch).unwrap();
    for (a, b) in [(&cf, &ch), (&prod, &ch), (&cg, &ch)] {
        let (an, bn) = (a.node(), b.node());
        same(&a.weak_div(b).unwrap(), c(&mgr, |dd| dd.zdd_weak_div(an, bn)));
        same(&a.divide(b).unwrap(), c(&mgr, |dd| dd.zdd_divide(an, bn)));
        same(&a.weak_div_f(b).unwrap(), c(&mgr, |dd| dd.zdd_weak_div_f(an, bn)));
        same(&a.divide_f(b).unwrap(), c(&mgr, |dd| dd.zdd_divide_f(an, bn)));
    }
    same(&cf.support().unwrap(), c(&mgr, |dd| dd.zdd_support(fz)));
    let (res, w) = captured(&mgr, || cf.print_minterm());
    res.unwrap();
    let (r, out) = captured(&mgr, || c(&mgr, |dd| dd.zdd_print_minterm(fz)));
    assert_eq!((r, w.clone()), (1, out));
    assert!(!w.is_empty());
    let _ = hz;
    drop((v, f, g, h, cf, cg, ch, prod));
    assert_clean(&mgr);

    // ZDD::PortToBdd: in a manager with as many ZDD as BDD variables.
    let mgr = Cudd::with_vars(4, 4);
    let v = bdd_vars(&mgr, 4);
    let f = (&v[0] & !&v[1]) | (&v[2] ^ &v[3]);
    let z = f.port_to_zdd().unwrap();
    let b = z.port_to_bdd().unwrap();
    same(&b, c(&mgr, |dd| dd.zdd_port_to_bdd(z.node())));
    assert!(b == f);
    drop((v, f, z, b));
    assert_clean(&mgr);
}

// ----------------------------------------------------------------------
// mod.rs and manager.rs: handlers, names, verbosity
// ----------------------------------------------------------------------

#[test]
fn manager_handlers_names_and_verbosity() {
    take_log();
    // Default: Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).
    let mgr = Cudd::default();
    let raw = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
    assert_eq!(
        (mgr.read_size(), mgr.read_zdd_size(), mgr.read_slots(), mgr.read_cache_slots(), mgr.read_max_cache_hard()),
        (u(raw.read_size()), u(raw.read_zdd_size()), raw.read_slots(), raw.read_cache_slots(), raw.read_max_cache_hard())
    );
    drop(raw);

    // Debug: the capsule's address, shared by clones.
    let other = Cudd::new();
    let dbg = format!("{:?}", mgr);
    assert!(dbg.starts_with("Cudd(0x") && dbg.ends_with(')'));
    assert_eq!(dbg, format!("{:?}", mgr.clone()));
    assert_ne!(dbg, format!("{:?}", other));

    // Handlers: set returns the old one, get returns the new one.
    let old = mgr.set_handler(log_error);
    old("ignored"); // defaultError does nothing
    (mgr.get_handler())("e");
    let old = mgr.set_timeout_handler(log_timeout);
    old("ignored");
    (mgr.get_timeout_handler())("t");
    let old = mgr.set_termination_handler(log_termination);
    old("ignored");
    (mgr.get_termination_handler())("x");
    assert_eq!(take_log(), vec!["error:e", "timeout:t", "termination:x"]);
    let prev = mgr.set_timeout_handler(cudd::obj::default_error);
    prev("t2");
    let prev = mgr.set_termination_handler(cudd::obj::default_error);
    prev("x2");
    assert_eq!(take_log(), vec!["timeout:t2", "termination:x2"]);

    // Variable names.
    mgr.push_variable_name("alpha");
    mgr.push_variable_name("beta");
    assert_eq!(mgr.get_variable_name(0).as_deref(), Some("alpha"));
    assert_eq!(mgr.get_variable_name(1).as_deref(), Some("beta"));
    assert_eq!(mgr.get_variable_name(2), None);
    mgr.clear_variable_names();
    assert_eq!(mgr.get_variable_name(0), None);

    // makeVerbose: the C++ constructor and destructor traces on the manager's
    // stdout ("<what> 0x<node> ref = <count>").
    assert!(!mgr.is_verbose());
    mgr.make_verbose();
    assert!(mgr.is_verbose());
    let (x, out) = captured(&mgr, || mgr.bdd_var(0).unwrap());
    let ptr = |n: DdNode| {
        let s = format!("{:?}", n);
        let compl = s.starts_with('!');
        let idx: u64 = s.trim_start_matches('!').trim_start_matches('#').parse().unwrap();
        (idx << 4) | compl as u64
    };
    let xr = c(&mgr, |dd| dd.node_ref_count(x.node()));
    assert_eq!(out, format!("Standard DD constructor for node 0x{:x} ref = {}\n", ptr(x.node()), xr));
    let (y, out) = captured(&mgr, || x.clone());
    assert_eq!(out, format!("Copy DD constructor for node 0x{:x} ref = {}\n", ptr(x.node()), xr + 1));
    let ((), out) = captured(&mgr, || drop(y));
    assert_eq!(out, format!("ADD/BDD destructor called for node 0x{:x} ref = {}\n", ptr(x.node()), xr));
    let (m2, out) = captured(&mgr, || mgr.clone());
    assert_eq!(out, "Cudd Copy Constructor\n");
    drop(m2);
    let (z, out) = captured(&mgr, || mgr.zdd_one(0).unwrap());
    let zr = c(&mgr, |dd| dd.node_ref_count(z.node()));
    assert_eq!(out, format!("Standard DD constructor for node 0x{:x} ref = {}\n", ptr(z.node()), zr));
    let ((), out) = captured(&mgr, || drop(z));
    assert!(out.starts_with("ZDD destructor called for node 0x"), "{}", out);
    mgr.make_terse();
    assert!(!mgr.is_verbose());
    let ((), out) = captured(&mgr, || drop(x));
    assert!(out.is_empty());

    // Cudd::info with an explicit fp: the text of Cudd_PrintInfo.
    let mut w = Vec::new();
    mgr.info_to(&mut w).unwrap();
    let mut r = Vec::new();
    assert_eq!(c(&mgr, |dd| dd.print_info(&mut r)), 1);
    assert_eq!(w, r);
    assert!(!w.is_empty());

    assert_clean(&mgr);
    assert_clean(&other);
}

#[test]
fn manager_variables_and_constants() {
    take_log();
    let mgr = Cudd::with_vars(2, 2);
    mgr.set_handler(log_error);
    // Cudd::addVar() and addVar(int).
    let a = mgr.add_new_var().unwrap();
    assert_eq!(mgr.read_size(), 3);
    same(&a, c(&mgr, |dd| dd.add_ith_var(2)));
    let a1 = mgr.add_var(1).unwrap();
    same(&a1, c(&mgr, |dd| dd.add_ith_var(1)));
    // Constants.
    assert_eq!(mgr.add_one().node(), c(&mgr, |dd| dd.read_one()));
    assert_eq!(mgr.add_zero().node(), c(&mgr, |dd| dd.read_zero()));
    assert_eq!(mgr.minus_infinity().node(), c(&mgr, |dd| dd.read_minus_infinity()));
    assert_eq!(mgr.minus_infinity().value(), Some(f64::NEG_INFINITY));
    // Cudd::zddVar.
    let z = mgr.zdd_var(1).unwrap();
    same(&z, c(&mgr, |dd| dd.zdd_ith_var(1)));
    // New variables at a level.
    let al = mgr.add_new_var_at_level(0).unwrap();
    assert_eq!(mgr.read_size(), 4);
    same(&al, c(&mgr, |dd| dd.add_ith_var(3)));
    assert_eq!((mgr.read_perm(3), c(&mgr, |dd| dd.read_perm(3))), (Some(0), 0));
    let bl = mgr.bdd_new_var_at_level(1).unwrap();
    same(&bl, c(&mgr, |dd| dd.bdd_ith_var(4)));
    assert_eq!((mgr.read_perm(4), c(&mgr, |dd| dd.read_perm(4))), (Some(1), 1));
    // Cudd::ReadVars.
    for i in 0..5 {
        let w = mgr.read_vars(i).unwrap();
        same(&w, c(&mgr, |dd| dd.read_vars(i as i32)));
        assert!(w == mgr.bdd_var(i).unwrap());
    }
    // Background.
    assert_eq!(mgr.background().node(), c(&mgr, |dd| dd.read_background()));
    let bg = mgr.constant(-5.0).unwrap();
    mgr.set_background(&bg);
    assert_eq!(c(&mgr, |dd| dd.read_background()), bg.node());
    assert!(mgr.background() == bg);
    let zero = mgr.add_zero();
    mgr.set_background(&zero);
    assert_eq!(mgr.background().node(), c(&mgr, |dd| dd.read_background()));
    // A background of another manager: the handler, then a panic (C++ calls
    // the error handler, which throws).
    let other = Cudd::new();
    let foreign = other.constant(1.0).unwrap();
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| mgr.set_background(&foreign)));
    assert!(r.is_err());
    assert_eq!(take_log(), vec!["error:Background comes from different manager."]);
    drop(foreign);
    assert_clean(&other);
    drop((a, a1, z, al, bl, bg, zero));
    assert_clean(&mgr);
}

#[test]
fn manager_time_limits_and_callbacks() {
    take_log();
    let mgr = Cudd::new();
    mgr.set_timeout_handler(log_timeout);
    mgr.set_termination_handler(log_termination);

    // Start time and elapsed time.
    assert_eq!(mgr.read_start_time(), c(&mgr, |dd| dd.read_start_time()));
    mgr.set_start_time(12345);
    assert_eq!((mgr.read_start_time(), c(&mgr, |dd| dd.read_start_time())), (12345, 12345));
    let e1 = mgr.read_elapsed_time();
    let e2 = c(&mgr, |dd| dd.read_elapsed_time());
    let e3 = mgr.read_elapsed_time();
    assert!(e1 <= e2 && e2 <= e3);
    mgr.reset_start_time();
    assert_eq!(mgr.read_start_time(), c(&mgr, |dd| dd.read_start_time()));
    assert!(mgr.read_elapsed_time() < 10_000);

    // Time limit.
    assert!(!mgr.time_limited());
    assert_eq!(mgr.read_time_limit(), c(&mgr, |dd| dd.read_time_limit()));
    let unlimited = mgr.read_time_limit();
    assert_eq!(mgr.set_time_limit(1_000_000_000), unlimited);
    assert!(mgr.time_limited());
    assert_eq!(c(&mgr, |dd| (dd.read_time_limit(), dd.time_limited())), (1_000_000_000, 1));
    mgr.increase_time_limit(500);
    assert_eq!(mgr.read_time_limit(), 1_000_000_500);
    mgr.update_time_limit();
    let tl = mgr.read_time_limit();
    assert!(tl <= 1_000_000_500 && tl >= 1_000_000_500 - 100_000);
    assert_eq!(tl, c(&mgr, |dd| dd.read_time_limit()));
    mgr.unset_time_limit();
    assert!(!mgr.time_limited());
    assert_eq!(c(&mgr, |dd| dd.time_limited()), 0);
    mgr.update_time_limit(); // no limit: unchanged
    assert_eq!(mgr.read_time_limit(), unlimited);
    mgr.increase_time_limit(7); // from "no limit": the increase becomes the limit
    assert_eq!(mgr.read_time_limit(), 7);
    mgr.unset_time_limit();

    // Out-of-memory callbacks.
    let before = counter();
    let _ = mgr.register_out_of_memory_callback(bump);
    let prev = c(&mgr, |dd| dd.register_out_of_memory_callback(other_oom));
    prev(0); // the callback registered through the wrapper
    assert_eq!(counter(), before + 1);
    mgr.unregister_out_of_memory_callback();
    let prev = c(&mgr, |dd| dd.register_out_of_memory_callback(other_oom));
    prev(0); // Cudd_OutOfMemSilent again
    assert_eq!(counter(), before + 1);
    let old = mgr.install_out_of_memory_handler(bump);
    let back = cudd::cudd::api::install_out_of_memory_handler(old);
    back(0); // the handler installed through the wrapper
    assert_eq!(counter(), before + 2);

    // Operands built before the callbacks: during termination only the
    // fallible named methods are used.
    let v = bdd_vars(&mgr, 8);
    let pool: Vec<Bdd> =
        (0..24).map(|i| (&v[i % 8] & &v[(i * 3 + 1) % 8]) ^ (&v[(i * 5 + 2) % 8] | !&v[(i + 6) % 8])).collect();
    let run = || -> CuddError {
        // Distinct ITE triples: each is a new computation (cache misses).
        let n = pool.len();
        for i in 0..n * n * n {
            let (a, b, c) = (i % n, (i / n) % n, i / (n * n));
            if let Err(e) = pool[a].ite(&pool[b], &pool[c]) {
                return e;
            }
        }
        panic!("the operation never stopped");
    };

    // Termination: the callback asks to stop; C++ calls the termination
    // handler with "Terminated.\n".
    take_log();
    mgr.register_termination_callback(Box::new(|| true));
    assert_eq!(run(), CuddError::Termination);
    assert_eq!(take_log(), vec!["termination:Terminated.\n"]);
    assert_eq!(mgr.read_error_code(), CuddErrorType::Termination);
    assert_eq!(c(&mgr, |dd| dd.read_error_code()), CuddErrorType::Termination);
    mgr.unregister_termination_callback();
    mgr.clear_error_code();
    assert_eq!(c(&mgr, |dd| dd.read_error_code()), CuddErrorType::NoError);

    // Timeout: C++ (DD::checkReturnValue) calls the timeout handler with
    // "Timeout expired.  Lag = <lag> ms." (no newline in the DD variant).
    mgr.set_start_time(0);
    mgr.set_time_limit(0);
    let e = run();
    let CuddError::TimeoutExpired { lag } = e else { panic!("expected a timeout, got {:?}", e) };
    assert_eq!(take_log(), vec![format!("timeout:Timeout expired.  Lag = {} ms.", lag)]);
    assert_eq!(mgr.read_error_code(), CuddErrorType::TimeoutExpired);
    mgr.unset_time_limit();
    mgr.reset_start_time();
    mgr.clear_error_code();

    drop((v, pool));
    assert_clean(&mgr);
}

// ----------------------------------------------------------------------
// manager.rs: reordering parameters, trees, linear transform
// ----------------------------------------------------------------------

#[test]
fn manager_reordering_parameters() {
    let mgr = Cudd::with_vars(0, 4);
    let v = bdd_vars(&mgr, 6);
    let f = (&v[0] & &v[3]) | (&v[1] & &v[4]) | (&v[2] & &v[5]);

    // Automatic reordering status.
    mgr.autodyn_enable(CuddReorderingType::Sift);
    assert_eq!(mgr.reordering_status(), (true, CuddReorderingType::Sift));
    assert_eq!(c(&mgr, |dd| dd.reordering_status()), (1, CuddReorderingType::Sift));
    mgr.autodyn_disable();
    assert_eq!(mgr.reordering_status().0, false);
    assert_eq!(c(&mgr, |dd| dd.reordering_status().0), 0);
    mgr.autodyn_enable_zdd(CuddReorderingType::Window2);
    assert_eq!(mgr.reordering_status_zdd(), (true, CuddReorderingType::Window2));
    assert_eq!(c(&mgr, |dd| dd.reordering_status_zdd()), (1, CuddReorderingType::Window2));
    mgr.autodyn_disable_zdd();
    assert_eq!(mgr.reordering_status_zdd().0, false);
    assert_eq!(c(&mgr, |dd| dd.reordering_status_zdd().0), 0);

    // Realignment.
    mgr.zdd_realign_enable();
    assert!(mgr.zdd_realignment_enabled());
    assert_eq!(c(&mgr, |dd| dd.zdd_realignment_enabled()), 1);
    mgr.zdd_realign_disable();
    assert!(!mgr.zdd_realignment_enabled());
    assert_eq!(c(&mgr, |dd| dd.zdd_realignment_enabled()), 0);
    mgr.bdd_realign_enable();
    assert!(mgr.bdd_realignment_enabled());
    assert_eq!(c(&mgr, |dd| dd.bdd_realignment_enabled()), 1);
    mgr.bdd_realign_disable();
    assert!(!mgr.bdd_realignment_enabled());
    assert_eq!(c(&mgr, |dd| dd.bdd_realignment_enabled()), 0);

    // Integer and float parameters: set through the wrapper, read through both.
    macro_rules! param {
        ($set:ident, $read:ident, $val:expr) => {{
            let old = mgr.$read();
            assert_eq!(old, c(&mgr, |dd| dd.$read()) as _);
            mgr.$set($val);
            assert_eq!(mgr.$read(), $val);
            assert_eq!(c(&mgr, |dd| dd.$read()), $val);
            c(&mgr, |dd| dd.$set(old as _));
            assert_eq!(mgr.$read(), old);
        }};
    }
    param!(set_max_reorderings, read_max_reorderings, 7);
    param!(set_sift_max_var, read_sift_max_var, 3);
    param!(set_sift_max_swap, read_sift_max_swap, 77);
    param!(set_max_growth, read_max_growth, 1.5);
    param!(set_groupcheck, read_groupcheck, CuddAggregationType::GroupCheck5);
    param!(set_recomb, read_recomb, 9);
    param!(set_symmviolation, read_symmviolation, 11);
    param!(set_arcviolation, read_arcviolation, 13);
    param!(set_population_size, read_population_size, 17);
    param!(set_number_xovers, read_number_xovers, 19);
    param!(set_order_randomization, read_order_randomization, 3);
    param!(set_next_reordering, read_next_reordering, 123);

    // Reordering reporting (installs and removes the reporting hooks).
    assert!(!mgr.reordering_reporting());
    mgr.enable_reordering_reporting().unwrap();
    assert!(mgr.reordering_reporting());
    assert_eq!(c(&mgr, |dd| dd.reordering_reporting()), 1);
    let (res, out) = captured(&mgr, || mgr.reduce_heap(CuddReorderingType::Sift, 0));
    res.unwrap();
    assert!(out.contains("reordering"), "{}", out);
    mgr.disable_reordering_reporting().unwrap();
    assert!(!mgr.reordering_reporting());
    assert_eq!(c(&mgr, |dd| dd.reordering_reporting()), 0);

    // Statistics of the reorderings.
    assert!(mgr.read_reorderings() >= 1);
    assert_eq!(mgr.read_reorderings(), c(&mgr, |dd| dd.read_reorderings()));
    assert_eq!(mgr.read_reordering_time(), c(&mgr, |dd| dd.read_reordering_time()));
    assert_eq!(mgr.read_swap_steps(), c(&mgr, |dd| dd.read_swap_steps()));
    assert_eq!(f.node_count(), 7);

    // Permutations: BDD and ZDD.
    mgr.shuffle_heap(&[5, 4, 3, 2, 1, 0]).unwrap();
    for i in 0..6 {
        assert_eq!(mgr.read_perm(i), Some(u(c(&mgr, |dd| dd.read_perm(i as i32)))));
        assert_eq!(mgr.read_perm(i), Some(5 - i));
    }
    for i in 0..4 {
        assert_eq!(mgr.read_perm_zdd(i), Some(u(c(&mgr, |dd| dd.read_perm_zdd(i as i32)))));
        assert_eq!(mgr.read_inv_perm_zdd(i), Some(u(c(&mgr, |dd| dd.read_inv_perm_zdd(i as i32)))));
    }
    mgr.zdd_shuffle_heap(&[3, 1, 2, 0]).unwrap();
    assert_eq!((0..4).filter_map(|i| mgr.read_inv_perm_zdd(i)).collect::<Vec<_>>(), vec![3, 1, 2, 0]);
    assert_eq!((0..4).filter_map(|i| mgr.read_perm_zdd(i)).collect::<Vec<_>>(), vec![3, 1, 2, 0]);

    // Cudd::SymmProfile.
    let ((), w) = captured(&mgr, || mgr.symm_profile(0, 5));
    let ((), r) = captured(&mgr, || c(&mgr, |dd| dd.symm_profile(0, 5)));
    assert_eq!(w, r);

    drop((v, f));
    assert_clean(&mgr);
}

#[test]
fn manager_trees_and_linear_transform() {
    let mgr = Cudd::with_vars(6, 4);
    // Variable group trees: ReadTree, SetTree, FreeTree, MakeTreeNode.
    assert_eq!(mgr.read_tree(), c(&mgr, |dd| dd.read_tree()));
    let t = mgr.make_tree_node(0, 2, MTR_DEFAULT);
    assert!(t.is_some());
    assert!(mgr.read_tree().is_some());
    assert_eq!(mgr.read_tree(), c(&mgr, |dd| dd.read_tree()));
    mgr.set_tree(None);
    assert_eq!((mgr.read_tree(), c(&mgr, |dd| dd.read_tree())), (None, None));
    assert!(mgr.make_tree_node(2, 3, MTR_DEFAULT).is_some());
    mgr.free_tree();
    assert_eq!((mgr.read_tree(), c(&mgr, |dd| dd.read_tree())), (None, None));
    // ZDD trees.
    assert_eq!(mgr.read_zdd_tree(), c(&mgr, |dd| dd.read_zdd_tree()));
    assert!(mgr.make_zdd_tree_node(0, 2, MTR_DEFAULT).is_some());
    assert!(mgr.read_zdd_tree().is_some());
    assert_eq!(mgr.read_zdd_tree(), c(&mgr, |dd| dd.read_zdd_tree()));
    mgr.set_zdd_tree(None);
    assert_eq!((mgr.read_zdd_tree(), c(&mgr, |dd| dd.read_zdd_tree())), (None, None));
    assert!(mgr.make_zdd_tree_node(1, 2, MTR_DEFAULT).is_some());
    mgr.free_zdd_tree();
    assert_eq!((mgr.read_zdd_tree(), c(&mgr, |dd| dd.read_zdd_tree())), (None, None));

    // Cudd::zddPrintSubtable: the node lines on the manager's stdout.
    let z = mgr.zdd_var(1).unwrap().union(&mgr.zdd_var(3).unwrap()).unwrap();
    let ((), w) = captured(&mgr, || mgr.zdd_print_subtable());
    let ((), r) = captured(&mgr, || c(&mgr, |dd| dd.zdd_print_subtable()));
    assert_eq!(w, r);
    assert!(w.contains("ID = 0x"));
    drop(z);

    assert_clean(&mgr);

    // Linear transform: PrintLinear, ReadLinear (after a linear sifting).
    let mgr = Cudd::with_vars(6, 0);
    let v = bdd_vars(&mgr, 6);
    let f = (&v[0] ^ &v[3]) & (&v[1] ^ &v[4]) | (&v[2] & &v[5]);
    mgr.reduce_heap(CuddReorderingType::Linear, 0).unwrap();
    let (res, w) = captured(&mgr, || mgr.print_linear());
    res.unwrap();
    let (r, out) = captured(&mgr, || c(&mgr, |dd| dd.print_linear()));
    assert_eq!((r, w.clone()), (1, out));
    assert_eq!(w.lines().count(), 6);
    for x in 0..6 {
        for y in 0..6 {
            assert_eq!(mgr.read_linear(x, y) as i32, c(&mgr, |dd| dd.read_linear(x as i32, y as i32)));
        }
    }
    drop((v, f));

    // After a linear transform the projection functions are no longer single
    // nodes, so Cudd_CheckZeroRef counts the nodes below them: compare with
    // the same run in a C-style manager (same matrix, same count).
    let mut dd = DdManager::init(6, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
    let vs: Vec<DdNode> = (0..6).map(|i| dd.bdd_ith_var(i).unwrap()).collect();
    let keep = |dd: &mut DdManager, n: Option<DdNode>| {
        let n = n.unwrap();
        dd.ref_(n);
        n
    };
    let t = dd.bdd_xor(vs[0], vs[3]);
    let a = keep(&mut dd, t);
    let t = dd.bdd_xor(vs[1], vs[4]);
    let b = keep(&mut dd, t);
    let t = dd.bdd_and(a, b);
    let ab = keep(&mut dd, t);
    let t = dd.bdd_and(vs[2], vs[5]);
    let cc = keep(&mut dd, t);
    let t = dd.bdd_or(ab, cc);
    let rf = keep(&mut dd, t);
    for n in [a, b, ab, cc] {
        dd.recursive_deref(n);
    }
    assert_eq!(dd.reduce_heap(CuddReorderingType::Linear, 0), 1);
    for x in 0..6 {
        for y in 0..6 {
            assert_eq!(mgr.read_linear(x, y) as i32, dd.read_linear(x as i32, y as i32));
        }
    }
    dd.recursive_deref(rf);
    dd.garbage_collect();
    let expect = dd.check_zero_ref();
    assert!(expect > 0);
    mgr.manager().garbage_collect();
    assert_eq!(mgr.manager().check_zero_ref(), expect);
    assert_eq!(c(&mgr, |dd| (dd.debug_check(), dd.check_keys())), (0, 0));
}

// ----------------------------------------------------------------------
// manager.rs: statistics, memory, hooks, errors, streams, misc
// ----------------------------------------------------------------------

#[test]
fn manager_statistics_and_memory() {
    let mgr = Cudd::new();
    let v = bdd_vars(&mgr, 6);
    let f = (&v[0] & &v[1]) | (&v[2] ^ &v[3]) | (&v[4] & !&v[5]);
    let zf = mgr.zdd_one(0).unwrap();
    drop(&v[0] ^ &v[5]); // some dead nodes

    macro_rules! read {
        ($($m:ident),*) => {$(
            assert_eq!(mgr.$m(), c(&mgr, |dd| dd.$m()) as _, stringify!($m));
        )*};
    }
    read!(
        read_cache_slots,
        read_cache_used_slots,
        read_cache_look_ups,
        read_cache_hits,
        read_max_cache,
        read_size,
        read_slots,
        read_keys,
        read_dead,
        read_min_dead,
        read_garbage_collections,
        read_garbage_collection_time,
        read_memory_in_use,
        read_peak_node_count,
        read_node_count,
        zdd_read_node_count,
        read_max_live,
        read_max_memory
    );
    assert!(mgr.read_cache_look_ups() > 0.0 && mgr.read_keys() > 0 && mgr.read_dead() > 0);
    assert_eq!(mgr.read_size(), 6);

    macro_rules! param {
        ($set:ident, $read:ident, $val:expr) => {{
            let old = mgr.$read();
            mgr.$set($val);
            assert_eq!((mgr.$read(), c(&mgr, |dd| dd.$read())), ($val, $val));
            c(&mgr, |dd| dd.$set(old));
            assert_eq!(mgr.$read(), old);
        }};
    }
    param!(set_min_hit, read_min_hit, 50);
    param!(set_loose_up_to, read_loose_up_to, 4096);
    param!(set_max_cache_hard, read_max_cache_hard, 1 << 20);
    param!(set_epsilon, read_epsilon, 1e-6);
    param!(set_max_live, read_max_live, 1_000_000);

    // SetMaxMemory returns the old limit.
    let old = mgr.read_max_memory();
    assert_eq!(mgr.set_max_memory(1 << 30), old);
    assert_eq!((mgr.read_max_memory(), c(&mgr, |dd| dd.read_max_memory())), (1 << 30, 1 << 30));
    assert_eq!(c(&mgr, |dd| dd.set_max_memory(old)), 1 << 30);

    // Garbage collection switches.
    assert!(mgr.garbage_collection_enabled());
    mgr.disable_garbage_collection();
    assert!(!mgr.garbage_collection_enabled());
    assert_eq!(c(&mgr, |dd| dd.garbage_collection_enabled()), 0);
    mgr.enable_garbage_collection();
    assert!(mgr.garbage_collection_enabled());
    assert_eq!(c(&mgr, |dd| dd.garbage_collection_enabled()), 1);
    let counted = mgr.dead_are_counted();
    mgr.turn_on_count_dead();
    assert!(mgr.dead_are_counted());
    assert_eq!(c(&mgr, |dd| dd.dead_are_counted()), 1);
    mgr.turn_off_count_dead();
    assert!(!mgr.dead_are_counted());
    assert_eq!(c(&mgr, |dd| dd.dead_are_counted()), 0);
    if counted {
        mgr.turn_on_count_dead();
    }

    // Cudd::Reserve: a negative amount fails in C (C++: "Unexpected error.");
    // an amount that does not fit C's int is an invalid argument.
    take_log();
    mgr.set_handler(log_error);
    mgr.reserve(10).unwrap();
    assert_eq!(mgr.reserve(usize::MAX), Err(CuddError::InvalidArg));
    assert_eq!(take_log(), vec!["error:Invalid argument."]);
    assert_eq!(c(&mgr, |dd| dd.reserve(-1)), 0);

    // A garbage collection shows in the statistics of both layers.
    let gcs = mgr.read_garbage_collections();
    c(&mgr, |dd| dd.garbage_collect());
    assert_eq!(mgr.read_garbage_collections(), gcs + 1);
    assert_eq!(mgr.read_dead(), 0);
    assert_eq!(mgr.read_node_count() as i64, c(&mgr, |dd| dd.read_node_count()));

    drop((v, f, zf));
    assert_clean(&mgr);
}

#[test]
fn manager_hooks_errors_and_streams() {
    take_log();
    let mgr = Cudd::new();
    mgr.set_handler(log_error);
    let v = bdd_vars(&mgr, 4);

    // Hooks: AddHook, IsInHook, RemoveHook.
    assert!(!mgr.is_in_hook(hook, CuddHookType::PreGcHook));
    mgr.add_hook(hook, CuddHookType::PreGcHook).unwrap();
    assert!(mgr.is_in_hook(hook, CuddHookType::PreGcHook));
    assert_eq!(c(&mgr, |dd| dd.is_in_hook(hook, CuddHookType::PreGcHook)), 1);
    assert!(!mgr.is_in_hook(hook, CuddHookType::PostGcHook));
    mgr.add_hook(hook, CuddHookType::PreGcHook).unwrap(); // already there: Cudd_AddHook returns 2
    let before = counter();
    c(&mgr, |dd| dd.garbage_collect());
    assert_eq!(counter(), before + 1);
    mgr.remove_hook(hook, CuddHookType::PreGcHook).unwrap();
    assert!(!mgr.is_in_hook(hook, CuddHookType::PreGcHook));
    assert_eq!(c(&mgr, |dd| dd.is_in_hook(hook, CuddHookType::PreGcHook)), 0);
    // Removing a hook that is not there: Cudd_RemoveHook returns 0, and C++
    // reports "Unexpected error." (the error code is CUDD_NO_ERROR).
    assert_eq!(mgr.remove_hook(hook, CuddHookType::PreGcHook), Err(CuddError::Unexpected));
    assert_eq!(take_log(), vec!["error:Unexpected error."]);

    // Error code.
    assert_eq!(mgr.read_error_code(), CuddErrorType::NoError);
    assert!(v[0].cofactor(&(&v[0] | &v[1])).is_err());
    assert_eq!(take_log(), vec!["error:Invalid argument."]);
    assert_eq!(mgr.read_error_code(), CuddErrorType::InvalidArg);
    assert_eq!(c(&mgr, |dd| dd.read_error_code()), CuddErrorType::InvalidArg);
    c(&mgr, |dd| dd.clear_error_code());
    assert_eq!(mgr.read_error_code(), CuddErrorType::NoError);

    // Streams: ReadStdout/SetStdout, ReadStderr/SetStderr.
    let out = Shared::default();
    let old_out = mgr.set_stdout(Box::new(out.clone()));
    mgr.with_stdout(|w| write!(w, "to stdout ").unwrap());
    c(&mgr, |dd| write!(dd.read_stdout(), "raw").unwrap());
    let back = mgr.set_stdout(old_out);
    drop(back);
    assert_eq!(out.text(), "to stdout raw");
    let err = Shared::default();
    let old_err = mgr.set_stderr(Box::new(err.clone()));
    mgr.with_stderr(|w| write!(w, "to stderr ").unwrap());
    c(&mgr, |dd| write!(dd.read_stderr(), "raw").unwrap());
    mgr.set_stderr(old_err);
    assert_eq!(err.text(), "to stderr raw");

    drop(v);
    assert_clean(&mgr);
}

#[test]
fn manager_binding_random_and_misc() {
    let mgr = Cudd::with_vars(4, 0);
    let v = bdd_vars(&mgr, 4);
    let f = (&v[0] & &v[1]) | &v[3];

    // bddBindVar, bddUnbindVar, bddVarIsBound.
    assert!(!mgr.bdd_var_is_bound(1));
    assert!(mgr.bdd_bind_var(1));
    assert!(mgr.bdd_var_is_bound(1));
    assert_eq!(c(&mgr, |dd| dd.bdd_var_is_bound(1)), 1);
    assert!(mgr.bdd_unbind_var(1));
    assert!(!mgr.bdd_var_is_bound(1));
    assert_eq!(c(&mgr, |dd| dd.bdd_var_is_bound(1)), 0);
    assert_eq!((mgr.bdd_bind_var(9), mgr.bdd_unbind_var(usize::MAX)), (false, false));

    // Prime, PrintVersion, AverageDistance, Random/Srandom.
    for p in [0, 1, 10, 100, 1000] {
        assert_eq!(mgr.prime(p), cudd::cudd::table::cudd_prime(p));
    }
    assert_eq!(mgr.prime(10), 11);
    let mut w = Vec::new();
    mgr.print_version(&mut w);
    let mut r = Vec::new();
    cudd::cudd::util::print_version(&mut r);
    assert_eq!(w, r);
    assert!(!w.is_empty());
    assert_eq!(mgr.average_distance(), c(&mgr, |dd| dd.average_distance()));
    mgr.srandom(99);
    let ws: Vec<i32> = (0..5).map(|_| mgr.random()).collect();
    let rs: Vec<i32> = c(&mgr, |dd| {
        dd.srandom(99);
        (0..5).map(|_| dd.random()).collect()
    });
    assert_eq!(ws, rs);

    drop((v, f));
    assert_clean(&mgr);
}

#[test]
fn manager_apa_arithmetic() {
    let mgr = Cudd::new();
    let digits = mgr.apa_number_of_digits(100);
    assert_eq!(digits, apa::apa_number_of_digits(100));
    let d = digits as usize;
    assert_eq!(mgr.new_apa_number(digits), apa::new_apa_number(digits));

    let mut a = mgr.new_apa_number(digits);
    let mut b = mgr.new_apa_number(digits);
    mgr.apa_set_to_literal(digits, &mut a, 0xdead_beef);
    let mut ra = vec![0; d];
    apa::apa_set_to_literal(digits, &mut ra, 0xdead_beef);
    assert_eq!(a, ra);
    mgr.apa_power_of_two(digits, &mut b, 70);
    let mut rb = vec![0; d];
    apa::apa_power_of_two(digits, &mut rb, 70);
    assert_eq!(b, rb);

    let mut copy = vec![0; d];
    mgr.apa_copy(digits, &b, &mut copy);
    assert_eq!(copy, b);
    let (mut sum, mut rsum) = (vec![0; d], vec![0; d]);
    assert_eq!(mgr.apa_add(digits, &a, &b, &mut sum), apa::apa_add(digits, &a, &b, &mut rsum));
    assert_eq!(sum, rsum);
    let (mut diff, mut rdiff) = (vec![0; d], vec![0; d]);
    assert_eq!(mgr.apa_subtract(digits, &b, &a, &mut diff), apa::apa_subtract(digits, &b, &a, &mut rdiff));
    assert_eq!(diff, rdiff);
    // a - b borrows.
    let (mut nd, mut rnd) = (vec![0; d], vec![0; d]);
    assert_eq!(mgr.apa_subtract(digits, &a, &b, &mut nd), apa::apa_subtract(digits, &a, &b, &mut rnd));
    assert_eq!(nd, rnd);
    let (mut q, mut rq) = (vec![0; d], vec![0; d]);
    assert_eq!(
        mgr.apa_short_division(digits, &sum, 7, &mut q),
        apa::apa_short_division(digits, &sum, 7, &mut rq)
    );
    assert_eq!(q, rq);
    let (mut s, mut rs) = (vec![0; d], vec![0; d]);
    mgr.apa_shift_right(digits, 1, &sum, &mut s);
    apa::apa_shift_right(digits, 1, &sum, &mut rs);
    assert_eq!(s, rs);

    // Printing: stdout and fp forms, against the C-style functions.
    for num in [&a, &b, &sum, &q] {
        let mut r = Vec::new();
        assert_eq!(apa::apa_print_hex(&mut r, digits, num), 1);
        let (res, w) = captured(&mgr, || mgr.apa_print_hex(digits, num));
        res.unwrap();
        assert_eq!(w.as_bytes(), &r[..]);
        let mut w = Vec::new();
        mgr.apa_print_hex_to(digits, num, &mut w).unwrap();
        assert_eq!(w, r);

        let mut r = Vec::new();
        assert_eq!(apa::apa_print_decimal(&mut r, digits, num), 1);
        let (res, w) = captured(&mgr, || mgr.apa_print_decimal(digits, num));
        res.unwrap();
        assert_eq!(w.as_bytes(), &r[..]);
        let mut w = Vec::new();
        mgr.apa_print_decimal_to(digits, num, &mut w).unwrap();
        assert_eq!(w, r);
        assert_eq!(mgr.apa_string_decimal(digits, num).as_bytes(), &r[..]);

        for precision in [3, 6] {
            let mut r = Vec::new();
            assert_eq!(apa::apa_print_exponential(&mut r, digits, num, precision), 1);
            let (res, w) = captured(&mgr, || mgr.apa_print_exponential(digits, num, precision));
            res.unwrap();
            assert_eq!(w.as_bytes(), &r[..]);
            let mut w = Vec::new();
            mgr.apa_print_exponential_to(digits, num, precision, &mut w).unwrap();
            assert_eq!(w, r);
        }
    }
    assert_eq!(mgr.apa_string_decimal(digits, &b), "1180591620717411303424"); // 2^70
    assert_clean(&mgr);
}

// ----------------------------------------------------------------------
// manager.rs: functions of vectors of variables, supports, cubes
// ----------------------------------------------------------------------

#[test]
fn manager_vector_functions_match_the_c_style_calls() {
    take_log();
    let mgr = Cudd::new();
    mgr.set_handler(log_error);
    let v = bdd_vars(&mgr, 6);
    let (x, y, z) = (v[0..2].to_vec(), v[2..4].to_vec(), v[4..6].to_vec());
    let (xn, yn, zn) = (nodes(&x), nodes(&y), nodes(&z));
    let ax: Vec<Add> = (0..2).map(|i| mgr.add_var(i).unwrap()).collect();
    let ay: Vec<Add> = (2..4).map(|i| mgr.add_var(i).unwrap()).collect();
    let (axn, ayn) = (nodes(&ax), nodes(&ay));

    same(&mgr.walsh(&ax, &ay).unwrap(), c(&mgr, |dd| dd.add_walsh(&axn, &ayn, 2)));
    for options in [0, 1, 2, 3] {
        same(&mgr.add_residue(3, 3, options, 0).unwrap(), c(&mgr, |dd| dd.add_residue(3, 3, options, 0)));
    }
    same(&mgr.xgty(&z, &x, &y).unwrap(), c(&mgr, |dd| dd.xgty(2, &zn, &xn, &yn)));
    let eq = mgr.xeqy(&x, &y).unwrap();
    same(&eq, c(&mgr, |dd| dd.xeqy(2, &xn, &yn)));
    // Cudd::Xeqy(vector<ADD>, ..): Rust passes x and y (C++ passes x twice,
    // which would give the constant one).
    let aeq = mgr.add_xeqy(&ax, &ay).unwrap();
    same(&aeq, c(&mgr, |dd| dd.add_xeqy(2, &axn, &ayn)));
    assert!(!aeq.is_one());
    assert!(aeq.bdd_pattern().unwrap() == eq);
    same(&mgr.dxygtdxz(&x, &y, &z).unwrap(), c(&mgr, |dd| dd.dxygtdxz(2, &xn, &yn, &zn)));
    same(&mgr.dxygtdyz(&x, &y, &z).unwrap(), c(&mgr, |dd| dd.dxygtdyz(2, &xn, &yn, &zn)));
    for cst in [-2, 0, 1, 3] {
        same(&mgr.inequality(cst, &x, &y).unwrap(), c(&mgr, |dd| dd.inequality(2, cst, &xn, &yn)));
        same(&mgr.disequality(cst, &x, &y).unwrap(), c(&mgr, |dd| dd.disequality(2, cst, &xn, &yn)));
    }
    let x3 = v[0..3].to_vec();
    same(&mgr.interval(&x3, 2, 5).unwrap(), c(&mgr, |dd| dd.bdd_interval(3, &nodes(&x3), 2, 5)));
    // Cudd::Hamming takes ADD variables; Cudd_addHamming uses its variables as
    // BDD variables (Cudd_bddIte, cuddPriority.c:1221), so the object layer
    // maps each ADD projection function to the BDD variable of the same index
    // (V-panic, C_DEFECTS CD-115) and the C-style call gets the BDD nodes.
    // Other ADDs (here: BDD nodes in ADD handles) are an invalid argument.
    let hx: Vec<Add> = x.iter().map(|b| Add::from_node(&mgr, b.node())).collect();
    let hy: Vec<Add> = y.iter().map(|b| Add::from_node(&mgr, b.node())).collect();
    assert_eq!(mgr.hamming(&hx, &hy).err(), Some(CuddError::InvalidArg));
    take_log();
    drop((hx, hy));
    let (hx, hy) = (ax.clone(), ay.clone());
    let ham = mgr.hamming(&hx, &hy).unwrap();
    same(&ham, c(&mgr, |dd| dd.add_hamming(&xn, &yn, 2)));
    for a in 0..16 {
        let inputs: Vec<bool> = (0..6).map(|i| i < 4 && (a >> i) & 1 == 1).collect();
        let dist = (inputs[0] != inputs[2]) as i32 + (inputs[1] != inputs[3]) as i32;
        assert_eq!(ham.eval(&inputs).unwrap().value(), Some(dist as f64));
    }
    drop((hx, hy, ham));

    // Sharing size and node count; C++ checks `n == 0 || result > 0` for
    // SharingSize and `result > 0` for nodeCount.
    let f = (&v[0] & &v[1]) | &v[4];
    let g = &v[1] ^ &v[5];
    let roots = vec![f.clone(), g.clone()];
    let rn = nodes(&roots);
    assert_eq!(mgr.sharing_size(&roots).unwrap(), u(c(&mgr, |dd| dd.sharing_size(&rn))));
    assert_eq!(mgr.sharing_size(&[aeq.clone(), ax[0].clone()]).unwrap(), u(c(&mgr, |dd| dd.sharing_size(&[aeq.node(), axn[0]]))));
    assert_eq!(mgr.sharing_size::<Bdd>(&[]).unwrap(), 0);
    assert_eq!(mgr.node_count(&roots).unwrap(), u(c(&mgr, |dd| dd.sharing_size(&rn))));
    take_log();
    assert_eq!(mgr.node_count(&[]), Err(CuddError::Unexpected));
    assert_eq!(take_log(), vec!["error:Unexpected error."]);

    // Supports of vectors (BDDs and ADDs).
    same(&mgr.vector_support(&roots).unwrap(), c(&mgr, |dd| dd.vector_support(&rn)));
    same(&mgr.vector_support(&ax).unwrap(), c(&mgr, |dd| dd.vector_support(&axn)));
    let si: Vec<usize> = c(&mgr, |dd| dd.vector_support_indices(&rn)).into_iter().map(u).collect();
    assert_eq!(mgr.support_indices(&roots), si);
    assert_eq!(si, vec![0, 1, 4, 5]);
    assert_eq!(mgr.vector_support_size(&roots).unwrap(), u(c(&mgr, |dd| dd.vector_support_size(&rn))));
    assert_eq!(mgr.vector_support_size(&ay).unwrap(), u(c(&mgr, |dd| dd.vector_support_size(&ayn))));

    // Cubes.
    let (phase, cphase) = ([true, false], [1, 0]);
    same(&mgr.bdd_compute_cube(&x, Some(&phase)).unwrap(), c(&mgr, |dd| dd.bdd_compute_cube(&xn, Some(&cphase), 2)));
    same(&mgr.bdd_compute_cube(&x, None).unwrap(), c(&mgr, |dd| dd.bdd_compute_cube(&xn, None, 2)));
    same(&mgr.add_compute_cube(&ax, Some(&phase)).unwrap(), c(&mgr, |dd| dd.add_compute_cube(&axn, Some(&cphase), 2)));
    let cube = mgr.compute_cube(&ax).unwrap();
    same(&cube, c(&mgr, |dd| dd.add_compute_cube(&axn, None, 2)));
    let ic = mgr.indices_to_cube(&[0, 2, 5]).unwrap();
    same(&ic, c(&mgr, |dd| dd.indices_to_cube(&[0, 2, 5])));
    assert!(ic == &v[0] & &v[2] & &v[5]);

    drop((v, x, y, z, ax, ay, eq, aeq, x3, f, g, roots, cube, ic));
    assert_clean(&mgr);
}

/// C++ API DEFECT (kept, V-cov): `Cudd::hamming` keeps the C++ signature (`Cudd::Hamming(std::vector<ADD>,
/// std::vector<ADD>)`, cuddObj.cc:4843), but `Cudd_addHamming` treats its
/// variables as BDD variables (`Cudd_bddIte(dd, xVars[i], Cudd_Not(yVars[i]),
/// yVars[i])`, cuddPriority.c:1221). With genuine ADD variables
/// (`Cudd::add_var`), whose else-child is the ADD zero, the C code reads
/// `perm[CUDD_CONST_INDEX]` (undefined behaviour in C); the port panics with
/// "index out of bounds: the len is 10 but the index is 2147483647"
/// (src/cudd/bdd_ite.rs:933, `cudd_bdd_xor_recur` under `add_hamming`).
/// Expected (C++ contract): an ADD of the Hamming distance, or an error.
/// Already fixed on `trans-v2-panic` (`Cudd::hamming` maps the ADD variables
/// to BDD variables, C_DEFECTS CD-115); un-ignore after that merge.
#[test]
fn hamming_with_add_variables_panics() {
    let mgr = Cudd::new();
    let ax: Vec<Add> = (0..2).map(|i| mgr.add_var(i).unwrap()).collect();
    let ay: Vec<Add> = (2..4).map(|i| mgr.add_var(i).unwrap()).collect();
    let ham = mgr.hamming(&ax, &ay).unwrap(); // panics
    assert_eq!(ham.eval(&[true, false, false, false]).unwrap().value(), Some(1.0));
}

// ----------------------------------------------------------------------
// manager.rs: matrix readers
// ----------------------------------------------------------------------

/// `Cudd::Harwell` and both `Cudd::Read` overloads. The wrapper builds the
/// variables; the C-style call, given the same variables, returns the same
/// matrix node.
///
/// Reference counts: `Cudd_addRead`/`Cudd_addHarwell`/`Cudd_bddRead` return
/// each new variable (and complemented variable) referenced
/// (`cuddRead.c` `cuddRef(lx[i])`, ...), and C++ wraps it again
/// (`x.push_back(ADD(p, xa[i]))` in cuddObj.cc, `Cudd::Read`/`Cudd::Harwell`)
/// without releasing C's reference. The port fixes that leak (AUDIT6, core-fix
/// a771db5): each new node ends with only its wrapper's reference, so the
/// manager is clean once every wrapper is dropped.
#[test]
fn manager_matrix_readers_match_the_c_style_calls() {
    use cudd::cudd::read::CFile;

    // Cudd::Read (ADD).
    let mgr = Cudd::new();
    let text = "5 6\n0 0 1.5\n0 5 2\n3 2 -1\n4 4 7\n4 4 8\n";
    let (mut x, mut y, mut xn, mut yn) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (e, m, n) = mgr.add_read(&mut text.as_bytes(), &mut x, &mut y, &mut xn, &mut yn, 0, 2, 1, 2).unwrap();
    assert_eq!((x.len(), y.len(), m, n), (3, 3, 5, 6));
    let (mut rx, mut ry, mut rxn, mut ryn) = (nodes(&x), nodes(&y), nodes(&xn), nodes(&yn));
    let (mut nx, mut ny, mut rm, mut rn) = (3, 3, 0, 0);
    let mut re = DdNode::default();
    let ok = c(&mgr, |dd| {
        let mut r = text.as_bytes();
        let mut fp = CFile::new(&mut r);
        dd.add_read(&mut fp, &mut re, &mut rx, &mut ry, &mut rxn, &mut ryn, &mut nx, &mut ny, &mut rm, &mut rn, 0, 2, 1, 2)
    });
    assert_eq!(ok, 1);
    assert_eq!((re, nx, ny, rm, rn), (e.node(), 3, 3, m as i32, n as i32));
    assert_eq!((rx, ry, rxn, ryn), (nodes(&x), nodes(&y), nodes(&xn), nodes(&yn)));
    c(&mgr, |dd| dd.recursive_deref(re));
    assert_eq!(e.eval(&[false; 6]).unwrap().value(), Some(1.5));
    drop((e, x, y, xn, yn));
    // No leaked references since AUDIT6's core-fix a771db5: assert_clean
    // expects Cudd_CheckZeroRef == 0.
    assert_clean(&mgr);

    // Cudd::Harwell.
    let mgr = Cudd::new();
    let text = format!("{:<72}{:<8}\n", "Test matrix", "KEY12345")
        + "             8             1             2             4             1
RUA                        3             4             5             0
(10I8)          (10I8)          (3E26.16)           (3E26.16)
F                          1             0
1 2 4 5 6
1 3 2 1 3
1.0 2.0 3.0 4.0 5.0
7.0 0.0 9.0
";
    let (mut x, mut y, mut xn, mut yn) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (e, m, n) = mgr.harwell(&mut text.as_bytes(), &mut x, &mut y, &mut xn, &mut yn, 0, 2, 1, 2, 0).unwrap();
    assert_eq!((x.len(), y.len(), m, n), (2, 3, 3, (1 << 2) + 1));
    let (mut rx, mut ry, mut rxn, mut ryn) = (nodes(&x), nodes(&y), nodes(&xn), nodes(&yn));
    let (mut nx, mut ny, mut rm, mut rn) = (2, 3, 0, 0);
    let mut re = DdNode::default();
    let ok = c(&mgr, |dd| {
        let mut r = text.as_bytes();
        let mut fp = CFile::new(&mut r);
        dd.add_harwell(&mut fp, &mut re, &mut rx, &mut ry, &mut rxn, &mut ryn, &mut nx, &mut ny, &mut rm, &mut rn, 0, 2, 1, 2, 0)
    });
    assert_eq!(ok, 1);
    assert_eq!((re, nx, ny, rm, rn), (e.node(), 2, 3, m as i32, n as i32));
    c(&mgr, |dd| dd.recursive_deref(re));
    drop((e, x, y, xn, yn));
    // No leaked references since AUDIT6's core-fix a771db5: assert_clean
    // expects Cudd_CheckZeroRef == 0.
    assert_clean(&mgr);

    // Cudd::Read (BDD), with one row variable given (the C++ copy of `y` used
    // the bound of `x`; Rust copies `y` with its own length).
    let mgr = Cudd::new();
    let text = "5 6\n0 0\n0 5\n3 2\n4 4\n";
    let x0 = mgr.bdd_var(0).unwrap();
    let (mut x, mut y) = (vec![x0.clone()], Vec::new());
    let (e, m, n) = mgr.bdd_read(&mut text.as_bytes(), &mut x, &mut y, 0, 2, 1, 2).unwrap();
    assert_eq!((x.len(), y.len(), m, n), (3, 3, 5, 6));
    assert!(x[0] == x0);
    let (mut rx, mut ry) = (nodes(&x), nodes(&y));
    let (mut nx, mut ny, mut rm, mut rn) = (3, 3, 0, 0);
    let mut re = DdNode::default();
    let ok = c(&mgr, |dd| {
        let mut r = text.as_bytes();
        let mut fp = CFile::new(&mut r);
        dd.bdd_read(&mut fp, &mut re, &mut rx, &mut ry, &mut nx, &mut ny, &mut rm, &mut rn, 0, 2, 1, 2)
    });
    assert_eq!(ok, 1);
    assert_eq!((re, nx, ny, rm, rn), (e.node(), 3, 3, m as i32, n as i32));
    c(&mgr, |dd| dd.recursive_deref(re));
    drop((e, x, y, x0));
    // No leaked references since AUDIT6's core-fix a771db5: assert_clean
    // expects Cudd_CheckZeroRef == 0.
    assert_clean(&mgr);
}

// ----------------------------------------------------------------------
// manager.rs: dumps
// ----------------------------------------------------------------------

#[test]
fn manager_dumps_match_the_c_style_calls() {
    let mgr = Cudd::new();
    let v = bdd_vars(&mgr, 4);
    let f = (&v[0] & &v[1]) | (!&v[2] & &v[3]);
    let g = &v[1] ^ &v[3];
    let roots = vec![f.clone(), g.clone()];
    let rn = nodes(&roots);
    let adds = vec![f.to_add().unwrap(), &g.to_add().unwrap() * &mgr.constant(2.5).unwrap()];
    let an = nodes(&adds);
    let inames = ["a", "b", "c", "d"];
    let onames = ["f", "g"];
    let ins = Some(&inames[..]);
    let outs = Some(&onames[..]);

    // DumpDot (BDDs, ADDs, ZDDs), stdout and fp.
    let (res, w) = captured(&mgr, || mgr.dump_dot(&roots, ins, outs));
    res.unwrap();
    let mut r = Vec::new();
    assert_eq!(c(&mgr, |dd| dd.dump_dot(2, &rn, ins, outs, &mut r)), 1);
    assert_eq!(w.as_bytes(), &r[..]);
    let mut w = Vec::new();
    mgr.dump_dot_to(&adds, None, None, &mut w).unwrap();
    let mut r = Vec::new();
    assert_eq!(c(&mgr, |dd| dd.dump_dot(2, &an, None, None, &mut r)), 1);
    assert_eq!(w, r);
    mgr.zdd_vars_from_bdd_vars(1).unwrap();
    let zs = vec![f.port_to_zdd().unwrap(), mgr.zdd_one(0).unwrap()];
    let zn = nodes(&zs);
    let mut w = Vec::new();
    mgr.dump_dot_to(&zs, ins, outs, &mut w).unwrap();
    let mut r = Vec::new();
    assert_eq!(c(&mgr, |dd| dd.zdd_dump_dot(2, &zn, ins, outs, &mut r)), 1);
    assert_eq!(w, r);
    assert!(!w.is_empty());

    // DumpDaVinci (BDDs and ADDs).
    let (res, w) = captured(&mgr, || mgr.dump_da_vinci(&roots, ins, outs));
    res.unwrap();
    let mut r = Vec::new();
    assert_eq!(c(&mgr, |dd| dd.dump_da_vinci(2, &rn, ins, outs, &mut r)), 1);
    assert_eq!(w.as_bytes(), &r[..]);
    let mut w = Vec::new();
    mgr.dump_da_vinci_to(&adds, ins, outs, &mut w).unwrap();
    let mut r = Vec::new();
    assert_eq!(c(&mgr, |dd| dd.dump_da_vinci(2, &an, ins, outs, &mut r)), 1);
    assert_eq!(w, r);

    // DumpBlif (both output forms, named and default model).
    for mv in [false, true] {
        let (res, w) = captured(&mgr, || mgr.dump_blif(&roots, ins, outs, Some("model"), mv));
        res.unwrap();
        let mut r = Vec::new();
        assert_eq!(c(&mgr, |dd| dd.dump_blif(2, &rn, ins, outs, Some("model"), &mut r, mv as i32)), 1);
        assert_eq!(w.as_bytes(), &r[..]);
        let mut w = Vec::new();
        mgr.dump_blif_to(&roots, ins, outs, None, &mut w, mv).unwrap();
        let mut r = Vec::new();
        assert_eq!(c(&mgr, |dd| dd.dump_blif(2, &rn, ins, outs, None, &mut r, mv as i32)), 1);
        assert_eq!(w, r);
    }

    // DumpDDcal.
    let (res, w) = captured(&mgr, || mgr.dump_ddcal(&roots, ins, outs));
    res.unwrap();
    let mut r = Vec::new();
    assert_eq!(c(&mgr, |dd| dd.dump_ddcal(2, &rn, ins, outs, &mut r)), 1);
    assert_eq!(w.as_bytes(), &r[..]);
    let mut w = Vec::new();
    mgr.dump_ddcal_to(&roots, None, None, &mut w).unwrap();
    let mut r = Vec::new();
    assert_eq!(c(&mgr, |dd| dd.dump_ddcal(2, &rn, None, None, &mut r)), 1);
    assert_eq!(w, r);

    // DumpFactoredForm.
    let (res, w) = captured(&mgr, || mgr.dump_factored_form(&roots, ins, outs));
    res.unwrap();
    let mut r = Vec::new();
    assert_eq!(c(&mgr, |dd| dd.dump_factored_form(2, &rn, ins, outs, &mut r)), 1);
    assert_eq!(w.as_bytes(), &r[..]);
    let mut w = Vec::new();
    mgr.dump_factored_form_to(&roots, None, None, &mut w).unwrap();
    let mut r = Vec::new();
    assert_eq!(c(&mgr, |dd| dd.dump_factored_form(2, &rn, None, None, &mut r)), 1);
    assert_eq!(w, r);

    drop((v, f, g, roots, adds, zs));
    assert_clean(&mgr);
}

// ----------------------------------------------------------------------
// dddmp_io.rs
// ----------------------------------------------------------------------

#[test]
fn dddmp_add_files_and_errors() {
    let dir = scratch_dir();
    let mgr = Cudd::new();
    let x: Vec<Add> = (0..3).map(|i| mgr.add_var(i).unwrap()).collect();
    let f = &(&x[0] * &mgr.constant(2.0).unwrap()) + &(&x[1] * &x[2]);
    let g = &x[2] + &mgr.constant(-3.0).unwrap();
    let roots = vec![f.clone(), g.clone()];
    let opts = StoreOptions::default();

    // Add::store and Cudd::add_array_store write what the _to forms write.
    let p1 = dir.join("add_single.add");
    f.store(&p1, &opts).unwrap();
    let mut buf = Vec::new();
    f.store_to(&mut buf, &opts).unwrap();
    assert_eq!(std::fs::read(&p1).unwrap(), buf);
    let p2 = dir.join("add_array.add");
    mgr.add_array_store(&roots, &p2, &opts).unwrap();
    let mut abuf = Vec::new();
    mgr.add_array_store_to(&roots, &mut abuf, &opts).unwrap();
    assert_eq!(std::fs::read(&p2).unwrap(), abuf);

    // Cudd::add_load and add_array_load read what the _from forms read: the
    // same nodes in the same manager.
    let l1 = mgr.add_load(&p1, &LoadOptions::default()).unwrap();
    assert!(l1 == f);
    assert!(mgr.add_load_from(&mut &buf[..], &LoadOptions::default()).unwrap() == l1);
    let l2 = mgr.add_array_load(&p2, &LoadOptions::default()).unwrap();
    assert_eq!(l2, roots);
    assert_eq!(mgr.add_array_load_from(&mut &abuf[..], &LoadOptions::default()).unwrap(), l2);
    // The first root of an array file.
    assert!(mgr.add_load(&p2, &LoadOptions::default()).unwrap() == f);

    // DddmpError: Display, source, From<CuddError>.
    let e = DddmpError::from(CuddError::MemoryOut);
    assert!(matches!(e, DddmpError::Cudd(CuddError::MemoryOut)));
    assert_eq!(e.to_string(), "dddmp: Out of memory.");
    assert_eq!(std::error::Error::source(&e).unwrap().to_string(), "Out of memory.");
    let missing = dir.join("does_not_exist.add");
    let e = mgr.add_load(&missing, &LoadOptions::default()).unwrap_err();
    assert!(matches!(e, DddmpError::Io(_)));
    assert!(e.to_string().starts_with("dddmp: "));
    assert!(std::error::Error::source(&e).is_some());
    let bad = StoreOptions { mode: cudd::obj::DddmpMode::Binary, ..Default::default() };
    let e = f.store(dir.join("binary_add_rejected.add"), &bad).unwrap_err();
    assert!(matches!(e, DddmpError::InvalidOptions(_)));
    assert!(e.to_string().starts_with("dddmp: invalid options: "));
    assert!(std::error::Error::source(&e).is_none());
    let e = DddmpError::Failed("op".into());
    assert_eq!(e.to_string(), "dddmp: op failed");
    assert!(std::error::Error::source(&e).is_none());

    // A file whose header is fine but whose nodes are cut off: the loader
    // fails. With no manager error this is `Failed`, also when an earlier
    // operation left an error code (a manager error during a load: obj_ergo2.rs).
    let text = String::from_utf8(buf.clone()).unwrap();
    let cut = text.find(".nodes").unwrap() + ".nodes\n".len();
    let truncated = text[..cut].to_string() + ".end\n";
    let e = mgr.add_load_from(&mut truncated.as_bytes(), &LoadOptions::default()).unwrap_err();
    assert!(matches!(e, DddmpError::Failed(ref s) if s == "Dddmp_cuddAddArrayLoad"), "{:?}", e);
    assert_eq!(e.to_string(), "dddmp: Dddmp_cuddAddArrayLoad failed");
    let v0 = mgr.bdd_var(0).unwrap();
    let _ = v0.cofactor(&(&v0 | &mgr.bdd_var(1).unwrap())); // leaves CUDD_INVALID_ARG
    assert_eq!(mgr.read_error_code(), CuddErrorType::InvalidArg);
    let e = mgr.add_load_from(&mut truncated.as_bytes(), &LoadOptions::default()).unwrap_err();
    assert!(matches!(e, DddmpError::Failed(ref s) if s == "Dddmp_cuddAddArrayLoad"), "{:?}", e);

    drop((x, f, g, roots, l1, l2, v0));
    assert_clean(&mgr);
}

/// `Zdd` handles in `Cudd::sharing_size` and the generic dump use the ZDD
/// node of the same manager; `Zdd::count_minterm` with a path count below
/// the support is what `Cudd_zddCountMinterm` returns.
#[test]
fn zdd_handles_in_generic_manager_methods() {
    let mgr = Cudd::with_vars(0, 4);
    let a = mgr.zdd_var(0).unwrap().union(&mgr.zdd_var(2).unwrap()).unwrap();
    let b = mgr.zdd_one(1).unwrap();
    let zs = vec![a.clone(), b.clone()];
    let zn = nodes(&zs);
    assert_eq!(mgr.sharing_size(&zs).unwrap(), u(c(&mgr, |dd| dd.sharing_size(&zn))));
    for path in [2, 4] {
        assert_eq!(a.count_minterm(path).unwrap(), c(&mgr, |dd| dd.zdd_count_minterm(a.node(), path as i32)));
    }
    let set: HashSet<Zdd> = zs.iter().cloned().chain(std::iter::once(a.clone())).collect();
    assert_eq!(set.len(), 2);
    assert_eq!(format!("{:?}", a), format!("Zdd({:?})", a.node()));
    drop((a, b, zs, set));
    assert_clean(&mgr);
}
