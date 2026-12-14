//! The ZDD-variable part of `cuddAPI.c` owned by the ZDD package (G4a):
//! `Cudd_zddVarsFromBddVars`, `Cudd_ReadZddTree`, `Cudd_SetZddTree`,
//! `Cudd_FreeZddTree` and `addMultiplicityGroups`.
//!
//! Kept in its own module so that the core's `api.rs` is not edited.

use super::cudd_h::*;
use super::cudd_int::*;
use crate::mtr::{MtrArena, MtrNode, MTR_FIXED};

impl DdManager {
    /// Port of `Cudd_zddVarsFromBddVars`: creates one or more ZDD variables
    /// for each BDD variable.
    ///
    /// If some ZDD variables already exist, only the missing variables are
    /// created. Parameter multiplicity allows the caller to control how many
    /// variables are created for each BDD variable in existence. For
    /// instance, if ZDDs are used to represent covers, two ZDD variables are
    /// required for each BDD variable. The order of the BDD variables is
    /// transferred to the ZDD variables. Returns 1 if successful; 0
    /// otherwise.
    #[doc(alias = "Cudd_zddVarsFromBddVars")]
    pub fn zdd_vars_from_bdd_vars(&mut self, multiplicity: i32) -> i32 {
        if multiplicity < 1 {
            self.error_code = CuddErrorType::InvalidArg;
            return 0;
        }
        let allnew = self.size_z == 0;
        if self.size * multiplicity > self.size_z {
            let res = self.cudd_resize_table_zdd(self.size * multiplicity - 1);
            if !res {
                return 0;
            }
        }
        /* Impose the order of the BDD variables to the ZDD variables. */
        if allnew {
            let m = multiplicity as usize;
            for i in 0..self.size as usize {
                for j in 0..m {
                    self.perm_z[i * m + j] = self.perm[i] * multiplicity + j as i32;
                    let p = self.perm_z[i * m + j] as usize;
                    self.invperm_z[p] = (i * m + j) as i32;
                }
            }
            for i in 0..self.size_z as usize {
                let u = self.univ.as_ref().unwrap()[i];
                let ip = self.invperm_z[i] as u32;
                self.node_mut(u).index = ip;
            }
        } else {
            let sz = self.size_z as usize;
            let m = multiplicity as usize;
            let mut permutation = vec![0i32; sz];
            for i in 0..self.size as usize {
                for j in 0..m {
                    permutation[i * m + j] = self.invperm[i] * multiplicity + j as i32;
                }
            }
            for (i, p) in permutation.iter_mut().enumerate().skip(self.size as usize * m) {
                *p = i as i32;
            }
            let res = self.zdd_shuffle_heap(&permutation);
            drop(permutation);
            if res == 0 {
                return 0;
            }
        }
        /* Copy and expand the variable group tree if it exists. */
        if self.tree_z.is_some() {
            self.free_zdd_tree();
        }
        if self.tree.is_some() {
            self.tree_z = self.mtr.copy_tree(self.tree, multiplicity);
            if self.tree_z.is_none() {
                return 0;
            }
        } else if multiplicity > 1 {
            let t = self.mtr.init_group_tree(0, self.size_z);
            self.mtr[t].index = self.invperm_z[0] as u32;
            self.tree_z = Some(t);
        }
        /* Create groups for the ZDD variables derived from the same BDD
         * variable. */
        if multiplicity > 1 {
            /* C allocates both masks with dd->size entries; for the
             * indices past the end see add_multiplicity_groups. */
            let mut vmask = vec![0u8; self.size as usize];
            let mut lmask = vec![0u8; self.size as usize];
            let tree_z = self.tree_z;
            let res = add_multiplicity_groups(self, tree_z, multiplicity, &mut vmask, &mut lmask);
            if res == 0 {
                return 0;
            }
        }
        1
    }

    /// Port of `Cudd_ReadZddTree`: returns the ZDD variable group tree of the
    /// manager (a node of the manager's Mtr arena).
    #[doc(alias = "Cudd_ReadZddTree")]
    pub fn read_zdd_tree(&self) -> Option<MtrNode> {
        self.tree_z
    }

    /// Port of `Cudd_SetZddTree`: sets the ZDD variable group tree of the
    /// manager. The tree must have been built in this manager's arena; the
    /// previous tree is freed.
    #[doc(alias = "Cudd_SetZddTree")]
    pub fn set_zdd_tree(&mut self, tree: Option<MtrNode>) {
        if self.tree_z.is_some() {
            self.mtr.free_tree(self.tree_z);
        }
        self.tree_z = tree;
        let Some(tree) = tree else { return };

        fix_var_tree_z(&mut self.mtr, tree, &self.perm_z, self.size_z);
    }

    /// Port of `Cudd_FreeZddTree`: frees the ZDD variable group tree of the
    /// manager.
    #[doc(alias = "Cudd_FreeZddTree")]
    pub fn free_zdd_tree(&mut self) {
        if self.tree_z.is_some() {
            self.mtr.free_tree(self.tree_z);
            self.tree_z = None;
        }
    }
}

