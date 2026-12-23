//! Port of class `ZDD`.

use super::{size, Bdd, Cudd, CuddError, DdHandle, Result};
use crate::cudd::cudd_h::CUDD_OUT_OF_MEM;
use crate::cudd::cudd_int::{DdManager, DdNode, CUDD_CONST_INDEX, DD_NON_CONSTANT};

/// Port of class `ZDD`: a zero-suppressed decision diagram that owns one
/// reference to its node (`Cudd_RecursiveDerefZdd` on drop).
///
/// A `Zdd` represents a family of sets (a set of subsets) of the manager's ZDD
/// variables `0..Cudd::read_zdd_size()`, or equivalently a cover (a set of
/// cubes) for the ZDD cover functions. ZDD variables are separate from BDD
/// variables; create them with [`Cudd::with_vars`], [`Cudd::zdd_var`] or
/// [`Cudd::zdd_vars_from_bdd_vars`]. The constants are the empty family
/// ([`Cudd::zdd_zero`]) and the family `{∅}`
/// ([`Cudd::zdd_empty_set_family`]); the universe of all subsets of the
/// variables of level `i` and below is [`Cudd::zdd_one`]. Equal families have
/// equal `Zdd`s (`==`).
///
/// Set operators: `*` and `&` (intersection), `+` and `|` (union), `-`
/// (difference), plus the assigning forms. `f <= g` is set inclusion.
///
/// Errors of the `Result` methods are those listed for [`Bdd`](Bdd#errors).
pub struct Zdd {
    pub(crate) mgr: Cudd,
    pub(crate) node: DdNode,
}

impl_dd!(
    Zdd,
    "Zdd",
    true,
    #[doc(alias = "ZDD::~ZDD")],
    #[doc(alias = "ZDD::operator=")],
    #[doc(alias = "ZDD::operator==", alias = "ZDD::operator!=")]
);

impl Zdd {
    fn op2(&self, g: &Zdd, f: impl FnOnce(&mut DdManager, DdNode, DdNode) -> Option<DdNode>) -> Result<Zdd> {
        self.mgr.check_same(&g.mgr)?;
        let r = self.mgr.op(|dd| f(dd, self.node, g.node));
        self.mk(r)
    }

    /// `var` as a C `int`; `Err(InvalidArg)` for a huge one, which overflows
    /// C's table resize.
    fn zdd_index(&self, var: usize) -> Result<i32> {
        let var = self.mgr.int(var)?;
        self.mgr.require(var < i32::MAX - 64)?;
        Ok(var)
    }

    /// `Err(InvalidArg)` unless the ZDD variable order is the identity.
    /// `cuddZddGetCofactors3` (used by `Cudd_zddProduct`, `Cudd_zddWeakDiv`,
    /// `Cudd_zddWeakDivF`) looks up `permZ` of a level as if it were an
    /// index: after `Cudd_zddShuffleHeap` or a ZDD reordering C computes
    /// wrong cofactors and corrupts the unique table (and crashes).
    /// `Err(InvalidArg)` when `g` is the empty family: C's divisions take
    /// the index of that constant as a variable and read past the
    /// permutation.
    fn check_divisor(&self, g: &Zdd) -> Result<()> {
        self.mgr.check_same(&g.mgr)?;
        let empty = self.mgr.with(|dd| g.node == dd.read_zero());
        self.mgr.require(!empty)
    }

    fn check_cover_order(&self) -> Result<()> {
        // The cover functions pair ZDD variables 2i and 2i+1: with an odd
        // number of ZDD variables C reads `permZ[sizeZ]`.
        let ok = self.mgr.with(|dd| dd.read_zdd_size() % 2 == 0 && (0..dd.read_zdd_size()).all(|i| dd.read_perm_zdd(i) == i));
        self.mgr.require(ok)
    }

    fn op_var(&self, f: impl FnOnce(&mut DdManager, DdNode) -> Option<DdNode>) -> Result<Zdd> {
        let r = self.mgr.op(|dd| f(dd, self.node));
        self.mk(r)
    }

