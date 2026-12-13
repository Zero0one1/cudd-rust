//! ADD helper functions of `cuddUtil.c` assigned to G3-add.

use super::cudd_int::*;

impl DdManager {
    /// Port of `Cudd_addComputeCube` (`cuddUtil.c`): computes the cube of an
    /// array of ADD variables.
    ///
    /// If non-null, the phase argument indicates which literal of each
    /// variable should appear in the cube. If `phase[i]` is nonzero, then the
    /// positive literal is used. If phase is `None`, the cube is positive
    /// unate. Returns the result if successful; `None` otherwise.
    #[doc(alias = "Cudd_addComputeCube")]
    pub fn add_compute_cube(&mut self, vars: &[DdNode], phase: Option<&[i32]>, n: i32) -> Option<DdNode> {
        let mut cube = self.dd_one();
        self.cudd_ref(cube);
        let azero = self.dd_zero();

        let mut i = n - 1;
        while i >= 0 {
            let v = vars[i as usize];
            let fn_ = match phase {
                Some(p) if p[i as usize] == 0 => self.add_ite(v, azero, cube),
                _ => self.add_ite(v, cube, azero),
            };
            let fn_ = match fn_ {
                Some(x) => x,
                None => {
                    self.recursive_deref(cube);
                    return None;
                }
            };
            self.cudd_ref(fn_);
            self.recursive_deref(cube);
            cube = fn_;
            i -= 1;
        }
        self.cudd_deref(cube);

        Some(cube)
    }
}
