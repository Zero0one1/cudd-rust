//! Adapters and checks for `spec::add`.
//!
//! Recorded operation names are the spec item names. A few documented corner cases are
//! recorded under a separate name `<item>@<case>` so that a known C deviation in that
//! corner does not hide regressions in the rest of the operation (see `tests/add.rs`).

use std::collections::HashMap;
use std::os::raw::c_int;

use spec::add as s;
use spec::{AddFn, Tt};

use crate::cimpl::{CImpl, CNode};
use crate::ffi::*;
use crate::gen::{self, Rng};
use crate::harness::{for_cases, Cfg, Check, Stats};
use crate::imp::DdImpl;

/// The binary operators of `Cudd_addApply` (one per exported C operator).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddOp {
    /// `Cudd_addPlus`.
    Plus,
    /// `Cudd_addTimes`.
    Times,
    /// `Cudd_addThreshold`.
    Threshold,
    /// `Cudd_addSetNZ`.
    SetNZ,
    /// `Cudd_addDivide`.
    Divide,
    /// `Cudd_addMinus`.
    Minus,
    /// `Cudd_addMinimum`.
    Minimum,
    /// `Cudd_addMaximum`.
    Maximum,
    /// `Cudd_addOneZeroMaximum`.
    OneZeroMaximum,
    /// `Cudd_addDiff`.
    Diff,
    /// `Cudd_addAgreement`.
    Agreement,
    /// `Cudd_addOr`.
    Or,
    /// `Cudd_addNand`.
    Nand,
    /// `Cudd_addNor`.
    Nor,
    /// `Cudd_addXor`.
    Xor,
    /// `Cudd_addXnor`.
    Xnor,
}

/// The monadic operators of `Cudd_addMonadicApply` exported by CUDD.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddMonadicOp {
    /// `Cudd_addLog`.
    Log,
}

/// Result of `Cudd_addIteConstant` / `Cudd_addEvalConst`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaybeConst<H> {
    /// `DD_NON_CONSTANT`.
    NonConstant,
    /// A diagram (constant or not).
    Dd(H),
}

/// Operations of `spec::add` that an implementation under test provides.
///
/// Variable arrays are passed as indices; the implementation builds the ADD (or, for
/// `add_hamming`, BDD) projection functions itself.
pub trait AddOps: DdImpl {
    /// `Cudd_ReadBackground` (as a value).
    fn add_background(&mut self) -> f64;
    /// `Cudd_addNewVar` on this manager: index of the new variable and its function over
    /// `nvars() + 1` variables.
    fn add_new_var_read(&mut self) -> Option<(usize, AddFn)>;
    /// `Cudd_addNewVarAtLevel`: index, function over `ReadSize` variables (after the
    /// call), and level of the new variable.
    fn add_new_var_at_level_read(&mut self, level: usize) -> Option<(usize, AddFn, usize)>;
    /// `Cudd_addExistAbstract`.
    fn add_exist_abstract(&mut self, f: Self::Add, cube: Self::Add) -> Option<Self::Add>;
    /// `Cudd_addUnivAbstract`.
    fn add_univ_abstract(&mut self, f: Self::Add, cube: Self::Add) -> Option<Self::Add>;
    /// `Cudd_addOrAbstract`.
    fn add_or_abstract(&mut self, f: Self::Add, cube: Self::Add) -> Option<Self::Add>;
    /// `Cudd_addApply(op)`.
    fn add_apply(&mut self, op: AddOp, f: Self::Add, g: Self::Add) -> Option<Self::Add>;
    /// `Cudd_addMonadicApply(op)`.
    fn add_monadic_apply(&mut self, op: AddMonadicOp, f: Self::Add) -> Option<Self::Add>;
    /// `Cudd_addFindMax`.
    fn add_find_max(&mut self, f: Self::Add) -> Option<Self::Add>;
    /// `Cudd_addFindMin`.
    fn add_find_min(&mut self, f: Self::Add) -> Option<Self::Add>;
    /// `Cudd_addIthBit`.
    fn add_ith_bit(&mut self, f: Self::Add, bit: u32) -> Option<Self::Add>;
    /// `Cudd_addScalarInverse` (`epsilon` a constant ADD).
    fn add_scalar_inverse(&mut self, f: Self::Add, epsilon: Self::Add) -> Option<Self::Add>;
    /// `Cudd_addIte` (also a `DdImpl` primitive; listed for completeness).
    fn add_ite_op(&mut self, f: Self::Add, g: Self::Add, h: Self::Add) -> Option<Self::Add> {
        self.add_ite(f, g, h)
    }
    /// `Cudd_addIteConstant`.
    fn add_ite_constant(&mut self, f: Self::Add, g: Self::Add, h: Self::Add) -> MaybeConst<Self::Add>;
    /// `Cudd_addEvalConst`.
    fn add_eval_const(&mut self, f: Self::Add, g: Self::Add) -> MaybeConst<Self::Add>;
    /// `Cudd_addCmpl`.
    fn add_cmpl(&mut self, f: Self::Add) -> Option<Self::Add>;
    /// `Cudd_addLeq`.
    fn add_leq(&mut self, f: Self::Add, g: Self::Add) -> bool;
    /// `Cudd_addNegate`.
    fn add_negate(&mut self, f: Self::Add) -> Option<Self::Add>;
    /// `Cudd_addRoundOff`.
    fn add_round_off(&mut self, f: Self::Add, n: i32) -> Option<Self::Add>;
    /// `Cudd_addWalsh` (`x`, `y`: ADD variable indices).
    fn add_walsh(&mut self, x: &[usize], y: &[usize]) -> Option<Self::Add>;
    /// `Cudd_addResidue`.
    fn add_residue(&mut self, bits: usize, modulus: u32, options: i32, top: usize) -> Option<Self::Add>;
    /// `Cudd_addMatrixMultiply` (`z`: ADD variable indices).
    fn add_matrix_multiply(&mut self, a: Self::Add, b: Self::Add, z: &[usize]) -> Option<Self::Add>;
    /// `Cudd_addTimesPlus`.
    fn add_times_plus(&mut self, a: Self::Add, b: Self::Add, z: &[usize]) -> Option<Self::Add>;
    /// `Cudd_addTriangle`.
    fn add_triangle(&mut self, f: Self::Add, g: Self::Add, z: &[usize]) -> Option<Self::Add>;
    /// `Cudd_addOuterSum`.
    fn add_outer_sum(&mut self, m: Self::Add, r: Self::Add, c: Self::Add) -> Option<Self::Add>;
    /// `Cudd_addBddThreshold`.
    fn add_bdd_threshold(&mut self, f: Self::Add, value: f64) -> Option<Self::Bdd>;
    /// `Cudd_addBddStrictThreshold`.
    fn add_bdd_strict_threshold(&mut self, f: Self::Add, value: f64) -> Option<Self::Bdd>;
    /// `Cudd_addBddInterval`.
    fn add_bdd_interval(&mut self, f: Self::Add, lower: f64, upper: f64) -> Option<Self::Bdd>;
    /// `Cudd_addBddIthBit`.
    fn add_bdd_ith_bit(&mut self, f: Self::Add, bit: u32) -> Option<Self::Bdd>;
    /// `Cudd_BddToAdd`.
    fn bdd_to_add(&mut self, f: Self::Bdd) -> Option<Self::Add>;
    /// `Cudd_addBddPattern`.
    fn add_bdd_pattern(&mut self, f: Self::Add) -> Option<Self::Bdd>;
    /// `Cudd_addCompose`.
    fn add_compose(&mut self, f: Self::Add, g: Self::Add, v: usize) -> Option<Self::Add>;
    /// `Cudd_addPermute` (`permut` has one entry per variable).
    fn add_permute(&mut self, f: Self::Add, permut: &[usize]) -> Option<Self::Add>;
    /// `Cudd_addSwapVariables` (`x`, `y`: ADD variable indices).
    fn add_swap_variables(&mut self, f: Self::Add, x: &[usize], y: &[usize]) -> Option<Self::Add>;
    /// `Cudd_addVectorCompose` (one entry per variable).
    fn add_vector_compose(&mut self, f: Self::Add, vector: &[Self::Add]) -> Option<Self::Add>;
    /// `Cudd_addGeneralVectorCompose`.
    fn add_general_vector_compose(&mut self, f: Self::Add, on: &[Self::Add], off: &[Self::Add]) -> Option<Self::Add>;
    /// `Cudd_addNonSimCompose`.
    fn add_non_sim_compose(&mut self, f: Self::Add, vector: &[Self::Add]) -> Option<Self::Add>;
    /// `Cudd_addConstrain`.
    fn add_constrain(&mut self, f: Self::Add, c: Self::Add) -> Option<Self::Add>;
    /// `Cudd_addRestrict`.
    fn add_restrict(&mut self, f: Self::Add, c: Self::Add) -> Option<Self::Add>;
    /// `Cudd_addXeqy` (`x`, `y`: ADD variable indices).
    fn add_xeqy(&mut self, x: &[usize], y: &[usize]) -> Option<Self::Add>;
    /// `Cudd_addHamming` (`x`, `y`: BDD variable indices).
    fn add_hamming(&mut self, x: &[usize], y: &[usize]) -> Option<Self::Add>;
    /// `Cudd_EqualSupNorm` (`pr = 0`).
    fn equal_sup_norm(&mut self, f: Self::Add, g: Self::Add, tolerance: f64) -> bool;
    /// `Cudd_addComputeCube` (`vars`: ADD variable indices).
    fn add_compute_cube(&mut self, vars: &[usize], phase: Option<&[bool]>) -> Option<Self::Add>;
    /// `Cudd_Eval` on an ADD: the value of the returned constant.
    fn eval_add(&mut self, f: Self::Add, m: u32) -> f64;
    /// `Cudd_CountMinterm` on an ADD.
    fn count_minterm_add(&mut self, f: Self::Add, nvars: usize) -> f64;
    /// `Cudd_CountPath` on an ADD.
    fn count_path_add(&mut self, f: Self::Add) -> f64;
    /// `Cudd_CountPathsToNonZero` on an ADD.
    fn count_paths_to_non_zero_add(&mut self, f: Self::Add) -> f64;
    /// `Cudd_CountLeaves` on an ADD.
    fn count_leaves_add(&mut self, f: Self::Add) -> usize;
}

