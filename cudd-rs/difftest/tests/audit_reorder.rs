//! AUDITR: deterministic lockstep tests (C vs Rust) for rare paths of the
//! reordering algorithms and the group trees, found by a line-by-line audit
//! of cuddSymmetry/Linear/Group/Window/Exact/Genetic/Anneal/Reorder/Interact
//! and mtrGroup/mtrBasic. Each test targets one suspected divergence.

use difftest::ffi;
use std::os::raw::c_uint;

extern "C" {
    fn Cudd_MakeTreeNode(dd: *mut ffi::DdManager, low: c_uint, size: c_uint, type_: c_uint) -> *mut ffi::MtrNode;
}

/// `Cudd_MakeTreeNode` rejects a group whose last level `low + size - 1`
/// does not fit `MTR_MAXHIGH` (unsigned comparison in C: `size == 0`
/// wraps to `UINT_MAX`), before it creates the tree. The port compared the
/// value as `i32` against `i32::MAX`, which is never true: it created the
/// tree (and, for a huge `low`, a group past `MTR_MAXHIGH`).
#[test]
fn make_tree_node_maxhigh_check() {
    // (low, size): an empty group, and a group starting at level 2^31.
    for &(low, size) in &[(0u32, 0u32), (2, 0), (0x8000_0000, 1), (0x7fff_fffe, 3)] {
        let (c_null, c_tree) = unsafe {
            let dd = ffi::Cudd_Init(4, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0);
            let g = Cudd_MakeTreeNode(dd, low, size, 0);
            let t = !ffi::Cudd_ReadTree(dd).is_null();
            ffi::Cudd_Quit(dd);
            (g.is_null(), t)
        };
        let mut dd = cudd::DdManager::init(4, 0, 256, 262144, 0).unwrap();
        let g = dd.make_tree_node(low, size, 0);
        let r_tree = dd.read_tree().is_some();
        assert_eq!(
            (g.is_none(), r_tree),
            (c_null, c_tree),
            "Cudd_MakeTreeNode(low={}, size={}): (NULL, tree exists)",
            low,
            size
        );
    }
}
