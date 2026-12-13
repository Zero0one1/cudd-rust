//! The ZDD-variable part of `cuddAPI.c` owned by the ZDD package (G4a):
//! `Cudd_zddVarsFromBddVars`.
//!
//! Kept in its own module so that the core's `api.rs` is not edited.

use super::cudd_h::*;
use super::cudd_int::*;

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
    ///
    /// Partial port (see PROGRESS.md):
    /// * if ZDD variables already exist, C reorders them with
    ///   `Cudd_zddShuffleHeap` (ZDD reordering, package G4b, not ported yet);
    ///   this case returns 0 with `CUDD_INVALID_ARG`;
    /// * the ZDD group tree (`treeZ`: `Mtr_CopyTree` / `Mtr_InitGroupTree` /
    ///   `addMultiplicityGroups`) is not built, because the core manager has
    ///   no `tree`/`treeZ` fields yet. The tree only affects ZDD reordering.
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
            // TODO(G4b): build `permutation` (invperm[i] * multiplicity + j,
            // then the identity for the extra ZDD variables) and call
            // Cudd_zddShuffleHeap(dd, permutation).
            self.error_code = CuddErrorType::InvalidArg;
            return 0;
        }
        // TODO(mtr): copy and expand the variable group tree (treeZ) and
        // create the multiplicity groups (addMultiplicityGroups).
        1
    }
}