/// `fixVarTree` (cuddAPI.c, static) applied to the ZDD tree: moves the
/// variable indices stored in `low` to `index` and stores their levels in
/// `low`. Local copy of the private core helper in `api.rs`.
fn fix_var_tree_z(arena: &mut MtrArena, treenode: MtrNode, perm: &[i32], size: i32) {
    let t = &mut arena[treenode];
    t.index = t.low;
    t.low = if (t.index as i32) < size { perm[t.index as usize] as u32 } else { t.index };
    let (child, younger) = (t.child, t.younger);
    if let Some(c) = child {
        fix_var_tree_z(arena, c, perm, size);
    }
    if let Some(y) = younger {
        fix_var_tree_z(arena, y, perm, size);
    }
}

/// Port of `addMultiplicityGroups`: adds multiplicity groups to a ZDD
/// variable group tree.
///
/// This function creates the groups for set of ZDD variables (whose
/// cardinality is given by parameter multiplicity) that are created for
/// each BDD variable in `Cudd_zddVarsFromBddVars`. The crux of the matter is
/// to determine the index each new group. (The index of the first variable
/// in the group.) We first build all the groups for the children of a node,
/// and then deal with the ZDD variables that are directly attached to the
/// node. The problem for these is that the tree itself does not provide
/// information on their position inside the group. While we deal with the
/// children of the node, therefore, we keep track of all the positions they
/// occupy. The remaining positions in the tree can be freely used. Also, we
/// keep track of all the variables placed in the children. All the remaining
/// variables are directly attached to the group. We can then place any pair
/// of variables not yet grouped in any pair of available positions in the
/// node. Returns 1 if successful; 0 otherwise.
///
/// Deviation (C undefined behaviour): `vmask` and `lmask` have `dd->size`
/// entries, but the indices run up to `size / multiplicity` of the tree
/// nodes, which exceeds `dd->size` when there are more ZDD variables than
/// `multiplicity * dd->size` and no BDD tree (`Cudd_Init(3, 9, ..)` then
/// `Cudd_zddVarsFromBddVars(dd, 2)`), or when the BDD tree extends past the
/// BDD variables. C then reads and writes past the end of the two arrays
/// (AddressSanitizer: heap-buffer-overflow in `addMultiplicityGroups`), and
/// the groups it builds depend on the heap contents: with zero bytes there
/// (fresh process) it also groups ZDD variables that do not come from BDD
/// variables, reading `invpermZ` past `sizeZ` for their index (garbage
/// such as 97 was observed); with nonzero bytes (inside the difftest
/// process) it skips them. The port is deterministic and follows the intent
/// of `vmask` (one entry per BDD variable): positions `i >= dd->size` count
/// as already grouped, so only ZDD variables derived from BDD variables get
/// multiplicity groups; `lmask` reads as 0 past its end and grows on write.
/// (The port used to panic on the index.)
#[doc(alias = "addMultiplicityGroups")]
fn add_multiplicity_groups(
    dd: &mut DdManager,
    treenode: Option<MtrNode>,
    multiplicity: i32,
    vmask: &mut [u8],
    lmask: &mut Vec<u8>,
) -> i32 {
    /* `vmask[k]` past the C allocation: grouped; `lmask[k]`: free. */
    fn get(mask: &[u8], k: usize, past_end: u8) -> u8 {
        mask.get(k).copied().unwrap_or(past_end)
    }
    fn set(mask: &mut Vec<u8>, k: usize) {
        if k >= mask.len() {
            mask.resize(k + 1, 0);
        }
        mask[k] = 1;
    }
    let mut auxnode = treenode;
    while let Some(a) = auxnode {
        let child = dd.mtr[a].child;
        if child.is_some() {
            add_multiplicity_groups(dd, child, multiplicity, vmask, lmask);
        }
        /* Build remaining groups. */
        let (index, low, size) = (dd.mtr[a].index, dd.mtr[a].low, dd.mtr[a].size);
        let start_v = dd.perm_z[index as usize] / multiplicity;
        let start_l = low as i32 / multiplicity;
        let stop_v = start_v + size as i32 / multiplicity;
        /* Walk down vmask starting at startV and build missing groups. */
        let mut j = start_l as usize;
        for i in start_v as usize..stop_v as usize {
            if get(vmask, i, 1) == 0 {
                while get(lmask, j, 0) == 1 {
                    j += 1;
                }
                let m = multiplicity as u32;
                let Some(node) = dd.mtr.make_group(a, j as u32 * m, m, MTR_FIXED) else {
                    return 0;
                };
                dd.mtr[node].index = dd.invperm_z[i * multiplicity as usize] as u32;
                vmask[i] = 1;
                set(lmask, j);
            }
        }
        auxnode = dd.mtr[a].younger;
    }
    1
}
