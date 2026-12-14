//! Port of class `ADD`.

use std::io::Write;

use super::{Abdd, Bdd, Cudd, DdHandle, Result};
use crate::cudd::add_apply::{DdAop, DdMaop};
use crate::cudd::apa::DdApaNumber;
use crate::cudd::cudd_h::{CuddValueType, CUDD_OUT_OF_MEM};
use crate::cudd::cudd_int::{DdManager, DdNode, DD_NON_CONSTANT};
use crate::cudd::util_g1::LongDouble;

/// Port of class `ADD`: an algebraic decision diagram that owns one reference to
/// its node.
///
/// Arithmetic operators: `+` (`Cudd_addPlus`), `*` (`Cudd_addTimes`), binary `-`
/// (`Cudd_addMinus`), unary `-` (`Cudd_addNegate`). Logical operators on 0-1 ADDs:
/// `&` (times), `|` (`Cudd_addOr`), `!` (`Cudd_addCmpl`, C++ `~`). `f <= g` is
/// `Cudd_addLeq`.
pub struct Add {
    pub(crate) mgr: Cudd,
    pub(crate) node: DdNode,
}

impl_dd!(
    Add,
    "Add",
    false,
    #[doc(alias = "ABDD::~ABDD")],
    #[doc(alias = "ADD::operator=")],
    #[doc(alias = "ABDD::operator==", alias = "ABDD::operator!=")]
);
impl_abdd!(Add);

impl Abdd for Add {
    fn wrap_node(mgr: &Cudd, node: DdNode) -> Add {
        Add::wrap(mgr, node)
    }
    fn compute_cube_raw(dd: &mut DdManager, vars: &[DdNode], phase: Option<&[i32]>) -> Option<DdNode> {
        dd.add_compute_cube(vars, phase, vars.len() as i32)
    }
}

fn nodes(v: &[Add]) -> Vec<DdNode> {
    v.iter().map(|b| b.node).collect()
}

impl Add {
    fn op1(&self, f: impl FnOnce(&mut DdManager, DdNode) -> Option<DdNode>) -> Result<Add> {
        let r = self.mgr.with(|dd| f(dd, self.node));
        self.mk(r)
    }

    fn op2(&self, g: &Add, f: impl FnOnce(&mut DdManager, DdNode, DdNode) -> Option<DdNode>) -> Result<Add> {
        self.mgr.check_same(&g.mgr)?;
        let r = self.mgr.with(|dd| f(dd, self.node, g.node));
        self.mk(r)
    }

    fn to_bdd(&self, f: impl FnOnce(&mut DdManager, DdNode) -> Option<DdNode>) -> Result<Bdd> {
        let r = self.mgr.with(|dd| f(dd, self.node));
        let n = self.mgr.check(r)?;
        Ok(Bdd::wrap(&self.mgr, n))
    }

    /// `Err(InvalidArg)` unless every entry is a non-constant, regular
    /// node: C reads `v[i]->index` (a tagged pointer if complemented,
    /// `CUDD_CONST_INDEX` for a constant, which then indexes `perm`).
    fn check_index_vec(&self, v: &[Add]) -> Result<()> {
        let ok = self.mgr.with(|dd| v.iter().all(|x| !x.node.is_complement() && dd.is_constant(x.node) == 0));
        self.mgr.require(ok)
    }

    fn check_vec(&self, v: &[Add]) -> Result<()> {
        for b in v {
            self.mgr.check_same(&b.mgr)?;
        }
        Ok(())
    }

    /// `Cudd_addApply(mgr, op, self, g)`.
    pub(crate) fn apply(&self, op: DdAop, g: &Add) -> Result<Add> {
        self.op2(g, |dd, f, g| dd.add_apply(op, f, g))
    }

    /// Port of `ADD::IsZero`: whether this is the ADD constant 0.
    #[doc(alias = "ADD::IsZero")]
    pub fn is_zero(&self) -> bool {
        self.mgr.with(|dd| self.node == dd.read_zero())
    }

    /// Port of `ADD::ExistAbstract`: sums out the variables of `cube`.
    #[doc(alias = "ADD::ExistAbstract")]
    pub fn exist_abstract(&self, cube: &Add) -> Result<Add> {
        self.op2(cube, |dd, f, c| dd.add_exist_abstract(f, c))
    }