// ---------------------------------------------------------------------------
// C adapter
// ---------------------------------------------------------------------------

fn add_var_ptrs(d: &mut CImpl, idx: &[usize]) -> Vec<*mut DdNode> {
    idx.iter().map(|&i| d.add_ith_var(i).0).collect()
}

fn bdd_var_ptrs(d: &mut CImpl, idx: &[usize]) -> Vec<*mut DdNode> {
    idx.iter().map(|&i| d.bdd_ith_var(i).0).collect()
}

/// Reads an ADD structurally over `n` variables (for managers that grew).
fn read_add_n(p: *mut DdNode, n: usize, memo: &mut HashMap<usize, AddFn>) -> AddFn {
    if let Some(a) = memo.get(&(p as usize)) {
        return a.clone();
    }
    // SAFETY: live node of the manager.
    let a = unsafe {
        if Cudd_IsConstant(p) != 0 {
            AddFn::constant(n, Cudd_V(p))
        } else {
            let i = Cudd_NodeReadIndex(p) as usize;
            let (t, e) = (read_add_n(Cudd_T(p), n, memo), read_add_n(Cudd_E(p), n, memo));
            AddFn::from_fn(n, |m| if m >> i & 1 == 1 { t.get(m) } else { e.get(m) })
        }
    };
    memo.insert(p as usize, a.clone());
    a
}

fn c_op(op: AddOp) -> DdAop {
    match op {
        AddOp::Plus => Cudd_addPlus,
        AddOp::Times => Cudd_addTimes,
        AddOp::Threshold => Cudd_addThreshold,
        AddOp::SetNZ => Cudd_addSetNZ,
        AddOp::Divide => Cudd_addDivide,
        AddOp::Minus => Cudd_addMinus,
        AddOp::Minimum => Cudd_addMinimum,
        AddOp::Maximum => Cudd_addMaximum,
        AddOp::OneZeroMaximum => Cudd_addOneZeroMaximum,
        AddOp::Diff => Cudd_addDiff,
        AddOp::Agreement => Cudd_addAgreement,
        AddOp::Or => Cudd_addOr,
        AddOp::Nand => Cudd_addNand,
        AddOp::Nor => Cudd_addNor,
        AddOp::Xor => Cudd_addXor,
        AddOp::Xnor => Cudd_addXnor,
    }
}

const NON_CONSTANT: usize = 1; // DD_NON_CONSTANT in cuddInt.h:90

