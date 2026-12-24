//! The members of the C++ base classes `DD` and `ABDD`, generated as inherent
//! methods on each DD type.

/// Members of class `DD` (and the constructors, copy constructor, destructor and
/// equality of the derived classes) for `$t`. `$zdd` selects
/// `Cudd_RecursiveDerefZdd` in `Drop`.
///
/// The three attribute lists are the C++ names (doc aliases) of the destructor,
/// the assignment operator and the equality operators of the class.
macro_rules! impl_dd {
    ($t:ident, $cxx:literal, $zdd:expr, #[$drop:meta], #[$assign:meta], #[$eq:meta]) => {
        impl $t {
            /// Port of the constructor `DD(Capsule *, DdNode *)`: references `node`
            /// and wraps it.
            pub(crate) fn wrap(mgr: &Cudd, node: DdNode) -> $t {
                mgr.ref_node(node, "Standard DD constructor for node");
                $t { mgr: mgr.clone_quiet(), node }
            }

            /// Wraps a node of `mgr` that was obtained through the C-style API,
            /// adding one reference (port of the public constructor
            /// `DD(Cudd const &, DdNode *)` for a non-NULL node).
            ///
            /// `node` must belong to `mgr`.
            #[doc(alias = "DD::DD")]
            pub fn from_node(mgr: &Cudd, node: DdNode) -> $t {
                $t::wrap(mgr, node)
            }

            /// Port of the constructor `DD(Cudd const &, DdNode *)`: `node` is the
            /// return value of a C-style call (`None` is C's `NULL`), checked as
            /// `DD::checkReturnValue` does.
            pub fn from_raw(mgr: &Cudd, node: Option<DdNode>) -> Result<$t> {
                let n = mgr.check(node)?;
                Ok($t::wrap(mgr, n))
            }

            /// Port of `DD::getNode`: the raw node. The DD keeps its reference.
            #[doc(alias = "DD::getNode")]
            pub fn node(&self) -> DdNode {
                self.node
            }

            /// Port of `DD::getRegularNode`: the node without its complement bit.
            #[doc(alias = "DD::getRegularNode")]
            pub fn regular_node(&self) -> DdNode {
                self.node.regular()
            }

            /// Port of `DD::manager`: the manager that owns this DD.
            #[doc(alias = "DD::manager")]
            pub fn manager(&self) -> &Cudd {
                &self.mgr
            }

            /// Port of `DD::nodeCount`: the number of nodes of the DD
            /// (`Cudd_DagSize`).
            #[doc(alias = "DD::nodeCount")]
            pub fn node_count(&self) -> usize {
                size(self.mgr.with(|dd| dd.dag_size(self.node)))
            }

            /// Port of `DD::NodeReadIndex`: the index of the top variable, or
            /// `None` for a constant (C's `CUDD_CONST_INDEX`).
            #[doc(alias = "DD::NodeReadIndex")]
            pub fn node_read_index(&self) -> Option<usize> {
                let i = self.mgr.with(|dd| dd.node_read_index(self.node));
                (i != CUDD_CONST_INDEX).then_some(i as usize)
            }

            /// Builds a DD of the same manager from a call result, as the C++
            /// methods do: `checkReturnValue(result); return T(p, result);`.
            pub(crate) fn mk(&self, r: Option<DdNode>) -> Result<$t> {
                let n = self.mgr.check(r)?;
                Ok($t::wrap(&self.mgr, n))
            }
        }

        impl Clone for $t {
            /// Port of the copy constructor `DD(const DD &)`: `Cudd_Ref`.
            /// Assignment (`operator=`) is `clone` (or `clone_from`) followed by
            /// dropping the old value.
            #[doc(alias = "DD::DD")]
            #[$assign]
            fn clone(&self) -> $t {
                self.mgr.ref_copy(self.node, "Copy DD constructor for node");
                $t { mgr: self.mgr.clone_quiet(), node: self.node }
            }
        }

        impl Drop for $t {
            /// Port of the destructor (`Cudd_RecursiveDeref`, or
            /// `Cudd_RecursiveDerefZdd` for ZDDs).
            #[doc(alias = "DD::~DD")]
            #[$drop]
            fn drop(&mut self) {
                self.mgr.deref_node(self.node, $zdd);
            }
        }

        impl PartialEq for $t {
            /// Port of `operator==`: same manager and same node. Canonicity makes
            /// this function equality. DDs of different managers are not equal
            /// (C++ calls the error handler instead).
            #[doc(alias = "operator==")]
            #[$eq]
            fn eq(&self, other: &$t) -> bool {
                self.mgr.same(&other.mgr) && self.node == other.node
            }
        }

        impl Eq for $t {}

        impl std::hash::Hash for $t {
            fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
                self.mgr.addr().hash(state);
                self.node.hash(state);
            }
        }

        impl std::fmt::Debug for $t {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}({:?})", $cxx, self.node)
            }
        }

        impl DdHandle for $t {
            fn node(&self) -> DdNode {
                self.node
            }
            fn is_zdd() -> bool {
                $zdd
            }
            fn cudd(&self) -> &Cudd {
                &self.mgr
            }
        }
    };
}

