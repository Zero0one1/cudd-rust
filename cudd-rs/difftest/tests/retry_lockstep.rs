//! `Cudd_addOuterSum` with a reordering inside the call, in lockstep with C.
//!
//! The recursion calls the public `Cudd_addApply` when its two vectors are constant. A reordering
//! inside that call is not reported to the recursion, which goes on with the old levels: the result
//! can be wrong and the nodes out of order (CD-165). The port keeps this behaviour. In such a case C
//! may crash or return other wrong values, depending on node addresses, so C runs only where the
//! port's result is right. There both sides must agree, also on the variable order.

use cudd::{CuddReorderingType, DdManager, DdNode};
use difftest::ffi::{self, DdManager as CMgr, DdNode as CNode};
use std::os::raw::{c_double, c_int, c_uint};

extern "C" {
    fn Cudd_addConst(dd: *mut CMgr, c: c_double) -> *mut CNode;
    fn Cudd_addIte(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, h: *mut CNode) -> *mut CNode;
    fn Cudd_ReduceHeap(dd: *mut CMgr, method: c_int, minsize: c_int) -> c_int;
    fn Cudd_AutodynEnable(dd: *mut CMgr, method: c_int);
    fn Cudd_SetNextReordering(dd: *mut CMgr, next: c_uint);
    fn Cudd_addOuterSum(dd: *mut CMgr, m: *mut CNode, r: *mut CNode, c: *mut CNode) -> *mut CNode;
}

const N: usize = 6;
/// `CUDD_REORDER_SIFT`.
const SIFT_C: c_int = 4;

/// Values of the three arguments on all assignments.
fn tables(seed: u64) -> [Vec<f64>; 3] {
    let mut s = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let mut rnd = |n: u64| {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s % n) as f64
    };
    let mut t = |n, step: f64| (0..1 << N).map(|_| rnd(n) * step).collect::<Vec<f64>>();
    [t(12, 0.375), t(12, 0.375), t(2, 1.0)]
}

/// Values of the result, the variable order after the call and the number of reorderings in it.
type Outcome = (Vec<f64>, Vec<i32>, u32);

fn inputs(m: usize) -> Vec<c_int> {
    (0..N).map(|i| ((m >> i) & 1) as c_int).collect()
}

fn run_c(t: &[Vec<f64>; 3], k: u32) -> Outcome {
    /// # Safety
    /// `dd` must be a live manager with N variables. Every intermediate node is referenced.
    unsafe fn build(dd: *mut CMgr, t: &[f64], v: usize) -> *mut CNode {
        if t.len() == 1 {
            let r = Cudd_addConst(dd, t[0]);
            ffi::Cudd_Ref(r);
            return r;
        }
        let lo: Vec<f64> = t.iter().step_by(2).copied().collect();
        let hi: Vec<f64> = t.iter().skip(1).step_by(2).copied().collect();
        let (e, h) = (build(dd, &lo, v + 1), build(dd, &hi, v + 1));
        let x = ffi::Cudd_addIthVar(dd, v as c_int);
        ffi::Cudd_Ref(x);
        let r = Cudd_addIte(dd, x, h, e);
        ffi::Cudd_Ref(r);
        for n in [h, e, x] {
            ffi::Cudd_RecursiveDeref(dd, n);
        }
        r
    }
    // SAFETY: plain C calls on a manager created and freed here.
    unsafe {
        let dd = ffi::Cudd_Init(N as u32, 0, 256, 262144, 0);
        let a: Vec<_> = t.iter().map(|t| build(dd, t, 0)).collect();
        Cudd_ReduceHeap(dd, SIFT_C, 0);
        Cudd_AutodynEnable(dd, SIFT_C);
        Cudd_SetNextReordering(dd, ffi::Cudd_ReadKeys(dd) - ffi::Cudd_ReadDead(dd) + k);
        let before = ffi::Cudd_ReadReorderings(dd);
        let r = Cudd_addOuterSum(dd, a[0], a[1], a[2]);
        ffi::Cudd_Ref(r);
        let n = ffi::Cudd_ReadReorderings(dd) - before;
        let values = (0..1 << N)
            .map(|m| ffi::Cudd_V(ffi::Cudd_Eval(dd, r, inputs(m).as_mut_ptr())))
            .collect();
        let order = (0..N).map(|i| ffi::Cudd_ReadInvPerm(dd, i as c_int)).collect();
        ffi::Cudd_Quit(dd);
        (values, order, n as u32)
    }
}

fn run_rust(t: &[Vec<f64>; 3], k: u32) -> Outcome {
    fn build(dd: &mut DdManager, t: &[f64], v: usize) -> DdNode {
        if t.len() == 1 {
            let r = dd.add_const(t[0]).unwrap();
            dd.ref_(r);
            return r;
        }
        let lo: Vec<f64> = t.iter().step_by(2).copied().collect();
        let hi: Vec<f64> = t.iter().skip(1).step_by(2).copied().collect();
        let (e, h) = (build(dd, &lo, v + 1), build(dd, &hi, v + 1));
        let x = dd.add_ith_var(v as i32).unwrap();
        dd.ref_(x);
        let r = dd.add_ite(x, h, e).unwrap();
        dd.ref_(r);
        for n in [h, e, x] {
            dd.recursive_deref(n);
        }
        r
    }
    let mut dd = DdManager::init(N as u32, 0, 256, 262144, 0).unwrap();
    let a: Vec<DdNode> = t.iter().map(|t| build(&mut dd, t, 0)).collect();
    dd.reduce_heap(CuddReorderingType::Sift, 0);
    dd.autodyn_enable(CuddReorderingType::Sift);
    dd.set_next_reordering(dd.read_keys() - dd.read_dead() + k);
    let before = dd.read_reorderings();
    let r = dd.add_outer_sum(a[0], a[1], a[2]).unwrap();
    dd.ref_(r);
    let n = dd.read_reorderings() - before;
    let values = (0..1 << N)
        .map(|m| {
            let e = dd.eval(r, &inputs(m));
            dd.v(e)
        })
        .collect();
    let order = (0..N as i32).map(|i| dd.read_inv_perm(i)).collect();
    (values, order, n)
}

#[test]
fn outer_sum_with_a_reordering_inside_matches_c() {
    let (mut runs, mut wrong) = (0, 0);
    for seed in 1..=20 {
        let t = tables(seed);
        let want: Vec<f64> = (0..1 << N).map(|m| f64::min(t[0][m], t[1][m] + t[2][m])).collect();
        for k in 0..400 {
            let r = run_rust(&t, k);
            if r.0 != want {
                assert!(r.2 > 0, "seed {seed}: wrong without reordering");
                wrong += 1;
                continue;
            }
            assert_eq!(run_c(&t, k), r, "seed {seed}, trigger {k}: C vs Rust");
            if r.2 == 0 {
                break;
            }
            runs += 1;
        }
    }
    println!("{runs} calls with a reordering inside match C; {wrong} more are wrong in the port (CD-165)");
    assert!(runs > 500 && wrong > 0, "{runs} {wrong}");
}