impl AddOps for CImpl {
    fn add_background(&mut self) -> f64 {
        // SAFETY: valid manager; the background is a constant node.
        unsafe { Cudd_V(Cudd_ReadBackground(self.dd)) }
    }
    fn add_new_var_read(&mut self) -> Option<(usize, AddFn)> {
        // SAFETY: valid manager.
        let p = unsafe { Cudd_addNewVar(self.dd) };
        let p = self.keep(p)?.0;
        // SAFETY: valid manager / live node.
        let (size, idx) = unsafe { (Cudd_ReadSize(self.dd) as usize, Cudd_NodeReadIndex(p) as usize) };
        Some((idx, read_add_n(p, size, &mut HashMap::new())))
    }
    fn add_new_var_at_level_read(&mut self, level: usize) -> Option<(usize, AddFn, usize)> {
        // SAFETY: valid manager.
        let p = unsafe { Cudd_addNewVarAtLevel(self.dd, level as c_int) };
        let p = self.keep(p)?.0;
        // SAFETY: valid manager / live node.
        let (size, idx) = unsafe { (Cudd_ReadSize(self.dd) as usize, Cudd_NodeReadIndex(p) as usize) };
        // SAFETY: idx is a valid variable index.
        let lvl = unsafe { Cudd_ReadPerm(self.dd, idx as c_int) as usize };
        Some((idx, read_add_n(p, size, &mut HashMap::new()), lvl))
    }
    fn add_exist_abstract(&mut self, f: CNode, cube: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_addExistAbstract(self.dd, f.0, cube.0) };
        self.keep(r)
    }
    fn add_univ_abstract(&mut self, f: CNode, cube: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_addUnivAbstract(self.dd, f.0, cube.0) };
        self.keep(r)
    }
    fn add_or_abstract(&mut self, f: CNode, cube: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_addOrAbstract(self.dd, f.0, cube.0) };
        self.keep(r)
    }
    fn add_apply(&mut self, op: AddOp, f: CNode, g: CNode) -> Option<CNode> {
        // SAFETY: live nodes; op is one of CUDD's exported operators.
        let r = unsafe { Cudd_addApply(self.dd, c_op(op), f.0, g.0) };
        self.keep(r)
    }
    fn add_monadic_apply(&mut self, op: AddMonadicOp, f: CNode) -> Option<CNode> {
        let o: DdMaop = match op {
            AddMonadicOp::Log => Cudd_addLog,
        };
        // SAFETY: live node; exported operator.
        let r = unsafe { Cudd_addMonadicApply(self.dd, o, f.0) };
        self.keep(r)
    }
    fn add_find_max(&mut self, f: CNode) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_addFindMax(self.dd, f.0) };
        self.keep(r)
    }
    fn add_find_min(&mut self, f: CNode) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_addFindMin(self.dd, f.0) };
        self.keep(r)
    }
    fn add_ith_bit(&mut self, f: CNode, bit: u32) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_addIthBit(self.dd, f.0, bit as c_int) };
        self.keep(r)
    }
    fn add_scalar_inverse(&mut self, f: CNode, epsilon: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_addScalarInverse(self.dd, f.0, epsilon.0) };
        self.keep(r)
    }
    fn add_ite_constant(&mut self, f: CNode, g: CNode, h: CNode) -> MaybeConst<CNode> {
        // SAFETY: live nodes; no new nodes are created.
        let r = unsafe { Cudd_addIteConstant(self.dd, f.0, g.0, h.0) };
        if r as usize == NON_CONSTANT {
            MaybeConst::NonConstant
        } else {
            MaybeConst::Dd(self.keep(r).expect("Cudd_addIteConstant returned NULL"))
        }
    }
    fn add_eval_const(&mut self, f: CNode, g: CNode) -> MaybeConst<CNode> {
        // SAFETY: live nodes; no new nodes are created.
        let r = unsafe { Cudd_addEvalConst(self.dd, f.0, g.0) };
        if r as usize == NON_CONSTANT {
            MaybeConst::NonConstant
        } else {
            MaybeConst::Dd(self.keep(r).expect("Cudd_addEvalConst returned NULL"))
        }
    }
    fn add_cmpl(&mut self, f: CNode) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_addCmpl(self.dd, f.0) };
        self.keep(r)
    }
    fn add_leq(&mut self, f: CNode, g: CNode) -> bool {
        // SAFETY: live nodes.
        unsafe { Cudd_addLeq(self.dd, f.0, g.0) != 0 }
    }
    fn add_negate(&mut self, f: CNode) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_addNegate(self.dd, f.0) };
        self.keep(r)
    }
    fn add_round_off(&mut self, f: CNode, n: i32) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_addRoundOff(self.dd, f.0, n) };
        self.keep(r)
    }
    fn add_walsh(&mut self, x: &[usize], y: &[usize]) -> Option<CNode> {
        let mut xs = add_var_ptrs(self, x);
        let mut ys = add_var_ptrs(self, y);
        // SAFETY: arrays of x.len() live ADD variables.
        let r = unsafe { Cudd_addWalsh(self.dd, xs.as_mut_ptr(), ys.as_mut_ptr(), x.len() as c_int) };
        self.keep(r)
    }
    fn add_residue(&mut self, bits: usize, modulus: u32, options: i32, top: usize) -> Option<CNode> {
        // SAFETY: valid manager; arguments in the documented domain.
        let r = unsafe { Cudd_addResidue(self.dd, bits as c_int, modulus as c_int, options, top as c_int) };
        self.keep(r)
    }
    fn add_matrix_multiply(&mut self, a: CNode, b: CNode, z: &[usize]) -> Option<CNode> {
        let mut zs = add_var_ptrs(self, z);
        // SAFETY: live nodes and array.
        let r = unsafe { Cudd_addMatrixMultiply(self.dd, a.0, b.0, zs.as_mut_ptr(), z.len() as c_int) };
        self.keep(r)
    }
    fn add_times_plus(&mut self, a: CNode, b: CNode, z: &[usize]) -> Option<CNode> {
        let mut zs = add_var_ptrs(self, z);
        // SAFETY: live nodes and array.
        let r = unsafe { Cudd_addTimesPlus(self.dd, a.0, b.0, zs.as_mut_ptr(), z.len() as c_int) };
        self.keep(r)
    }
    fn add_triangle(&mut self, f: CNode, g: CNode, z: &[usize]) -> Option<CNode> {
        let mut zs = add_var_ptrs(self, z);
        // SAFETY: live nodes and array.
        let r = unsafe { Cudd_addTriangle(self.dd, f.0, g.0, zs.as_mut_ptr(), z.len() as c_int) };
        self.keep(r)
    }
    fn add_outer_sum(&mut self, m: CNode, r: CNode, c: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let p = unsafe { Cudd_addOuterSum(self.dd, m.0, r.0, c.0) };
        self.keep(p)
    }
    fn add_bdd_threshold(&mut self, f: CNode, value: f64) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_addBddThreshold(self.dd, f.0, value) };
        self.keep(r)
    }
    fn add_bdd_strict_threshold(&mut self, f: CNode, value: f64) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_addBddStrictThreshold(self.dd, f.0, value) };
        self.keep(r)
    }
    fn add_bdd_interval(&mut self, f: CNode, lower: f64, upper: f64) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_addBddInterval(self.dd, f.0, lower, upper) };
        self.keep(r)
    }
    fn add_bdd_ith_bit(&mut self, f: CNode, bit: u32) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_addBddIthBit(self.dd, f.0, bit as c_int) };
        self.keep(r)
    }
    fn bdd_to_add(&mut self, f: CNode) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_BddToAdd(self.dd, f.0) };
        self.keep(r)
    }
    fn add_bdd_pattern(&mut self, f: CNode) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_addBddPattern(self.dd, f.0) };
        self.keep(r)
    }
    fn add_compose(&mut self, f: CNode, g: CNode, v: usize) -> Option<CNode> {
        // SAFETY: live nodes, valid index.
        let r = unsafe { Cudd_addCompose(self.dd, f.0, g.0, v as c_int) };
        self.keep(r)
    }
    fn add_permute(&mut self, f: CNode, permut: &[usize]) -> Option<CNode> {
        let mut p: Vec<c_int> = permut.iter().map(|&x| x as c_int).collect();
        // SAFETY: one entry per variable.
        let r = unsafe { Cudd_addPermute(self.dd, f.0, p.as_mut_ptr()) };
        self.keep(r)
    }
    fn add_swap_variables(&mut self, f: CNode, x: &[usize], y: &[usize]) -> Option<CNode> {
        let mut xs = add_var_ptrs(self, x);
        let mut ys = add_var_ptrs(self, y);
        // SAFETY: arrays of x.len() live variables.
        let r = unsafe { Cudd_addSwapVariables(self.dd, f.0, xs.as_mut_ptr(), ys.as_mut_ptr(), x.len() as c_int) };
        self.keep(r)
    }
    fn add_vector_compose(&mut self, f: CNode, vector: &[CNode]) -> Option<CNode> {
        let mut v: Vec<*mut DdNode> = vector.iter().map(|x| x.0).collect();
        // SAFETY: one live node per variable.
        let r = unsafe { Cudd_addVectorCompose(self.dd, f.0, v.as_mut_ptr()) };
        self.keep(r)
    }
    fn add_general_vector_compose(&mut self, f: CNode, on: &[CNode], off: &[CNode]) -> Option<CNode> {
        let mut a: Vec<*mut DdNode> = on.iter().map(|x| x.0).collect();
        let mut b: Vec<*mut DdNode> = off.iter().map(|x| x.0).collect();
        // SAFETY: one live node per variable in each array.
        let r = unsafe { Cudd_addGeneralVectorCompose(self.dd, f.0, a.as_mut_ptr(), b.as_mut_ptr()) };
        self.keep(r)
    }
    fn add_non_sim_compose(&mut self, f: CNode, vector: &[CNode]) -> Option<CNode> {
        let mut v: Vec<*mut DdNode> = vector.iter().map(|x| x.0).collect();
        // SAFETY: one live node per variable.
        let r = unsafe { Cudd_addNonSimCompose(self.dd, f.0, v.as_mut_ptr()) };
        self.keep(r)
    }
    fn add_constrain(&mut self, f: CNode, c: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_addConstrain(self.dd, f.0, c.0) };
        self.keep(r)
    }
    fn add_restrict(&mut self, f: CNode, c: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_addRestrict(self.dd, f.0, c.0) };
        self.keep(r)
    }
    fn add_xeqy(&mut self, x: &[usize], y: &[usize]) -> Option<CNode> {
        let mut xs = add_var_ptrs(self, x);
        let mut ys = add_var_ptrs(self, y);
        // SAFETY: arrays of x.len() >= 1 live ADD variables.
        let r = unsafe { Cudd_addXeqy(self.dd, x.len() as c_int, xs.as_mut_ptr(), ys.as_mut_ptr()) };
        self.keep(r)
    }
    fn add_hamming(&mut self, x: &[usize], y: &[usize]) -> Option<CNode> {
        let mut xs = bdd_var_ptrs(self, x);
        let mut ys = bdd_var_ptrs(self, y);
        // SAFETY: arrays of live BDD variables.
        let r = unsafe { Cudd_addHamming(self.dd, xs.as_mut_ptr(), ys.as_mut_ptr(), x.len() as c_int) };
        self.keep(r)
    }
    fn equal_sup_norm(&mut self, f: CNode, g: CNode, tolerance: f64) -> bool {
        // SAFETY: live nodes; pr = 0 prints nothing.
        unsafe { Cudd_EqualSupNorm(self.dd, f.0, g.0, tolerance, 0) != 0 }
    }
    fn add_compute_cube(&mut self, vars: &[usize], phase: Option<&[bool]>) -> Option<CNode> {
        let mut vs = add_var_ptrs(self, vars);
        let mut ph: Vec<c_int> = phase.map(|p| p.iter().map(|&b| b as c_int).collect()).unwrap_or_default();
        let php = if phase.is_some() { ph.as_mut_ptr() } else { std::ptr::null_mut() };
        // SAFETY: arrays of vars.len() entries (phase may be NULL).
        let r = unsafe { Cudd_addComputeCube(self.dd, vs.as_mut_ptr(), php, vars.len() as c_int) };
        self.keep(r)
    }
    fn eval_add(&mut self, f: CNode, m: u32) -> f64 {
        let mut inp: Vec<c_int> = (0..self.nvars()).map(|i| (m >> i & 1) as c_int).collect();
        if inp.is_empty() {
            inp.push(0);
        }
        // SAFETY: one input per variable; the result is a constant node.
        unsafe { Cudd_V(Cudd_Eval(self.dd, f.0, inp.as_mut_ptr())) }
    }
    fn count_minterm_add(&mut self, f: CNode, nvars: usize) -> f64 {
        // SAFETY: live node.
        unsafe { Cudd_CountMinterm(self.dd, f.0, nvars as c_int) }
    }
    fn count_path_add(&mut self, f: CNode) -> f64 {
        // SAFETY: live node.
        unsafe { Cudd_CountPath(f.0) }
    }
    fn count_paths_to_non_zero_add(&mut self, f: CNode) -> f64 {
        // SAFETY: live node.
        unsafe { Cudd_CountPathsToNonZero(f.0) }
    }
    fn count_leaves_add(&mut self, f: CNode) -> usize {
        // SAFETY: live node.
        unsafe { Cudd_CountLeaves(f.0) as usize }
    }
}