    /// Set inclusion, the test behind `ZDD::operator<=`:
    /// `Cudd_zddDiffConst(f, g) == Cudd_ReadZero`. Every set of `self` is a
    /// set of `other`.
    ///
    /// Deviation from C++ (a C bug): when `Cudd_zddDiffConst` finds a dead
    /// difference in the cache it shares with `Cudd_zddDiff`, the lookup
    /// revives the node without referencing it, so the node is neither live
    /// nor counted as dead, and the next garbage collection aborts ("dead
    /// count != deleted"; reproduced with libcudd). The result is therefore
    /// referenced and released again (`Cudd_Ref` + `Cudd_RecursiveDerefZdd`),
    /// which counts a revived node as dead and changes nothing otherwise.
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    ///
    /// let mgr = Cudd::with_vars(0, 3);
    /// let a = mgr.zdd_empty_set_family().change(0)?; // {{0}}
    /// let b = a.union(&mgr.zdd_empty_set_family())?; // {{0}, {}}
    /// assert!(a.leq(&b) && !b.leq(&a));
    /// assert!(a.leq(&b) == (a <= b));
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    pub fn leq(&self, other: &Zdd) -> bool {
        self.mgr.assert_same(&other.mgr);
        self.mgr.with(|dd| {
            let r = dd.zdd_diff_const(self.node, other.node);
            if r != DD_NON_CONSTANT {
                dd.ref_(r);
                dd.recursive_deref_zdd(r);
            }
            r == dd.read_zero()
        })
    }

    /// Port of `ZDD::print` (`Cudd_zddPrintDebug`): prints the number of nodes
    /// and minterms and, depending on `verbosity`, the minterms and nodes, on
    /// the manager's stdout. On failure C++ calls the error handler with
    /// `"print failed"`; so does this method, which then returns
    /// `Err(CuddError::PrintFailed)`.
    #[doc(alias = "ZDD::print")]
    pub fn print(&self, nvars: usize, verbosity: i32) -> Result<()> {
        let nvars = self.mgr.int(nvars)?;
        let r = self.mgr.op(|dd| {
            let _ = dd.read_stdout().flush();
            let r = dd.zdd_print_debug(self.node, nvars, verbosity);
            let _ = dd.read_stdout().flush();
            r
        });
        if r == 0 {
            self.mgr.call_error_handler("print failed");
            return Err(CuddError::PrintFailed);
        }
        Ok(())
    }

    /// Port of `ZDD::Count`: the number of minterms (paths to one) of the ZDD.
    ///
    /// # Errors
    ///
    /// `Err(CuddError::InvalidArg)` if the count does not fit in C's `int`
    /// (which overflows: a family of `2^40` sets gave 0). This is a
    /// deviation from C++, chosen because no other variant fits better: the
    /// argument is too large for this function. [`Zdd::count_u64`] and
    /// [`Zdd::count_double`] handle large families.
    ///
    /// ```
    /// use cudd::obj::{Cudd, CuddError};
    /// let mgr = Cudd::with_vars(0, 40);
    /// assert_eq!(mgr.zdd_one(30)?.count()?, 1024);
    /// assert_eq!(mgr.zdd_one(0)?.count(), Err(CuddError::InvalidArg));
    /// assert_eq!(mgr.zdd_one(0)?.count_u64(), Some(1 << 40));
    /// # Ok::<(), CuddError>(())
    /// ```
    #[doc(alias = "ZDD::Count")]
    pub fn count(&self) -> Result<usize> {
        // The double count is exact well beyond i32::MAX, so it tells whether
        // the int count overflows.
        let d = self.mgr.op(|dd| dd.zdd_count_double(self.node));
        self.mgr.check_int(d != CUDD_OUT_OF_MEM as f64)?;
        self.mgr.require(d <= i32::MAX as f64)?;
        let r = self.mgr.op(|dd| dd.zdd_count(self.node));
        self.mgr.check_int(r != CUDD_OUT_OF_MEM)?;
        Ok(size(r))
    }

    /// The number of sets in the family, as an `f64` (exact up to 2^53).
    /// C: `Cudd_zddCountDouble` (C++ `ZDD::CountDouble`); like [`Zdd::count`]
    /// without the `int` overflow. Fails only when memory runs out.
    #[doc(alias = "ZDD::CountDouble")]
    pub fn count_double(&self) -> Result<f64> {
        let r = self.mgr.op(|dd| dd.zdd_count_double(self.node));
        self.mgr.check_int(r != CUDD_OUT_OF_MEM as f64)?;
        Ok(r)
    }

    /// Port of `ZDD::CountMinterm`: the number of minterms over `path`
    /// variables.
    #[doc(alias = "ZDD::CountMinterm")]
    pub fn count_minterm(&self, path: usize) -> Result<f64> {
        let path = self.mgr.int(path)?;
        let r = self.mgr.op(|dd| dd.zdd_count_minterm(self.node, path));
        self.mgr.check_int(r != CUDD_OUT_OF_MEM as f64)?;
        Ok(r)
    }

