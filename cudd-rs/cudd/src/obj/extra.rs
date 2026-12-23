//! Rust conveniences beyond the C++ wrapper (`cuddObj`). They have no C++
//! counterpart; `DESIGN_OBJ.md` lists them in "Rust conveniences beyond
//! cuddObj". Every one is built from existing C functions or plain reads of
//! the DAG, and changes nothing in the C-style layer.

use std::borrow::Borrow;
use std::collections::{HashMap, HashSet};

use super::{is_add_var, Add, Bdd, Cudd, Result, Zdd};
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
    ///
    /// # Panics
    ///
    /// As [`Cudd::with_params`].
    pub fn with_vars(num_vars: usize, num_vars_z: usize) -> Cudd {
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

    /// The conjunction of all the BDDs of `fs` (`Bdd` or `&Bdd` items), the
    /// constant 1 if there are none. They are combined from left to right, so
    /// the order can matter for the size of the intermediate results.
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    ///
    /// let mgr = Cudd::with_vars(4, 0);
    /// let vars: Vec<_> = (0..4).map(|i| mgr.bdd_var(i)).collect::<Result<_, _>>()?;
    /// let all = mgr.bdd_and_all(&vars)?;
    /// assert_eq!(all.count_u64(4), Some(1));
    /// // No two neighbours are both 1.
    /// let apart = mgr.bdd_and_all(vars.windows(2).map(|w| !(&w[0] & &w[1])))?;
    /// assert_eq!(apart.count_u64(4), Some(8));
    /// assert!(mgr.bdd_and_all(&vars[..0])?.is_one());
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    pub fn bdd_and_all<B: Borrow<Bdd>>(&self, fs: impl IntoIterator<Item = B>) -> Result<Bdd> {
        fs.into_iter().try_fold(self.bdd_one(), |acc, f| acc.and(f.borrow()))
    }

    /// The disjunction of all the BDDs of `fs` (`Bdd` or `&Bdd` items), the
    /// constant 0 if there are none. See [`Cudd::bdd_and_all`].
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    ///
    /// let mgr = Cudd::with_vars(3, 0);
    /// let any = mgr.bdd_or_all((0..3).map(|i| mgr.bdd_var(i)).collect::<Result<Vec<_>, _>>()?)?;
    /// assert_eq!(any.count_u64(3), Some(7));
    /// assert!(mgr.bdd_or_all(&[])?.is_zero());
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    pub fn bdd_or_all<B: Borrow<Bdd>>(&self, fs: impl IntoIterator<Item = B>) -> Result<Bdd> {
        fs.into_iter().try_fold(self.bdd_zero(), |acc, f| acc.or(f.borrow()))
    }

    /// The ADD over `vars` whose value at an assignment is `f(assignment)`,
    /// where `assignment[i]` is the value of `vars[i]`.
    ///
    /// `f` is called once for each of the `2^vars.len()` assignments, in an
    /// unspecified order. It may use the manager. Values closer together than
    /// [`Cudd::read_epsilon`] can become the same constant, as with
    /// [`Cudd::constant`]. Infinities are allowed.
    ///
    /// # Errors
    ///
    /// `Err(CuddError::InvalidArg)` if an entry of `vars` is not an ADD
    /// variable, a variable is repeated, there are more than 30 variables, or
    /// `f` returns NaN (NaN differs from itself, so the constant would not be
    /// unique and equal functions would get different ADDs). Nothing built
    /// before an error, or before a panic of `f`, stays referenced.
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    ///
    /// let mgr = Cudd::new();
    /// let v = [mgr.add_var(0)?, mgr.add_var(1)?, mgr.add_var(2)?];
    /// // The number of variables that are 1.
    /// let ones = mgr.add_from_fn(&v, |a| a.iter().filter(|&&b| b).count() as f64)?;
    /// assert!(ones == &v[0] + &v[1] + &v[2]);
    /// assert_eq!(ones.eval(&[true, false, true])?.value(), Some(2.0));
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    pub fn add_from_fn(&self, vars: &[Add], mut f: impl FnMut(&[bool]) -> f64) -> Result<Add> {
        self.check_add_vars(vars)?;
        // The variables from the bottom of the order up: bit `j` of the
        // assignment number `k` is the value of `vars[order[j]]`, so equal
        // subtrees merge as soon as they are complete.
        let mut order: Vec<usize> = (0..vars.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(self.with(|dd| dd.read_perm(dd.node_read_index(vars[i].node) as i32))));
        let mut assignment = vec![false; vars.len()];
        // low[j]: the finished function of the variables below `order[j]` for
        // `order[j]` = 0, waiting for the one for 1.
        let mut low: Vec<Option<Add>> = vec![None; vars.len()];
        for k in 0u32..1 << vars.len() {
            for (j, &i) in order.iter().enumerate() {
                assignment[i] = k >> j & 1 == 1;
            }
            let value = f(&assignment);
            self.require(!value.is_nan())?;
            let mut g = self.constant(value)?;
            let mut j = 0;
            while let Some(e) = low.get_mut(j).and_then(Option::take) {
                if g != e {
                    g = vars[order[j]].ite(&g, &e)?;
                }
                j += 1;
            }
            match low.get_mut(j) {
                Some(slot) => *slot = Some(g),
                None => return Ok(g), // the last assignment
            }
        }
        unreachable!("the last assignment completes every variable")
    }

    /// The matrix `rows` as an ADD: its value is `rows[r][c]` where the row
    /// variables encode `r` and the column variables encode `c`.
    ///
    /// **Bit order.** `row_vars[i]` is bit `i` of the row number, so the first
    /// variable is the least significant bit; the same for `col_vars`. With
    /// this encoding `A(x, z).matrix_multiply(&B(z, y), &z)` is the matrix
    /// product (see [`Add::matrix_multiply`]).
    ///
    /// # Errors
    ///
    /// `Err(CuddError::InvalidArg)` unless there are exactly
    /// `2^row_vars.len()` rows of `2^col_vars.len()` entries, and for the
    /// variables and entries that [`Cudd::add_from_fn`] rejects (the row and
    /// column variables together must be distinct and at most 30; no entry may
    /// be NaN). Pad a matrix of another size, for example with zeros.
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    ///
    /// let mgr = Cudd::new();
    /// let v = (0..3).map(|i| mgr.add_var(i)).collect::<Result<Vec<_>, _>>()?;
    /// let (x, y, z) = (&v[0..1], &v[1..2], &v[2..3]);
    /// let a = mgr.add_from_matrix(x, z, &[[1.0, 2.0], [3.0, 4.0]])?;
    /// let b = mgr.add_from_matrix(z, y, &[[0.0, 1.0], [1.0, 1.0]])?;
    /// let product = mgr.add_from_matrix(x, y, &[[2.0, 3.0], [4.0, 7.0]])?;
    /// assert!(a.matrix_multiply(&b, z)? == product);
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    pub fn add_from_matrix<R: AsRef<[f64]>>(&self, row_vars: &[Add], col_vars: &[Add], rows: &[R]) -> Result<Add> {
        let vars = [row_vars, col_vars].concat();
        self.check_add_vars(&vars)?;
        let (nr, nc) = (1usize << row_vars.len(), 1usize << col_vars.len());
        self.require(rows.len() == nr && rows.iter().all(|r| r.as_ref().len() == nc))?;
        let number = |bits: &[bool]| bits.iter().rev().fold(0, |n, &b| n << 1 | b as usize);
        self.add_from_fn(&vars, |a| {
            let (r, c) = a.split_at(row_vars.len());
            rows[number(r)].as_ref()[number(c)]
        })
    }

    /// The checks of [`Cudd::add_from_fn`] on its variables.
    fn check_add_vars(&self, vars: &[Add]) -> Result<()> {
        vars.iter().try_for_each(|v| self.check_same(&v.mgr))?;
        let ok = self.with(|dd| {
            let mut seen = HashSet::new();
            vars.len() <= 30 && vars.iter().all(|v| is_add_var(dd, v.node) && seen.insert(v.node))
        });
        self.require(ok)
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

    /// The number of minterms over exactly the variables `vars`:
    /// [`Bdd::count_minterm`] with the number of distinct variables in `vars`,
    /// after checking that they contain the support. `vars` may come in any
    /// order and repeat a variable.
    ///
    /// # Errors
    ///
    /// `Err(CuddError::InvalidArg)` if an entry of `vars` is not a variable
    /// ([`Bdd::is_var`]), or if the function depends on a variable that is not
    /// in `vars`. Otherwise as [`Bdd::count_minterm`].
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::{Cudd, CuddError};
    ///
    /// let mgr = Cudd::with_vars(6, 0);
    /// let (x, y, z) = (mgr.bdd_var(1)?, mgr.bdd_var(3)?, mgr.bdd_var(5)?);
    /// let f = &x | &y;
    /// assert_eq!(f.count_minterm_over(&[x.clone(), y.clone()])?, 3.0);
    /// assert_eq!(f.count_minterm_over(&[x.clone(), y, z.clone()])?, 6.0);
    /// assert_eq!(f.count_minterm_over(&[x, z]), Err(CuddError::InvalidArg));
    /// # Ok::<(), CuddError>(())
    /// ```
    pub fn count_minterm_over(&self, vars: &[Bdd]) -> Result<f64> {
        vars.iter().try_for_each(|v| self.mgr.check_same(&v.mgr))?;
        let count = self.mgr.with(|dd| {
            let vars: Option<HashSet<i32>> =
                vars.iter().map(|v| (dd.bdd_is_var(v.node) != 0).then(|| dd.node_read_index(v.node) as i32)).collect();
            vars.filter(|vars| dd.support_indices(self.node).iter().all(|i| vars.contains(i))).map(|vars| vars.len())
        });
        match count {
            Some(n) => self.count_minterm(n),
            None => Err(self.mgr.invalid_arg()),
        }
    }

    /// The exact number of minterms over `nvars` variables, or `None` if it
    /// exceeds `u64::MAX` or `nvars` is smaller than the size of the support.
    ///
    /// [`Bdd::count_minterm`] returns an `f64`, exact only up to 2^53. This
    /// method and [`Bdd::count_u128`] count with checked integers in one pass
    /// over the DAG, without recursion or manager allocation, so they cannot
    /// fail otherwise. For larger counts there is [`Bdd::apa_count_minterm`].
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    ///
    /// let mgr = Cudd::new();
    /// let f = mgr.bdd_var(0)? | mgr.bdd_var(1)?;
    /// assert_eq!(f.count_u64(2), Some(3));
    /// assert_eq!(f.count_u64(64), Some(3 << 62));
    /// assert_eq!(f.count_u64(65), None); // 3 * 2^63
    /// assert_eq!(f.count_u64(1), None); // f depends on two variables
    /// assert_eq!(mgr.bdd_zero().count_u64(1000), Some(0));
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    pub fn count_u64(&self, nvars: usize) -> Option<u64> {
        self.count_u128(nvars)?.try_into().ok()
    }

    /// [`Bdd::count_u64`] for counts up to `u128::MAX`.
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::Cudd;
    ///
    /// let mgr = Cudd::new();
    /// let x = mgr.bdd_var(0)?;
    /// assert_eq!(x.count_u128(128), Some(1 << 127));
    /// assert_eq!(mgr.bdd_one().count_u128(128), None);
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    pub fn count_u128(&self, nvars: usize) -> Option<u128> {
        self.mgr.with(|dd| {
            let (one, zero) = (dd.read_one(), dd.read_logic_zero());
            let level = |f: DdNode| dd.read_perm(dd.node_read_index(f) as i32);
            // The cofactors of the function `f`, a node with its complement bit.
            let children = |f: DdNode| {
                let (t, e) = (dd.t(f), dd.e(f));
                if f.is_complement() {
                    (t.not(), e.not())
                } else {
                    (t, e)
                }
            };
            // Every function in the DAG that is not constant, bottom-up.
            let mut seen = HashSet::new();
            let mut stack = vec![self.node];
            while let Some(f) = stack.pop() {
                if f != one && f != zero && seen.insert(f) {
                    let (t, e) = children(f);
                    stack.extend([t, e]);
                }
            }
            let mut functions: Vec<(i32, DdNode)> = seen.into_iter().map(|f| (level(f), f)).collect();
            functions.sort_unstable_by_key(|&(l, _)| std::cmp::Reverse(l));
            // `below`: the number of support variables from the present level
            // down. counts[f] = (number of minterms, `below` at f), over the
            // support variables from the level of `f` down.
            let mut counts: HashMap<DdNode, (u128, usize)> = HashMap::from([(one, (1, 0)), (zero, (0, 0))]);
            let shift = |(count, vars): (u128, usize), to: usize| -> Option<u128> {
                let by = to.checked_sub(vars)?;
                if count == 0 {
                    return Some(0);
                }
                (by <= count.leading_zeros() as usize).then(|| count << by)
            };
            let (mut below, mut last) = (0, None);
            for (l, f) in functions {
                if last != Some(l) {
                    (below, last) = (below + 1, Some(l));
                }
                let (t, e) = children(f);
                // Each count is at most the final one: an overflow here means
                // that the result overflows.
                let count = shift(counts[&t], below - 1)?.checked_add(shift(counts[&e], below - 1)?)?;
                counts.insert(f, (count, below));
            }
            // The root is the topmost function: `below` is the support size.
            shift(counts[&self.node], nvars)
        })
    }
}

impl Zdd {
    /// The exact number of sets in the family, or `None` if it exceeds
    /// `u64::MAX`.
    ///
    /// [`Zdd::count`] (`Cudd_zddCount`) counts in C's `int` and fails past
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