// ---------------------------------------------------------------------------
// Generators
// ---------------------------------------------------------------------------

/// Edge-case ADDs, indexed by `k`: constants 0, 1, -1, 2.5, a projection function,
/// its "complement" (1 - x), and a value-per-minterm ramp.
fn edge_add(n: usize, k: usize) -> AddFn {
    match k % 7 {
        0 => AddFn::constant(n, 0.0),
        1 => AddFn::constant(n, 1.0),
        2 => AddFn::constant(n, -1.0),
        3 => AddFn::constant(n, 2.5),
        4 if n > 0 => AddFn::var(n, n - 1),
        5 if n > 0 => AddFn::var(n, 0).map(|v| 1.0 - v),
        _ => AddFn::from_fn(n, |m| (m % 5) as f64),
    }
}

/// A general ADD (no infinities); the first cases are edge cases.
fn gen_general(r: &mut Rng, n: usize, case: usize) -> AddFn {
    if case < 7 && r.chance(0.6) {
        edge_add(n, case + r.below(3) as usize)
    } else {
        gen::add(r, n)
    }
}

/// A general ADD where some discriminants may be `+∞` or `-∞`.
fn gen_inf(r: &mut Rng, n: usize, case: usize) -> AddFn {
    let a = gen_general(r, n, case);
    if r.chance(0.5) {
        let p = r.unit() * 0.4;
        let neg = r.chance(0.5);
        let mut b = a.clone();
        for m in 0..(1u32 << n) {
            if r.chance(p) {
                b.set(m, if neg && r.chance(0.5) { f64::NEG_INFINITY } else { f64::INFINITY });
            }
        }
        b
    } else {
        a
    }
}

/// An ADD whose discriminants are in `[-∞..]` without `-∞` (for (min,+) operators).
fn gen_plus_inf(r: &mut Rng, n: usize, case: usize) -> AddFn {
    gen_inf(r, n, case).map(|v| if v == f64::NEG_INFINITY { f64::INFINITY } else { v })
}

/// A 0-1 ADD.
fn gen_01(r: &mut Rng, n: usize, case: usize) -> AddFn {
    if case < 3 {
        return match case {
            0 => AddFn::constant(n, 0.0),
            1 => AddFn::constant(n, 1.0),
            _ => {
                if n > 0 {
                    AddFn::var(n, r.below(n as u64) as usize)
                } else {
                    AddFn::constant(n, 1.0)
                }
            }
        };
    }
    AddFn::from_tt(&gen::tt(r, n))
}

/// An ADD with positive discriminants.
fn gen_pos(r: &mut Rng, n: usize, _case: usize) -> AddFn {
    let vals = [0.5, 1.0, 2.0, 3.0, 4.0, 8.0, 10.0];
    let a = *r.pick(&vals);
    if r.chance(0.2) {
        return AddFn::constant(n, a);
    }
    AddFn::from_fn(n, |_| *r.pick(&vals))
}

/// An ADD whose values are small integers (for bit extraction), possibly negative or with
/// fractional parts.
fn gen_int(r: &mut Rng, n: usize, _case: usize) -> AddFn {
    let frac = r.chance(0.3);
    let neg = r.chance(0.3);
    AddFn::from_fn(n, |_| {
        let mut v = r.range(0, 40) as f64;
        if neg && r.chance(0.4) {
            v = -v;
        }
        if frac {
            v += if v < 0.0 { -0.5 } else { 0.25 };
        }
        v
    })
}

/// An ADD that depends only on the variables in `mask`.
fn restrict_support(a: &AddFn, mask: u32) -> AddFn {
    AddFn::from_fn(a.n(), |m| a.get(m & mask))
}

/// A random list of `k` distinct variables out of `0..n` (k clamped to n).
fn distinct_vars(r: &mut Rng, n: usize, k: usize) -> Vec<usize> {
    let p = r.perm(n);
    p.into_iter().take(k.min(n)).collect()
}

/// `got == flush_epsilon(want)` (A-1).
fn same(got: &AddFn, want: &AddFn) -> bool {
    *got == s::flush_epsilon(want, s::DEFAULT_EPSILON)
}

fn close(a: &AddFn, b: &AddFn) -> bool {
    a.approx_eq(b, 1e-12)
}

// ---------------------------------------------------------------------------
// Checks
// ---------------------------------------------------------------------------

/// All checks of this category, instantiated for implementation `I`.
pub fn checks<I: AddOps>() -> Vec<Check> {
    vec![
        ("add_ith_var", check_add_ith_var::<I>),
        ("add_new_var", check_add_new_var::<I>),
        ("add_new_var_at_level", check_add_new_var_at_level::<I>),
        ("add_const", check_add_const::<I>),
        ("add_exist_abstract", check_add_abstract::<I>),
        ("add_apply", check_add_apply_ops::<I>),
        ("add_monadic_apply", check_add_monadic::<I>),
        ("add_find_max", check_add_find::<I>),
        ("add_ith_bit", check_add_ith_bit::<I>),
        ("add_scalar_inverse", check_add_scalar_inverse::<I>),
        ("add_ite", check_add_ite::<I>),
        ("add_ite_constant", check_add_ite_constant::<I>),
        ("add_eval_const", check_add_eval_const::<I>),
        ("add_cmpl", check_add_cmpl::<I>),
        ("add_leq", check_add_leq::<I>),
        ("add_negate", check_add_negate::<I>),
        ("add_round_off", check_add_round_off::<I>),
        ("add_walsh", check_add_walsh::<I>),
        ("add_residue", check_add_residue::<I>),
        ("add_matrix_multiply", check_add_matmul::<I>),
        ("add_triangle", check_add_triangle::<I>),
        ("add_outer_sum", check_add_outer_sum::<I>),
        ("add_bdd_threshold", check_add_bridge::<I>),
        ("bdd_to_add", check_bdd_to_add::<I>),
        ("add_compose", check_add_compose::<I>),
        ("add_permute", check_add_permute::<I>),
        ("add_vector_compose", check_add_vector_compose::<I>),
        ("add_general_vector_compose", check_add_general_vector_compose::<I>),
        ("add_non_sim_compose", check_add_non_sim_compose::<I>),
        ("add_constrain", check_add_constrain::<I>),
        ("add_restrict", check_add_restrict::<I>),
        ("add_xeqy", check_add_xeqy::<I>),
        ("add_hamming", check_add_hamming::<I>),
        ("equal_sup_norm", check_equal_sup_norm::<I>),
        ("add_compute_cube", check_add_compute_cube::<I>),
        ("eval_add", check_eval_add::<I>),
        ("count_minterm_add", check_add_counts::<I>),
        ("count_minterm_add@constant_table", check_count_minterm_pollution::<I>),
    ]
}

/// Like `harness::for_cases`, but with a fresh manager for every case (for operations
/// whose result in C depends on the computed table left by earlier calls).
fn for_cases_fresh<I: DdImpl>(
    cfg: &Cfg,
    st: &mut Stats,
    op: &str,
    nmin: usize,
    nmax: usize,
    mut body: impl FnMut(&mut I, &mut Rng, &mut Stats, &str),
) {
    for n in nmin..=nmax {
        for case in 0..cfg.cases {
            let mut d = I::new(n, 0);
            let mut r = Rng::derive(cfg.seed, op, n as u64, case as u64);
            let tag = format!("[{op} n={n} case={case}]");
            body(&mut d, &mut r, st, &tag);
            if case + 1 == cfg.cases {
                let inv = d.check_invariants();
                st.record(op, inv.is_ok(), || format!("[{op} n={n}] invariants: {}", inv.unwrap_err()));
            }
        }
    }
}

/// The case index encoded in a tag `[op n=.. case=K]`.
fn case_of(tag: &str) -> usize {
    tag.rsplit("case=").next().and_then(|s| s.trim_end_matches(']').parse().ok()).unwrap_or(99)
}

fn record_add<I: AddOps>(
    d: &I,
    st: &mut Stats,
    op: &str,
    res: Option<I::Add>,
    want: &AddFn,
    eq: fn(&AddFn, &AddFn) -> bool,
    ctx: impl FnOnce() -> String,
) {
    let got = res.map(|x| d.add_to_fn(x));
    let ok = got.as_ref().is_some_and(|g| eq(g, want));
    st.record(op, ok, || format!("got={got:?} want={want:?} {}", ctx()));
}

