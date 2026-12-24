//! Port of class `BDD`.

use std::io::Write;

use super::manager::without_autodyn;
use super::{c_bools, c_int, size, Abdd, Add, Cudd, CuddError, DdHandle, Result, Zdd};
use crate::cudd::apa::DdApaNumber;
use crate::cudd::cudd_h::CUDD_OUT_OF_MEM;
use crate::cudd::cudd_int::{DdManager, DdNode, CUDD_CONST_INDEX, CUDD_MAXINDEX, DD_NON_CONSTANT};
use crate::cudd::priority::DdPrfp;
use crate::cudd::util_g1::LongDouble;

/// Port of class `BDD`: a binary decision diagram that owns one reference to its
/// node.
///
/// A `Bdd` represents a Boolean function of the manager's variables. Because the
/// diagram is canonical (reduced, ordered, with complement edges), two `Bdd`s of
/// the same manager are equal (`==`) exactly when they represent the same
/// function, and the test takes constant time.
///
/// Logical operators: `&` and `*` (and), `|` and `+` (or), `^` (xor), `-` (and
/// not), `!` (not), plus the assigning forms `&=`, `|=`, ... . They work on
/// references (`&f & &g`) and on values. `f <= g` is implication (`Cudd_bddLeq`).
///
/// # Errors
///
/// A method returning `Result` fails when the C function returns `NULL`; the
/// [`CuddError`] variant comes from the manager's error code, as in C++
/// `DD::checkReturnValue`:
///
/// - [`CuddError::MemoryOut`]: an allocation failed, or the manager reached its
///   limit of 2^28 nodes;
/// - [`CuddError::TooManyNodes`]: a node limit was exceeded (the `limit`
///   argument of a `*_limit` method, or [`Cudd::set_max_live`]);
/// - [`CuddError::MaxMemExceeded`]: the memory limit ([`Cudd::set_max_memory`]);
/// - [`CuddError::TimeoutExpired`]: the time limit ([`Cudd::set_time_limit`]);
/// - [`CuddError::Termination`]: the termination callback asked to stop;
/// - [`CuddError::InvalidArg`]: an argument was rejected (e.g. a
///   quantification cube that is not a cube of positive literals);
/// - [`CuddError::Unexpected`]: C returned `NULL` without setting an error
///   code (e.g. some out-of-range variable indices).
///
/// The manager's handler ([`Cudd::set_handler`], [`Cudd::set_timeout_handler`],
/// [`Cudd::set_termination_handler`]) is called before the `Err` is returned,
/// except for `TooManyNodes`, which C++ leaves to the caller. The operators
/// panic with the same message instead of returning `Err`.
///
/// No operation changes its operands. A failed operation leaves the manager
/// usable. Its code can be read with [`Cudd::read_error_code`] until the next
/// operation, which starts with a clear code.
///
/// # Linear reordering
///
/// `CuddReorderingType::Linear` and `LinearConverge` replace variables by
/// combinations (XOR) of variables. A node with index `i` then need not test
/// variable `i`, and C returns wrong results without an error (CD-086). In a
/// manager where this has happened ([`Cudd::print_linear`] shows the
/// combinations):
///
/// - methods that take or return variables, cubes, indices or assignments
///   (`exist_abstract`, `cofactor`, `compose`, `permute`, `eval`,
///   `pick_one_cube`, `transfer`, ...) return `Err(CuddError::InvalidArg)`,
///   whatever their arguments are. Methods with a plain result, such as
///   `var_are_symmetric`, panic;
/// - an automatic linear reordering ([`Cudd::autodyn_enable`]) doesn't start
///   inside these methods, only inside the others (`and`, `ite`, ...);
/// - storing with dddmp gives an error too, and so does loading an ADD;
/// - `support`, `support_size`, `support_indices`, `classify_support`,
///   `is_cube` and the printing and dumping functions still work. They describe
///   the *nodes*: their indices are the combinations and not the variables;
/// - logical operations (`&`, `ite`, `constrain`, `leq`, ...), counting, and
///   functions built from [`Cudd::bdd_var`] are not affected.
///
/// [`Add`] and the methods of [`Cudd`] follow the same rules.
pub struct Bdd {
    pub(crate) mgr: Cudd,
    pub(crate) node: DdNode,
}

impl_dd!(
    Bdd,
    "Bdd",
    false,
    #[doc(alias = "ABDD::~ABDD")],
    #[doc(alias = "BDD::operator=")],
    #[doc(alias = "ABDD::operator==", alias = "ABDD::operator!=")]
);
impl_abdd!(Bdd);

impl Abdd for Bdd {
    fn wrap_node(mgr: &Cudd, node: DdNode) -> Bdd {
        Bdd::wrap(mgr, node)
    }
    fn compute_cube_raw(dd: &mut DdManager, vars: &[DdNode], n: i32) -> Option<DdNode> {
        dd.bdd_compute_cube(vars, None, n)
    }
}

fn nodes(v: &[Bdd]) -> Vec<DdNode> {
    v.iter().map(|b| b.node).collect()
}

impl Bdd {
    fn op1(&self, f: impl FnOnce(&mut DdManager, DdNode) -> Option<DdNode>) -> Result<Bdd> {
        let r = self.mgr.op(|dd| f(dd, self.node));
        self.mk(r)
    }

    fn op2(&self, g: &Bdd, f: impl FnOnce(&mut DdManager, DdNode, DdNode) -> Option<DdNode>) -> Result<Bdd> {
        self.mgr.check_same(&g.mgr)?;
        let r = self.mgr.op(|dd| f(dd, self.node, g.node));
        self.mk(r)
    }

    fn op3(
        &self,
        g: &Bdd,
        h: &Bdd,
        f: impl FnOnce(&mut DdManager, DdNode, DdNode, DdNode) -> Option<DdNode>,
    ) -> Result<Bdd> {
        self.mgr.check_same(&g.mgr)?;
        self.mgr.check_same(&h.mgr)?;
        let r = self.mgr.op(|dd| f(dd, self.node, g.node, h.node));
        self.mk(r)
    }

    /// `Cudd_bddAndAbstract` and `Cudd_bddClippingAndAbstract` do not check
    /// the cube: a complemented one (zero, or a negative literal on top)
    /// makes C read `perm[CUDD_CONST_INDEX]` or a field of a tagged pointer.
    /// `Err(InvalidArg)` for those; other non-cubes behave as in C.
    fn check_abstract_cube(&self, g: &Bdd, cube: &Bdd) -> Result<()> {
        self.mgr.check_same(&g.mgr)?;
        self.mgr.check_same(&cube.mgr)?;
        self.mgr.require(!cube.node.is_complement())
    }

    /// `Err(InvalidArg)` unless every entry is a non-constant, regular
    /// node: C reads `v[i]->index` (a tagged pointer if complemented,
    /// `CUDD_CONST_INDEX` for a constant, which then indexes `perm`).
    fn check_index_vec(&self, v: &[Bdd]) -> Result<()> {
        let ok = self.mgr.with(|dd| v.iter().all(|x| !x.node.is_complement() && dd.is_constant(x.node) == 0));
        self.mgr.require(ok)
    }

    fn check_vec(&self, v: &[Bdd]) -> Result<()> {
        for b in v {
            self.mgr.check_same(&b.mgr)?;
        }
        Ok(())
    }

    /// Port of `BDD::IsZero`: whether this is the constant 0.
    #[doc(alias = "BDD::IsZero")]
    pub fn is_zero(&self) -> bool {
        self.mgr.with(|dd| self.node == dd.read_logic_zero())
    }

    /// Port of `BDD::IsVar`: whether this is a projection function.
    #[doc(alias = "BDD::IsVar")]
    pub fn is_var(&self) -> bool {
        self.mgr.with(|dd| dd.bdd_is_var(self.node)) != 0
    }

    /// Port of `BDD::operator!` and `BDD::operator~`: the complement (no
    /// allocation, cannot fail).
    #[doc(alias = "BDD::operator!")]
    #[doc(alias = "BDD::operator~")]
    pub fn not(&self) -> Bdd {
        Bdd::wrap(&self.mgr, self.node.not())
    }

