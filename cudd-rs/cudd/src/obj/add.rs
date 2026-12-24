//! Port of class `ADD`.

use std::io::Write;

use super::{c_bools, c_int, size, Abdd, Bdd, Cudd, DdHandle, Result};
use crate::cudd::add_apply::{DdAop, DdMaop};
use crate::cudd::apa::DdApaNumber;
use crate::cudd::cudd_h::{CuddValueType, CUDD_OUT_OF_MEM};
use crate::cudd::cudd_int::{DdManager, DdNode, CUDD_CONST_INDEX, DD_NON_CONSTANT};
use crate::cudd::util_g1::LongDouble;

/// Port of class `ADD`: an algebraic decision diagram that owns one reference to
/// its node.
///
/// An `Add` represents a function from assignments of the manager's variables
/// to `f64` (C's `CUDD_VALUE_TYPE`), with one terminal node per distinct
/// value. A 0-1 ADD (values 0 and 1 only) represents a Boolean function; convert
/// with [`Bdd::to_add`] and [`Add::bdd_pattern`]. Equal functions have equal
/// `Add`s (`==`). Errors of the `Result` methods are those listed for
/// [`Bdd`](Bdd#errors).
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
    fn compute_cube_raw(dd: &mut DdManager, vars: &[DdNode], n: i32) -> Option<DdNode> {
        dd.add_compute_cube(vars, None, n)
    }
}

fn nodes(v: &[Add]) -> Vec<DdNode> {
    v.iter().map(|b| b.node).collect()
}

impl Add {
    fn op1(&self, f: impl FnOnce(&mut DdManager, DdNode) -> Option<DdNode>) -> Result<Add> {
        let r = self.mgr.op(|dd| f(dd, self.node));
        self.mk(r)
    }

    fn op2(&self, g: &Add, f: impl FnOnce(&mut DdManager, DdNode, DdNode) -> Option<DdNode>) -> Result<Add> {
        self.mgr.check_same(&g.mgr)?;
        let r = self.mgr.op(|dd| f(dd, self.node, g.node));
        self.mk(r)
    }