fn check_add_ith_var<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_ith_var", 1, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let i = r.below(n as u64) as usize;
        let v = d.add_ith_var(i);
        let got = d.add_to_fn(v);
        let want = s::add_ith_var(n, i);
        st.record("add_ith_var", got == want, || format!("{tag} i={i} got={got:?}"));
    });
}

fn check_add_new_var<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for n in 0..=cfg.nmax.min(6) {
        let mut d = I::new(n, 0);
        let got = d.add_new_var_read();
        let want = s::add_new_var(n);
        st.record("add_new_var", got.as_ref() == Some(&want), || format!("[add_new_var n={n}] got={got:?} want={want:?}"));
    }
}

fn check_add_new_var_at_level<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for n in 0..=cfg.nmax.min(6) {
        for level in 0..=n + 2 {
            let mut d = I::new(n, 0);
            let got = d.add_new_var_at_level_read(level);
            let (idx, f, lvl) = s::add_new_var_at_level(n, level);
            // level > n is outside the order: recorded separately (C deviates there, A-24)
            let op = if level > n { "add_new_var_at_level@beyond" } else { "add_new_var_at_level" };
            let ok = got.as_ref().is_some_and(|(gi, gf, gl)| *gi == idx && *gf == f && *gl == lvl);
            st.record(op, ok, || format!("[{op} n={n} level={level}] got={got:?} want=({idx}, {f:?}, level {lvl})"));
        }
    }
}

fn check_add_const<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_const", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let c = *r.pick(&[0.0, 1.0, -1.0, 0.5, 3.25, 1e6, -7.0, f64::INFINITY, f64::NEG_INFINITY]);
        let h = d.add_const(c);
        let got = d.add_to_fn(h);
        st.record("add_const", got == s::add_const(n, c), || format!("{tag} c={c} got={got:?}"));
    });
}

fn check_add_abstract<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_exist_abstract", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let case = case_of(tag);
        let f = gen_general(r, n, case);
        let f01 = gen_01(r, n, case);
        // cube: usually a positive cube; sometimes a cube with a negative literal or a
        // non-cube (expected NULL, A-2)
        let cube = match r.below(8) {
            0 if n > 0 => {
                let c = gen::cube(r, n);
                AddFn::from_tt(&c.to_tt(n))
            }
            1 => gen_01(r, n, 5),
            _ => AddFn::from_tt(&spec::Cube::positive(gen::var_set(r, n)).to_tt(n)),
        };
        let (hf, h01, hc) = (d.add_from_fn(&f), d.add_from_fn(&f01), d.add_from_fn(&cube));
        let ctx = |f: &AddFn| format!("{tag} f={f:?} cube={cube:?}");
        for (op, arg, harg) in [("add_exist_abstract", &f, hf), ("add_univ_abstract", &f, hf), ("add_or_abstract", &f01, h01)] {
            let want = match op {
                "add_exist_abstract" => s::add_exist_abstract(arg, &cube),
                "add_univ_abstract" => s::add_univ_abstract(arg, &cube),
                _ => s::add_or_abstract(arg, &cube),
            };
            let res = match op {
                "add_exist_abstract" => d.add_exist_abstract(harg, hc),
                "add_univ_abstract" => d.add_univ_abstract(harg, hc),
                _ => d.add_or_abstract(harg, hc),
            };
            let got = res.map(|x| d.add_to_fn(x));
            let want = want.map(|w| s::flush_epsilon(&w, s::DEFAULT_EPSILON));
            st.record(op, got == want, || format!("got={got:?} want={want:?} {}", ctx(arg)));
        }
    });
}

type BinSpec = fn(&AddFn, &AddFn) -> AddFn;
type GenFn = fn(&mut Rng, usize, usize) -> AddFn;

fn check_add_apply_ops<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    let table: Vec<(&str, AddOp, BinSpec, GenFn)> = vec![
        ("add_plus", AddOp::Plus, s::add_plus, gen_general),
        ("add_times", AddOp::Times, s::add_times, gen_inf),
        ("add_threshold", AddOp::Threshold, s::add_threshold, gen_inf),
        ("add_set_nz", AddOp::SetNZ, s::add_set_nz, gen_inf),
        ("add_divide", AddOp::Divide, s::add_divide, gen_general),
        ("add_minus", AddOp::Minus, s::add_minus, gen_inf),
        ("add_minimum", AddOp::Minimum, s::add_minimum, gen_inf),
        ("add_maximum", AddOp::Maximum, s::add_maximum, gen_inf),
        ("add_one_zero_maximum", AddOp::OneZeroMaximum, s::add_one_zero_maximum, gen_inf),
        ("add_diff", AddOp::Diff, s::add_diff, gen_inf),
        ("add_or", AddOp::Or, s::add_or, gen_01),
        ("add_nand", AddOp::Nand, s::add_nand, gen_01),
        ("add_nor", AddOp::Nor, s::add_nor, gen_01),
        ("add_xor", AddOp::Xor, s::add_xor, gen_01),
        ("add_xnor", AddOp::Xnor, s::add_xnor, gen_01),
    ];
    for (name, op, spec_fn, g) in table {
        for_cases::<I>(cfg, st, name, 0, cfg.nmax, |_| 0, |d, r, st, tag| {
            let n = d.nvars();
            let case = case_of(tag);
            let f = g(r, n, case);
            // half of the time, g shares structure with f
            let gg = if r.chance(0.3) { f.clone() } else { g(r, n, case + 3) };
            let (hf, hg) = (d.add_from_fn(&f), d.add_from_fn(&gg));
            let res = d.add_apply(op, hf, hg);
            let want = spec_fn(&f, &gg);
            let eq: fn(&AddFn, &AddFn) -> bool = if op == AddOp::Divide { close } else { same };
            record_add(d, st, name, res, &want, eq, || format!("{tag} f={f:?} g={gg:?}"));
            if name == "add_plus" {
                // the generic entry point, recorded once per case
                let res = d.add_apply(AddOp::Plus, hg, hf);
                record_add(d, st, "add_apply", res, &s::add_apply(|a, b| a + b, &gg, &f), same, || tag.to_string());
            }
        });
    }
    // agreement depends on the background value
    for_cases::<I>(cfg, st, "add_agreement", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let case = case_of(tag);
        let f = gen_inf(r, n, case);
        let g = if r.chance(0.3) { f.map(|v| if v > 1.0 { v + 1.0 } else { v }) } else { gen_inf(r, n, case + 3) };
        let (hf, hg) = (d.add_from_fn(&f), d.add_from_fn(&g));
        let bg = d.add_background();
        let res = d.add_apply(AddOp::Agreement, hf, hg);
        record_add(d, st, "add_agreement", res, &s::add_agreement(&f, &g, bg), same, || format!("{tag} f={f:?} g={g:?} bg={bg}"));
    });
}

fn check_add_monadic<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_monadic_apply", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = gen_pos(r, n, case_of(tag));
        let hf = d.add_from_fn(&f);
        let res = d.add_monadic_apply(AddMonadicOp::Log, hf);
        record_add(d, st, "add_log", res, &s::add_log(&f), close, || format!("{tag} f={f:?}"));
        let res = d.add_monadic_apply(AddMonadicOp::Log, hf);
        record_add(d, st, "add_monadic_apply", res, &s::add_monadic_apply(f64::ln, &f), close, || format!("{tag} f={f:?}"));
    });
}

fn check_add_find<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_find_max", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = gen_inf(r, n, case_of(tag));
        let hf = d.add_from_fn(&f);
        let res = d.add_find_max(hf);
        record_add(d, st, "add_find_max", res, &s::add_find_max(&f), same, || format!("{tag} f={f:?}"));
        let res = d.add_find_min(hf);
        record_add(d, st, "add_find_min", res, &s::add_find_min(&f), same, || format!("{tag} f={f:?}"));
    });
}

fn check_add_ith_bit<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_ith_bit", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = gen_int(r, n, case_of(tag));
        let bit = r.below(7) as u32;
        let hf = d.add_from_fn(&f);
        let res = d.add_ith_bit(hf, bit);
        record_add(d, st, "add_ith_bit", res, &s::add_ith_bit(&f, bit), same, || format!("{tag} bit={bit} f={f:?}"));
        let res = d.add_bdd_ith_bit(hf, bit).map(|x| d.bdd_to_tt(x));
        let want = s::add_bdd_ith_bit(&f, bit);
        st.record("add_bdd_ith_bit", res.as_ref() == Some(&want), || format!("{tag} bit={bit} f={f:?} got={res:?} want={want:?}"));
    });
}

