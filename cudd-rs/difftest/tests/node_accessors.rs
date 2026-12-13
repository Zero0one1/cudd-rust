//! Node accessors (`Cudd_bddIsVar`, `Cudd_IsConstant`, `Cudd_IsNonConstant`,
//! `Cudd_NodeReadIndex`, `Cudd_T`, `Cudd_E`, `Cudd_V`) on regular and
//! complemented handles, compared with C.
//!
//! For a complemented handle C's `Cudd_bddIsVar` reads through a misaligned
//! pointer (it lacks `Cudd_Regular`; undefined behaviour) and returns 0 in
//! practice; Rust returns 0 explicitly. The other accessors use
//! `Cudd_Regular` in C.

use cudd::{DdManager, DdNode};
use difftest::ffi;

/// One row per handle: bddIsVar, IsConstant, IsNonConstant, NodeReadIndex,
/// then (for internal nodes) index/constness/complement of T and E, or (for
/// constants) the value.
fn c_rows() -> Vec<String> {
    // SAFETY: plain C calls; all handles come from this manager, which is
    // freed at the end (unreferenced nodes are fine: no GC runs).
    unsafe {
        let dd = ffi::Cudd_Init(6, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0);
        let not = |n: *mut ffi::DdNode| (n as usize ^ 1) as *mut ffi::DdNode;
        let x0 = ffi::Cudd_bddIthVar(dd, 0);
        let x3 = ffi::Cudd_bddIthVar(dd, 3);
        let nv = ffi::Cudd_bddNewVarAtLevel(dd, 0);
        let f = ffi::Cudd_bddAnd(dd, x0, not(x3));
        ffi::Cudd_Ref(f);
        let a = ffi::Cudd_addIthVar(dd, 2);
        ffi::Cudd_Ref(a);
        let one = ffi::Cudd_ReadOne(dd);
        let zero = ffi::Cudd_ReadZero(dd);
        let handles = [x0, x3, nv, f, a, one, zero];
        let mut rows = Vec::new();
        for h in handles {
            for n in [h, not(h)] {
                let mut row = format!(
                    "isvar {} const {} nonconst {} index {}",
                    ffi::Cudd_bddIsVar(dd, n),
                    ffi::Cudd_IsConstant(n),
                    ffi::Cudd_IsNonConstant(n),
                    ffi::Cudd_NodeReadIndex(n)
                );
                if ffi::Cudd_IsConstant(n) != 0 {
                    row += &format!(" value {}", ffi::Cudd_V(n));
                } else {
                    for c in [ffi::Cudd_T(n), ffi::Cudd_E(n)] {
                        row += &format!(
                            " child {}/{}/{}",
                            ffi::Cudd_NodeReadIndex(c),
                            ffi::Cudd_IsConstant(c),
                            c as usize & 1
                        );
                    }
                }
                rows.push(row);
            }
        }
        ffi::Cudd_RecursiveDeref(dd, f);
        ffi::Cudd_RecursiveDeref(dd, a);
        ffi::Cudd_Quit(dd);
        rows
    }
}

fn r_rows() -> Vec<String> {
    let mut dd = DdManager::init(6, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let x0 = dd.bdd_ith_var(0).unwrap();
    let x3 = dd.bdd_ith_var(3).unwrap();
    let nv = dd.bdd_new_var_at_level(0).unwrap();
    let f = dd.bdd_and(x0, x3.not()).unwrap();
    dd.ref_(f);
    let a = dd.add_ith_var(2).unwrap();
    dd.ref_(a);
    let one = dd.read_one();
    let zero = dd.read_zero();
    let handles: [DdNode; 7] = [x0, x3, nv, f, a, one, zero];
    let mut rows = Vec::new();
    for h in handles {
        for n in [h, h.not()] {
            let mut row = format!(
                "isvar {} const {} nonconst {} index {}",
                dd.bdd_is_var(n),
                dd.is_constant(n),
                dd.is_non_constant(n),
                dd.node_read_index(n)
            );
            if dd.is_constant(n) != 0 {
                row += &format!(" value {}", dd.v(n));
            } else {
                for c in [dd.t(n), dd.e(n)] {
                    row += &format!(
                        " child {}/{}/{}",
                        dd.node_read_index(c),
                        dd.is_constant(c),
                        c.is_complement() as u8
                    );
                }
            }
            rows.push(row);
        }
    }
    dd.recursive_deref(f);
    dd.recursive_deref(a);
    rows
}

#[test]
fn accessors_on_regular_and_complemented_handles_match_c() {
    let c = c_rows();
    let r = r_rows();
    assert_eq!(r, c);
    // x0, x3 and the new variable are variables; their complements are not.
    assert!(c[0].starts_with("isvar 1") && c[1].starts_with("isvar 0"));
    assert!(c[2].starts_with("isvar 1") && c[3].starts_with("isvar 0"));
    assert!(c[4].starts_with("isvar 1") && c[5].starts_with("isvar 0"));
}