    /// Relational product: `∃cube. self ∧ g`, the conjunction with the
    /// variables of `cube` quantified away existentially.
    ///
    /// C: `Cudd_bddAndAbstract` (C++ `BDD::AndAbstract` with `limit = 0`). The
    /// result equals `self.and(g)?.exist_abstract(cube)?`, but is computed in
    /// one pass without building the (often much larger) conjunction; this is
    /// the basic step of image computation. `cube` is the conjunction of the
    /// variables to quantify (see [`Cudd::compute_cube`]); C does not check it
    /// here, and treats any BDD as the cube of the variables on its path to one.
    /// Errors: see [the type-level list](Bdd#errors).
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::new();
    /// let x = mgr.bdd_var(0)?; // present state
    /// let y = mgr.bdd_var(1)?; // next state
    /// let t = x.xnor(&y)?;     // transition relation: y' = x
    /// let s = x.clone();       // state set {x = 1}
    /// let img = s.and_abstract(&t, &x)?; // image, over y: y = 1
    /// assert!(img == y);
    /// assert!(img == s.and(&t)?.exist_abstract(&x)?);
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "BDD::AndAbstract")]
    pub fn and_abstract(&self, g: &Bdd, cube: &Bdd) -> Result<Bdd> {
        self.and_abstract_limit(g, cube, 0)
    }

    /// [`Bdd::and_abstract`] with a node limit (C++ `BDD::AndAbstract` with
    /// `limit`): C `Cudd_bddAndAbstractLimit` if `limit != 0`, else
    /// `Cudd_bddAndAbstract`. Exceeding `limit` new nodes gives
    /// `Err(CuddError::TooManyNodes)`; as in C, the limit is checked only when
    /// the node free list is empty, so it is approximate.
    pub fn and_abstract_limit(&self, g: &Bdd, cube: &Bdd, limit: u32) -> Result<Bdd> {
        self.mgr.plain_vars(|| {
            self.check_abstract_cube(g, cube)?;
            self.op3(g, cube, |dd, f, g, c| {
                if limit == 0 {
                    dd.bdd_and_abstract(f, g, c)
                } else {
                    dd.bdd_and_abstract_limit(f, g, c, limit)
                }
            })
        })
    }

    /// Existential quantification: `∃cube. self`, the disjunction of the
    /// cofactors of `self` over all assignments to the variables of `cube`.
    ///
    /// C: `Cudd_bddExistAbstract` (C++ `BDD::ExistAbstract` with `limit = 0`).
    /// `cube` must be a conjunction of positive literals (e.g. a variable, or
    /// [`Cudd::compute_cube`] of variables); anything else gives
    /// `Err(CuddError::InvalidArg)` and C prints "Error: Can only abstract
    /// positive cubes" on the manager's error stream. Other errors: see [the
    /// type-level list](Bdd#errors).
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::new();
    /// let x = mgr.bdd_var(0)?;
    /// let y = mgr.bdd_var(1)?;
    /// let f = &x & &y;
    /// assert!(f.exist_abstract(&x)? == y);
    /// let both = mgr.compute_cube(&[x.clone(), y.clone()])?;
    /// assert!(f.exist_abstract(&both)?.is_one());
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "BDD::ExistAbstract")]
    pub fn exist_abstract(&self, cube: &Bdd) -> Result<Bdd> {
        self.exist_abstract_limit(cube, 0)
    }

    /// [`Bdd::exist_abstract`] with a node limit (C++ `BDD::ExistAbstract` with
    /// `limit`): C `Cudd_bddExistAbstractLimit` if `limit != 0`. Exceeding the
    /// limit gives `Err(CuddError::TooManyNodes)` (checked only when the free
    /// list is empty, as in C).
    pub fn exist_abstract_limit(&self, cube: &Bdd, limit: u32) -> Result<Bdd> {
        self.mgr.plain_vars(|| {
            self.op2(cube, |dd, f, c| {
                if limit == 0 {
                    dd.bdd_exist_abstract(f, c)
                } else {
                    dd.bdd_exist_abstract_limit(f, c, limit)
                }
            })
        })
    }

    /// Port of `BDD::XorExistAbstract`: `∃cube. self ⊕ g`.
    #[doc(alias = "BDD::XorExistAbstract")]
    pub fn xor_exist_abstract(&self, g: &Bdd, cube: &Bdd) -> Result<Bdd> {
        self.mgr.plain_vars(|| self.op3(g, cube, |dd, f, g, c| dd.bdd_xor_exist_abstract(f, g, c)))
    }

    /// Universal quantification: `∀cube. self`, the conjunction of the
    /// cofactors of `self` over all assignments to the variables of `cube`.
    ///
    /// C: `Cudd_bddUnivAbstract` (C++ `BDD::UnivAbstract`), computed as
    /// `¬∃cube. ¬self`. `cube` must be a cube of positive literals, else
    /// `Err(CuddError::InvalidArg)`. Other errors: see [the type-level
    /// list](Bdd#errors).
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::new();
    /// let x = mgr.bdd_var(0)?;
    /// let y = mgr.bdd_var(1)?;
    /// // For all x: (x | y) holds exactly when y does.
    /// assert!((&x | &y).univ_abstract(&x)? == y);
    /// assert!((&x & &y).univ_abstract(&x)?.is_zero());
    /// // A negative literal is not a valid cube.
    /// assert!((&x | &y).univ_abstract(&!&x).is_err());
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "BDD::UnivAbstract")]
    pub fn univ_abstract(&self, cube: &Bdd) -> Result<Bdd> {
        self.mgr.plain_vars(|| self.op2(cube, |dd, f, c| dd.bdd_univ_abstract(f, c)))
    }

    /// Port of `BDD::BooleanDiff`: the Boolean difference with respect to
    /// variable `x` (zero if the manager has no variable `x`).
    #[doc(alias = "BDD::BooleanDiff")]
    pub fn boolean_diff(&self, x: usize) -> Result<Bdd> {
        self.mgr.plain_vars(|| {
            let x = self.mgr.int(x)?;
            self.op1(|dd, f| dd.bdd_boolean_diff(f, x))
        })
    }

    /// Port of `BDD::VarIsDependent`.
    ///
    /// # Panics
    ///
    /// If `var` is a constant, or after a linear reordering (see [`Bdd`](Bdd#linear-reordering)).
    #[doc(alias = "BDD::VarIsDependent")]
    pub fn var_is_dependent(&self, var: &Bdd) -> bool {
        self.mgr.assert_same(&var.mgr);
        assert!(!(var.is_one() || var.is_zero()), "Invalid argument: var_is_dependent needs a variable, not a constant");
        self.mgr.assert_plain_vars("var_is_dependent");
        self.mgr.with(|dd| dd.bdd_var_is_dependent(self.node, var.node)) != 0
    }

    /// Port of `BDD::Correlation`.
    #[doc(alias = "BDD::Correlation")]
    pub fn correlation(&self, g: &Bdd) -> f64 {
        self.mgr.assert_same(&g.mgr);
        self.mgr.with(|dd| dd.bdd_correlation(self.node, g.node))
    }

    /// Port of `BDD::CorrelationWeights`.
    ///
    /// # Panics
    ///
    /// If `prob` has fewer than `read_size()` entries, or after a linear
    /// reordering (see [`Bdd`](Bdd#linear-reordering)).
    #[doc(alias = "BDD::CorrelationWeights")]
    pub fn correlation_weights(&self, g: &Bdd, prob: &[f64]) -> f64 {
        self.mgr.assert_same(&g.mgr);
        assert!(prob.len() >= self.mgr.read_size(), "Invalid argument: correlation_weights needs one probability per variable");
        self.mgr.assert_plain_vars("correlation_weights");
        self.mgr.with(|dd| dd.bdd_correlation_weights(self.node, g.node, prob))
    }

    /// Port of `BDD::Ite` with `limit = 0`: if `self` then `g` else `h`.
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::new();
    /// let x = mgr.bdd_var(0)?;
    /// let y = mgr.bdd_var(1)?;
    /// let z = mgr.bdd_var(2)?;
    /// let f = x.ite(&y, &z)?; // x ? y : z
    /// assert!(f == (&x & &y) | (!&x & &z));
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "BDD::Ite")]
    pub fn ite(&self, g: &Bdd, h: &Bdd) -> Result<Bdd> {
        self.ite_limit(g, h, 0)
    }

    /// Port of `BDD::Ite`: `Cudd_bddIteLimit` if `limit != 0`.
    pub fn ite_limit(&self, g: &Bdd, h: &Bdd, limit: u32) -> Result<Bdd> {
        self.op3(g, h, |dd, f, g, h| {
            if limit == 0 {
                dd.bdd_ite(f, g, h)
            } else {
                dd.bdd_ite_limit(f, g, h, limit)
            }
        })
    }

    /// Port of `BDD::IteConstant`: the constant value of ite(self, g, h) if it is
    /// constant, `None` otherwise (C's `DD_NON_CONSTANT`; C++ wraps that value in
    /// a BDD, which is undefined behaviour).
    #[doc(alias = "BDD::IteConstant")]
    pub fn ite_constant(&self, g: &Bdd, h: &Bdd) -> Option<Bdd> {
        self.mgr.assert_same(&g.mgr);
        self.mgr.assert_same(&h.mgr);
        let r = self.mgr.with(|dd| dd.bdd_ite_constant(self.node, g.node, h.node));
        if r == DD_NON_CONSTANT {
            None
        } else {
            Some(Bdd::wrap(&self.mgr, r))
        }
    }

    /// Port of `BDD::Intersect`: a function contained in `self ∧ g`, which is
    /// non-zero iff the conjunction is.
    #[doc(alias = "BDD::Intersect")]
    pub fn intersect(&self, g: &Bdd) -> Result<Bdd> {
        self.op2(g, |dd, f, g| dd.bdd_intersect(f, g))
    }

    /// Conjunction `self ∧ g`.
    ///
    /// C: `Cudd_bddAnd` (C++ `BDD::And` with `limit = 0`). The operators `&f &
    /// &g` and `&f * &g` do the same but panic on failure. Errors: see [the
    /// type-level list](Bdd#errors).
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::new();
    /// let x = mgr.bdd_var(0)?;
    /// let y = mgr.bdd_var(1)?;
    /// let f = x.and(&y)?;
    /// assert_eq!(f.count_minterm(2)?, 1.0); // only x = y = 1
    /// assert!(f == &x & &y);                // the operator form
    /// assert!(x.and(&!&x)?.is_zero());      // x ∧ ¬x = 0
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "BDD::And")]
    pub fn and(&self, g: &Bdd) -> Result<Bdd> {
        self.and_limit(g, 0)
    }

    /// Port of `BDD::And`: `Cudd_bddAndLimit` if `limit != 0`. Exceeding the
    /// limit gives `Err(CuddError::TooManyNodes)`.
    ///
    /// `limit` bounds the number of *new* nodes, and `limit == 0` means no
    /// limit. As in C, the limit is checked only when the manager's free list
    /// of nodes is empty, so an operation may create more nodes than `limit`
    /// before it fails, or not fail at all. A result found in the computed
    /// table needs no new node: after `f.and(&g)`, `f.and_limit(&g, 1)`
    /// succeeds. The error handler is not called for this error (C++
    /// returns an empty DD). The same holds for the other `_limit` methods.
    /// `cargo run --example usable_node_limit` shows a retry loop.
    pub fn and_limit(&self, g: &Bdd, limit: u32) -> Result<Bdd> {
        self.op2(g, |dd, f, g| if limit == 0 { dd.bdd_and(f, g) } else { dd.bdd_and_limit(f, g, limit) })
    }

    /// Disjunction `self ∨ g`.
    ///
    /// C: `Cudd_bddOr` (C++ `BDD::Or` with `limit = 0`), computed as
    /// `¬(¬self ∧ ¬g)` with complement edges. The operators `&f | &g` and `&f +
    /// &g` do the same but panic on failure. Errors: see [the type-level
    /// list](Bdd#errors).
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::new();
    /// let x = mgr.bdd_var(0)?;
    /// let y = mgr.bdd_var(1)?;
    /// let f = x.or(&y)?;
    /// assert_eq!(f.count_minterm(2)?, 3.0); // all but x = y = 0
    /// assert!(f == &x | &y);
    /// assert!(x.or(&!&x)?.is_one());        // x ∨ ¬x = 1
    /// assert!(x <= f && y <= f);            // <= is implication
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "BDD::Or")]
    pub fn or(&self, g: &Bdd) -> Result<Bdd> {
        self.or_limit(g, 0)
    }

    /// [`Bdd::or`] with a node limit (C++ `BDD::Or` with `limit`): C
    /// `Cudd_bddOrLimit` if `limit != 0`. Exceeding the limit gives
    /// `Err(CuddError::TooManyNodes)` (approximate, as in C).
    pub fn or_limit(&self, g: &Bdd, limit: u32) -> Result<Bdd> {
        self.op2(g, |dd, f, g| if limit == 0 { dd.bdd_or(f, g) } else { dd.bdd_or_limit(f, g, limit) })
    }

    /// `self ∧ ¬g` (C++ `BDD::operator-`: `Cudd_bddAnd(f, Cudd_Not(g))`).
    pub fn and_not(&self, g: &Bdd) -> Result<Bdd> {
        self.op2(g, |dd, f, g| dd.bdd_and(f, g.not()))
    }

    /// `¬(self ∧ g)`. C: `Cudd_bddNand` (C++ `BDD::Nand`). Errors: see [the
    /// type-level list](Bdd#errors).
    #[doc(alias = "BDD::Nand")]
    pub fn nand(&self, g: &Bdd) -> Result<Bdd> {
        self.op2(g, |dd, f, g| dd.bdd_nand(f, g))
    }

    /// `¬(self ∨ g)`. C: `Cudd_bddNor` (C++ `BDD::Nor`). Errors: see [the
    /// type-level list](Bdd#errors).
    #[doc(alias = "BDD::Nor")]
    pub fn nor(&self, g: &Bdd) -> Result<Bdd> {
        self.op2(g, |dd, f, g| dd.bdd_nor(f, g))
    }

    /// Exclusive or `self ⊕ g`. C: `Cudd_bddXor` (C++ `BDD::Xor`); the
    /// operator is `^`. Errors: see [the type-level list](Bdd#errors).
    #[doc(alias = "BDD::Xor")]
    pub fn xor(&self, g: &Bdd) -> Result<Bdd> {
        self.op2(g, |dd, f, g| dd.bdd_xor(f, g))
    }

    /// Equivalence `self ↔ g` (`¬(self ⊕ g)`). C: `Cudd_bddXnor` (C++
    /// `BDD::Xnor` with `limit = 0`). Errors: see [the type-level
    /// list](Bdd#errors).
    #[doc(alias = "BDD::Xnor")]
    pub fn xnor(&self, g: &Bdd) -> Result<Bdd> {
        self.xnor_limit(g, 0)
    }

    /// [`Bdd::xnor`] with a node limit: C `Cudd_bddXnorLimit` if `limit != 0`
    /// (C++ `BDD::Xnor` with `limit`). Exceeding the limit gives
    /// `Err(CuddError::TooManyNodes)` (approximate, as in C).
    pub fn xnor_limit(&self, g: &Bdd, limit: u32) -> Result<Bdd> {
        self.op2(g, |dd, f, g| if limit == 0 { dd.bdd_xnor(f, g) } else { dd.bdd_xnor_limit(f, g, limit) })
    }

    /// Whether `self` implies `g` (`self ≤ g`, i.e. `self ∧ ¬g = 0`), without
    /// building any node. C: `Cudd_bddLeq` (C++ `BDD::Leq` and
    /// `BDD::operator<=`). Cannot fail.
    #[doc(alias = "BDD::Leq")]
    pub fn leq(&self, g: &Bdd) -> bool {
        self.mgr.assert_same(&g.mgr);
        self.mgr.with(|dd| dd.bdd_leq(self.node, g.node)) != 0
    }

    /// Port of `BDD::Add` (`Cudd_BddToAdd`): the 0-1 ADD of this BDD.
    #[doc(alias = "BDD::Add")]
    pub fn to_add(&self) -> Result<Add> {
        let r = self.mgr.op(|dd| dd.bdd_to_add(self.node));
        let n = self.mgr.check(r)?;
        Ok(Add::wrap(&self.mgr, n))
    }

    /// Port of `BDD::Transfer`: the same function in manager `destination`.
    ///
    /// The error, if any, is read from the destination manager (C++ reads the
    /// source manager's error code). Transferring to the same manager returns a
    /// copy.
    #[doc(alias = "BDD::Transfer")]
    pub fn transfer(&self, destination: &Cudd) -> Result<Bdd> {
        self.mgr.plain_vars(|| {
            if self.mgr.same(destination) {
                return Ok(self.clone());
            }
            // Flush queued derefs of both managers first. The operation runs in
            // the destination, so that is where the error code is cleared.
            self.mgr.with(|_| ());
            destination.op(|_| ());
            let r = {
                let src = self.mgr.p.manager.borrow();
                let mut dst = destination.p.manager.borrow_mut();
                src.bdd_transfer(&mut dst, self.node)
            };
            self.mgr.resume_callback_panic();
            destination.resume_callback_panic();
            let n = destination.check(r)?;
            Ok(Bdd::wrap(destination, n))
        })
    }

    /// Port of `BDD::ClippingAnd`: an approximate conjunction (under-approximation
    /// for `direction == false`, C's 0; an over-approximation for `true`).
    /// `max_depth` is the recursion depth at which the result is approximated.
    #[doc(alias = "BDD::ClippingAnd")]
    pub fn clipping_and(&self, g: &Bdd, max_depth: usize, direction: bool) -> Result<Bdd> {
        self.mgr.check_same(&g.mgr)?;
        let max_depth = self.mgr.int(max_depth)?;
        self.op2(g, |dd, f, g| dd.bdd_clipping_and(f, g, max_depth, direction as i32))
    }

    /// Port of `BDD::ClippingAndAbstract`: [`Bdd::and_abstract`] approximated
    /// as in [`Bdd::clipping_and`].
    #[doc(alias = "BDD::ClippingAndAbstract")]
    pub fn clipping_and_abstract(&self, g: &Bdd, cube: &Bdd, max_depth: usize, direction: bool) -> Result<Bdd> {
        self.mgr.plain_vars(|| {
            self.check_abstract_cube(g, cube)?;
            let max_depth = self.mgr.int(max_depth)?;
            self.op3(g, cube, |dd, f, g, c| dd.bdd_clipping_and_abstract(f, g, c, max_depth, direction as i32))
        })
    }

    /// Port of `BDD::Cofactor` (`Cudd_Cofactor`): the cofactor with respect to
    /// the cube `g`. A non-cube `g` gives `Err(CuddError::InvalidArg)`.
    #[doc(alias = "BDD::Cofactor")]
    pub fn cofactor(&self, g: &Bdd) -> Result<Bdd> {
        self.mgr.plain_vars(|| self.op2(g, |dd, f, g| dd.cofactor(f, g)))
    }

    /// Port of `BDD::VarAreSymmetric` (`Cudd_VarsAreSymmetric`).
    ///
    /// # Panics
    ///
    /// If an index does not fit C's `int`, or after a linear reordering (see
    /// [`Bdd`](Bdd#linear-reordering)).
    #[doc(alias = "BDD::VarAreSymmetric")]
    pub fn var_are_symmetric(&self, index1: usize, index2: usize) -> bool {
        let (Some(i1), Some(i2)) = (c_int(index1), c_int(index2)) else {
            panic!("Invalid argument: var_are_symmetric with an index that does not fit C's int");
        };
        self.mgr.assert_plain_vars("var_are_symmetric");
        self.mgr.with(|dd| dd.vars_are_symmetric(self.node, i1, i2)) != 0
    }

    /// Functional composition: `self[x_v := g]`, the function obtained by
    /// substituting `g` for the variable of index `v`.
    ///
    /// C: `Cudd_bddCompose` (C++ `BDD::Compose`): the ITE of `g` and the two
    /// cofactors of `self` with respect to `x_v`. If `v` is not a variable
    /// index of the manager the call fails (C returns `NULL`). Other errors: see [the
    /// type-level list](Bdd#errors). To substitute several variables at once
    /// use [`Bdd::vector_compose`].
    ///
    /// # Errors
    ///
    /// `Err(CuddError::InvalidArg)` if `v` is not a variable index (C returns
    /// NULL without an error code).
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::new();
    /// let x = mgr.bdd_var(0)?;
    /// let y = mgr.bdd_var(1)?;
    /// let z = mgr.bdd_var(2)?;
    /// let f = &x & &y;
    /// assert!(f.compose(&z, 0)? == &z & &y);          // x := z
    /// assert!(f.compose(&mgr.bdd_one(), 1)? == x);    // y := 1
    /// assert!(f.compose(&!&y, 0)?.is_zero());         // x := ¬y
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "BDD::Compose")]
    pub fn compose(&self, g: &Bdd, v: usize) -> Result<Bdd> {
        self.mgr.plain_vars(|| {
            self.mgr.check_same(&g.mgr)?;
            let v = self.mgr.var_index(v)?;
            self.op2(g, |dd, f, g| dd.bdd_compose(f, g, v))
        })
    }

    /// Port of `BDD::Permute`: renames variable `i` to `permut[i]`.
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::new();
    /// let x = mgr.bdd_var(0)?;
    /// let y = mgr.bdd_var(1)?;
    /// let f = &x & !&y;
    /// // permut[i] is the new index of variable i.
    /// assert!(f.permute(&[1, 0])? == &y & !&x);
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    ///
    /// `permut` needs an entry for each variable, each a variable index;
    /// otherwise `Err(InvalidArg)` (C reads out of bounds).
    #[doc(alias = "BDD::Permute")]
    pub fn permute(&self, permut: &[usize]) -> Result<Bdd> {
        self.mgr.plain_vars(|| {
            let permut = self.mgr.substitution(permut)?;
            self.op1(|dd, f| dd.bdd_permute(f, &permut))
        })
    }

    /// Port of `BDD::SwapVariables`: swaps the variables of `x` and `y`.
    ///
    /// `y` shorter than `x` is `Err(InvalidArg)` (C++ reads `y[i]` for `i < x.size()`).
    #[doc(alias = "BDD::SwapVariables")]
    pub fn swap_variables(&self, x: &[Bdd], y: &[Bdd]) -> Result<Bdd> {
        self.mgr.plain_vars(|| {
            self.check_vec(x)?;
            self.check_vec(y)?;
            self.check_index_vec(x)?;
            self.check_index_vec(y)?;
            self.mgr.require(y.len() >= x.len())?;
            let (xs, ys, n) = (nodes(x), nodes(y), self.mgr.int(x.len())?);
            self.op1(|dd, f| dd.bdd_swap_variables(f, &xs, &ys, n))
        })
    }

    /// Port of `BDD::AdjPermuteX`.
    #[doc(alias = "BDD::AdjPermuteX")]
    pub fn adj_permute_x(&self, x: &[Bdd]) -> Result<Bdd> {
        self.mgr.plain_vars(|| {
            self.check_vec(x)?;
            self.check_index_vec(x)?;
            let (xs, n) = (nodes(x), self.mgr.int(x.len())?);
            self.op1(|dd, f| dd.bdd_adj_permute_x(f, &xs, n))
        })
    }

    /// Port of `BDD::VectorCompose`: substitutes `vector[i]` for variable `i`
    /// (`vector` must have one entry per BDD variable).
    ///
    /// `vector` needs an entry for each variable; otherwise `Err(InvalidArg)`.
    #[doc(alias = "BDD::VectorCompose")]
    pub fn vector_compose(&self, vector: &[Bdd]) -> Result<Bdd> {
        self.mgr.plain_vars(|| {
            self.check_vec(vector)?;
            let n = self.mgr.read_size();
            self.mgr.require(vector.len() >= n)?;
            let vs = nodes(&vector[..n]);
            self.op1(|dd, f| dd.bdd_vector_compose(f, &vs))
        })
    }

    /// Port of `BDD::IsVarEssential`: whether `self` implies the literal of
    /// variable `id` that is positive if `phase`, else negative. As with
    /// [`Cudd::bdd_var`], a variable that does not exist is created.
    ///
    /// # Panics
    ///
    /// If `id` is not a possible variable index, or after a linear reordering
    /// (see [`Bdd`](Bdd#linear-reordering)).
    #[doc(alias = "BDD::IsVarEssential")]
    pub fn is_var_essential(&self, id: usize, phase: bool) -> bool {
        let Some(id) = c_int(id).filter(|&id| id < CUDD_MAXINDEX as i32 - 1) else {
            panic!("Invalid argument: is_var_essential with an invalid index");
        };
        self.mgr.assert_plain_vars("is_var_essential");
        self.mgr.op(|dd| dd.bdd_is_var_essential(self.node, id, phase as i32)) != 0
    }

    /// Port of `BDD::Constrain` (generalized cofactor).
    #[doc(alias = "BDD::Constrain")]
    pub fn constrain(&self, c: &Bdd) -> Result<Bdd> {
        self.op2(c, |dd, f, c| dd.bdd_constrain(f, c))
    }

    /// Port of `BDD::Restrict`.
    #[doc(alias = "BDD::Restrict")]
    pub fn restrict(&self, c: &Bdd) -> Result<Bdd> {
        self.mgr.plain_vars(|| self.op2(c, |dd, f, c| dd.bdd_restrict(f, c)))
    }

    /// Port of `BDD::NPAnd`.
    #[doc(alias = "BDD::NPAnd")]
    pub fn np_and(&self, g: &Bdd) -> Result<Bdd> {
        self.op2(g, |dd, f, g| dd.bdd_np_and(f, g))
    }

    fn vector_result(&self, r: Option<Vec<DdNode>>) -> Result<Vec<Bdd>> {
        let v = match r {
            Some(v) => v,
            None => return Err(self.mgr.dd_error(false)),
        };
        let size = self.mgr.read_size();
        let mut out = Vec::with_capacity(size);
        for &n in v.iter().take(size) {
            self.mgr.with(|dd| dd.deref(n));
            out.push(Bdd::wrap(&self.mgr, n));
        }
        Ok(out)
    }

    /// Port of `BDD::ConstrainDecomp`: one factor per BDD variable.
    #[doc(alias = "BDD::ConstrainDecomp")]
    pub fn constrain_decomp(&self) -> Result<Vec<Bdd>> {
        let r = self.mgr.op(|dd| dd.bdd_constrain_decomp(self.node));
        self.vector_result(r)
    }

    /// Port of `BDD::CharToVect`: the vector of functions whose image is this
    /// characteristic function.
    #[doc(alias = "BDD::CharToVect")]
    pub fn char_to_vect(&self) -> Result<Vec<Bdd>> {
        self.mgr.plain_vars(|| {
            let r = self.mgr.op(|dd| dd.bdd_char_to_vect(self.node));
            self.vector_result(r)
        })
    }

    /// Port of `BDD::LICompaction`.
    #[doc(alias = "BDD::LICompaction")]
    pub fn li_compaction(&self, c: &Bdd) -> Result<Bdd> {
        self.op2(c, |dd, f, c| dd.bdd_li_compaction(f, c))
    }

    /// Port of `BDD::Squeeze`: a small BDD between `self` and `u`.
    #[doc(alias = "BDD::Squeeze")]
    pub fn squeeze(&self, u: &Bdd) -> Result<Bdd> {
        self.op2(u, |dd, l, u| dd.bdd_squeeze(l, u))
    }

    /// Port of `BDD::Interpolate`: an interpolant between `self` and `u`.
    #[doc(alias = "BDD::Interpolate")]
    pub fn interpolate(&self, u: &Bdd) -> Result<Bdd> {
        self.op2(u, |dd, l, u| dd.bdd_interpolate(l, u))
    }

    /// Port of `BDD::LiteralSetIntersection`.
    #[doc(alias = "BDD::LiteralSetIntersection")]
    pub fn literal_set_intersection(&self, g: &Bdd) -> Result<Bdd> {
        self.mgr.plain_vars(|| self.op2(g, |dd, f, g| dd.bdd_literal_set_intersection(f, g)))
    }

    /// Port of `BDD::PrioritySelect`.
    #[doc(alias = "BDD::PrioritySelect")]
    pub fn priority_select(
        &self,
        x: &[Bdd],
        y: &[Bdd],
        z: Option<&[Bdd]>,
        pi: Option<&Bdd>,
        pifunc: Option<DdPrfp>,
    ) -> Result<Bdd> {
        self.mgr.plain_vars(|| {
            self.check_vec(x)?;
            self.check_vec(y)?;
            if let Some(z) = z {
                self.check_vec(z)?;
            }
            if let Some(pi) = pi {
                self.mgr.check_same(&pi.mgr)?;
            }
            let (xs, ys) = (nodes(x), nodes(y));
            let zs = z.map(nodes);
            let pin = pi.map(|p| p.node);
            let n = self.mgr.int(xs.len())?;
            self.op1(|dd, f| dd.priority_select(f, &xs, &ys, zs.as_deref(), pin, n, pifunc))
        })
    }

    /// Port of `BDD::CProjection`.
    #[doc(alias = "BDD::CProjection")]
    pub fn c_projection(&self, y: &Bdd) -> Result<Bdd> {
        self.mgr.plain_vars(|| self.op2(y, |dd, r, y| dd.c_projection(r, y)))
    }

    /// Port of `BDD::MinHammingDist`: the smallest number of variables whose
    /// values must change to turn the assignment `minterm` (by variable index)
    /// into one that satisfies `self`, or `upper_bound` if that is smaller or
    /// `self` is zero. `None` if the computation failed (C's
    /// `CUDD_OUT_OF_MEM`; [`Cudd::read_error_code`] has the reason).
    ///
    /// # Panics
    ///
    /// If `minterm` has fewer than `read_size()` entries, if `upper_bound` does
    /// not fit C's `int`, or after a linear reordering (see
    /// [`Bdd`](Bdd#linear-reordering)).
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::new();
    /// let f = mgr.bdd_var(0)? & mgr.bdd_var(1)?;
    /// assert_eq!(f.min_hamming_dist(&[false, false], 5), Some(2));
    /// assert_eq!(f.min_hamming_dist(&[true, true], 5), Some(0));
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "BDD::MinHammingDist")]
    pub fn min_hamming_dist(&self, minterm: &[bool], upper_bound: usize) -> Option<usize> {
        assert!(minterm.len() >= self.mgr.read_size(), "Invalid argument: min_hamming_dist needs one entry per variable");
        self.mgr.assert_plain_vars("min_hamming_dist");
        let bound = c_int(upper_bound).expect("Invalid argument: min_hamming_dist with a bound that does not fit C's int");
        let minterm = c_bools(minterm);
        let r = self.mgr.op(|dd| dd.min_hamming_dist(self.node, &minterm, bound));
        (r != CUDD_OUT_OF_MEM).then(|| size(r))
    }

    /// Port of `BDD::Eval`: the value (constant BDD) for the assignment
    /// `inputs`, where `inputs[i]` is the value of the variable of index `i`.
    ///
    /// # Errors
    ///
    /// `Err(CuddError::InvalidArg)` if `inputs` has fewer than `read_size()`
    /// entries.
    ///
    /// ```
    /// use cudd::obj::{Cudd, CuddError};
    /// let mgr = Cudd::with_vars(2, 0);
    /// let f = mgr.bdd_var(0)? & !mgr.bdd_var(1)?;
    /// assert!(f.eval(&[true, false])?.is_one());
    /// assert_eq!(f.eval(&[true]).err(), Some(CuddError::InvalidArg));
    /// # Ok::<(), CuddError>(())
    /// ```
    #[doc(alias = "BDD::Eval")]
    pub fn eval(&self, inputs: &[bool]) -> Result<Bdd> {
        self.mgr.plain_vars(|| {
            self.mgr.require(inputs.len() >= self.mgr.read_size())?;
            let inputs = c_bools(inputs);
            let r = self.mgr.with(|dd| dd.eval(self.node, &inputs));
            Ok(Bdd::wrap(&self.mgr, r))
        })
    }

    /// Port of `BDD::Decreasing`.
    ///
    /// `i` must be a variable index (`i < read_size()`); otherwise
    /// `Err(InvalidArg)` (C asserts).
    #[doc(alias = "BDD::Decreasing")]
    pub fn decreasing(&self, i: usize) -> Result<Bdd> {
        self.mgr.plain_vars(|| {
            let i = self.mgr.var_index(i)?;
            self.op1(|dd, f| dd.decreasing(f, i))
        })
    }

    /// Port of `BDD::Increasing`.
    ///
    /// `i` must be a variable index; otherwise `Err(InvalidArg)` (C asserts).
    #[doc(alias = "BDD::Increasing")]
    pub fn increasing(&self, i: usize) -> Result<Bdd> {
        self.mgr.plain_vars(|| {
            let i = self.mgr.var_index(i)?;
            self.op1(|dd, f| dd.increasing(f, i))
        })
    }

    /// Port of `BDD::LeqUnless`: whether `self ≤ g` outside `d`.
    #[doc(alias = "BDD::LeqUnless")]
    pub fn leq_unless(&self, g: &Bdd, d: &Bdd) -> bool {
        self.mgr.assert_same(&g.mgr);
        self.mgr.assert_same(&d.mgr);
        self.mgr.with(|dd| dd.bdd_leq_unless(self.node, g.node, d.node)) != 0
    }

    /// Port of `BDD::MakePrime`: expands the cube `self` to a prime implicant of
    /// `f`. `self` must be a cube (`Err(CuddError::InvalidArg)` otherwise).
    #[doc(alias = "BDD::MakePrime")]
    pub fn make_prime(&self, f: &Bdd) -> Result<Bdd> {
        self.mgr.plain_vars(|| {
            self.mgr.check_same(&f.mgr)?;
            if !self.is_cube() {
                self.mgr.call_error_handler("Invalid argument.");
                return Err(CuddError::InvalidArg);
            }
            // C fails or returns a cube that is not prime if a reordering starts inside (CD-166).
            self.op2(f, |dd, c, f| without_autodyn(dd, |dd| dd.bdd_make_prime(c, f)))
        })
    }

    /// Port of `BDD::MaximallyExpand`: the prime implicants of `f` that contain
    /// `self` and are contained in `ub`.
    #[doc(alias = "BDD::MaximallyExpand")]
    pub fn maximally_expand(&self, ub: &Bdd, f: &Bdd) -> Result<Bdd> {
        self.op3(ub, f, |dd, lb, ub, f| dd.bdd_maximally_expand(lb, ub, f))
    }

    /// Port of `BDD::LargestPrimeUnate`.
    #[doc(alias = "BDD::LargestPrimeUnate")]
    pub fn largest_prime_unate(&self, phases: &Bdd) -> Result<Bdd> {
        self.mgr.plain_vars(|| self.op2(phases, |dd, f, p| dd.bdd_largest_prime_unate(f, p)))
    }

    /// Port of `BDD::SolveEqn`: solves `self(x, y) = 0` for the `n` unknowns in
    /// the cube `y`. Returns the consistency condition, the solutions (C++
    /// appends them to `G`) and the indices of the unknowns (C++ `yIndex`).
    ///
    /// `n` must be the number of variables of the cube `y`; otherwise
    /// `Err(InvalidArg)` (C writes `yIndex` past `n`, and C++ wraps the
    /// uninitialized entries of `G` beyond the cube's size).
    #[doc(alias = "BDD::SolveEqn")]
    pub fn solve_eqn(&self, y: &Bdd, n: usize) -> Result<(Bdd, Vec<Bdd>, Vec<usize>)> {
        self.mgr.plain_vars(|| {
            self.mgr.check_same(&y.mgr)?;
            let ny = self.mgr.with(|dd| dd.support_size(y.node));
            self.mgr.require(n == size(ny))?;
            let mut g = vec![DdNode::NULL; n];
            let (r, y_index) = self.mgr.op(|dd| dd.solve_eqn(self.node, y.node, &mut g, ny));
            // `res` first: it has no reference yet, and the derefs below run queued
            // operations (see `Cudd::ref_node`). The solutions hold C's reference.
            let res = Bdd::wrap(&self.mgr, self.mgr.check(r)?);
            let mut sols = Vec::with_capacity(g.len());
            for &gi in &g {
                sols.push(Bdd::wrap(&self.mgr, gi));
                self.mgr.with(|dd| dd.recursive_deref(gi));
            }
            Ok((res, sols, y_index.into_iter().map(size).collect()))
        })
    }

    /// Port of `BDD::VerifySol`: substitutes the solutions `g` into `self`.
    ///
    /// `y_index` shorter than `g`, or holding a value that is not a variable
    /// index, is `Err(InvalidArg)`.
    #[doc(alias = "BDD::VerifySol")]
    pub fn verify_sol(&self, g: &[Bdd], y_index: &[usize]) -> Result<Bdd> {
        self.mgr.plain_vars(|| {
            self.check_vec(g)?;
            let size = self.mgr.read_size();
            self.mgr.require(y_index.len() >= g.len() && y_index[..g.len()].iter().all(|&v| v < size))?;
            let (gs, n) = (nodes(g), self.mgr.int(g.len())?);
            let yi = self.mgr.ints(&y_index[..g.len()])?;
            self.op1(|dd, f| dd.verify_sol(f, &gs, yi, n))
        })
    }

    /// Port of `BDD::PrintCover()`: prints a sum-of-products cover on the
    /// manager's stdout (`Cudd_bddPrintCover(f, f)`).
    #[doc(alias = "BDD::PrintCover", alias = "BDD::PrintCover()")]
    pub fn print_cover(&self) -> Result<()> {
        let r = self.mgr.op(|dd| {
            let _ = dd.read_stdout().flush();
            dd.bdd_print_cover(self.node, self.node)
        });
        self.mgr.check_int(r == 1)
    }

    /// Port of `BDD::PrintCover(const BDD& u)`: a cover of the interval
    /// `[self, u]`.
    pub fn print_cover_with(&self, u: &Bdd) -> Result<()> {
        self.mgr.check_same(&u.mgr)?;
        let r = self.mgr.op(|dd| {
            let _ = dd.read_stdout().flush();
            dd.bdd_print_cover(self.node, u.node)
        });
        self.mgr.check_int(r == 1)
    }

    /// Port of `BDD::EstimateCofactor`: an estimate of the number of nodes of
    /// the cofactor of `self` with respect to variable `i` (`phase`: the
    /// positive cofactor), without building it.
    ///
    /// `i` must be a variable index; otherwise `Err(InvalidArg)` (C reads `perm[i]`).
    #[doc(alias = "BDD::EstimateCofactor")]
    pub fn estimate_cofactor(&self, i: usize, phase: bool) -> Result<usize> {
        self.mgr.plain_vars(|| {
            let i = self.mgr.var_index(i)?;
            let r = self.mgr.op(|dd| dd.estimate_cofactor(self.node, i, phase as i32));
            self.mgr.check_int(r != CUDD_OUT_OF_MEM)?;
            Ok(size(r))
        })
    }

    /// Port of `BDD::EstimateCofactorSimple`: a coarser and cheaper estimate
    /// than [`Bdd::estimate_cofactor`], for the positive cofactor.
    ///
    /// # Panics
    ///
    /// If `i` does not fit C's `int`, or after a linear reordering (see
    /// [`Bdd`](Bdd#linear-reordering)).
    #[doc(alias = "BDD::EstimateCofactorSimple")]
    pub fn estimate_cofactor_simple(&self, i: usize) -> usize {
        let i = c_int(i).expect("Invalid argument: estimate_cofactor_simple with an index that does not fit C's int");
        self.mgr.assert_plain_vars("estimate_cofactor_simple");
        size(self.mgr.with(|dd| dd.estimate_cofactor_simple(self.node, i)))
    }

    /// One cube (product term) contained in the function: a vector with one
    /// entry per manager variable, indexed by variable index: `Some(false)`
    /// (negative literal), `Some(true)` (positive literal) or `None` (don't
    /// care), as in [`Bdd::cubes`]. (C writes 0, 1 or 2.)
    ///
    /// C: `Cudd_bddPickOneCube` (C++ `BDD::PickOneCube`). The cube is a path to
    /// one in the BDD; at a node where neither branch is the constant zero, the
    /// branch is chosen with `Cudd_Random`, so the result depends on the manager's random
    /// state (it is reproducible from a fresh manager or after
    /// [`Cudd::srandom`]). Every assignment matching the cube satisfies `self`.
    /// The constant zero has no cube: `Err(CuddError::InvalidArg)`.
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::new();
    /// let x = mgr.bdd_var(0)?;
    /// let y = mgr.bdd_var(1)?;
    /// let _z = mgr.bdd_var(2)?;
    /// let f = &x & !&y;
    /// // x ∧ ¬y, z don't care
    /// assert_eq!(f.pick_one_cube()?, [Some(true), Some(false), None]);
    /// let g = &x | &y;
    /// let c = g.pick_one_cube()?;
    /// assert!(c[0] == Some(true) || c[1] == Some(true));
    /// assert!(mgr.bdd_zero().pick_one_cube().is_err());
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "BDD::PickOneCube")]
    pub fn pick_one_cube(&self) -> Result<Vec<Option<bool>>> {
        self.mgr.plain_vars(|| {
            let (r, s) = self.mgr.op(|dd| {
                let mut s = vec![0i8; size(dd.read_size())];
                let r = dd.bdd_pick_one_cube(self.node, &mut s);
                (r, s)
            });
            self.mgr.check_int(r == 1)?;
            Ok(s.into_iter().map(|l| super::iter::literal(l.into())).collect())
        })
    }

    /// Port of `BDD::PickOneMinterm`: one minterm over `vars`. The zero BDD
    /// gives `Err(CuddError::InvalidArg)`.
    #[doc(alias = "BDD::PickOneMinterm")]
    pub fn pick_one_minterm(&self, vars: &[Bdd]) -> Result<Bdd> {
        self.mgr.plain_vars(|| {
            self.check_vec(vars)?;
            self.check_index_vec(vars)?;
            let (vs, n) = (nodes(vars), self.mgr.int(vars.len())?);
            self.op1(|dd, f| dd.bdd_pick_one_minterm(f, &vs, n))
        })
    }
}

