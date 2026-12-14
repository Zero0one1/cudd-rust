//! Pinning tests for round-2 C defects (C_DEFECTS_R2.md) in the group trees and reordering:
//! each test fixes what the port does on the input of the C reproducer
//! (`c_defects/repro/cdNNN_*.c`), so a later change of the port's choice is noticed.

use cudd::mtr::{MtrArena, MTR_DEFAULT, MTR_FIXED};
use cudd::{CuddReorderingType as R, DdManager};

/// CD-129: `Mtr_MakeGroup` for a group that already exists nests a duplicate inside it
/// (the doc says it returns the existing group). Kept faithful: the port builds the same
/// tree as C, `(0(2(2,4)4)7)`.
#[test]
fn cd129_make_group_twice_nests_a_duplicate() {
    let mut mtr = MtrArena::new();
    let t = mtr.init_group_tree(0, 8);
    let g1 = mtr.make_group(t, 2, 3, MTR_DEFAULT).unwrap();
    let g2 = mtr.make_group(t, 2, 3, MTR_DEFAULT).unwrap();
    assert_ne!(g1, g2, "C returns a new node, not the existing group");
    assert_eq!(mtr[g2].parent, Some(g1));
    assert_eq!((mtr[g2].low, mtr[g2].size), (mtr[g1].low, mtr[g1].size));
    assert_eq!(mtr[g1].child, Some(g2));
}

/// CD-130 (and the CD-131 symptom): after ZDD sifting with BDD realignment, `bddFixTree` sets
/// a group's low to `perm[index]` of its creation index. Kept faithful: same stale tree as C
/// (BDD order 1 0 2 3 4 5; group {x0,x1,x2} low 1 although its top level is 0; root levels 1..6
/// on a 6-variable manager).
#[test]
fn cd130_bdd_fix_tree_leaves_a_stale_low() {
    let mut dd = DdManager::init(6, 0, 256, 4096, 0).unwrap();
    assert_eq!(dd.zdd_vars_from_bdd_vars(2), 1);
    dd.make_tree_node(0, 6, MTR_DEFAULT).unwrap();
    dd.make_tree_node(0, 3, MTR_DEFAULT).unwrap();
    dd.make_tree_node(3, 2, MTR_FIXED).unwrap();
    assert_eq!(dd.zdd_shuffle_heap(&[2, 3, 0, 1, 4, 5, 6, 7, 8, 9, 10, 11]), 1);
    let z = dd.zdd_ith_var(0).unwrap();
    dd.ref_(z);
    dd.bdd_realign_enable();
    assert_eq!(dd.zdd_reduce_heap(R::Sift, 0), 1);
    let perm: Vec<i32> = (0..6).map(|i| dd.read_perm(i)).collect();
    assert_eq!(perm, vec![1, 0, 2, 3, 4, 5]);
    let root = dd.read_tree().unwrap();
    let a = dd.mtr();
    assert_eq!((a[root].low, a[root].size), (1, 6), "root extends past the last level, as in C");
    let mut stack = vec![Some(root)];
    let mut group3 = None;
    while let Some(x) = stack.pop() {
        let Some(n) = x else { continue };
        if a[n].size == 3 {
            group3 = Some((a[n].low, a[n].index));
        }
        stack.push(a[n].child);
        stack.push(a[n].younger);
    }
    assert_eq!(group3, Some((1, 0)), "group {{x0,x1,x2}}: low = perm[0] = 1, not its top level 0");
}

/// CD-134: `Cudd_SetTree(dd, Cudd_ReadTree(dd))` frees the tree it then keeps (C: heap use after
/// free in fixVarTree). Defined behaviour in the port: the freed arena slot is detected and the
/// call panics.
#[test]
#[should_panic(expected = "use of a freed MtrNode")]
fn cd134_set_tree_with_its_own_tree_panics() {
    let mut dd = DdManager::init(4, 0, 256, 4096, 0).unwrap();
    dd.make_tree_node(0, 2, MTR_DEFAULT).unwrap();
    let t = dd.read_tree();
    dd.set_tree(t);
    // Not reached if set_tree already panicked; otherwise any use of the tree must.
    let r = dd.read_tree().unwrap();
    let _ = dd.mtr()[r].low;
}