fn check_add_scalar_inverse<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_scalar_inverse", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = gen_general(r, n, case_of(tag));
        let eps = *r.pick(&[1e-9, 0.25, 0.5, 1.0, 1.5]);
        let (hf, he) = (d.add_from_fn(&f), d.add_const(eps));
        let got = d.add_scalar_inverse(hf, he).map(|x| d.add_to_fn(x));
        let want = s::add_scalar_inverse(&f, eps);
        let ok = match (&got, &want) {
            (None, None) => true,
            (Some(a), Some(b)) => close(a, b),
            _ => false,
        };
        st.record("add_scalar_inverse", ok, || format!("{tag} eps={eps} f={f:?} got={got:?} want={want:?}"));
    });
}

fn check_add_ite<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_ite", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let case = case_of(tag);
        let (f, g, h) = (gen_01(r, n, case), gen_general(r, n, case), gen_general(r, n, case + 1));
        let (hf, hg, hh) = (d.add_from_fn(&f), d.add_from_fn(&g), d.add_from_fn(&h));
        let res = d.add_ite_op(hf, hg, hh);
        record_add(d, st, "add_ite", res, &s::add_ite(&f, &g, &h), same, || format!("{tag} f={f:?} g={g:?} h={h:?}"));
    });
}

fn read_maybe<I: AddOps>(d: &I, x: MaybeConst<I::Add>) -> Option<AddFn> {
    match x {
        MaybeConst::NonConstant => None,
        MaybeConst::Dd(h) => Some(d.add_to_fn(h)),
    }
}

fn check_add_ite_constant<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_ite_constant", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let case = case_of(tag);
        let f = gen_01(r, n, case);
        // shapes that often make ITE(f,g,h) constant: g constant c on f, h = c off f
        let c = gen::small_value(r);
        let (g, h) = match r.below(4) {
            0 => (AddFn::constant(n, c), AddFn::constant(n, c)),
            1 => {
                let g = gen_general(r, n, case);
                (AddFn::from_fn(n, |m| if f.get(m) == 1.0 { c } else { g.get(m) }), AddFn::constant(n, c))
            }
            2 => {
                let g = gen_general(r, n, case);
                (g.clone(), g)
            }
            _ => (gen_general(r, n, case), gen_general(r, n, case + 2)),
        };
        let (hf, hg, hh) = (d.add_from_fn(&f), d.add_from_fn(&g), d.add_from_fn(&h));
        let res = d.add_ite_constant(hf, hg, hh);
        let got = read_maybe(d, res);
        let ok = s::add_ite_constant_ok(&f, &g, &h, got.as_ref());
        st.record("add_ite_constant", ok, || format!("{tag} f={f:?} g={g:?} h={h:?} got={got:?} (None = DD_NON_CONSTANT)"));
    });
}

fn check_add_eval_const<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_eval_const", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let case = case_of(tag);
        let f = gen_01(r, n, case);
        let g0 = gen_general(r, n, case + 1);
        let c = gen::small_value(r);
        let g = if r.chance(0.5) { AddFn::from_fn(n, |m| if f.get(m) == 1.0 { c } else { g0.get(m) }) } else { g0 };
        let (hf, hg) = (d.add_from_fn(&f), d.add_from_fn(&g));
        let bg = d.add_background();
        let res = d.add_eval_const(hf, hg);
        let got = read_maybe(d, res);
        let ok = s::add_eval_const_ok(&f, &g, bg, got.as_ref());
        // f identically 0 with a constant g: C returns g, not the background (A-10)
        let op = if f.as_const() == Some(0.0) && g.as_const().is_some() { "add_eval_const@f_zero" } else { "add_eval_const" };
        st.record(op, ok, || format!("{tag} f={f:?} g={g:?} got={got:?} (None = DD_NON_CONSTANT)"));
    });
}

fn check_add_cmpl<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_cmpl", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = gen_general(r, n, case_of(tag));
        let hf = d.add_from_fn(&f);
        let res = d.add_cmpl(hf);
        record_add(d, st, "add_cmpl", res, &s::add_cmpl(&f), same, || format!("{tag} f={f:?}"));
    });
}

fn check_add_leq<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_leq", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let case = case_of(tag);
        let f = gen_inf(r, n, case);
        let g = match r.below(3) {
            0 => AddFn::from_fn(n, |m| f.get(m) + *r.pick(&[0.0, 0.5, 1.0])),
            1 => f.clone(),
            _ => gen_inf(r, n, case + 1),
        };
        let (hf, hg) = (d.add_from_fn(&f), d.add_from_fn(&g));
        let got = d.add_leq(hf, hg);
        let want = s::add_leq(&f, &g);
        st.record("add_leq", got == want, || format!("{tag} f={f:?} g={g:?} got={got} want={want}"));
    });
}

fn check_add_negate<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_negate", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = gen_inf(r, n, case_of(tag));
        let hf = d.add_from_fn(&f);
        let res = d.add_negate(hf);
        record_add(d, st, "add_negate", res, &s::add_negate(&f), same, || format!("{tag} f={f:?}"));
    });
}

fn check_add_round_off<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases_fresh::<I>(cfg, st, "add_round_off", 0, cfg.nmax, |d, r, st, tag| {
        let n = d.nvars();
        let vals = [0.123, 0.5, -1.25, 2.0, 3.14159, -0.875, 7.777, 10.01];
        let f = AddFn::from_fn(n, |_| *r.pick(&vals));
        let hf = d.add_from_fn(&f);
        // fresh manager per case; then a second N on the same f (A-11: N is not in the cache key)
        let n1 = r.range(0, 3) as i32;
        let res = d.add_round_off(hf, n1).map(|x| d.add_to_fn(x));
        let ok = res.as_ref().is_some_and(|g| s::add_round_off_ok(&f, n1, g));
        st.record("add_round_off", ok, || format!("{tag} N={n1} f={f:?} got={res:?}"));
        let n2 = (n1 + 1 + r.below(2) as i32) % 4;
        let res2 = d.add_round_off(hf, n2).map(|x| d.add_to_fn(x));
        let ok2 = res2.as_ref().is_some_and(|g| s::add_round_off_ok(&f, n2, g));
        st.record("add_round_off@second_n", ok2, || {
            format!("{tag} f={f:?}: RoundOff(f,{n1}) = {res:?}, then RoundOff(f,{n2}) = {res2:?}")
        });
    });
}

fn check_add_walsh<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_walsh", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let k = r.below(n as u64 / 2 + 1) as usize;
        let vs = distinct_vars(r, n, 2 * k);
        let (x, y) = (vs[..k].to_vec(), vs[k..].to_vec());
        let res = d.add_walsh(&x, &y);
        record_add(d, st, "add_walsh", res, &s::add_walsh(n, &x, &y), same, || format!("{tag} x={x:?} y={y:?}"));
    });
}

fn check_add_residue<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_residue", 1, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let bits = r.range(1, n as i64) as usize;
        let top = r.below((n - bits + 1) as u64) as usize;
        let m = r.range(2, 7) as u32;
        let options = r.below(4) as i32;
        let res = d.add_residue(bits, m, options, top);
        let op = if options & s::RESIDUE_TC != 0 { "add_residue@tc" } else { "add_residue" };
        record_add(d, st, op, res, &s::add_residue(n, bits, m, options, top), same, || {
            format!("{tag} bits={bits} m={m} options={options} top={top}")
        });
    });
}

fn matrix_inputs(r: &mut Rng, n: usize, case: usize, g: GenFn) -> (AddFn, AddFn, Vec<usize>) {
    // random partition of the variables into x (rows), z (summation), y (columns)
    let p = r.perm(n);
    let nz = r.below(n as u64 + 1) as usize;
    let nx = r.below((n - nz) as u64 + 1) as usize;
    let z: Vec<usize> = p[..nz].to_vec();
    let x: Vec<usize> = p[nz..nz + nx].to_vec();
    let y: Vec<usize> = p[nz + nx..].to_vec();
    let mz = z.iter().fold(0u32, |m, &i| m | 1 << i);
    let mx = x.iter().fold(0u32, |m, &i| m | 1 << i);
    let my = y.iter().fold(0u32, |m, &i| m | 1 << i);
    let (a, b) = (g(r, n, case), g(r, n, case + 1));
    if r.chance(0.8) {
        (restrict_support(&a, mx | mz), restrict_support(&b, mz | my), z)
    } else {
        // inputs that depend on all variables (outside the documented assumption)
        (a, b, z)
    }
}