/// Approximation, decomposition, subsetting, ISOP and factored forms (C files of
/// work packages G4a and G5).
impl Bdd {
    /// Port of `BDD::UnderApprox` (`Cudd_UnderApprox`): a subset of `self`
    /// with at most about `threshold` nodes (0: as small as possible).
    #[doc(alias = "BDD::UnderApprox")]
    pub fn under_approx(&self, num_vars: usize, threshold: usize, safe: bool, quality: f64) -> Result<Bdd> {
        let (n, t) = (self.mgr.int(num_vars)?, self.mgr.int(threshold)?);
        self.op1(|dd, f| dd.under_approx(f, n, t, safe as i32, quality))
    }

    /// Port of `BDD::OverApprox` (`Cudd_OverApprox`): a superset of `self`.
    #[doc(alias = "BDD::OverApprox")]
    pub fn over_approx(&self, num_vars: usize, threshold: usize, safe: bool, quality: f64) -> Result<Bdd> {
        let (n, t) = (self.mgr.int(num_vars)?, self.mgr.int(threshold)?);
        self.op1(|dd, f| dd.over_approx(f, n, t, safe as i32, quality))
    }

    /// Port of `BDD::RemapUnderApprox` (`Cudd_RemapUnderApprox`). C++
    /// defaults: `threshold = 0`, `quality = 1.0`.
    #[doc(alias = "BDD::RemapUnderApprox")]
    pub fn remap_under_approx(&self, num_vars: usize, threshold: usize, quality: f64) -> Result<Bdd> {
        let (n, t) = (self.mgr.int(num_vars)?, self.mgr.int(threshold)?);
        self.op1(|dd, f| dd.remap_under_approx(f, n, t, quality))
    }