    /// Port of `ZDD::Product`: the product of two covers.
    ///
    /// `Err(InvalidArg)` after the ZDD variables were reordered (a C defect in
    /// `cuddZddGetCofactors3`); the same for `weak_div` and `weak_div_f`.
    #[doc(alias = "ZDD::Product")]
    pub fn product(&self, g: &Zdd) -> Result<Zdd> {
        self.mgr.check_same(&g.mgr)?;
        self.check_cover_order()?;
        self.op2(g, |dd, f, g| dd.zdd_product(f, g))
    }

    /// Port of `ZDD::UnateProduct`: the product of two unate covers.
    #[doc(alias = "ZDD::UnateProduct")]
    pub fn unate_product(&self, g: &Zdd) -> Result<Zdd> {
        self.op2(g, |dd, f, g| dd.zdd_unate_product(f, g))
    }

    /// Port of `ZDD::WeakDiv`: weak division of covers.
    #[doc(alias = "ZDD::WeakDiv")]
    pub fn weak_div(&self, g: &Zdd) -> Result<Zdd> {
        self.check_divisor(g)?;
        self.check_cover_order()?;
        self.op2(g, |dd, f, g| dd.zdd_weak_div(f, g))
    }

    /// Port of `ZDD::Divide`: division of unate covers.
    #[doc(alias = "ZDD::Divide")]
    pub fn divide(&self, g: &Zdd) -> Result<Zdd> {
        self.check_divisor(g)?;
        self.op2(g, |dd, f, g| dd.zdd_divide(f, g))
    }

    /// Port of `ZDD::WeakDivF`: modified weak division of covers.
    #[doc(alias = "ZDD::WeakDivF")]
    pub fn weak_div_f(&self, g: &Zdd) -> Result<Zdd> {
        self.check_divisor(g)?;
        self.check_cover_order()?;
        self.op2(g, |dd, f, g| dd.zdd_weak_div_f(f, g))
    }

    /// Port of `ZDD::DivideF`: modified division of unate covers.
    #[doc(alias = "ZDD::DivideF")]
    pub fn divide_f(&self, g: &Zdd) -> Result<Zdd> {
        self.check_divisor(g)?;
        self.op2(g, |dd, f, g| dd.zdd_divide_f(f, g))
    }

    /// Port of `ZDD::PortToBdd`: the BDD of the function whose minterms are
    /// the sets of this ZDD.
    #[doc(alias = "ZDD::PortToBdd")]
    pub fn port_to_bdd(&self) -> Result<Bdd> {
        let r = self.mgr.op(|dd| dd.zdd_port_to_bdd(self.node));
        let n = self.mgr.check(r)?;
        Ok(Bdd::wrap(&self.mgr, n))
    }

    /// Port of `ZDD::Ite`.
    #[doc(alias = "ZDD::Ite")]
    pub fn ite(&self, g: &Zdd, h: &Zdd) -> Result<Zdd> {
        self.mgr.check_same(&g.mgr)?;
        self.mgr.check_same(&h.mgr)?;
        let r = self.mgr.op(|dd| dd.zdd_ite(self.node, g.node, h.node));
        self.mk(r)
    }