fn check_add_matmul<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases_fresh::<I>(cfg, st, "add_matrix_multiply", 0, cfg.nmax_slow, |d, r, st, tag| {
        let n = d.nvars();
        let (a, b, z) = matrix_inputs(r, n, case_of(tag), gen_general);
        let (ha, hb) = (d.add_from_fn(&a), d.add_from_fn(&b));
        let want = s::add_matrix_multiply(&a, &b, &z);
        let res = d.add_matrix_multiply(ha, hb, &z);
        record_add(d, st, "add_matrix_multiply", res, &want, same, || format!("{tag} A={a:?} B={b:?} z={z:?}"));
        // same A, B with another set of summation variables in the same manager
        // (A-14: z is not part of C's cache key)
        let z2: Vec<usize> = (0..n).filter(|_| r.chance(0.5)).collect();
        let res = d.add_matrix_multiply(ha, hb, &z2);
        let want2 = s::add_matrix_multiply(&a, &b, &z2);
        record_add(d, st, "add_matrix_multiply@reuse", res, &want2, same, || {
            format!("{tag} A={a:?} B={b:?} first z={z:?}, then z={z2:?}")
        });
        let res = d.add_times_plus(ha, hb, &z);
        record_add(d, st, "add_times_plus", res, &s::add_times_plus(&a, &b, &z), same, || format!("{tag} A={a:?} B={b:?} z={z:?}"));
    });
}

fn check_add_triangle<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_triangle", 0, cfg.nmax_slow, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let (f, g, z) = matrix_inputs(r, n, case_of(tag), gen_plus_inf);
        let (hf, hg) = (d.add_from_fn(&f), d.add_from_fn(&g));
        let res = d.add_triangle(hf, hg, &z);
        record_add(d, st, "add_triangle", res, &s::add_triangle(&f, &g, &z), same, || format!("{tag} f={f:?} g={g:?} z={z:?}"));
    });
}

fn check_add_outer_sum<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_outer_sum", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let case = case_of(tag);
        let m = gen_plus_inf(r, n, case);
        // r on row variables, c on column variables (documented use), sometimes arbitrary
        let rows = r.mask(n, 0.5);
        let (mut rv, mut cv) = (gen_plus_inf(r, n, case + 1), gen_plus_inf(r, n, case + 2));
        if r.chance(0.7) {
            rv = restrict_support(&rv, rows);
            cv = restrict_support(&cv, !rows & ((1u32 << n) - 1));
        }
        let (hm, hr, hc) = (d.add_from_fn(&m), d.add_from_fn(&rv), d.add_from_fn(&cv));
        let res = d.add_outer_sum(hm, hr, hc);
        record_add(d, st, "add_outer_sum", res, &s::add_outer_sum(&m, &rv, &cv), same, || {
            format!("{tag} M={m:?} r={rv:?} c={cv:?}")
        });
    });
}

fn check_add_bridge<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_bdd_threshold", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = gen_inf(r, n, case_of(tag));
        let v = *r.pick(&[-1.0, 0.0, 0.5, 1.0, 2.0, 3.0, f64::INFINITY]);
        let u = v + *r.pick(&[0.0, 1.0, 2.5]);
        let hf = d.add_from_fn(&f);
        let rec = |d: &mut I, st: &mut Stats, op: &str, res: Option<I::Bdd>, want: Tt| {
            let got = res.map(|x| d.bdd_to_tt(x));
            st.record(op, got.as_ref() == Some(&want), || format!("{tag} f={f:?} v={v} u={u} got={got:?} want={want:?}"));
        };
        let res = d.add_bdd_threshold(hf, v);
        rec(d, st, "add_bdd_threshold", res, s::add_bdd_threshold(&f, v));
        let res = d.add_bdd_strict_threshold(hf, v);
        rec(d, st, "add_bdd_strict_threshold", res, s::add_bdd_strict_threshold(&f, v));
        let res = d.add_bdd_interval(hf, v, u);
        rec(d, st, "add_bdd_interval", res, s::add_bdd_interval(&f, v, u));
        let res = d.add_bdd_pattern(hf);
        rec(d, st, "add_bdd_pattern", res, s::add_bdd_pattern(&f));
    });
}

fn check_bdd_to_add<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "bdd_to_add", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let t = gen::tt(r, n);
        let b = d.bdd_from_tt(&t);
        let res = d.bdd_to_add(b);
        record_add(d, st, "bdd_to_add", res, &s::bdd_to_add(&t), same, || format!("{tag} f={t:?}"));
    });
}

fn check_add_compose<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_compose", 1, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let case = case_of(tag);
        let f = gen_general(r, n, case);
        let g = gen_01(r, n, case + 1);
        let v = r.below(n as u64) as usize;
        let (hf, hg) = (d.add_from_fn(&f), d.add_from_fn(&g));
        let res = d.add_compose(hf, hg, v);
        record_add(d, st, "add_compose", res, &s::add_compose(&f, &g, v), same, || format!("{tag} f={f:?} g={g:?} v={v}"));
    });
}

fn check_add_permute<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_permute", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = gen_general(r, n, case_of(tag));
        let p = r.perm(n);
        let hf = d.add_from_fn(&f);
        let res = d.add_permute(hf, &p);
        record_add(d, st, "add_permute", res, &s::add_permute(&f, &p), same, || format!("{tag} f={f:?} permut={p:?}"));
        let k = r.below(n as u64 / 2 + 1) as usize;
        let vs = distinct_vars(r, n, 2 * k);
        let (x, y) = (vs[..k].to_vec(), vs[k..].to_vec());
        let res = d.add_swap_variables(hf, &x, &y);
        record_add(d, st, "add_swap_variables", res, &s::add_swap_variables(&f, &x, &y), same, || {
            format!("{tag} f={f:?} x={x:?} y={y:?}")
        });
    });
}

/// A vector of 0-1 ADDs, one per variable; each entry is the projection function with
/// probability 1/2.
fn gen_vector01(r: &mut Rng, n: usize) -> Vec<AddFn> {
    (0..n)
        .map(|i| {
            if r.chance(0.5) {
                AddFn::var(n, i)
            } else {
                let k = 3 + r.below(5) as usize;
                gen_01(r, n, k)
            }
        })
        .collect()
}

fn check_add_vector_compose<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_vector_compose", 0, cfg.nmax_slow, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = gen_general(r, n, case_of(tag));
        let v = gen_vector01(r, n);
        let hf = d.add_from_fn(&f);
        let hv: Vec<I::Add> = v.iter().map(|x| d.add_from_fn(x)).collect();
        let res = d.add_vector_compose(hf, &hv);
        record_add(d, st, "add_vector_compose", res, &s::add_vector_compose(&f, &v), same, || format!("{tag} f={f:?} vector={v:?}"));
    });
}

fn check_add_non_sim_compose<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases_fresh::<I>(cfg, st, "add_non_sim_compose", 0, cfg.nmax_slow, |d, r, st, tag| {
        let n = d.nvars();
        let f = gen_general(r, n, case_of(tag));
        let v = gen_vector01(r, n);
        let hf = d.add_from_fn(&f);
        let hv: Vec<I::Add> = v.iter().map(|x| d.add_from_fn(x)).collect();
        let order = d.order();
        let res = d.add_non_sim_compose(hf, &hv);
        record_add(d, st, "add_non_sim_compose", res, &s::add_non_sim_compose(&f, &v, &order), same, || {
            format!("{tag} f={f:?} vector={v:?}")
        });
    });
}

fn check_add_general_vector_compose<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_general_vector_compose", 0, cfg.nmax_slow, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = gen_general(r, n, case_of(tag));
        let mut on = Vec::new();
        let mut off = Vec::new();
        for i in 0..n {
            match r.below(3) {
                0 => {
                    on.push(AddFn::var(n, i));
                    off.push(AddFn::var(n, i).map(|v| 1.0 - v));
                }
                1 => {
                    let g = gen_01(r, n, 4);
                    off.push(g.map(|v| 1.0 - v));
                    on.push(g);
                }
                _ => {
                    on.push(gen::add(r, n));
                    off.push(gen::add(r, n));
                }
            }
        }
        let hf = d.add_from_fn(&f);
        let hon: Vec<I::Add> = on.iter().map(|x| d.add_from_fn(x)).collect();
        let hoff: Vec<I::Add> = off.iter().map(|x| d.add_from_fn(x)).collect();
        let order = d.order();
        let res = d.add_general_vector_compose(hf, &hon, &hoff);
        let want = s::add_general_vector_compose(&f, &on, &off, &order);
        record_add(d, st, "add_general_vector_compose", res, &want, same, || format!("{tag} f={f:?} on={on:?} off={off:?}"));
    });
}