/// Members of class `ABDD` for `$t` (`Bdd` or `Add`).
macro_rules! impl_abdd {
    ($t:ident) => {
        impl $t {
            /// Port of `ABDD::IsOne`: whether this is the constant 1.
            #[doc(alias = "ABDD::IsOne")]
            pub fn is_one(&self) -> bool {
                self.mgr.with(|dd| self.node == dd.read_one())
            }

            /// Port of `ABDD::print` (`Cudd_PrintDebug`): prints a summary and,
            /// depending on `verbosity`, the minterms, on the manager's stdout.
            #[doc(alias = "ABDD::print")]
            pub fn print(&self, nvars: usize, verbosity: i32) -> Result<()> {
                let nvars = self.mgr.int(nvars)?;
                let r = self.mgr.op(|dd| {
                    let _ = dd.read_stdout().flush();
                    let r = dd.print_debug(Some(self.node), nvars, verbosity);
                    let _ = dd.read_stdout().flush();
                    r
                });
                self.mgr.check_int(r == 1)
            }

            /// `nvars` as a C `int` for the functions that compute in arbitrary
            /// precision: C allocates digits for `nvars + 1` bits.
            fn apa_vars(&self, nvars: usize) -> Result<i32> {
                let n = self.mgr.int(nvars)?;
                self.mgr.require(n < i32::MAX)?;
                Ok(n)
            }

            /// Port of `ABDD::summary` (`Cudd_PrintSummary`): prints the number
            /// of nodes, leaves and minterms, the minterms in decimal or, if
            /// `exponential` (C's `mode` 1), in exponential notation.
            #[doc(alias = "ABDD::summary")]
            pub fn summary(&self, nvars: usize, exponential: bool) -> Result<()> {
                let nvars = self.apa_vars(nvars)?;
                let r = self.mgr.op(|dd| {
                    let _ = dd.read_stdout().flush();
                    let r = dd.print_summary(Some(self.node), nvars, exponential as i32);
                    let _ = dd.read_stdout().flush();
                    r
                });
                self.mgr.check_int(r == 1)
            }

            /// Port of `ABDD::ApaCountMinterm`: the number of minterms as an
            /// arbitrary-precision number and its number of digits. No error check
            /// (as in C++): `None` on failure.
            #[doc(alias = "ABDD::ApaCountMinterm")]
            pub fn apa_count_minterm(&self, nvars: usize) -> Option<(DdApaNumber, i32)> {
                // C writes `number[-1]` for i32::MAX (no digits).
                let nvars = c_int(nvars).filter(|&n| n < i32::MAX)?;
                self.mgr.with(|dd| dd.apa_count_minterm(self.node, nvars))
            }

            /// Port of `ABDD::ApaPrintMinterm` with `fp = stdout`: prints the
            /// number of minterms on the manager's stdout.
            #[doc(alias = "ABDD::ApaPrintMinterm")]
            pub fn apa_print_minterm(&self, nvars: usize) -> Result<()> {
                let nvars = self.apa_vars(nvars)?;
                let r = self.mgr.op_out(|dd, out| dd.apa_print_minterm(out, self.node, nvars));
                self.mgr.check_int(r == 1)
            }

            /// Port of `ABDD::ApaPrintMinterm` writing to `fp`.
            pub fn apa_print_minterm_to(&self, nvars: usize, fp: &mut dyn Write) -> Result<()> {
                let nvars = self.apa_vars(nvars)?;
                let r = self.mgr.op(|dd| dd.apa_print_minterm(fp, self.node, nvars));
                self.mgr.check_int(r == 1)
            }

            /// Port of `ABDD::ApaPrintMintermExp` with `fp = stdout`.
            #[doc(alias = "ABDD::ApaPrintMintermExp")]
            pub fn apa_print_minterm_exp(&self, nvars: usize, precision: i32) -> Result<()> {
                let nvars = self.apa_vars(nvars)?;
                let r = self.mgr.op_out(|dd, out| dd.apa_print_minterm_exp(out, self.node, nvars, precision));
                self.mgr.check_int(r == 1)
            }

            /// Port of `ABDD::ApaPrintMintermExp` writing to `fp`.
            pub fn apa_print_minterm_exp_to(&self, nvars: usize, precision: i32, fp: &mut dyn Write) -> Result<()> {
                let nvars = self.apa_vars(nvars)?;
                let r = self.mgr.op(|dd| dd.apa_print_minterm_exp(fp, self.node, nvars, precision));
                self.mgr.check_int(r == 1)
            }

            /// Port of `ABDD::EpdPrintMinterm` with `fp = stdout`: prints the number
            /// of minterms in extended precision (no newline, as in C++).
            #[doc(alias = "ABDD::EpdPrintMinterm")]
            pub fn epd_print_minterm(&self, nvars: usize) -> Result<()> {
                let s = self.epd_count_string(nvars)?;
                self.mgr.with(|dd| {
                    let _ = write!(dd.read_stdout(), "{}", s);
                });
                Ok(())
            }

            /// Port of `ABDD::EpdPrintMinterm` writing to `fp`.
            pub fn epd_print_minterm_to(&self, nvars: usize, fp: &mut dyn Write) -> Result<()> {
                let s = self.epd_count_string(nvars)?;
                let _ = write!(fp, "{}", s);
                Ok(())
            }

            fn epd_count_string(&self, nvars: usize) -> Result<String> {
                let nvars = self.mgr.int(nvars)?;
                let (r, count) = self.mgr.op(|dd| dd.epd_count_minterm(self.node, nvars));
                self.mgr.check_int(r == 0)?;
                Ok(crate::epd::epd_get_string(&count))
            }

            /// Port of `ABDD::LdblCountMinterm`: the number of minterms as an
            /// emulated x87 `long double`.
            #[doc(alias = "ABDD::LdblCountMinterm")]
            pub fn ldbl_count_minterm(&self, nvars: usize) -> Result<LongDouble> {
                let nvars = self.mgr.int(nvars)?;
                let r = self.mgr.op(|dd| dd.ldbl_count_minterm(self.node, nvars));
                self.mgr.check_int(r != LongDouble::OUT_OF_MEM)?;
                Ok(r)
            }

            /// Port of `ABDD::IsCube` (`Cudd_CheckCube`).
            #[doc(alias = "ABDD::IsCube")]
            pub fn is_cube(&self) -> bool {
                self.mgr.with(|dd| dd.check_cube(self.node)) != 0
            }

            /// Port of `ABDD::FindEssential`: the cube of the essential variables.
            #[doc(alias = "ABDD::FindEssential")]
            pub fn find_essential(&self) -> Result<Bdd> {
                self.mgr.plain_vars(|| {
                    let r = self.mgr.op(|dd| dd.find_essential(self.node));
                    let n = self.mgr.check(r)?;
                    Ok(Bdd::wrap(&self.mgr, n))
                })
            }

            /// Port of `ABDD::PrintTwoLiteralClauses` with `fp = stdout`.
            #[doc(alias = "ABDD::PrintTwoLiteralClauses")]
            pub fn print_two_literal_clauses(&self, names: Option<&[&str]>) -> Result<()> {
                self.mgr.plain_vars(|| {
                    let r = self.mgr.op(|dd| dd.print_two_literal_clauses(self.node, names, None));
                    self.mgr.check_int(r == 1)
                })
            }

            /// Port of `ABDD::PrintTwoLiteralClauses` writing to `fp`.
            pub fn print_two_literal_clauses_to(&self, names: Option<&[&str]>, fp: &mut dyn Write) -> Result<()> {
                self.mgr.plain_vars(|| {
                    let r = self.mgr.op(|dd| dd.print_two_literal_clauses(self.node, names, Some(fp)));
                    self.mgr.check_int(r == 1)
                })
            }

            /// Port of `ABDD::ShortestPath`: a shortest path to 1 as a cube, and
            /// its length: the sum of the weights of its positive literals
            /// (`weight[i]` for the variable of index `i`; `None`: 1 each).
            /// `support[i]` (if given) is set to whether the function depends on
            /// variable `i`. The zero function has no path: the cube is zero and
            /// the length `None` (C returns 100000000).
            #[doc(alias = "ABDD::ShortestPath")]
            ///
            /// # Errors
            ///
            /// `Err(CuddError::InvalidArg)` if `weight` or `support` has fewer
            /// than `read_size()` entries.
            pub fn shortest_path(
                &self,
                weight: Option<&[i32]>,
                support: Option<&mut [bool]>,
            ) -> Result<(Bdd, Option<i32>)> {
                self.mgr.plain_vars(|| {
                    let size = self.mgr.read_size();
                    self.mgr.require(weight.is_none_or(|w| w.len() >= size) && support.as_ref().is_none_or(|s| s.len() >= size))?;
                    let mut marks = support.as_ref().map(|_| vec![0; size]);
                    let (r, length) = self.mgr.op(|dd| dd.shortest_path(self.node, weight, marks.as_deref_mut()));
                    let n = self.mgr.check(r)?;
                    if let (Some(s), Some(marks)) = (support, marks) {
                        s.iter_mut().zip(marks).for_each(|(b, m)| *b = m != 0);
                    }
                    Ok((Bdd::wrap(&self.mgr, n), (!self.is_logic_zero()).then_some(length)))
                })
            }

            /// Whether this is the BDD or the ADD zero, the functions without a
            /// path to 1 (C then returns `DD_BIGGY` as a length).
            fn is_logic_zero(&self) -> bool {
                self.mgr.with(|dd| self.node == dd.read_logic_zero() || self.node == dd.read_zero())
            }

            /// Port of `ABDD::LargestCube`: a largest cube of the function and its
            /// length (number of literals). The zero function has none: the cube
            /// is zero and the length `None` (C returns 100000000).
            #[doc(alias = "ABDD::LargestCube")]
            pub fn largest_cube(&self) -> Result<(Bdd, Option<usize>)> {
                self.mgr.plain_vars(|| {
                    let (r, length) = self.mgr.op(|dd| dd.largest_cube(self.node));
                    let n = self.mgr.check(r)?;
                    Ok((Bdd::wrap(&self.mgr, n), (!self.is_logic_zero()).then(|| size(length))))
                })
            }

            /// Port of `ABDD::ShortestLength`: the length that
            /// [`shortest_path`](Self::shortest_path) gives, `None` for the zero
            /// function.
            #[doc(alias = "ABDD::ShortestLength")]
            ///
            /// # Errors
            ///
            /// `Err(CuddError::InvalidArg)` if `weight` has fewer than
            /// `read_size()` entries.
            pub fn shortest_length(&self, weight: Option<&[i32]>) -> Result<Option<i32>> {
                self.mgr.plain_vars(|| {
                    self.mgr.require(weight.is_none_or(|w| w.len() >= self.mgr.read_size()))?;
                    let r = self.mgr.op(|dd| dd.shortest_length(self.node, weight));
                    self.mgr.check_int(r != CUDD_OUT_OF_MEM)?;
                    Ok((!self.is_logic_zero()).then_some(r))
                })
            }

            /// Port of `ABDD::EquivDC`: whether `self` and `g` agree outside the
            /// don't-care set `d`.
            #[doc(alias = "ABDD::EquivDC")]
            pub fn equiv_dc(&self, g: &$t, d: &$t) -> bool {
                self.mgr.assert_same(&g.mgr);
                self.mgr.assert_same(&d.mgr);
                self.mgr.with(|dd| dd.equiv_dc(self.node, g.node, d.node)) != 0
            }

            /// Port of `ABDD::CofMinterm` (`Cudd_CofMinterm`).
            #[doc(alias = "ABDD::CofMinterm")]
            pub fn cof_minterm(&self) -> Result<Vec<f64>> {
                self.mgr.plain_vars(|| {
                    match self.mgr.op(|dd| dd.cof_minterm(self.node)) {
                        Some(v) => Ok(v),
                        None => Err(self.mgr.dd_error(false)),
                    }
                })
            }

            /// Port of `ABDD::PrintMinterm` (`Cudd_PrintMinterm`).
            #[doc(alias = "ABDD::PrintMinterm")]
            pub fn print_minterm(&self) -> Result<()> {
                let r = self.mgr.op(|dd| {
                    let _ = dd.read_stdout().flush();
                    dd.print_minterm(self.node)
                });
                self.mgr.check_int(r == 1)
            }

            /// The number of minterms (satisfying assignments) of the function,
            /// counted over `nvars` variables. For an ADD, the minterms whose
            /// value is not the ADD zero.
            ///
            /// C: `Cudd_CountMinterm` (C++ `ABDD::CountMinterm`). The function is
            /// assumed to depend on `nvars` variables, which must include its
            /// support; each variable outside the support doubles the count.
            /// The count is an `f64`, so it is exact only up to 2^53 and gives
            /// `+inf` when it exceeds the `f64` range; use
            /// [`Bdd::apa_count_minterm`] or [`Bdd::ldbl_count_minterm`] for
            /// those. Fails (C's `(double) CUDD_OUT_OF_MEM`) when memory runs
            /// out, and for `nvars` above 2024 with `Err(CuddError::Unexpected)`
            /// (C's scaling does not reach further).
            ///
            /// For a BDD, [`Bdd::count_u64`] and [`Bdd::count_u128`] are exact,
            /// and [`Bdd::count_minterm_over`] counts over given variables.
            ///
            /// # Examples
            ///
            /// ```
            /// use cudd::obj::Cudd;
            /// let mgr = Cudd::new();
            /// let x = mgr.bdd_var(0)?;
            /// let y = mgr.bdd_var(1)?;
            /// let f = &x | &y;
            /// assert_eq!(f.count_minterm(2)?, 3.0); // over {x, y}
            /// assert_eq!(f.count_minterm(3)?, 6.0); // over {x, y, z}
            /// assert_eq!(mgr.bdd_one().count_minterm(10)?, 1024.0);
            /// // The same count on the 0-1 ADD of f.
            /// assert_eq!(f.to_add()?.count_minterm(2)?, 3.0);
            /// # Ok::<(), cudd::obj::CuddError>(())
            /// ```
            #[doc(alias = "ABDD::CountMinterm")]
            pub fn count_minterm(&self, nvars: usize) -> Result<f64> {
                let nvars = self.mgr.int(nvars)?;
                let r = self.mgr.op(|dd| dd.count_minterm(self.node, nvars));
                self.mgr.check_int(r != CUDD_OUT_OF_MEM as f64)?;
                Ok(r)
            }

            /// Port of `ABDD::CountPath`.
            #[doc(alias = "ABDD::CountPath")]
            pub fn count_path(&self) -> Result<f64> {
                let r = self.mgr.op(|dd| dd.count_path(self.node));
                self.mgr.check_int(r != CUDD_OUT_OF_MEM as f64)?;
                Ok(r)
            }

            /// Port of `ABDD::Support`: the support as a cube.
            #[doc(alias = "ABDD::Support")]
            pub fn support(&self) -> Result<Bdd> {
                let r = self.mgr.op(|dd| dd.support(self.node));
                let n = self.mgr.check(r)?;
                Ok(Bdd::wrap(&self.mgr, n))
            }

            /// Port of `ABDD::SupportSize`.
            #[doc(alias = "ABDD::SupportSize")]
            pub fn support_size(&self) -> Result<usize> {
                let r = self.mgr.op(|dd| dd.support_size(self.node));
                self.mgr.check_int(r != CUDD_OUT_OF_MEM)?;
                Ok(size(r))
            }

            /// Port of `ABDD::SupportIndices`: the indices of the support
            /// variables.
            #[doc(alias = "ABDD::SupportIndices")]
            pub fn support_indices(&self) -> Vec<usize> {
                self.mgr.with(|dd| dd.support_indices(self.node)).into_iter().map(size).collect()
            }

            /// Port of `ABDD::ClassifySupport`: `(common, only_f, only_g)`, the
            /// cubes of the variables in both supports, only in `self`, and only
            /// in `g`.
            #[doc(alias = "ABDD::ClassifySupport")]
            pub fn classify_support(&self, g: &$t) -> Result<(Bdd, Bdd, Bdd)> {
                self.mgr.check_same(&g.mgr)?;
                let r = self.mgr.op(|dd| dd.classify_support(self.node, g.node));
                match r {
                    Some((c, f, gg)) => {
                        Ok((Bdd::wrap(&self.mgr, c), Bdd::wrap(&self.mgr, f), Bdd::wrap(&self.mgr, gg)))
                    }
                    None => Err(self.mgr.dd_error(true)),
                }
            }

            /// Port of `ABDD::CountLeaves`.
            #[doc(alias = "ABDD::CountLeaves")]
            pub fn count_leaves(&self) -> usize {
                size(self.mgr.with(|dd| dd.count_leaves(self.node)))
            }

            /// Port of `ABDD::Density`.
            #[doc(alias = "ABDD::Density")]
            pub fn density(&self, nvars: usize) -> Result<f64> {
                let nvars = self.mgr.int(nvars)?;
                let r = self.mgr.op(|dd| dd.density(self.node, nvars));
                self.mgr.check_int(r != CUDD_OUT_OF_MEM as f64)?;
                Ok(r)
            }
        }
    };
}