    /// Port of `BDD::RemapOverApprox` (`Cudd_RemapOverApprox`).
    #[doc(alias = "BDD::RemapOverApprox")]
    pub fn remap_over_approx(&self, num_vars: usize, threshold: usize, quality: f64) -> Result<Bdd> {
        let (n, t) = (self.mgr.int(num_vars)?, self.mgr.int(threshold)?);
        self.op1(|dd, f| dd.remap_over_approx(f, n, t, quality))
    }

    /// Port of `BDD::BiasedUnderApprox` (`Cudd_BiasedUnderApprox`).
    #[doc(alias = "BDD::BiasedUnderApprox")]
    pub fn biased_under_approx(
        &self,
        bias: &Bdd,
        num_vars: usize,
        threshold: usize,
        quality1: f64,
        quality0: f64,
    ) -> Result<Bdd> {
        self.mgr.check_same(&bias.mgr)?;
        let (n, t) = (self.mgr.int(num_vars)?, self.mgr.int(threshold)?);
        self.op2(bias, |dd, f, b| dd.biased_under_approx(f, b, n, t, quality1, quality0))
    }

    /// Port of `BDD::BiasedOverApprox` (`Cudd_BiasedOverApprox`).
    #[doc(alias = "BDD::BiasedOverApprox")]
    pub fn biased_over_approx(
        &self,
        bias: &Bdd,
        num_vars: usize,
        threshold: usize,
        quality1: f64,
        quality0: f64,
    ) -> Result<Bdd> {
        self.mgr.check_same(&bias.mgr)?;
        let (n, t) = (self.mgr.int(num_vars)?, self.mgr.int(threshold)?);
        self.op2(bias, |dd, f, b| dd.biased_over_approx(f, b, n, t, quality1, quality0))
    }

