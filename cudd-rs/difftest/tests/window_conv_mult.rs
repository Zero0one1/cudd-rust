//! Regression test (PERF2): `Cudd_ReduceHeap` with the convergent window
//! methods on the outputs of a multiplier in a bad order, C vs Rust: same
//! order, keys, unique-table slots and minDead.
//!
//! C runs an extra `ddWindow3`/`ddWindow4` pass after
//! `ddWindowConv3`/`ddWindowConv4` only under `DD_DEBUG` (not defined in the
//! reference build). The port used to run it unconditionally; the order and
//! sizes were the same, but the extra swaps grew the subtables (C 9472
//! slots, Rust 10240 on the 11-bit multiplier). The random sweeps of
//! `reorder_g2` are too small to show it.

use difftest::ffi;
use std::os::raw::c_int;

extern "C" {
    fn Cudd_ReduceHeap(table: *mut ffi::DdManager, heuristic: c_int, minsize: c_int) -> c_int;
}

/// The n low output bits of an n x n multiplier with all a's before all
/// b's, through `and`/`or`/`xor` callbacks; the outputs are referenced.
fn mult<N: Copy>(
    n: usize,
    var: &mut dyn FnMut(usize) -> N,
    zero: N,
    op: &mut dyn FnMut(u8, N, N) -> N,
    deref: &mut dyn FnMut(N),
    refn: &mut dyn FnMut(N),
) -> Vec<N> {
    let a: Vec<N> = (0..n).map(|i| var(i)).collect();
    let b: Vec<N> = (0..n).map(|i| var(n + i)).collect();
    let mut acc: Vec<N> = (0..n)
        .map(|_| {
            refn(zero);
            zero
        })
        .collect();
    for i in 0..n {
        let row: Vec<N> = (0..n)
            .map(|p| {
                if p >= i {
                    op(b'&', a[p - i], b[i])
                } else {
                    refn(zero);
                    zero
                }
            })
            .collect();
        /* acc + row (mod 2^n), ripple carry */
        refn(zero);
        let mut carry = zero;
        let mut sum = Vec::with_capacity(n);
        for k in 0..n {
            let axb = op(b'^', acc[k], row[k]);
            sum.push(op(b'^', axb, carry));
            if k + 1 < n {
                let ab = op(b'&', acc[k], row[k]);
                let cx = op(b'&', carry, axb);
                let nc = op(b'|', ab, cx);
                deref(ab);
                deref(cx);
                deref(carry);
                carry = nc;
            }
            deref(axb);
        }
        deref(carry);
        for f in acc.into_iter().chain(row) {
            deref(f);
        }
        acc = sum;
    }
    acc
}

fn run_c(n: usize, method: c_int) -> String {
    unsafe {
        let dd = ffi::Cudd_Init((2 * n) as u32, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 1 << 30);
        let zero = ffi::Cudd_ReadLogicZero(dd);
        let outs = mult(
            n,
            &mut |i| ffi::Cudd_bddIthVar(dd, i as c_int),
            zero,
            &mut |o, f, g| {
                let r = match o {
                    b'&' => ffi::Cudd_bddAnd(dd, f, g),
                    b'|' => ffi::Cudd_bddOr(dd, f, g),
                    _ => ffi::Cudd_bddXor(dd, f, g),
                };
                ffi::Cudd_Ref(r);
                r
            },
            &mut |f| ffi::Cudd_RecursiveDeref(dd, f),
            &mut |f| ffi::Cudd_Ref(f),
        );
        let ok = Cudd_ReduceHeap(dd, method, 0);
        let perm: Vec<String> = (0..2 * n).map(|i| ffi::Cudd_ReadPerm(dd, i as c_int).to_string()).collect();
        let s = format!(
            "ok={} keys={} dead={} slots={} minDead={} perm={}",
            ok,
            ffi::Cudd_ReadKeys(dd),
            ffi::Cudd_ReadDead(dd),
            ffi::Cudd_ReadSlots(dd),
            ffi::Cudd_ReadMinDead(dd),
            perm.join(",")
        );
        for f in outs {
            ffi::Cudd_RecursiveDeref(dd, f);
        }
        ffi::Cudd_Quit(dd);
        s
    }
}

fn run_rust(n: usize, method: c_int) -> String {
    let dd = std::cell::RefCell::new(cudd::DdManager::init((2 * n) as u32, 0, 256, 262144, 1 << 30).unwrap());
    let zero = dd.borrow().read_logic_zero();
    let outs = mult(
        n,
        &mut |i| dd.borrow_mut().bdd_ith_var(i as i32).unwrap(),
        zero,
        &mut |o, f, g| {
            let mut d = dd.borrow_mut();
            let r = match o {
                b'&' => d.bdd_and(f, g),
                b'|' => d.bdd_or(f, g),
                _ => d.bdd_xor(f, g),
            }
            .unwrap();
            d.ref_(r);
            r
        },
        &mut |f| dd.borrow_mut().recursive_deref(f),
        &mut |f| dd.borrow_mut().ref_(f),
    );
    let mut d = dd.borrow_mut();
    let ok = d.reduce_heap(cudd::CuddReorderingType::from_i32(method).unwrap(), 0);
    let perm: Vec<String> = (0..2 * n).map(|i| d.read_perm(i as i32).to_string()).collect();
    let s = format!(
        "ok={} keys={} dead={} slots={} minDead={} perm={}",
        ok,
        d.read_keys(),
        d.read_dead(),
        d.read_slots(),
        d.read_min_dead(),
        perm.join(",")
    );
    for f in outs {
        d.recursive_deref(f);
    }
    s
}

#[test]
fn window_conv_on_multiplier() {
    /* CUDD_REORDER_WINDOW2_CONV .. WINDOW4_CONV, and the plain windows. */
    for method in [8, 9, 10, 11, 12, 13] {
        for n in [9, 10, 11] {
            let c = run_c(n, method);
            let r = run_rust(n, method);
            assert_eq!(c, r, "method {} n {}", method, n);
        }
    }
}