    /// Union of two families: the sets that are in `self` or in `q`.
    ///
    /// C: `Cudd_zddUnion` (C++ `ZDD::Union`); the operators are `|` and `+`.
    /// Errors: see [`Bdd`](Bdd#errors).
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::with_vars(0, 3);       // ZDD variables 0, 1, 2
    /// let e = mgr.zdd_empty_set_family();    // {∅}
    /// let a = e.change(0)?;                  // {{0}}
    /// let b = e.change(1)?;                  // {{1}}
    /// let ab = a.change(1)?;                 // {{0, 1}}
    /// let u = a.union(&b)?.union(&ab)?;     // {{0}, {1}, {0, 1}}
    /// assert_eq!(u.count_double()?, 3.0);
    /// assert!(a.leq(&u) && !u.leq(&a));
    /// assert!(u.union(&a)? == u);            // idempotent
    /// assert!(&a | &b == a.union(&b)?);      // the operator form
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "ZDD::Union")]
    pub fn union(&self, q: &Zdd) -> Result<Zdd> {
        self.op2(q, |dd, p, q| dd.zdd_union(p, q))
    }

    /// Intersection of two families: the sets that are in both `self` and `q`.
    ///
    /// C: `Cudd_zddIntersect` (C++ `ZDD::Intersect`); the operators are `&` and
    /// `*`. Note that this intersects families, not the sets in them. Errors:
    /// see [`Bdd`](Bdd#errors).
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::with_vars(0, 3);       // ZDD variables 0, 1, 2
    /// let e = mgr.zdd_empty_set_family();    // {∅}
    /// let a = e.change(0)?;                  // {{0}}
    /// let b = e.change(1)?;                  // {{1}}
    /// let ab = a.change(1)?;                 // {{0, 1}}
    /// let p = a.union(&b)?;                 // {{0}, {1}}
    /// let q = b.union(&ab)?;                 // {{1}, {0, 1}}
    /// assert!(p.intersect(&q)? == b);        // {{1}}
    /// let none = a.intersect(&ab)?;          // {0} ≠ {0, 1}: empty family
    /// assert!(none == mgr.zdd_zero());
    /// assert_eq!(none.count_double()?, 0.0);
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "ZDD::Intersect")]
    pub fn intersect(&self, q: &Zdd) -> Result<Zdd> {
        self.op2(q, |dd, p, q| dd.zdd_intersect(p, q))
    }

    /// Difference of two families: the sets of `self` that are not in `q`.
    /// C: `Cudd_zddDiff` (C++ `ZDD::Diff`); the operator is `-`. Errors: see
    /// [`Bdd`](Bdd#errors).
    #[doc(alias = "ZDD::Diff")]
    pub fn diff(&self, q: &Zdd) -> Result<Zdd> {
        self.op2(q, |dd, p, q| dd.zdd_diff(p, q))
    }

    /// Port of `ZDD::DiffConst` (`Cudd_zddDiffConst`), the inclusion test:
    /// `Some(empty)` if `self` is contained in `q`. Otherwise the result is a
    /// non-empty ZDD (C returns `self` when `q` is empty, or a difference it
    /// finds in the cache it shares with `Cudd_zddDiff`) or `None` for C's
    /// `DD_NON_CONSTANT`.
    ///
    /// C++ wraps `DD_NON_CONSTANT` in a `ZDD` and calls `Cudd_Ref` on it, which
    /// is undefined behaviour; Rust returns `Option`.
    #[doc(alias = "ZDD::DiffConst")]
    pub fn diff_const(&self, q: &Zdd) -> Option<Zdd> {
        self.mgr.assert_same(&q.mgr);
        let r = self.mgr.with(|dd| dd.zdd_diff_const(self.node, q.node));
        (r != DD_NON_CONSTANT).then(|| Zdd::wrap(&self.mgr, r))
    }

    /// The sets that contain `var`, with `var` removed (the positive cofactor
    /// of the family). C: `Cudd_zddSubset1` (C++ `ZDD::Subset1`).
    #[doc(alias = "ZDD::Subset1")]
    pub fn subset1(&self, var: usize) -> Result<Zdd> {
        let var = self.zdd_index(var)?;
        self.op_var(|dd, p| dd.zdd_subset1(p, var))
    }

    /// The sets that do not contain `var` (the negative cofactor of the
    /// family). C: `Cudd_zddSubset0` (C++ `ZDD::Subset0`).
    #[doc(alias = "ZDD::Subset0")]
    pub fn subset0(&self, var: usize) -> Result<Zdd> {
        let var = self.zdd_index(var)?;
        self.op_var(|dd, p| dd.zdd_subset0(p, var))
    }

    /// Toggles `var` in every set: adds it where absent, removes it where
    /// present. C: `Cudd_zddChange` (C++ `ZDD::Change`). Applied to
    /// [`Cudd::zdd_empty_set_family`] it builds the singleton `{{var}}`.
    #[doc(alias = "ZDD::Change")]
    pub fn change(&self, var: usize) -> Result<Zdd> {
        let var = self.zdd_index(var)?;
        self.op_var(|dd, p| dd.zdd_change(p, var))
    }

    /// Port of `ZDD::PrintMinterm` (`Cudd_zddPrintMinterm`), on the manager's
    /// stdout.
    #[doc(alias = "ZDD::PrintMinterm")]
    pub fn print_minterm(&self) -> Result<()> {
        let r = self.mgr.op(|dd| {
            let _ = dd.read_stdout().flush();
            dd.zdd_print_minterm(self.node)
        });
        self.mgr.check_int(r == 1)
    }

    /// Port of `ZDD::PrintCover` (`Cudd_zddPrintCover`), on the manager's
    /// stdout.
    #[doc(alias = "ZDD::PrintCover")]
    pub fn print_cover(&self) -> Result<()> {
        let r = self.mgr.op(|dd| {
            let _ = dd.read_stdout().flush();
            dd.zdd_print_cover(self.node)
        });
        self.mgr.check_int(r == 1)
    }

    /// Port of `ZDD::Support`: the support of the ZDD as a BDD cube.
    #[doc(alias = "ZDD::Support")]
    pub fn support(&self) -> Result<Bdd> {
        let r = self.mgr.op(|dd| dd.zdd_support(self.node));
        let n = self.mgr.check(r)?;
        Ok(Bdd::wrap(&self.mgr, n))
    }
}