    /// `Err(InvalidArg)` if a linear reordering (`CuddReorderingType::Linear`,
    /// `LinearConverge`) has replaced the projection function of a variable in
    /// the support by a function of several variables. `Cudd_SubsetHeavyBranch`
    /// and `Cudd_SubsetShortPaths` rebuild the nodes of `self` as
    /// `ITE(vars[i], T, E)`, so C then returns functions that are not subsets,
    /// and `Cudd_SubsetCompress` reads out of bounds. The `Gen` decompositions
    /// do the same, and their pieces do not give `self` back (CD-164).
    fn check_projections(&self) -> Result<()> {
        let ok = self.mgr.with(|dd| dd.support_indices(self.node).into_iter().all(|i| super::is_projection(dd, i)));
        self.mgr.require(ok)
    }

    /// The `num_vars` of the short-path functions as a C `int`:
    /// `Err(InvalidArg)` unless it is 0 or at least the support size, and
    /// below `i32::MAX`.
    fn path_vars(&self, num_vars: usize) -> Result<i32> {
        let n = self.mgr.int(num_vars)?;
        let support = self.mgr.with(|dd| dd.support_size(self.node));
        self.mgr.require(n < i32::MAX && (n == 0 || n >= support))?;
        self.check_projections()?;
        Ok(n)
    }

