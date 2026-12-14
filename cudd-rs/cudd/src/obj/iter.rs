//! Iterators over the cubes of a BDD and the sets of a ZDD (Rust conveniences,
//! not in cuddObj). They wrap the C generators `Cudd_FirstCube`/`Cudd_NextCube`
//! and `Cudd_zddFirstPath`/`Cudd_zddNextPath`.
//!
//! A C generator keeps unreferenced nodes of the DD on a stack, so the manager
//! must not change (no reordering, no new nodes) while it is in use. The
//! iterators enforce this by holding the manager's borrow ([`Cudd::manager`])
//! until they are dropped: the DD and its manager outlive the iterator (it
//! borrows the DD), and any other call into the object layer during the
//! iteration panics with the "manager is already in use" message instead of
//! invalidating the generator. Cloning and dropping DDs stays possible (those
//! calls are queued). Collect the items first to work with the manager in the
//! loop body.

use std::cell::RefMut;

use crate::{DdGen, DdManager};

use super::{Add, Bdd, Cudd, Zdd};

/// Iterator over the cubes of a [`Bdd`], from [`Bdd::cubes`].
///
/// Each item has one entry per BDD variable (by index): `Some(true)` for a
/// positive literal, `Some(false)` for a negative one, `None` if the
/// variable does not appear in the cube. The cubes are disjoint and their
/// union is the function. Holds the manager's borrow until dropped (see
/// [`Bdd::cubes`]).
pub struct BddCubes<'a> {
    mgr: &'a Cudd,
    dd: RefMut<'a, DdManager>,
    gen: Option<DdGen>,
    started: bool,
}

/// Iterator over the cubes of an [`Add`] and their values, from
/// [`Add::cubes`]: items `(cube, value)`, with cubes as in [`BddCubes`].
pub struct AddCubes<'a> {
    mgr: &'a Cudd,
    dd: RefMut<'a, DdManager>,
    gen: Option<DdGen>,
    started: bool,
}

/// Iterator over the sets of a [`Zdd`] family, from [`Zdd::sets`].
///
/// Each item is a set, as the increasing list of its ZDD variable indices.
/// Holds the manager's borrow until dropped (see [`Zdd::sets`]).
pub struct ZddSets<'a> {
    mgr: &'a Cudd,
    dd: RefMut<'a, DdManager>,
    gen: Option<DdGen>,
    started: bool,
}

/// Advances a generator: the first call only checks the first item.
fn advance(dd: &DdManager, gen: &mut Option<DdGen>, started: &mut bool, zdd: bool) -> bool {
    let Some(g) = gen.as_mut() else {
        return false;
    };
    if *started {
        if zdd {
            dd.zdd_next_path(g);
        } else {
            dd.next_cube(g);
        }
    }
    *started = true;
    g.is_gen_empty() == 0
}

/// A C cube (0, 1, 2 per variable) as literals.
fn literals(cube: &[i32]) -> Vec<Option<bool>> {
    cube.iter()
        .map(|&l| match l {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        })
        .collect()
}

impl Iterator for BddCubes<'_> {
    type Item = Vec<Option<bool>>;

    fn next(&mut self) -> Option<Vec<Option<bool>>> {
        if !advance(&self.dd, &mut self.gen, &mut self.started, false) {
            self.finish();
            return None;
        }
        Some(literals(self.gen.as_ref()?.cube()))
    }
}

impl Iterator for AddCubes<'_> {
    type Item = (Vec<Option<bool>>, f64);

    fn next(&mut self) -> Option<(Vec<Option<bool>>, f64)> {
        if !advance(&self.dd, &mut self.gen, &mut self.started, false) {
            self.finish();
            return None;
        }
        let g = self.gen.as_ref()?;
        Some((literals(g.cube()), g.value()))
    }
}

