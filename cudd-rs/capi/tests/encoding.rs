//! Invariants of the `DdNode *` encoding that the cudd.h macros rely on,
//! checked on real handles of a manager (so a change of the handle layout
//! that breaks them fails here), and a round trip through the exported
//! functions.

use cudd::DdManager;
use cudd_capi::ffi::{node_in, node_out, node_slot, DdNodeC};
use cudd_capi::generated::*;
use cudd_capi::manual::{Cudd_Init, Cudd_Quit};

/// The cudd.h macros, on pointer values.
fn not(p: *mut DdNodeC) -> *mut DdNodeC {
    (p as usize ^ 1) as *mut DdNodeC
}
fn regular(p: *mut DdNodeC) -> *mut DdNodeC {
    (p as usize & !1) as *mut DdNodeC
}
fn complement(p: *mut DdNodeC) -> *mut DdNodeC {
    (p as usize | 1) as *mut DdNodeC
}
fn is_complement(p: *mut DdNodeC) -> bool {
    p as usize & 1 != 0
}

#[test]
fn macros_commute_with_encoding() {
    let mut dd = DdManager::init(0, 0, 256, 4096, 0).unwrap();
    let mut handles = vec![dd.read_one(), dd.read_logic_zero(), dd.read_zero()];
    for _ in 0..20 {
        let v = dd.bdd_new_var().unwrap();
        handles.push(v);
        handles.push(v.not());
    }
    let a = dd.bdd_and(handles[3], handles[6]).unwrap();
    handles.push(a);
    handles.push(a.not());
    for slot in [1u32, 7, 4095] {
        for &h in &handles {
            let p = node_out(slot, h);
            assert!(!p.is_null());
            assert_eq!(node_in(p), h);
            assert_eq!(node_slot(p), slot);
            assert_eq!(node_in(not(p)), h.not());
            assert_eq!(node_in(regular(p)), h.regular());
            assert_eq!(node_in(complement(p)), h.complement());
            assert_eq!(is_complement(p), h.is_complement());
            assert_eq!(node_slot(not(p)), slot);
            // Pointer order is handle order within a manager.
            for &g in &handles {
                assert_eq!((p as usize) < (node_out(slot, g) as usize), h < g);
            }
        }
    }
    assert!(node_out(1, cudd::DdNode::default()).is_null());
}

#[test]
fn exported_round_trip() {
    unsafe {
        let dd = Cudd_Init(4, 0, 256, 4096, 0);
        assert!(!dd.is_null());
        let x0 = Cudd_bddIthVar(dd, 0);
        let x1 = Cudd_bddIthVar(dd, 1);
        let f = Cudd_bddAnd(dd, x0, not(x1));
        Cudd_Ref(f);
        assert_eq!(Cudd_DagSize(f), 3);
        assert_eq!(Cudd_CountMinterm(dd, f, 4), 4.0);
        // Cudd_T/Cudd_E ignore the complement bit, as in C.
        assert_eq!(Cudd_T(f), Cudd_T(regular(f)));
        assert_eq!(Cudd_E(not(f)), Cudd_E(f));
        let g = Cudd_bddOr(dd, not(x0), x1);
        assert_eq!(g, not(f));
        // A second manager gets another slot; its nodes find it.
        let d2 = Cudd_Init(2, 0, 256, 4096, 0);
        let y = Cudd_bddIthVar(d2, 1);
        assert_ne!(node_slot(y), node_slot(f));
        assert_eq!(Cudd_NodeReadIndex(y), 1);
        Cudd_RecursiveDeref(dd, f);
        assert_eq!(Cudd_CheckZeroRef(dd), 0);
        Cudd_Quit(d2);
        Cudd_Quit(dd);
    }
}