    /// The two-way decompositions. C++ checks `result == 2`, then wraps both
    /// pieces (`Cudd_Ref`) and releases the references C returned. C returns a
    /// single piece (`result == 1`) when the decomposition is trivial, and C++
    /// then reports "Unexpected error."; Rust returns that piece with the
    /// neutral element (one for conjunctive, zero for disjunctive
    /// decompositions) instead.
    fn decomp(&self, disj: bool, f: impl FnOnce(&mut DdManager, DdNode) -> (i32, Vec<DdNode>)) -> Result<(Bdd, Bdd)> {
        let (r, pieces) = self.mgr.op(|dd| f(dd, self.node));
        if r != 2 && r != 1 {
            self.mgr.with(|dd| {
                for &p in &pieces {
                    dd.recursive_deref(p);
                }
            });
            return Err(self.mgr.dd_error(true));
        }
        let g = Bdd::wrap(&self.mgr, pieces[0]);
        let h = if r == 2 {
            Bdd::wrap(&self.mgr, pieces[1])
        } else if disj {
            self.mgr.bdd_zero()
        } else {
            self.mgr.bdd_one()
        };
        self.mgr.with(|dd| {
            for &p in &pieces {
                dd.recursive_deref(p);
            }
        });
        Ok((g, h))
    }

