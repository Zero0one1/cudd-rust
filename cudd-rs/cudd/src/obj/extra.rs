//! Rust conveniences beyond the C++ wrapper (`cuddObj`). They have no C++
//! counterpart; `DESIGN_OBJ.md` lists them in "Rust conveniences beyond
//! cuddObj". Every one is built from existing C functions or plain reads of
//! the DAG, and changes nothing in the C-style layer.

use std::collections::HashMap;

use super::{Add, Bdd, Cudd, Zdd};
use crate::cudd::cudd_h::{CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
use crate::cudd::cudd_int::DdNode;

/// `from_referenced` and `cudd` for `$t`. `$deref` names the C function that
/// releases the adopted reference.
macro_rules! impl_conveniences {
    ($t:ident, $deref:literal) => {
        impl $t {
            #[doc = concat!(
                "Wraps `node`, taking over a reference the caller already holds ",
                "(no `Cudd_Ref`).\n\n",
                "**Ownership rule.** `node` must be a node of `mgr` on which the caller owns ",
                "one reference: the result of a C-style call followed by `ref_`, or a root ",
                "returned by a `cudd::dddmp` loader (those are returned referenced). That ",
                "reference moves into the returned value and is released by its `Drop` (`",
                $deref,
                "`), so the caller must not release it again. When the caller keeps its own ",
                "reference, use [`", stringify!($t), "::from_node`] instead, which adds one.\n\n",
                "Breaking the rule is not undefined behaviour (the crate has no `unsafe`), but it ",
                "unbalances the reference counts: either a leak (`Cudd_CheckZeroRef` reports it) ",
                "or a node freed while still in use, which gives wrong results.\n\n",
                "This function does not borrow the manager, so it may be called while ",
                "[`Cudd::manager`] is borrowed.",
            )]
            ///
            /// # Examples
            ///
            /// ```
            /// use cudd::obj::{Bdd, Cudd};
            ///
            /// let mgr = Cudd::new();
            /// let x = mgr.bdd_var(0)?;
            /// let y = mgr.bdd_var(1)?;
            /// let n = {
            ///     let mut dd = mgr.manager(); // the C-style API
            ///     let n = dd.bdd_and(x.node(), y.node()).expect("out of memory");
            ///     dd.ref_(n); // the reference that `from_referenced` takes over
            ///     n
            /// };
            /// let f = Bdd::from_referenced(&mgr, n);
            /// assert!(f == &x & &y);
            /// drop((f, x, y));
            /// assert_eq!(mgr.manager().check_zero_ref(), 0); // balanced
            /// # Ok::<(), cudd::obj::CuddError>(())
            /// ```
            pub fn from_referenced(mgr: &Cudd, node: DdNode) -> $t {
                $t { mgr: mgr.clone_quiet(), node }
            }

            /// The [`Cudd`] handle of the manager that owns this DD: the same as
            #[doc = concat!("[`", stringify!($t), "::manager`]")]
            /// (C++ `DD::manager`), under a name that cannot be confused with
            /// [`Cudd::manager`], which borrows the C-style [`DdManager`](crate::DdManager).
            pub fn cudd(&self) -> &Cudd {
                &self.mgr
            }
        }
    };
}

impl_conveniences!(Bdd, "Cudd_RecursiveDeref");
impl_conveniences!(Add, "Cudd_RecursiveDeref");
impl_conveniences!(Zdd, "Cudd_RecursiveDerefZdd");

impl Cudd {
    /// A manager with `num_vars` BDD variables, `num_vars_z` ZDD variables and
    /// the default sizes: `Cudd::with_params(num_vars, num_vars_z,
    /// CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0)` (C++ `Cudd(numVars, numVarsZ)`).
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    ///
    /// let mgr = Cudd::with_vars(3, 4);
    /// assert_eq!((mgr.read_size(), mgr.read_zdd_size()), (3, 4));
    /// ```
    pub fn with_vars(num_vars: u32, num_vars_z: u32) -> Cudd {
        Cudd::with_params(num_vars, num_vars_z, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0)
    }