impl Iterator for ZddSets<'_> {
    type Item = Vec<u32>;

    fn next(&mut self) -> Option<Vec<u32>> {
        if !advance(&self.dd, &mut self.gen, &mut self.started, true) {
            self.finish();
            return None;
        }
        let g = self.gen.as_ref()?;
        // 1: the element is in the set; 0 (else arc) or 2 (no node on the path): not.
        Some(g.cube().iter().enumerate().filter(|&(_, &l)| l == 1).map(|(i, _)| i as u32).collect())
    }
}

macro_rules! finish_and_drop {
    ($t:ident) => {
        impl $t<'_> {
            /// `Cudd_GenFree`.
            fn finish(&mut self) {
                if let Some(g) = self.gen.take() {
                    self.dd.gen_free(g);
                }
            }
        }
        impl Drop for $t<'_> {
            /// Frees the generator, then applies the references queued by
            /// clones and drops during the iteration while the borrow is still
            /// held, so that a later drop cannot run before an earlier
            /// queued `Cudd_Ref`.
            fn drop(&mut self) {
                self.finish();
                let pending = std::mem::take(&mut *self.mgr.p.pending.borrow_mut());
                super::apply_pending(&mut self.dd, pending);
            }
        }
        impl std::iter::FusedIterator for $t<'_> {}
    };
}
finish_and_drop!(BddCubes);
finish_and_drop!(AddCubes);
finish_and_drop!(ZddSets);

fn borrow(mgr: &Cudd) -> RefMut<'_, DdManager> {
    mgr.manager()
}

impl Bdd {
    /// The cubes of this BDD (`Cudd_ForeachCube`): disjoint cubes whose
    /// union is the function, each with one entry per variable (`Some(true)`,
    /// `Some(false)`, or `None` for "don't care"). The zero BDD has no cube.
    ///
    /// The iterator holds the manager's borrow until it is dropped, so the
    /// manager cannot change under the C generator: calling another method
    /// of the object layer during the iteration panics. Collect first if
    /// the loop body needs the manager.
    ///
    /// # Panics
    ///
    /// If the manager is already borrowed (by [`Cudd::manager`] or another
    /// iterator of the same manager).
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::new();
    /// let (x, y, z) = (mgr.bdd_new_var()?, mgr.bdd_new_var()?, mgr.bdd_new_var()?);
    /// let f = &x & !&y | &z;
    /// let cubes: Vec<Vec<Option<bool>>> = f.cubes().collect();
    /// assert!(cubes.contains(&vec![Some(true), Some(false), None]));
    /// // The cubes are disjoint: their minterms add up.
    /// let minterms: usize = cubes.iter().map(|c| 1 << c.iter().filter(|l| l.is_none()).count()).sum();
    /// assert_eq!(minterms as f64, f.count_minterm(3)?);
    /// assert_eq!(mgr.bdd_zero().cubes().count(), 0);
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "Cudd_ForeachCube", alias = "Cudd_FirstCube", alias = "Cudd_NextCube")]
    pub fn cubes(&self) -> BddCubes<'_> {
        let dd = borrow(&self.mgr);
        let gen = dd.first_cube(self.node);
        BddCubes { mgr: &self.mgr, dd, gen, started: false }
    }
}

impl Zdd {
    /// The sets of this family (`Cudd_zddForeachPath`), each as the increasing
    /// list of its ZDD variable indices. The empty family has no set; the
    /// empty set is the empty list.
    ///
    /// The iterator holds the manager's borrow until it is dropped, so the
    /// manager cannot change under the C generator: calling another method
    /// of the object layer during the iteration panics. Collect first if
    /// the loop body needs the manager.
    ///
    /// # Panics
    ///
    /// If the manager is already borrowed (by [`Cudd::manager`] or another
    /// iterator of the same manager).
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::with_vars(0, 4);
    /// let empty = mgr.zdd_empty_set_family(); // {{}}
    /// let family = &empty.change(1)?.change(3)? | &empty.change(2)? | &empty;
    /// let mut sets: Vec<Vec<u32>> = family.sets().collect();
    /// sets.sort();
    /// assert_eq!(sets, vec![vec![], vec![1, 3], vec![2]]);
    /// assert_eq!(mgr.zdd_zero().sets().count(), 0);
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "Cudd_zddForeachPath", alias = "Cudd_zddFirstPath", alias = "Cudd_zddNextPath")]
    pub fn sets(&self) -> ZddSets<'_> {
        let dd = borrow(&self.mgr);
        let gen = dd.zdd_first_path(self.node);
        ZddSets { mgr: &self.mgr, dd, gen, started: false }
    }
}

