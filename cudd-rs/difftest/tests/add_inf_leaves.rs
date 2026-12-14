//! V-gaps: ADD arithmetic with infinite leaves, pinned against the C library.
//!
//! * `Cudd_addTimes` checks `F == DD_ZERO || G == DD_ZERO` before any
//!   arithmetic, so a product with the constant 0 is 0 even where the other
//!   operand is +-infinity (IEEE: 0 * inf = NaN). The mutation study's M251
//!   (`||` -> `&&`) turns those leaves into NaN.
//! * `Cudd_addPlus(+inf, -inf)` does produce a NaN leaf. `cuddUniqueConst`
//!   compares values with `==` and `ddEqualVal`, both false for NaN, so every
//!   NaN result is a new constant node: NaN leaves are not canonical, in C
//!   and in the port alike.

use cudd::{DdAop, DdManager, DdNode};
use difftest::ffi::{self, DdManager as CMgr, DdNode as CNode};
use std::os::raw::{c_double, c_int};

type CAop = unsafe extern "C" fn(*mut CMgr, *mut *mut CNode, *mut *mut CNode) -> *mut CNode;

extern "C" {
    fn Cudd_addApply(dd: *mut CMgr, op: CAop, f: *mut CNode, g: *mut CNode) -> *mut CNode;
    fn Cudd_addTimes(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addPlus(dd: *mut CMgr, f: *mut *mut CNode, g: *mut *mut CNode) -> *mut CNode;
    fn Cudd_addIte(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, h: *mut CNode) -> *mut CNode;
    fn Cudd_addConst(dd: *mut CMgr, c: c_double) -> *mut CNode;
    fn Cudd_addIthVar(dd: *mut CMgr, i: c_int) -> *mut CNode;
    fn Cudd_ReadPlusInfinity(dd: *mut CMgr) -> *mut CNode;
    fn Cudd_ReadMinusInfinity(dd: *mut CMgr) -> *mut CNode;
    fn Cudd_CheckZeroRef(dd: *mut CMgr) -> c_int;
}

/// The leaf values of `f` over the 2^n assignments (C side).
unsafe fn c_leaves(dd: *mut CMgr, f: *mut CNode, n: usize) -> Vec<f64> {
    let mut inputs = vec![0 as c_int; n];
    (0..1usize << n)
        .map(|m| {
            for (i, x) in inputs.iter_mut().enumerate() {
                *x = ((m >> i) & 1) as c_int;
            }
            ffi::Cudd_V(ffi::Cudd_Eval(dd, f, inputs.as_mut_ptr()))
        })
        .collect()
}

fn r_leaves(dd: &DdManager, f: DdNode, n: usize) -> Vec<f64> {
    let mut inputs = vec![0i32; n];
    (0..1usize << n)
        .map(|m| {
            for (i, x) in inputs.iter_mut().enumerate() {
                *x = ((m >> i) & 1) as i32;
            }
            dd.v(dd.eval(f, &inputs))
        })
        .collect()
}

/// Bitwise equality (NaN == NaN, 0.0 != -0.0).
fn same(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
}

#[test]
fn add_times_with_infinite_leaves_matches_c() {
    const N: usize = 3;
    // f = x0 ? +inf : (x1 ? -inf : 2);  z = x2 ? 0 : 1.
    let fv = |m: usize| -> f64 {
        if m & 1 == 1 {
            f64::INFINITY
        } else if m & 2 == 2 {
            f64::NEG_INFINITY
        } else {
            2.0
        }
    };
    let want_zf: Vec<f64> = (0..1usize << N).map(|m| if m & 4 == 4 { 0.0 } else { fv(m) }).collect();

    // SAFETY: plain C calls on a manager created here and freed at the end;
    // every node used is referenced.
    unsafe {
        let dd = ffi::Cudd_Init(N as u32, 0, 16, 256, 0);
        let x: Vec<*mut CNode> = (0..N)
            .map(|i| {
                let v = Cudd_addIthVar(dd, i as c_int);
                ffi::Cudd_Ref(v);
                v
            })
            .collect();
        let (pinf, minf, zero, one) =
            (Cudd_ReadPlusInfinity(dd), Cudd_ReadMinusInfinity(dd), ffi::Cudd_ReadZero(dd), ffi::Cudd_ReadOne(dd));
        let two = Cudd_addConst(dd, 2.0);
        ffi::Cudd_Ref(two);
        let g1 = Cudd_addIte(dd, x[1], minf, two);
        ffi::Cudd_Ref(g1);
        let f = Cudd_addIte(dd, x[0], pinf, g1);
        ffi::Cudd_Ref(f);
        let z = Cudd_addIte(dd, x[2], zero, one);
        ffi::Cudd_Ref(z);
        // Times with the constant 0: the constant 0 itself.
        assert_eq!(Cudd_addApply(dd, Cudd_addTimes, zero, f), zero);
        assert_eq!(Cudd_addApply(dd, Cudd_addTimes, f, zero), zero);
        // Times with an ADD that is 0 on half of the assignments.
        for (a, b) in [(z, f), (f, z)] {
            let r = Cudd_addApply(dd, Cudd_addTimes, a, b);
            ffi::Cudd_Ref(r);
            let c = c_leaves(dd, r, N);
            assert!(same(&c, &want_zf), "C: Times(z, f) = {:?}, pinned {:?}", c, want_zf);
            ffi::Cudd_RecursiveDeref(dd, r);
        }
        // +inf + -inf = NaN; two NaN results are two different constants.
        let n1 = Cudd_addApply(dd, Cudd_addPlus, pinf, minf);
        ffi::Cudd_Ref(n1);
        let n2 = Cudd_addApply(dd, Cudd_addPlus, pinf, minf);
        ffi::Cudd_Ref(n2);
        assert!(ffi::Cudd_V(n1).is_nan() && ffi::Cudd_V(n2).is_nan());
        assert_ne!(n1, n2, "C: NaN constants are not shared");
        for n in [n1, n2, z, f, g1, two, x[0], x[1], x[2]] {
            ffi::Cudd_RecursiveDeref(dd, n);
        }
        assert_eq!(Cudd_CheckZeroRef(dd), 0);
        ffi::Cudd_Quit(dd);
    }

    // The port: same values, same NaN behaviour.
    let mut dd = DdManager::init(N as u32, 0, 16, 256, 0).unwrap();
    let x: Vec<DdNode> = (0..N)
        .map(|i| {
            let v = dd.add_ith_var(i as i32).unwrap();
            dd.ref_(v);
            v
        })
        .collect();
    let (pinf, minf, zero, one) = (dd.read_plus_infinity(), dd.read_minus_infinity(), dd.read_zero(), dd.read_one());
    let two = dd.add_const(2.0).unwrap();
    dd.ref_(two);
    let g1 = dd.add_ite(x[1], minf, two).unwrap();
    dd.ref_(g1);
    let f = dd.add_ite(x[0], pinf, g1).unwrap();
    dd.ref_(f);
    let z = dd.add_ite(x[2], zero, one).unwrap();
    dd.ref_(z);
    assert_eq!(dd.add_apply(DdAop::Times, zero, f), Some(zero));
    assert_eq!(dd.add_apply(DdAop::Times, f, zero), Some(zero));
    for (a, b) in [(z, f), (f, z)] {
        let r = dd.add_apply(DdAop::Times, a, b).unwrap();
        dd.ref_(r);
        let l = r_leaves(&dd, r, N);
        assert!(same(&l, &want_zf), "Rust: Times(z, f) = {:?}, pinned {:?}", l, want_zf);
        dd.recursive_deref(r);
    }
    let n1 = dd.add_apply(DdAop::Plus, pinf, minf).unwrap();
    dd.ref_(n1);
    let n2 = dd.add_apply(DdAop::Plus, pinf, minf).unwrap();
    dd.ref_(n2);
    assert!(dd.v(n1).is_nan() && dd.v(n2).is_nan());
    assert_ne!(n1, n2, "Rust: NaN constants are not shared (as in C)");
    for n in [n1, n2, z, f, g1, two, x[0], x[1], x[2]] {
        dd.recursive_deref(n);
    }
    assert_eq!(dd.check_zero_ref(), 0);
}