    /// The ZDD `{{}}`: the family whose only member is the empty set (the ZDD
    /// terminal `DD_ONE`, called "base" in cuddZddSetop.c).
    ///
    /// Unlike [`Cudd::zdd_one`]`(i)`, the result does not depend on the number
    /// of ZDD variables: it stays `{{}}` when variables are added later.
    /// It equals `zdd_one(read_zdd_size())` at any moment.
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    ///
    /// let mgr = Cudd::with_vars(0, 3);
    /// let base = mgr.zdd_empty_set_family();
    /// assert_eq!(base.count_u64(), Some(1));
    /// let x0 = base.change(0)?; // {{0}}
    /// assert_eq!(x0.count_u64(), Some(1));
    /// assert!(base == mgr.zdd_one(3)?);
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    pub fn zdd_empty_set_family(&self) -> Zdd {
        let one = self.with(|dd| dd.read_one());
        Zdd::wrap(self, one)
    }
}

impl Bdd {
    /// Whether the BDD is the constant 1 (valid formula). Same as
    /// [`Bdd::is_one`]; canonicity makes it a node comparison.
    ///
    /// [`Bdd::leq`] is the other `bool` test: `f.leq(&g)` is "`f` implies `g`".
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    ///
    /// let mgr = Cudd::new();
    /// let x = mgr.bdd_var(0)?;
    /// assert!((&x | !&x).is_tautology());
    /// assert!(!x.is_tautology());
    /// assert!((&x & !&x).leq(&x));
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    pub fn is_tautology(&self) -> bool {
        self.is_one()
    }
}

impl Zdd {
    /// The exact number of sets in the family, or `None` if it exceeds
    /// `u64::MAX`.
    ///
    /// [`Zdd::count`] (`Cudd_zddCount`) returns an `i32` and overflows past
    /// `i32::MAX`; [`Zdd::count_double`] does not overflow but is exact only up
    /// to 2^53. This method counts the paths to the terminal 1 in `u64` with
    /// checked additions, in one pass over the DAG (no manager allocation, so
    /// it cannot fail otherwise).
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    ///
    /// let mgr = Cudd::with_vars(0, 40);
    /// let all = mgr.zdd_one(0)?; // every subset of 40 elements
    /// assert_eq!(all.count_u64(), Some(1 << 40));
    /// assert_eq!(all.count_double()?, (1u64 << 40) as f64);
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    pub fn count_u64(&self) -> Option<u64> {
        self.mgr.with(|dd| {
            let (base, empty) = (dd.read_one(), dd.read_zero());
            let mut memo: HashMap<DdNode, Option<u64>> = HashMap::new();
            let value = |memo: &HashMap<DdNode, Option<u64>>, n: DdNode| -> Option<Option<u64>> {
                if n == base {
                    Some(Some(1))
                } else if n == empty {
                    Some(Some(0))
                } else {
                    memo.get(&n).copied()
                }
            };
            // Post-order with an explicit stack (ZDDs can be deep).
            let mut stack = vec![self.node];
            while let Some(&n) = stack.last() {
                if value(&memo, n).is_some() {
                    stack.pop();
                    continue;
                }
                let (t, e) = (dd.t(n), dd.e(n));
                match (value(&memo, t), value(&memo, e)) {
                    (Some(a), Some(b)) => {
                        let sum = a.zip(b).and_then(|(a, b)| a.checked_add(b));
                        memo.insert(n, sum);
                        stack.pop();
                    }
                    (vt, ve) => {
                        if vt.is_none() {
                            stack.push(t);
                        }
                        if ve.is_none() {
                            stack.push(e);
                        }
                    }
                }
            }
            value(&memo, self.node).flatten()
        })
    }
}