    /// Port of `BDD::ApproxConjDecomp`: `(g, h)` with `g & h == self`.
    #[doc(alias = "BDD::ApproxConjDecomp")]
    pub fn approx_conj_decomp(&self) -> Result<(Bdd, Bdd)> {
        self.decomp(false, |dd, f| dd.bdd_approx_conj_decomp(f))
    }

    /// Port of `BDD::ApproxDisjDecomp`: `(g, h)` with `g | h == self`.
    #[doc(alias = "BDD::ApproxDisjDecomp")]
    pub fn approx_disj_decomp(&self) -> Result<(Bdd, Bdd)> {
        self.decomp(true, |dd, f| dd.bdd_approx_disj_decomp(f))
    }

    /// Port of `BDD::IterConjDecomp`.
    #[doc(alias = "BDD::IterConjDecomp")]
    pub fn iter_conj_decomp(&self) -> Result<(Bdd, Bdd)> {
        self.decomp(false, |dd, f| dd.bdd_iter_conj_decomp(f))
    }

    /// Port of `BDD::IterDisjDecomp`.
    #[doc(alias = "BDD::IterDisjDecomp")]
    pub fn iter_disj_decomp(&self) -> Result<(Bdd, Bdd)> {
        self.decomp(true, |dd, f| dd.bdd_iter_disj_decomp(f))
    }

    /// Port of `BDD::GenConjDecomp`.
    ///
    /// After a linear reordering that changed the projection functions, the
    /// result is `Err(InvalidArg)` (C returns wrong functions).
    #[doc(alias = "BDD::GenConjDecomp")]
    pub fn gen_conj_decomp(&self) -> Result<(Bdd, Bdd)> {
        self.check_projections()?;
        self.decomp(false, |dd, f| dd.bdd_gen_conj_decomp(f))
    }

    /// Port of `BDD::GenDisjDecomp`.
    ///
    /// After a linear reordering that changed the projection functions, the
    /// result is `Err(InvalidArg)` (C returns wrong functions).
    #[doc(alias = "BDD::GenDisjDecomp")]
    pub fn gen_disj_decomp(&self) -> Result<(Bdd, Bdd)> {
        self.check_projections()?;
        self.decomp(true, |dd, f| dd.bdd_gen_disj_decomp(f))
    }

    /// Port of `BDD::VarConjDecomp`.
    #[doc(alias = "BDD::VarConjDecomp")]
    pub fn var_conj_decomp(&self) -> Result<(Bdd, Bdd)> {
        self.decomp(false, |dd, f| dd.bdd_var_conj_decomp(f))
    }

    /// Port of `BDD::VarDisjDecomp`.
    #[doc(alias = "BDD::VarDisjDecomp")]
    pub fn var_disj_decomp(&self) -> Result<(Bdd, Bdd)> {
        self.decomp(true, |dd, f| dd.bdd_var_disj_decomp(f))
    }

    /// Port of `BDD::Minimize` (`Cudd_bddMinimize`): a small BDD that agrees
    /// with `self` where `c` holds.
    #[doc(alias = "BDD::Minimize")]
    pub fn minimize(&self, c: &Bdd) -> Result<Bdd> {
        self.op2(c, |dd, f, c| dd.bdd_minimize(f, c))
    }

    /// Port of `BDD::SubsetCompress`.
    ///
    /// `nvars` and the errors as for [`Bdd::subset_short_paths`] (C passes
    /// `nvars` on to `Cudd_SubsetShortPaths`).
    #[doc(alias = "BDD::SubsetCompress")]
    pub fn subset_compress(&self, nvars: usize, threshold: usize) -> Result<Bdd> {
        let (n, t) = (self.path_vars(nvars)?, self.mgr.int(threshold)?);
        self.op1(|dd, f| dd.subset_compress(f, n, t))
    }