fn check_add_constrain<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_constrain", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let case = case_of(tag);
        let f = if r.chance(0.2) { gen_01(r, n, case) } else { gen_general(r, n, case) };
        let c = if r.chance(0.1) { f.clone() } else { gen_01(r, n, case + 1) };
        let c = if c.is_01() { c } else { gen_01(r, n, 3) };
        let (hf, hc) = (d.add_from_fn(&f), d.add_from_fn(&c));
        let order = d.order();
        let res = d.add_constrain(hf, hc);
        record_add(d, st, "add_constrain", res, &s::add_constrain(&f, &c, &order), same, || format!("{tag} f={f:?} c={c:?}"));
    });
}

fn check_add_restrict<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    if I::UNPORTED.contains(&"add_restrict") {
        return;
    }
    for_cases::<I>(cfg, st, "add_restrict", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let case = case_of(tag);
        let f = gen_general(r, n, case);
        let c = gen_01(r, n, case + 1);
        let (hf, hc) = (d.add_from_fn(&f), d.add_from_fn(&c));
        let order = d.order();
        let res = d.add_restrict(hf, hc).map(|x| d.add_to_fn(x));
        let ok = res.as_ref().is_some_and(|g| s::add_restrict_ok(&f, &c, g, &order));
        st.record("add_restrict", ok, || format!("{tag} f={f:?} c={c:?} got={res:?}"));
    });
}

fn check_add_xeqy<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_xeqy", 2, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let k = r.range(1, n as i64 / 2) as usize;
        let vs = distinct_vars(r, n, 2 * k);
        let (x, y) = (vs[..k].to_vec(), vs[k..].to_vec());
        let res = d.add_xeqy(&x, &y);
        record_add(d, st, "add_xeqy", res, &s::add_xeqy(n, &x, &y), same, || format!("{tag} x={x:?} y={y:?}"));
    });
}

fn check_add_hamming<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_hamming", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let k = r.below(n as u64 / 2 + 1) as usize;
        let vs = distinct_vars(r, n, 2 * k);
        let (x, y) = (vs[..k].to_vec(), vs[k..].to_vec());
        let res = d.add_hamming(&x, &y);
        record_add(d, st, "add_hamming", res, &s::add_hamming(n, &x, &y), same, || format!("{tag} x={x:?} y={y:?}"));
    });
}

fn check_equal_sup_norm<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases_fresh::<I>(cfg, st, "equal_sup_norm", 0, cfg.nmax, |d, r, st, tag| {
        let n = d.nvars();
        let f = gen_general(r, n, case_of(tag));
        let g = match r.below(3) {
            0 => f.clone(),
            1 => AddFn::from_fn(n, |m| f.get(m) + *r.pick(&[0.0, 0.25, 0.5])),
            _ => gen_general(r, n, 9),
        };
        let max_diff = f.values().iter().zip(g.values()).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        let tol = *r.pick(&[0.0, 0.1, 0.25, 0.3, 0.5, 0.75, 1.0, 2.0]);
        let (hf, hg) = (d.add_from_fn(&f), d.add_from_fn(&g));
        let got = d.equal_sup_norm(hf, hg, tol);
        let want = s::equal_sup_norm(&f, &g, tol);
        // the documented boundary (sup norm exactly equal to the tolerance) is recorded
        // separately: C uses a strict comparison there (A-23)
        let op = if max_diff == tol && max_diff > 0.0 { "equal_sup_norm@boundary" } else { "equal_sup_norm" };
        st.record(op, got == want, || format!("{tag} f={f:?} g={g:?} tol={tol} got={got} want={want}"));
        // a second comparison of the same pair with a smaller tolerance (A-23: the
        // tolerance is not part of C's cache key; only successes are cached)
        let tol2 = tol / 2.0;
        let got2 = d.equal_sup_norm(hf, hg, tol2);
        let want2 = s::equal_sup_norm(&f, &g, tol2);
        let boundary2 = max_diff == tol2 && max_diff > 0.0;
        if !boundary2 {
            st.record("equal_sup_norm@reuse", got2 == want2, || {
                format!("{tag} f={f:?} g={g:?} first tol={tol} -> {got}, then tol={tol2} -> {got2}, want {want2}")
            });
        }
    });
}

fn check_add_compute_cube<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "add_compute_cube", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let k = r.below(n as u64 + 1) as usize;
        let vars = distinct_vars(r, n, k);
        let phase: Option<Vec<bool>> = if r.chance(0.3) { None } else { Some((0..k).map(|_| r.chance(0.5)).collect()) };
        let res = d.add_compute_cube(&vars, phase.as_deref());
        record_add(d, st, "add_compute_cube", res, &s::add_compute_cube(n, &vars, phase.as_deref()), same, || {
            format!("{tag} vars={vars:?} phase={phase:?}")
        });
    });
}

fn check_eval_add<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases::<I>(cfg, st, "eval_add", 0, cfg.nmax, |_| 0, |d, r, st, tag| {
        let n = d.nvars();
        let f = gen_inf(r, n, case_of(tag));
        let hf = d.add_from_fn(&f);
        for _ in 0..4 {
            let m = r.below(1 << n) as u32;
            let got = d.eval_add(hf, m);
            let want = s::eval_add(&f, m);
            st.record("eval_add", got == want, || format!("{tag} f={f:?} m={m} got={got} want={want}"));
        }
    });
}

fn check_add_counts<I: AddOps>(cfg: &Cfg, st: &mut Stats) {
    for_cases_fresh::<I>(cfg, st, "count_minterm_add", 0, cfg.nmax, |d, r, st, tag| {
        let n = d.nvars();
        let f = gen_general(r, n, case_of(tag));
        let hf = d.add_from_fn(&f);
        let order = d.order();
        let bg = d.add_background();
        let nv = n + r.below(3) as usize;
        let got = d.count_minterm_add(hf, nv);
        let want = s::count_minterm_add(&f, nv, bg);
        st.record("count_minterm_add", got == want, || format!("{tag} nvars={nv} got={got} want={want} f={f:?}"));
        let got = d.count_path_add(hf);
        let want = s::count_path_add(&f, &order);
        st.record("count_path_add", got == want, || format!("{tag} f={f:?} got={got} want={want}"));
        let got = d.count_paths_to_non_zero_add(hf);
        let want = s::count_paths_to_non_zero_add(&f, &order);
        st.record("count_paths_to_non_zero_add", got == want, || format!("{tag} got={got} want={want} f={f:?}"));
        let got = d.count_leaves_add(hf);
        let want = s::count_leaves_add(&f);
        st.record("count_leaves_add", got == want, || format!("{tag} f={f:?} got={got} want={want}"));
        // after a CountMinterm, the constant 0 must still be the arithmetic zero and a
        // freshly built copy of f must count the same (A-22: C leaves tiny constants)
        let z = d.add_const(0.0);
        let zv = d.add_to_fn(z);
        let h2 = d.add_from_fn(&f);
        let again = d.count_minterm_add(h2, nv);
        let want = s::count_minterm_add(&f, nv, bg);
        st.record("count_minterm_add@constant_table", zv == AddFn::constant(n, 0.0) && again == want, || {
            format!("{tag} after CountMinterm: addConst(0.0) reads {zv:?}; recount of a rebuilt f = {again}, want {want}; f={f:?}")
        });
    });
}

/// A deterministic reproducer of the CountMinterm constant-table pollution (A-22):
/// `f = (x0 + x1) · g(x4..x7)` with `g` true on 9 of its 16 minterms, `n = 8`.
fn check_count_minterm_pollution<I: AddOps>(_cfg: &Cfg, st: &mut Stats) {
    let n = 8;
    let mut d = I::new(n, 0);
    let g = |m: u32| ((m >> 4) & 15) < 9;
    let f = AddFn::from_fn(n, |m| if m & 3 != 0 && g(m) { 1.0 } else { 0.0 });
    let hf = d.add_from_fn(&f);
    let first = d.count_minterm_add(hf, n);
    let z = d.add_const(0.0);
    let zv = d.add_to_fn(z);
    let h2 = d.add_from_fn(&f);
    let second = d.count_minterm_add(h2, n);
    let want = s::count_minterm_add(&f, n, 0.0);
    st.record("count_minterm_add@constant_table", first == want && second == want && zv == AddFn::constant(n, 0.0), || {
        format!("[reproducer] CountMinterm(f,8) = {first}, then addConst(0.0) reads {:?}, CountMinterm(rebuilt f,8) = {second}; want {want}", zv.as_const())
    });
}