    /// Port of `ADD::UnivAbstract`: multiplies out the variables of `cube`.
    #[doc(alias = "ADD::UnivAbstract")]
    pub fn univ_abstract(&self, cube: &Add) -> Result<Add> {
        self.op2(cube, |dd, f, c| dd.add_univ_abstract(f, c))
    }

    /// Port of `ADD::OrAbstract`.
    #[doc(alias = "ADD::OrAbstract")]
    pub fn or_abstract(&self, cube: &Add) -> Result<Add> {
        self.op2(cube, |dd, f, c| dd.add_or_abstract(f, c))
    }

    /// Port of `ADD::Plus` (`Cudd_addPlus`).
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::new();
    /// let x = mgr.add_var(0)?; // 0/1-valued
    /// let f = x.plus(&mgr.constant(2.0)?)?; // the operator form is &x + &two
    /// assert_eq!(f.eval(&[0])?.value(), Some(2.0));
    /// assert_eq!(f.eval(&[1])?.value(), Some(3.0));
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "ADD::Plus")]
    pub fn plus(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Plus, g)
    }

    /// Port of `ADD::Times` (`Cudd_addTimes`).
    #[doc(alias = "ADD::Times")]
    pub fn times(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Times, g)
    }

    /// Port of `ADD::Threshold` (`Cudd_addThreshold`).
    #[doc(alias = "ADD::Threshold")]
    pub fn threshold(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Threshold, g)
    }

    /// Port of `ADD::SetNZ` (`Cudd_addSetNZ`).
    #[doc(alias = "ADD::SetNZ")]
    pub fn set_nz(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::SetNZ, g)
    }

    /// Port of `ADD::Divide` (`Cudd_addDivide`).
    #[doc(alias = "ADD::Divide")]
    pub fn divide(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Divide, g)
    }

    /// Port of `ADD::Minus` (`Cudd_addMinus`).
    #[doc(alias = "ADD::Minus")]
    pub fn minus(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Minus, g)
    }

    /// Port of `ADD::Minimum` (`Cudd_addMinimum`).
    #[doc(alias = "ADD::Minimum")]
    pub fn minimum(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Minimum, g)
    }

    /// Port of `ADD::Maximum` (`Cudd_addMaximum`).
    #[doc(alias = "ADD::Maximum")]
    pub fn maximum(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Maximum, g)
    }

    /// Port of `ADD::OneZeroMaximum` (`Cudd_addOneZeroMaximum`).
    #[doc(alias = "ADD::OneZeroMaximum")]
    pub fn one_zero_maximum(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::OneZeroMaximum, g)
    }

    /// Port of `ADD::Diff` (`Cudd_addDiff`).
    #[doc(alias = "ADD::Diff")]
    pub fn diff(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Diff, g)
    }

    /// Port of `ADD::Agreement` (`Cudd_addAgreement`).
    #[doc(alias = "ADD::Agreement")]
    pub fn agreement(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Agreement, g)
    }

    /// Port of `ADD::Or` (`Cudd_addOr`).
    #[doc(alias = "ADD::Or")]
    pub fn or(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Or, g)
    }

    /// Port of `ADD::Nand` (`Cudd_addNand`).
    #[doc(alias = "ADD::Nand")]
    pub fn nand(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Nand, g)
    }

    /// Port of `ADD::Nor` (`Cudd_addNor`).
    #[doc(alias = "ADD::Nor")]
    pub fn nor(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Nor, g)
    }

    /// Port of `ADD::Xor` (`Cudd_addXor`).
    #[doc(alias = "ADD::Xor")]
    pub fn xor(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Xor, g)
    }

    /// Port of `ADD::Xnor` (`Cudd_addXnor`).
    #[doc(alias = "ADD::Xnor")]
    pub fn xnor(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Xnor, g)
    }

    /// Port of `ADD::Log` (`Cudd_addMonadicApply(Cudd_addLog)`): the natural
    /// logarithm of every leaf.
    #[doc(alias = "ADD::Log")]
    pub fn log(&self) -> Result<Add> {
        self.op1(|dd, f| dd.add_monadic_apply(DdMaop::Log, f))
    }

    /// Port of `ADD::FindMax`: the largest leaf.
    #[doc(alias = "ADD::FindMax")]
    pub fn find_max(&self) -> Result<Add> {
        self.op1(|dd, f| dd.add_find_max(f))
    }

    /// Port of `ADD::FindMin`: the smallest leaf.
    #[doc(alias = "ADD::FindMin")]
    pub fn find_min(&self) -> Result<Add> {
        self.op1(|dd, f| dd.add_find_min(f))
    }

    /// Port of `ADD::IthBit`.
    #[doc(alias = "ADD::IthBit")]
    pub fn ith_bit(&self, bit: i32) -> Result<Add> {
        self.op1(|dd, f| dd.add_ith_bit(f, bit))
    }

    /// Port of `ADD::ScalarInverse`.
    #[doc(alias = "ADD::ScalarInverse")]
    pub fn scalar_inverse(&self, epsilon: &Add) -> Result<Add> {
        self.op2(epsilon, |dd, f, e| dd.add_scalar_inverse(f, e))
    }

    /// Port of `ADD::Ite` (`Cudd_addIte`).
    #[doc(alias = "ADD::Ite")]
    pub fn ite(&self, g: &Add, h: &Add) -> Result<Add> {
        self.mgr.check_same(&g.mgr)?;
        self.mgr.check_same(&h.mgr)?;
        let ok = self.mgr.with(|dd| super::is_01_add(dd, self.node));
        self.mgr.require(ok)?;
        let r = self.mgr.with(|dd| dd.add_ite(self.node, g.node, h.node));
        self.mk(r)
    }

    /// Port of `ADD::IteConstant`: the constant value of ite(self, g, h), or
    /// `None` if it is not constant (C++ wraps `DD_NON_CONSTANT`, which is
    /// undefined behaviour).
    #[doc(alias = "ADD::IteConstant")]
    pub fn ite_constant(&self, g: &Add, h: &Add) -> Option<Add> {
        self.mgr.assert_same(&g.mgr);
        self.mgr.assert_same(&h.mgr);
        let ok = self.mgr.with(|dd| super::is_01_add(dd, self.node));
        assert!(ok, "Invalid argument: ite_constant needs a 0-1 ADD condition");
        let r = self.mgr.with(|dd| dd.add_ite_constant(self.node, g.node, h.node));
        if r == DD_NON_CONSTANT {
            None
        } else {
            Some(Add::wrap(&self.mgr, r))
        }
    }

    /// Port of `ADD::EvalConst`: the constant value of `self` restricted to the
    /// cube-like `g`, or `None` if not constant.
    #[doc(alias = "ADD::EvalConst")]
    pub fn eval_const(&self, g: &Add) -> Option<Add> {
        self.mgr.assert_same(&g.mgr);
        let ok = self.mgr.with(|dd| super::is_01_add(dd, self.node));
        assert!(ok, "Invalid argument: eval_const needs a 0-1 ADD");
        let r = self.mgr.with(|dd| dd.add_eval_const(self.node, g.node));
        if r == DD_NON_CONSTANT {
            None
        } else {
            Some(Add::wrap(&self.mgr, r))
        }
    }

    /// Port of `ADD::Leq` and `ADD::operator<=` (`Cudd_addLeq`).
    #[doc(alias = "ADD::Leq")]
    pub fn leq(&self, g: &Add) -> bool {
        self.mgr.assert_same(&g.mgr);
        self.mgr.with(|dd| dd.add_leq(self.node, g.node)) != 0
    }

    /// Port of `ADD::Cmpl` (`Cudd_addCmpl`): 1 where `self` is 0, else 0.
    #[doc(alias = "ADD::Cmpl")]
    pub fn cmpl(&self) -> Result<Add> {
        self.op1(|dd, f| dd.add_cmpl(f))
    }

    /// Port of `ADD::Negate` (`Cudd_addNegate`).
    #[doc(alias = "ADD::Negate")]
    pub fn negate(&self) -> Result<Add> {
        self.op1(|dd, f| dd.add_negate(f))
    }

    /// Port of `ADD::RoundOff`: rounds the leaves to `n` decimal places.
    #[doc(alias = "ADD::RoundOff")]
    pub fn round_off(&self, n: i32) -> Result<Add> {
        self.op1(|dd, f| dd.add_round_off(f, n))
    }

    /// Port of `ADD::BddThreshold`: the BDD of the leaves `>= value`.
    #[doc(alias = "ADD::BddThreshold")]
    pub fn bdd_threshold(&self, value: CuddValueType) -> Result<Bdd> {
        self.to_bdd(|dd, f| dd.add_bdd_threshold(f, value))
    }

    /// Port of `ADD::BddStrictThreshold`: the BDD of the leaves `> value`.
    #[doc(alias = "ADD::BddStrictThreshold")]
    pub fn bdd_strict_threshold(&self, value: CuddValueType) -> Result<Bdd> {
        self.to_bdd(|dd, f| dd.add_bdd_strict_threshold(f, value))
    }

    /// Port of `ADD::BddInterval`: the BDD of the leaves in `[lower, upper]`.
    #[doc(alias = "ADD::BddInterval")]
    pub fn bdd_interval(&self, lower: CuddValueType, upper: CuddValueType) -> Result<Bdd> {
        self.to_bdd(|dd, f| dd.add_bdd_interval(f, lower, upper))
    }

    /// Port of `ADD::BddIthBit`.
    #[doc(alias = "ADD::BddIthBit")]
    pub fn bdd_ith_bit(&self, bit: i32) -> Result<Bdd> {
        self.to_bdd(|dd, f| dd.add_bdd_ith_bit(f, bit))
    }

    /// Port of `ADD::BddPattern`: the BDD of the non-zero leaves.
    #[doc(alias = "ADD::BddPattern")]
    pub fn bdd_pattern(&self) -> Result<Bdd> {
        self.to_bdd(|dd, f| dd.add_bdd_pattern(f))
    }

    /// Port of `ADD::Cofactor` (`Cudd_Cofactor`).
    #[doc(alias = "ADD::Cofactor")]
    pub fn cofactor(&self, g: &Add) -> Result<Add> {
        self.op2(g, |dd, f, g| dd.cofactor(f, g))
    }

    /// Port of `ADD::Compose`: substitutes the 0-1 ADD `g` for variable `v`.
    ///
    /// # Errors
    ///
    /// `Err(CuddError::InvalidArg)` if `v` is not a variable index.
    #[doc(alias = "ADD::Compose")]
    pub fn compose(&self, g: &Add, v: i32) -> Result<Add> {
        self.mgr.check_same(&g.mgr)?;
        let size = self.mgr.with(|dd| dd.read_size());
        self.mgr.require(v >= 0 && v < size)?;
        self.op2(g, |dd, f, g| dd.add_compose(f, g, v))
    }

    /// Port of `ADD::Permute`.
    ///
    /// `permut` needs an entry for each variable, each a variable index;
    /// otherwise `Err(InvalidArg)` (C reads out of bounds).
    #[doc(alias = "ADD::Permute")]
    pub fn permute(&self, permut: &[i32]) -> Result<Add> {
        self.mgr.check_substitution(permut)?;
        self.op1(|dd, f| dd.add_permute(f, permut))
    }

    /// Port of `ADD::SwapVariables`.
    ///
    /// `y` shorter than `x` is `Err(InvalidArg)`.
    #[doc(alias = "ADD::SwapVariables")]
    pub fn swap_variables(&self, x: &[Add], y: &[Add]) -> Result<Add> {
        self.check_vec(x)?;
        self.check_vec(y)?;
        self.check_index_vec(x)?;
        self.check_index_vec(y)?;
        self.mgr.require(y.len() >= x.len())?;
        let (xs, ys) = (nodes(x), nodes(y));
        self.op1(|dd, f| dd.add_swap_variables(f, &xs, &ys, xs.len() as i32))
    }

    /// Port of `ADD::VectorCompose` (one entry of `vector` per variable).
    ///
    /// `vector` needs an entry for each variable; otherwise `Err(InvalidArg)`.
    #[doc(alias = "ADD::VectorCompose")]
    pub fn vector_compose(&self, vector: &[Add]) -> Result<Add> {
        self.check_vec(vector)?;
        self.mgr.require(vector.len() >= self.mgr.read_size().max(0) as usize)?;
        let vs = nodes(vector);
        self.op1(|dd, f| {
            let n = dd.read_size() as usize;
            dd.add_vector_compose(f, &vs[..n])
        })
    }

    /// Port of `ADD::NonSimCompose` (one entry of `vector` per variable).
    ///
    /// `vector` needs an entry for each variable; otherwise `Err(InvalidArg)`.
    #[doc(alias = "ADD::NonSimCompose")]
    pub fn non_sim_compose(&self, vector: &[Add]) -> Result<Add> {
        self.check_vec(vector)?;
        self.mgr.require(vector.len() >= self.mgr.read_size().max(0) as usize)?;
        let vs = nodes(vector);
        self.op1(|dd, f| {
            let n = dd.read_size() as usize;
            dd.add_non_sim_compose(f, &vs[..n])
        })
    }

    /// Port of `ADD::Constrain` (`Cudd_addConstrain`).
    #[doc(alias = "ADD::Constrain")]
    pub fn constrain(&self, c: &Add) -> Result<Add> {
        self.op2(c, |dd, f, c| dd.add_constrain(f, c))
    }

    /// Port of `ADD::Restrict` (`Cudd_addRestrict`).
    #[doc(alias = "ADD::Restrict")]
    pub fn restrict(&self, c: &Add) -> Result<Add> {
        self.op2(c, |dd, f, c| dd.add_restrict(f, c))
    }

    /// Port of `ADD::MatrixMultiply`: `self × b`, summing over the variables `z`.
    ///
    /// `self` is a matrix `A(x, z)` (rows on variables `x`, columns on `z`) and
    /// `b` is `B(z, y)`; the result is `C(x, y) = Σ_z A(x, z) · B(z, y)`.
    /// `cargo run --example add_matrix` shows how to build the matrices.
    #[doc(alias = "ADD::MatrixMultiply")]
    pub fn matrix_multiply(&self, b: &Add, z: &[Add]) -> Result<Add> {
        self.check_vec(z)?;
        let zs = nodes(z);
        self.check_index_vec(z)?;
        self.op2(b, |dd, a, b| dd.add_matrix_multiply(a, b, &zs, zs.len() as i32))
    }

    /// Port of `ADD::TimesPlus`: the same product as
    /// [`Add::matrix_multiply`], computed by another algorithm
    /// (`Cudd_addTimesPlus`).
    #[doc(alias = "ADD::TimesPlus")]
    pub fn times_plus(&self, b: &Add, z: &[Add]) -> Result<Add> {
        self.check_vec(z)?;
        let zs = nodes(z);
        self.check_index_vec(z)?;
        self.op2(b, |dd, a, b| dd.add_times_plus(a, b, &zs, zs.len() as i32))
    }

    /// Port of `ADD::Triangle`: the min-plus product, the step of a shortest
    /// path computation. With `self = A(x, z)` and `g = B(z, y)`, the result is
    /// `C(x, y) = min_z (A(x, z) + B(z, y))`. Use `f64::INFINITY`
    /// ([`Cudd::plus_infinity`]) for missing edges. See
    /// `cargo run --example add_matrix`.
    #[doc(alias = "ADD::Triangle")]
    pub fn triangle(&self, g: &Add, z: &[Add]) -> Result<Add> {
        self.check_vec(z)?;
        let zs = nodes(z);
        self.check_index_vec(z)?;
        self.op2(g, |dd, f, g| dd.add_triangle(f, g, &zs, zs.len() as i32))
    }

    /// Port of `ADD::Eval`: the leaf reached by the assignment `inputs`
    /// (`inputs[i]` is the value of the variable of index `i`).
    ///
    /// # Errors
    ///
    /// `Err(CuddError::InvalidArg)` if `inputs` has fewer than `read_size()`
    /// entries.
    #[doc(alias = "ADD::Eval")]
    pub fn eval(&self, inputs: &[i32]) -> Result<Add> {
        self.mgr.require(inputs.len() >= self.mgr.read_size().max(0) as usize)?;
        let r = self.mgr.with(|dd| dd.eval(self.node, inputs));
        Ok(Add::wrap(&self.mgr, r))
    }

    /// The value of a constant ADD, or `None` if `self` is not a leaf.
    ///
    /// Not in the C++ API (there, `Cudd_V(f.getNode())`); added so that
    /// leaves can be read without borrowing the manager.
    #[doc(alias = "Cudd_V")]
    pub fn value(&self) -> Option<CuddValueType> {
        self.mgr.with(|dd| (dd.is_constant(self.node) != 0).then(|| dd.v(self.node)))
    }

    /// Port of `ADD::EqualSupNorm`: whether `|self - g| < tolerance` everywhere.
    #[doc(alias = "ADD::EqualSupNorm")]
    pub fn equal_sup_norm(&self, g: &Add, tolerance: CuddValueType, pr: i32) -> bool {
        self.mgr.assert_same(&g.mgr);
        self.mgr.with(|dd| dd.equal_sup_norm(self.node, g.node, tolerance, pr)) != 0
    }
}