    /// Port of `BDD::SupersetCompress`.
    ///
    /// `nvars` and the errors as for [`Bdd::subset_short_paths`].
    #[doc(alias = "BDD::SupersetCompress")]
    pub fn superset_compress(&self, nvars: usize, threshold: usize) -> Result<Bdd> {
        let (n, t) = (self.path_vars(nvars)?, self.mgr.int(threshold)?);
        self.op1(|dd, f| dd.superset_compress(f, n, t))
    }

    /// Port of `BDD::SplitSet` (`Cudd_SplitSet`): a subset of `self` with `m`
    /// minterms over `x_vars`.
    ///
    /// `m` must be a whole number of minterms (`m >= 0`, at most the number
    /// of minterms of `self`; more than `2^x_vars.len()` gives `Err`, as in
    /// C), and `x_vars` must be distinct variables that contain the
    /// support of `self`; otherwise `Err(InvalidArg)` (C then reads past
    /// `xVars` or recurses until the stack overflows).
    #[doc(alias = "BDD::SplitSet")]
    pub fn split_set(&self, x_vars: &[Bdd], m: f64) -> Result<Bdd> {
        self.mgr.plain_vars(|| {
            self.check_vec(x_vars)?;
            let xs = nodes(x_vars);
            // x_vars: distinct variables (C reads `xVars[i]->index`, and a
            // repeated variable makes C's minterm bookkeeping wrong: endless
            // recursion), covering the support of `self`.
            let covered = self.mgr.with(|dd| {
                let vars: Vec<u32> = xs.iter().map(|&x| dd.node_read_index(x)).collect();
                let plain = xs.iter().all(|&x| !x.is_complement() && dd.is_constant(x) == 0);
                let distinct = vars.iter().enumerate().all(|(k, v)| !vars[..k].contains(v));
                plain && distinct && dd.support_indices(self.node).iter().all(|&i| vars.contains(&(i as u32)))
            });
            self.mgr.require(m >= 0.0 && m.fract() == 0.0 && covered)?;
            let n = self.mgr.int(xs.len())?;
            // C also needs m <= the number of minterms of `self` (or m == 0, or
            // a zero `self`, or m > 2^n, which C rejects): otherwise it recurses
            // without end.
            let enough = m == 0.0 || self.is_zero() || m > 2f64.powi(n) || m <= self.mgr.with(|dd| dd.count_minterm(self.node, n));
            self.mgr.require(enough)?;
            self.op1(|dd, f| dd.split_set(f, &xs, n, m))
        })
    }

    /// Port of `BDD::SubsetHeavyBranch`.
    ///
    /// After a linear reordering that changed the projection functions, the
    /// result is `Err(InvalidArg)` (C returns wrong functions).
    #[doc(alias = "BDD::SubsetHeavyBranch")]
    pub fn subset_heavy_branch(&self, num_vars: usize, threshold: usize) -> Result<Bdd> {
        let (n, t) = (self.mgr.int(num_vars)?, self.mgr.int(threshold)?);
        self.check_projections()?;
        self.op1(|dd, f| dd.subset_heavy_branch(f, n, t))
    }

    /// Port of `BDD::SupersetHeavyBranch`.
    ///
    /// After a linear reordering that changed the projection functions, the
    /// result is `Err(InvalidArg)` (C returns wrong functions).
    #[doc(alias = "BDD::SupersetHeavyBranch")]
    pub fn superset_heavy_branch(&self, num_vars: usize, threshold: usize) -> Result<Bdd> {
        let (n, t) = (self.mgr.int(num_vars)?, self.mgr.int(threshold)?);
        self.check_projections()?;
        self.op1(|dd, f| dd.superset_heavy_branch(f, n, t))
    }

    /// Port of `BDD::SubsetShortPaths`.
    ///
    /// `num_vars` must be 0 (all variables) or at least the support size of
    /// `self`, and below C's `INT_MAX`; otherwise `Err(InvalidArg)` (C allocates
    /// `num_vars + 1` path lengths and indexes them by path length).
    ///
    /// After a linear reordering that changed the projection functions, the
    /// result is `Err(InvalidArg)` (C returns wrong functions).
    #[doc(alias = "BDD::SubsetShortPaths")]
    pub fn subset_short_paths(&self, num_vars: usize, threshold: usize, hardlimit: bool) -> Result<Bdd> {
        let (n, t) = (self.path_vars(num_vars)?, self.mgr.int(threshold)?);
        self.op1(|dd, f| dd.subset_short_paths(f, n, t, hardlimit as i32))
    }

    /// Port of `BDD::SupersetShortPaths`.
    ///
    /// `num_vars` and the errors as for [`Bdd::subset_short_paths`].
    #[doc(alias = "BDD::SupersetShortPaths")]
    pub fn superset_short_paths(&self, num_vars: usize, threshold: usize, hardlimit: bool) -> Result<Bdd> {
        let (n, t) = (self.path_vars(num_vars)?, self.mgr.int(threshold)?);
        self.op1(|dd, f| dd.superset_short_paths(f, n, t, hardlimit as i32))
    }

    /// Port of `BDD::zddIsop` (`Cudd_zddIsop`): an irredundant sum of products
    /// between `self` (lower bound) and `u` (upper bound). Returns the BDD of
    /// the cover and the cover as a ZDD (C++ `*zdd_I`), which uses the ZDD
    /// variables `2i` and `2i+1` for the literals of BDD variable `i` (see
    /// [`Cudd::zdd_vars_from_bdd_vars`]).
    #[doc(alias = "BDD::zddIsop")]
    pub fn zdd_isop(&self, u: &Bdd) -> Result<(Bdd, Zdd)> {
        self.mgr.check_same(&u.mgr)?;
        let r = self.mgr.op(|dd| dd.zdd_isop(self.node, u.node));
        let (b, z) = match r {
            Some(p) => p,
            None => return Err(self.mgr.dd_error(false)),
        };
        let z = Zdd::wrap(&self.mgr, z);
        Ok((Bdd::wrap(&self.mgr, b), z))
    }

    /// Port of `BDD::Isop` (`Cudd_bddIsop`): the BDD of an irredundant sum of
    /// products between `self` and `u`.
    #[doc(alias = "BDD::Isop")]
    pub fn isop(&self, u: &Bdd) -> Result<Bdd> {
        self.op2(u, |dd, l, u| dd.bdd_isop(l, u))
    }

    /// Port of `BDD::PortToZdd` (`Cudd_zddPortFromBdd`).
    #[doc(alias = "BDD::PortToZdd")]
    pub fn port_to_zdd(&self) -> Result<Zdd> {
        let r = self.mgr.op(|dd| dd.zdd_port_from_bdd(self.node));
        let n = self.mgr.check(r)?;
        Ok(Zdd::wrap(&self.mgr, n))
    }

    /// Port of `BDD::PrintFactoredForm` with `fp = stdout`: prints the
    /// factored form on the manager's stdout. `inames` are the variable names
    /// (`None`: C's `NULL`, which prints `x<index>`).
    #[doc(alias = "BDD::PrintFactoredForm")]
    pub fn print_factored_form(&self, inames: Option<&[&str]>) -> Result<()> {
        let r = self.mgr.op_out(|dd, out| dd.dump_factored_form(0, &[self.node], inames, None, out));
        self.mgr.check_int(r == 1)
    }

    /// Port of `BDD::PrintFactoredForm` with an explicit `fp`.
    pub fn print_factored_form_to(&self, inames: Option<&[&str]>, fp: &mut dyn Write) -> Result<()> {
        let r = self.mgr.op(|dd| dd.dump_factored_form(0, &[self.node], inames, None, fp));
        self.mgr.check_int(r == 1)
    }

    /// Port of `BDD::FactoredFormString` (`Cudd_FactoredFormString`).
    #[doc(alias = "BDD::FactoredFormString")]
    pub fn factored_form_string(&self, inames: Option<&[&str]>) -> Result<String> {
        let r = self.mgr.op(|dd| dd.factored_form_string(self.node, inames));
        r.ok_or_else(|| self.mgr.dd_error(false))
    }
}

impl std::fmt::Display for Bdd {
    /// Port of `operator<<(ostream &, BDD const &)`: the factored form, with
    /// the names pushed by [`Cudd::push_variable_name`] if there is one for
    /// every variable. On failure the error handler is called (C++ throws) and
    /// `fmt::Error` is returned.
    #[doc(alias = "operator<<")]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names = self.mgr.variable_names_if_complete();
        let inames: Option<Vec<&str>> = names.as_ref().map(|v| v.iter().map(String::as_str).collect());
        match self.factored_form_string(inames.as_deref()) {
            Ok(s) => f.write_str(&s),
            Err(_) => Err(std::fmt::Error),
        }
    }
}