    fn to_bdd(&self, f: impl FnOnce(&mut DdManager, DdNode) -> Option<DdNode>) -> Result<Bdd> {
        let r = self.mgr.op(|dd| f(dd, self.node));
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

    /// `Err(InvalidArg)` unless every entry is a 0-1 ADD. The compositions use
    /// the entries as conditions of `cuddAddIteRecur`, which otherwise reads the
    /// value of a constant other than 0 and 1 as two child pointers.
    fn check_01(&self, v: &[Add]) -> Result<()> {
        let ok = self.mgr.with(|dd| v.iter().all(|x| super::is_01_add(dd, x.node)));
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
        self.mgr.plain_vars(|| self.op2(cube, |dd, f, c| dd.add_exist_abstract(f, c)))
    }

    /// Port of `ADD::UnivAbstract`: multiplies out the variables of `cube`.
    #[doc(alias = "ADD::UnivAbstract")]
    pub fn univ_abstract(&self, cube: &Add) -> Result<Add> {
        self.mgr.plain_vars(|| self.op2(cube, |dd, f, c| dd.add_univ_abstract(f, c)))
    }

    /// Port of `ADD::OrAbstract`.
    #[doc(alias = "ADD::OrAbstract")]
    pub fn or_abstract(&self, cube: &Add) -> Result<Add> {
        self.mgr.plain_vars(|| self.op2(cube, |dd, f, c| dd.add_or_abstract(f, c)))
    }

    /// Pointwise sum `self + g`.
    ///
    /// C: `Cudd_addApply(Cudd_addPlus, f, g)` (C++ `ADD::Plus`); the operator
    /// is `+`. Errors: see [`Bdd`](Bdd#errors). Other pointwise operators
    /// ([`Add::times`], [`Add::minus`], [`Add::maximum`], ...) work the same
    /// way; the C-style [`DdManager::add_apply`] takes the operator as a
    /// [`DdAop`] value.
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::new();
    /// let x = mgr.add_var(0)?; // 0/1-valued
    /// let f = x.plus(&mgr.constant(2.0)?)?; // the operator form is &x + &two
    /// assert_eq!(f.eval(&[false])?.value(), Some(2.0));
    /// assert_eq!(f.eval(&[true])?.value(), Some(3.0));
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "ADD::Plus")]
    pub fn plus(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Plus, g)
    }

    /// Pointwise product `self · g`. On 0-1 ADDs it is the conjunction.
    ///
    /// C: `Cudd_addApply(Cudd_addTimes, f, g)` (C++ `ADD::Times`); the
    /// operators are `*` and `&`. Errors: see [`Bdd`](Bdd#errors).
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::new();
    /// let x = mgr.add_var(0)?; // 1 where x = 1, 0 elsewhere
    /// let y = mgr.add_var(1)?;
    /// let c = mgr.constant(3.0)?;
    /// let f = x.times(&c)?;    // 3 where x = 1, else 0
    /// assert_eq!(f.find_max()?.value(), Some(3.0));
    /// assert_eq!(f.find_min()?.value(), Some(0.0));
    /// // On 0-1 ADDs, times is the conjunction.
    /// let bx = mgr.bdd_var(0)?;
    /// let by = mgr.bdd_var(1)?;
    /// assert!(x.times(&y)? == (&bx & &by).to_add()?);
    /// assert!(mgr.constant(2.0)?.times(&c)? == mgr.constant(6.0)?);
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "ADD::Times")]
    pub fn times(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Times, g)
    }

    /// Pointwise threshold: `self` where `self ≥ g`, 0 where `self < g`.
    ///
    /// C: `Cudd_addApply(Cudd_addThreshold, f, g)` (C++ `ADD::Threshold`). Errors: see [`Bdd`](Bdd#errors).
    #[doc(alias = "ADD::Threshold")]
    pub fn threshold(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Threshold, g)
    }

    /// `g` where `g ≠ 0`, `self` elsewhere.
    ///
    /// C: `Cudd_addApply(Cudd_addSetNZ, f, g)` (C++ `ADD::SetNZ`). Errors: see [`Bdd`](Bdd#errors).
    #[doc(alias = "ADD::SetNZ")]
    pub fn set_nz(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::SetNZ, g)
    }

    /// Pointwise quotient `self / g` (IEEE division: dividing by 0 gives an infinity or NaN leaf).
    ///
    /// C: `Cudd_addApply(Cudd_addDivide, f, g)` (C++ `ADD::Divide`). Errors: see [`Bdd`](Bdd#errors).
    #[doc(alias = "ADD::Divide")]
    pub fn divide(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Divide, g)
    }

    /// Pointwise difference `self - g`; the operator is binary `-`.
    ///
    /// C: `Cudd_addApply(Cudd_addMinus, f, g)` (C++ `ADD::Minus`). Errors: see [`Bdd`](Bdd#errors).
    #[doc(alias = "ADD::Minus")]
    pub fn minus(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Minus, g)
    }

    /// Pointwise minimum `min(self, g)`.
    ///
    /// C: `Cudd_addApply(Cudd_addMinimum, f, g)` (C++ `ADD::Minimum`). Errors: see [`Bdd`](Bdd#errors).
    #[doc(alias = "ADD::Minimum")]
    pub fn minimum(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Minimum, g)
    }

    /// Pointwise maximum `max(self, g)`.
    ///
    /// C: `Cudd_addApply(Cudd_addMaximum, f, g)` (C++ `ADD::Maximum`). Errors: see [`Bdd`](Bdd#errors).
    #[doc(alias = "ADD::Maximum")]
    pub fn maximum(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Maximum, g)
    }

    /// 1 where `self > g`, 0 elsewhere.
    ///
    /// C: `Cudd_addApply(Cudd_addOneZeroMaximum, f, g)` (C++ `ADD::OneZeroMaximum`). Errors: see [`Bdd`](Bdd#errors).
    #[doc(alias = "ADD::OneZeroMaximum")]
    pub fn one_zero_maximum(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::OneZeroMaximum, g)
    }

    /// +∞ where `self = g`, `min(self, g)` elsewhere.
    ///
    /// C: `Cudd_addApply(Cudd_addDiff, f, g)` (C++ `ADD::Diff`). Errors: see [`Bdd`](Bdd#errors).
    #[doc(alias = "ADD::Diff")]
    pub fn diff(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Diff, g)
    }

    /// `self` where `self = g`, the manager's background value ([`Cudd::background`]) elsewhere.
    ///
    /// C: `Cudd_addApply(Cudd_addAgreement, f, g)` (C++ `ADD::Agreement`). Errors: see [`Bdd`](Bdd#errors).
    #[doc(alias = "ADD::Agreement")]
    pub fn agreement(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Agreement, g)
    }

    /// Disjunction of two 0-1 ADDs; the operator is `|`.
    ///
    /// C: `Cudd_addApply(Cudd_addOr, f, g)` (C++ `ADD::Or`). Errors: see [`Bdd`](Bdd#errors).
    #[doc(alias = "ADD::Or")]
    pub fn or(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Or, g)
    }

    /// NAND of two 0-1 ADDs.
    ///
    /// C: `Cudd_addApply(Cudd_addNand, f, g)` (C++ `ADD::Nand`). Errors: see [`Bdd`](Bdd#errors).
    #[doc(alias = "ADD::Nand")]
    pub fn nand(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Nand, g)
    }

    /// NOR of two 0-1 ADDs.
    ///
    /// C: `Cudd_addApply(Cudd_addNor, f, g)` (C++ `ADD::Nor`). Errors: see [`Bdd`](Bdd#errors).
    #[doc(alias = "ADD::Nor")]
    pub fn nor(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Nor, g)
    }

    /// Exclusive or of two 0-1 ADDs.
    ///
    /// C: `Cudd_addApply(Cudd_addXor, f, g)` (C++ `ADD::Xor`). Errors: see [`Bdd`](Bdd#errors).
    #[doc(alias = "ADD::Xor")]
    pub fn xor(&self, g: &Add) -> Result<Add> {
        self.apply(DdAop::Xor, g)
    }

    /// Equivalence (XNOR) of two 0-1 ADDs.
    ///
    /// C: `Cudd_addApply(Cudd_addXnor, f, g)` (C++ `ADD::Xnor`). Errors: see [`Bdd`](Bdd#errors).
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

    /// The 0-1 ADD that is 1 where bit `bit` of the integer part of the leaf
    /// value is 1. C: `Cudd_addIthBit` (C++ `ADD::IthBit`).
    #[doc(alias = "ADD::IthBit")]
    pub fn ith_bit(&self, bit: usize) -> Result<Add> {
        let bit = self.mgr.int(bit)?;
        self.op1(|dd, f| dd.add_ith_bit(f, bit))
    }

    /// Pointwise multiplicative inverse `1 / self`. C: `Cudd_addScalarInverse`
    /// (C++ `ADD::ScalarInverse`); `epsilon` must be a constant ADD, and the
    /// call fails if a leaf is smaller than `epsilon` in absolute value.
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
        let r = self.mgr.op(|dd| dd.add_ite(self.node, g.node, h.node));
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

    /// Pointwise additive inverse `-self` (C: `Cudd_addNegate`, C++
    /// `ADD::Negate`); the operator is unary `-`.
    #[doc(alias = "ADD::Negate")]
    pub fn negate(&self) -> Result<Add> {
        self.op1(|dd, f| dd.add_negate(f))
    }

    /// Port of `ADD::RoundOff`: rounds the leaves to `n` decimal places
    /// (negative: to tens, hundreds, ...).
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

    /// The BDD that is 1 where bit `bit` of the integer part of the leaf
    /// value is 1. C: `Cudd_addBddIthBit` (C++ `ADD::BddIthBit`).
    #[doc(alias = "ADD::BddIthBit")]
    pub fn bdd_ith_bit(&self, bit: usize) -> Result<Bdd> {
        let bit = self.mgr.int(bit)?;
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
        self.mgr.plain_vars(|| self.op2(g, |dd, f, g| dd.cofactor(f, g)))
    }

    /// Port of `ADD::Compose`: substitutes the 0-1 ADD `g` for variable `v`.
    ///
    /// # Errors
    ///
    /// `Err(CuddError::InvalidArg)` if `v` is not a variable index or `g` is not
    /// a 0-1 ADD (C reads the constant's value as pointers).
    #[doc(alias = "ADD::Compose")]
    pub fn compose(&self, g: &Add, v: usize) -> Result<Add> {
        self.mgr.plain_vars(|| {
            self.mgr.check_same(&g.mgr)?;
            let v = self.mgr.var_index(v)?;
            self.check_01(std::slice::from_ref(g))?;
            self.op2(g, |dd, f, g| dd.add_compose(f, g, v))
        })
    }

    /// Port of `ADD::Permute`: renames variable `i` to `permut[i]`.
    ///
    /// `permut` needs an entry for each variable, each a variable index;
    /// otherwise `Err(InvalidArg)` (C reads out of bounds).
    #[doc(alias = "ADD::Permute")]
    pub fn permute(&self, permut: &[usize]) -> Result<Add> {
        self.mgr.plain_vars(|| {
            let permut = self.mgr.substitution(permut)?;
            self.op1(|dd, f| dd.add_permute(f, &permut))
        })
    }

    /// Port of `ADD::SwapVariables`.
    ///
    /// `y` shorter than `x` is `Err(InvalidArg)`.
    #[doc(alias = "ADD::SwapVariables")]
    pub fn swap_variables(&self, x: &[Add], y: &[Add]) -> Result<Add> {
        self.mgr.plain_vars(|| {
            self.check_vec(x)?;
            self.check_vec(y)?;
            self.check_index_vec(x)?;
            self.check_index_vec(y)?;
            self.mgr.require(y.len() >= x.len())?;
            let (xs, ys, n) = (nodes(x), nodes(y), self.mgr.int(x.len())?);
            self.op1(|dd, f| dd.add_swap_variables(f, &xs, &ys, n))
        })
    }

    /// Port of `ADD::VectorCompose` (one entry of `vector` per variable).
    ///
    /// `vector` needs an entry for each variable, each a 0-1 ADD; otherwise
    /// `Err(InvalidArg)` (C reads a constant's value as pointers).
    #[doc(alias = "ADD::VectorCompose")]
    pub fn vector_compose(&self, vector: &[Add]) -> Result<Add> {
        self.mgr.plain_vars(|| {
            self.check_vec(vector)?;
            let n = self.mgr.read_size();
            self.mgr.require(vector.len() >= n)?;
            self.check_01(&vector[..n])?;
            let vs = nodes(&vector[..n]);
            self.op1(|dd, f| dd.add_vector_compose(f, &vs))
        })
    }

    /// Port of `ADD::NonSimCompose` (one entry of `vector` per variable).
    ///
    /// `vector` needs an entry for each variable, each a 0-1 ADD; otherwise
    /// `Err(InvalidArg)` (C reads a constant's value as pointers).
    #[doc(alias = "ADD::NonSimCompose")]
    pub fn non_sim_compose(&self, vector: &[Add]) -> Result<Add> {
        self.mgr.plain_vars(|| {
            self.check_vec(vector)?;
            let n = self.mgr.read_size();
            self.mgr.require(vector.len() >= n)?;
            self.check_01(&vector[..n])?;
            let vs = nodes(&vector[..n]);
            self.op1(|dd, f| dd.add_non_sim_compose(f, &vs))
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
        self.mgr.plain_vars(|| self.op2(c, |dd, f, c| dd.add_restrict(f, c)))
    }

    /// Port of `ADD::MatrixMultiply`: `self × b`, summing over the variables `z`.
    ///
    /// `self` is a matrix `A(x, z)` (rows on variables `x`, columns on `z`) and
    /// `b` is `B(z, y)`; the result is `C(x, y) = Σ_z A(x, z) · B(z, y)`.
    /// [`Cudd::add_from_matrix`] builds the matrices, and `cargo run --example
    /// add_matrix` shows a product.
    #[doc(alias = "ADD::MatrixMultiply")]
    pub fn matrix_multiply(&self, b: &Add, z: &[Add]) -> Result<Add> {
        self.mgr.plain_vars(|| {
            self.check_vec(z)?;
            let (zs, n) = (nodes(z), self.mgr.int(z.len())?);
            self.check_index_vec(z)?;
            self.op2(b, |dd, a, b| dd.add_matrix_multiply(a, b, &zs, n))
        })
    }

    /// Matrix product `self × b` by the CMU algorithm (Clarke et al.): `self`
    /// has rows `x` and columns `z`, `b` rows `z` and columns `y`; `z` lists
    /// the summation variables. C: `Cudd_addTimesPlus` (C++ `ADD::TimesPlus`).
    /// The same product as [`Add::matrix_multiply`], computed by another algorithm.
    #[doc(alias = "ADD::TimesPlus")]
    pub fn times_plus(&self, b: &Add, z: &[Add]) -> Result<Add> {
        self.mgr.plain_vars(|| {
            self.check_vec(z)?;
            let (zs, n) = (nodes(z), self.mgr.int(z.len())?);
            self.check_index_vec(z)?;
            self.op2(b, |dd, a, b| dd.add_times_plus(a, b, &zs, n))
        })
    }

    /// Min-plus (shortest path) product: the triangulation step of
    /// all-pairs shortest paths, `min_z (self(x,z) + g(z,y))`, with `z` the
    /// abstracted variables. C: `Cudd_addTriangle` (C++ `ADD::Triangle`).
    /// Use `f64::INFINITY` ([`Cudd::plus_infinity`]) for missing edges. See
    /// `cargo run --example add_matrix`.
    #[doc(alias = "ADD::Triangle")]
    pub fn triangle(&self, g: &Add, z: &[Add]) -> Result<Add> {
        self.mgr.plain_vars(|| {
            self.check_vec(z)?;
            let (zs, n) = (nodes(z), self.mgr.int(z.len())?);
            self.check_index_vec(z)?;
            self.op2(g, |dd, f, g| dd.add_triangle(f, g, &zs, n))
        })
    }

    /// Port of `ADD::Eval`: the leaf reached by the assignment `inputs`
    /// (`inputs[i]` is the value of the variable of index `i`).
    ///
    /// # Errors
    ///
    /// `Err(CuddError::InvalidArg)` if `inputs` has fewer than `read_size()`
    /// entries.
    #[doc(alias = "ADD::Eval")]
    pub fn eval(&self, inputs: &[bool]) -> Result<Add> {
        self.mgr.plain_vars(|| {
            self.mgr.require(inputs.len() >= self.mgr.read_size())?;
            let inputs = c_bools(inputs);
            let r = self.mgr.with(|dd| dd.eval(self.node, &inputs));
            Ok(Add::wrap(&self.mgr, r))
        })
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
    /// With `pr`, the first pair of leaves that differ is printed on the
    /// manager's stdout.
    #[doc(alias = "ADD::EqualSupNorm")]
    pub fn equal_sup_norm(&self, g: &Add, tolerance: CuddValueType, pr: bool) -> bool {
        self.mgr.assert_same(&g.mgr);
        self.mgr.with(|dd| dd.equal_sup_norm(self.node, g.node, tolerance, pr as i32)) != 0
    }
}