impl Add {
    /// The cubes of this ADD with their values (`Cudd_ForeachCube` on an
    /// ADD): disjoint cubes, as in [`Bdd::cubes`], covering every assignment
    /// whose value is not the background (zero), each with the value of the
    /// ADD on it.
    ///
    /// The iterator holds the manager's borrow until it is dropped (see
    /// [`Bdd::cubes`]).
    ///
    /// # Panics
    ///
    /// If the manager is already borrowed.
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::new();
    /// let x = mgr.add_new_var()?;
    /// let f = x.ite(&mgr.constant(3.0)?, &mgr.constant(0.5)?)?;
    /// let mut cubes: Vec<_> = f.cubes().collect();
    /// cubes.sort_by(|a, b| a.1.total_cmp(&b.1));
    /// assert_eq!(cubes, vec![(vec![Some(false)], 0.5), (vec![Some(true)], 3.0)]);
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "Cudd_ForeachCube")]
    pub fn cubes(&self) -> AddCubes<'_> {
        let dd = borrow(&self.mgr);
        let gen = dd.first_cube(self.node);
        AddCubes { mgr: &self.mgr, dd, gen, started: false }
    }
}

/// Writes a cube in `Cudd_PrintMinterm` style: `0`, `1` or `-` per variable.
fn write_cube(f: &mut std::fmt::Formatter<'_>, cube: &[Option<bool>]) -> std::fmt::Result {
    for l in cube {
        f.write_str(match l {
            Some(false) => "0",
            Some(true) => "1",
            None => "-",
        })?;
    }
    Ok(())
}

impl std::fmt::Display for Zdd {
    /// The family in set notation, sets as ZDD variable indices, in the
    /// order of the path generator: `{{0, 2}, {1}, {}}`; the empty family is
    /// `{}`. Not in C++. Panics if the manager is borrowed (see [`Zdd::sets`]).
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::with_vars(0, 3);
    /// let base = mgr.zdd_empty_set_family();
    /// assert_eq!(base.change(0)?.change(2)?.to_string(), "{{0, 2}}");
    /// assert_eq!(base.to_string(), "{{}}");
    /// assert_eq!(mgr.zdd_zero().to_string(), "{}");
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("{")?;
        for (i, set) in self.sets().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            f.write_str("{")?;
            for (j, e) in set.iter().enumerate() {
                if j > 0 {
                    f.write_str(", ")?;
                }
                write!(f, "{e}")?;
            }
            f.write_str("}")?;
        }
        f.write_str("}")
    }
}

impl std::fmt::Display for Add {
    /// A constant ADD is its value. Otherwise the non-background cubes with
    /// their values, one `0`/`1`/`-` per variable as in `Cudd_PrintMinterm`:
    /// `[1-: 3, 01: 0.5]` (background, normally 0, elsewhere). Not in C++.
    /// Panics if the manager is borrowed (see [`Add::cubes`]).
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::new();
    /// let x = mgr.add_new_var()?;
    /// let y = mgr.add_new_var()?;
    /// assert_eq!(mgr.constant(2.5)?.to_string(), "2.5");
    /// let f = &x * &mgr.constant(3.0)? + &y;
    /// assert_eq!(f.to_string(), "[01: 1, 10: 3, 11: 4]");
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(v) = self.value() {
            return write!(f, "{v}");
        }
        f.write_str("[")?;
        for (i, (cube, v)) in self.cubes().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            write_cube(f, &cube)?;
            write!(f, ": {v}")?;
        }
        f.write_str("]")
    }
}
