//! ZDD operations: set operations, products and division of covers, ISOP, BDD<->ZDD porting, counting.
//!
//! Conventions shared by this module (see `AMBIGUITIES.md`, IDs `Z-n`):
//! * A ZDD denotes a [`Family`] of subsets of the manager's `nz` ZDD variables. Seen as a
//!   Boolean function (its characteristic function over all `nz` ZDD variables) it is
//!   [`Family::to_tt`]; this is the reading used by [`zdd_ite`], [`zdd_ith_var`],
//!   [`read_zdd_one`] and the BDD<->ZDD ports (Z-1).
//! * **Covers**: a set `s` of ZDD variables denotes the cube that has the positive literal
//!   `x_i` iff ZDD variable `2i` is in `s` and the negative literal `x_i'` iff `2i+1` is in
//!   `s`; a set containing both `2i` and `2i+1` denotes the empty (constant-0) cube. A
//!   family denotes the disjunction of its cubes: [`cover_fn`] (Z-2).
//! * A cover is *consistent* when no set contains both literals of a variable
//!   ([`is_consistent_cover`]). The binate cover operations ([`zdd_product`],
//!   [`zdd_weak_div`], [`zdd_weak_div_f`]) are specified for consistent covers only (Z-3).
//! * Variable orders are identity unless a function takes an explicit `order`
//!   (`order[level] = ZDD index`).

use std::collections::BTreeSet;

use crate::family::Family;
use crate::tt::{Cube, Tt};

// ---------------------------------------------------------------------------
// Cover helpers
// ---------------------------------------------------------------------------

/// The cube denoted by a set of ZDD variables in the cover encoding (Z-2):
/// `None` if the set contains both literals of some variable (the cube is empty), or a
/// ZDD variable `>= 2n`.
pub fn set_to_cube(s: u32, n: usize) -> Option<Cube> {
    if n < 16 && s >> (2 * n) != 0 {
        return None;
    }
    let mut c = Cube::default();
    for i in 0..n {
        let p = s >> (2 * i) & 1 == 1;
        let q = s >> (2 * i + 1) & 1 == 1;
        if p && q {
            return None;
        }
        if p {
            c.pos |= 1 << i;
        }
        if q {
            c.neg |= 1 << i;
        }
    }
    Some(c)
}

/// The set of ZDD variables encoding a cube (Z-2).
pub fn cube_to_set(c: &Cube) -> u32 {
    let mut s = 0;
    for i in 0..16 {
        if c.pos >> i & 1 == 1 {
            s |= 1 << (2 * i);
        }
        if c.neg >> i & 1 == 1 {
            s |= 1 << (2 * i + 1);
        }
    }
    s
}

/// The Boolean function of `n` variables denoted by a cover (a family over `2n` ZDD
/// variables): the disjunction of its cubes, a set with both literals of a variable being
/// the empty cube (Z-2).
pub fn cover_fn(f: &Family, n: usize) -> Tt {
    let mut t = Tt::zero(n);
    for &s in f.sets() {
        if let Some(c) = set_to_cube(s, n) {
            t = t.or(&c.to_tt(n));
        }
    }
    t
}

/// `true` iff no set of the family contains both ZDD variables `2i` and `2i+1` of any `i`.
pub fn is_consistent_cover(f: &Family) -> bool {
    f.sets().iter().all(|&s| (s & (s >> 1) & 0x5555_5555) == 0)
}

/// `true` iff the cover is irredundant with respect to the lower bound `lower` of an
/// interval: removing any one cube leaves a cover that no longer contains `lower` (Z-9).
/// With `lower` equal to the cover's own function this is plain irredundancy (no cube can
/// be dropped without changing the function).
pub fn is_irredundant_cover(f: &Family, n: usize, lower: &Tt) -> bool {
    f.sets().iter().all(|&s| {
        let rest = Family::from_sets(f.nz(), f.sets().iter().copied().filter(|&t| t != s));
        !lower.leq(&cover_fn(&rest, n))
    })
}

/// `true` iff every cube of the cover is a prime implicant of `upper` (dropping any literal
/// gives a cube not contained in `upper`). **Not documented** for CUDD's ISOP; a known
/// property of the Minato–Morreale algorithm, checked separately (Z-9).
pub fn is_prime_cover(f: &Family, n: usize, upper: &Tt) -> bool {
    f.sets().iter().all(|&s| match set_to_cube(s, n) {
        None => false,
        Some(c) => (0..n).filter(|&i| c.vars() >> i & 1 == 1).all(|i| {
            let d = Cube { pos: c.pos & !(1 << i), neg: c.neg & !(1 << i) };
            !d.to_tt(n).leq(upper)
        }),
    })
}

// ---------------------------------------------------------------------------
// Constants and projection functions
// ---------------------------------------------------------------------------

/// `Cudd_ReadOne`, read as a ZDD: the family `{∅}`.
///
/// > "The constant 1 (returned by Cudd_ReadOne) is common to BDDs, ADDs, and ZDDs.
/// > However, its meaning is different [...] For ZDDs, its meaning depends on the number
/// > of variables: It is the conjunction of the complements of all variables."
/// > (src_c/doc/cudd.tex.in:352-358)
pub fn read_one(nz: usize) -> Family {
    Family::base(nz)
}

/// `Cudd_ReadZero`, read as a ZDD: the empty family.
///
/// > "Returns the zero constant of the manager." (src_c/cudd/cuddAPI.c:1321)
/// > "The constant 0 is common to ADDs and ZDDs, but not to BDDs." (src_c/doc/cudd.tex.in:363)
pub fn read_zero(nz: usize) -> Family {
    Family::empty(nz)
}

/// `Cudd_ReadZddOne(dd, i)`: the constant-1 function of the variables from level `i`
/// down, i.e. the family of all subsets of the ZDD variables at levels `>= i` of `order`;
/// `{∅}` when `i >= nz`; `None` (NULL) for `i < 0` (Z-4).
///
/// > "Returns the ZDD for the constant 1 function." / "The representation of the
/// > constant 1 function as a ZDD depends on how many variables it (nominally) depends
/// > on. The index of the topmost variable in the support is given as argument i."
/// > (src_c/cudd/cuddAPI.c:1295-1300)
/// > "The constant 1 function of n variables is returned by Cudd_ReadZddOne."
/// > (src_c/doc/cudd.tex.in:359-361)
pub fn read_zdd_one(nz: usize, order: &[usize], i: i32) -> Option<Family> {
    if i < 0 {
        return None;
    }
    let i = i as usize;
    let vars: u32 = order.iter().skip(i).fold(0, |m, &v| m | (1 << v));
    Some(Family::from_sets(nz, (0..(1u32 << nz)).filter(|s| s & !vars == 0)))
}

/// `Cudd_zddIthVar(dd, i)`: the projection function `x_i` over the `nz` ZDD variables,
/// i.e. the family of all subsets of `{0..nz-1}` that contain `i` (Z-1, Z-5).
///
/// > "Returns the ZDD variable with index i." (src_c/cudd/cuddAPI.c:323)
/// > "Unlike the projection functions of BDDs and ADDs, the projection functions of ZDDs
/// > have diagrams with n+1 nodes, where n is the number of variables. [...] The ZDD of
/// > the i-th projection function is returned by Cudd_zddIthVar."
/// > (src_c/doc/cudd.tex.in:476-483)
pub fn zdd_ith_var(nz: usize, i: usize) -> Family {
    assert!(i < nz);
    Family::from_tt(&Tt::var(nz, i))
}

/// `Cudd_zddVarsFromBddVars(dd, multiplicity)`. Given the BDD order (`bdd_order[level] =
/// index`, `n = bdd_order.len()` BDD variables) and the current number `nz_old` of ZDD
/// variables, returns the new number of ZDD variables and the new ZDD order, or `None`
/// (C returns 0) for `multiplicity < 1` (Z-6).
///
/// ZDD variable `i*m + j` (`j < m`) is derived from BDD variable `i`; it sits at level
/// `level(i)*m + j`. Pre-existing ZDD variables `>= n*m` keep their positions after them.
///
/// > "Creates one or more ZDD variables for each BDD variable." / "If some ZDD variables
/// > already exist, only the missing variables are created. Parameter multiplicity allows
/// > the caller to control how many variables are created for each BDD variable in
/// > existence. [...] The order of the BDD variables is transferred to the ZDD variables."
/// > (src_c/cudd/cuddAPI.c:393-400)
/// > "A call to Cudd_zddVarsFromBddVars with multiplicity equal to 2 will associate to BDD
/// > variable i the two ZDD variables 2i and 2i+1." (src_c/doc/cudd.tex.in:703-705)
pub fn zdd_vars_from_bdd_vars(bdd_order: &[usize], nz_old: usize, multiplicity: i32) -> Option<(usize, Vec<usize>)> {
    if multiplicity < 1 {
        return None;
    }
    let m = multiplicity as usize;
    let n = bdd_order.len();
    let nz = nz_old.max(n * m);
    let mut order = Vec::with_capacity(nz);
    for &i in bdd_order {
        for j in 0..m {
            order.push(i * m + j);
        }
    }
    order.extend(n * m..nz);
    Some((nz, order))
}

// ---------------------------------------------------------------------------
// Set operations (cuddZddSetop.c)
// ---------------------------------------------------------------------------

/// `Cudd_zddIte`: the families read as characteristic functions over the `nz` ZDD
/// variables, `f·g + f'·h`; in set terms `{s : (s∈F ∧ s∈G) ∨ (s∉F ∧ s∈H)}` (Z-7).
///
/// > "Computes the ITE of three ZDDs." (src_c/cudd/cuddZddSetop.c:91)
pub fn zdd_ite(f: &Family, g: &Family, h: &Family) -> Family {
    f.intersect(g).union(&h.diff(f))
}

/// `Cudd_zddUnion`.
///
/// > "Computes the union of two ZDDs." (src_c/cudd/cuddZddSetop.c:120)
pub fn zdd_union(p: &Family, q: &Family) -> Family {
    p.union(q)
}

/// `Cudd_zddIntersect`.
///
/// > "Computes the intersection of two ZDDs." (src_c/cudd/cuddZddSetop.c:148)
pub fn zdd_intersect(p: &Family, q: &Family) -> Family {
    p.intersect(q)
}

/// `Cudd_zddDiff`: `P \ Q`.
///
/// > "Computes the difference of two ZDDs." (src_c/cudd/cuddZddSetop.c:176)
pub fn zdd_diff(p: &Family, q: &Family) -> Family {
    p.diff(q)
}

/// `Cudd_zddDiffConst` (relation): `result_is_empty` tells whether the returned pointer is
/// the empty ZDD; it must be so iff `P ⊆ Q`. The non-empty return value (a ZDD or
/// `DD_NON_CONSTANT`) carries no further documented meaning (Z-8).
///
/// > "Performs the inclusion test for ZDDs (P implies Q)." / "No new nodes are generated
/// > by this procedure." / "@return empty if true; a valid pointer different from empty or
/// > DD_NON_CONSTANT otherwise." (src_c/cudd/cuddZddSetop.c:204-209)
pub fn zdd_diff_const_ok(p: &Family, q: &Family, result_is_empty: bool) -> bool {
    result_is_empty == p.diff(q).is_empty()
}

/// `Cudd_zddSubset1(P, var)`: the sets containing `var`, with `var` removed (Z-10).
///
/// > "Computes the positive cofactor of a ZDD w.r.t. a variable." / "In terms of
/// > combinations, the result is the set of all combinations in which the variable is
/// > asserted." (src_c/cudd/cuddZddSetop.c:267-270)
pub fn zdd_subset1(p: &Family, var: usize) -> Family {
    Family::from_sets(p.nz(), p.sets().iter().filter(|&&s| s >> var & 1 == 1).map(|&s| s & !(1 << var)))
}

/// `Cudd_zddSubset0(P, var)`: the sets not containing `var`.
///
/// > "Computes the negative cofactor of a ZDD w.r.t. a variable." / "In terms of
/// > combinations, the result is the set of all combinations in which the variable is
/// > negated." (src_c/cudd/cuddZddSetop.c:301-304)
pub fn zdd_subset0(p: &Family, var: usize) -> Family {
    p.filter(|s| s >> var & 1 == 0)
}

/// `Cudd_zddChange(P, var)`: toggles `var` in every set, `{s ⊕ {var} : s ∈ P}` (Z-11).
///
/// > "Substitutes a variable with its complement in a ZDD." (src_c/cudd/cuddZddSetop.c:335)
pub fn zdd_change(p: &Family, var: usize) -> Family {
    p.map(|s| s ^ (1 << var))
}

// ---------------------------------------------------------------------------
// Cover algebra (cuddZddFuncs.c)
// ---------------------------------------------------------------------------

/// `Cudd_zddProduct` (precondition: `f`, `g` consistent covers over `2n` ZDD variables):
/// the product of the cubes, `{a ∪ b : a ∈ F, b ∈ G, a ∪ b consistent}` (cubes with
/// complementary literals vanish) (Z-3, Z-12).
///
/// > "Computes the product of two covers represented by ZDDs." / "The covers on which
/// > Cudd_zddProduct operates use two ZDD variables for each function variable (one ZDD
/// > variable for each literal of the variable). Those two ZDD variables should be
/// > adjacent in the order." (src_c/cudd/cuddZddFuncs.c:88-93)
pub fn zdd_product(f: &Family, g: &Family) -> Family {
    let mut r = BTreeSet::new();
    for &a in f.sets() {
        for &b in g.sets() {
            let s = a | b;
            if s & (s >> 1) & 0x5555_5555 == 0 {
                r.insert(s);
            }
        }
    }
    Family::from_sets(f.nz(), r)
}

/// `Cudd_zddUnateProduct`: `{a ∪ b : a ∈ F, b ∈ G}` (Z-12).
///
/// > "Computes the product of two unate covers represented as ZDDs." / "Unate covers use
/// > one ZDD variable for each BDD variable." (src_c/cudd/cuddZddFuncs.c:123-126)
pub fn zdd_unate_product(f: &Family, g: &Family) -> Family {
    let mut r = BTreeSet::new();
    for &a in f.sets() {
        for &b in g.sets() {
            r.insert(a | b);
        }
    }
    Family::from_sets(f.nz(), r)
}

/// Algebraic (weak) division of set families, precondition `G ≠ ∅`:
/// `F / G = ⋂_{g ∈ G} { f \ g : f ∈ F, g ⊆ f }` — the largest `Q` such that every
/// `q ∪ g` (`q ∈ Q`, `g ∈ G`, `q ∩ g = ∅`) is in `F` (Z-13).
pub fn family_quotient(f: &Family, g: &Family) -> Family {
    assert!(!g.is_empty(), "division by the empty family is undefined");
    let mut acc: Option<BTreeSet<u32>> = None;
    for &d in g.sets() {
        let q: BTreeSet<u32> = f.sets().iter().filter(|&&s| s & d == d).map(|&s| s & !d).collect();
        acc = Some(match acc {
            None => q,
            Some(a) => a.intersection(&q).copied().collect(),
        });
    }
    Family::from_sets(f.nz(), acc.unwrap_or_default())
}

/// `Cudd_zddWeakDiv` (preconditions: consistent covers, `G ≠ ∅`): the algebraic quotient
/// [`family_quotient`] of the two covers (Z-3, Z-13, Z-14).
///
/// > "Applies weak division to two covers." / "Applies weak division to two ZDDs
/// > representing two covers. The result of weak division depends on the variable order.
/// > The covers on which Cudd_zddWeakDiv operates use two ZDD variables for each function
/// > variable (one ZDD variable for each literal of the variable). Those two ZDD variables
/// > should be adjacent in the order." (src_c/cudd/cuddZddFuncs.c:156-162)
pub fn zdd_weak_div(f: &Family, g: &Family) -> Family {
    family_quotient(f, g)
}

/// `Cudd_zddDivide` (precondition `G ≠ ∅`): the quotient of two unate covers,
/// [`family_quotient`] (Z-13).
///
/// > "Computes the quotient of two unate covers." / "Computes the quotient of two unate
/// > covers represented by ZDDs. Unate covers use one ZDD variable for each BDD
/// > variable." (src_c/cudd/cuddZddFuncs.c:193-196)
pub fn zdd_divide(f: &Family, g: &Family) -> Family {
    family_quotient(f, g)
}

/// `Cudd_zddWeakDivF`: same result as [`zdd_weak_div`] (Z-15).
///
/// > "Modified version of Cudd_zddWeakDiv." / "This function may disappear in future
/// > releases." (src_c/cudd/cuddZddFuncs.c:227-229)
pub fn zdd_weak_div_f(f: &Family, g: &Family) -> Family {
    family_quotient(f, g)
}

/// `Cudd_zddDivideF`: same result as [`zdd_divide`] (Z-15).
///
/// > "Modified version of Cudd_zddDivide." / "This function may disappear in future
/// > releases." (src_c/cudd/cuddZddFuncs.c:257-259)
pub fn zdd_divide_f(f: &Family, g: &Family) -> Family {
    family_quotient(f, g)
}

/// `Cudd_zddComplement` (relation; `f` a cover over `2n` ZDD variables): the result is a
/// consistent cover of the complement of the function of `f`, and — being produced by
/// ISOP — irredundant (Z-9, Z-16).
///
/// > "Computes a complement cover for a ZDD node." / "For lack of a better method, we
/// > first extract the function BDD from the ZDD cover, then make the complement of the
/// > ZDD cover from the complement of the BDD node by using ISOP. The result depends on
/// > current variable order." (src_c/cudd/cuddZddFuncs.c:285-290)
pub fn zdd_complement_ok(f: &Family, n: usize, result: &Family) -> bool {
    let c = cover_fn(f, n).not();
    is_consistent_cover(result) && cover_fn(result, n) == c && is_irredundant_cover(result, n, &c)
}

// ---------------------------------------------------------------------------
// ISOP (cuddZddIsop.c)
// ---------------------------------------------------------------------------

/// `Cudd_zddIsop(dd, L, U, &zdd_I)` (relation; precondition `L <= U`, Z-17): `bdd` is the
/// returned BDD, `cover` the ZDD returned in `zdd_I` (over `2n` ZDD variables). Promised:
/// `L <= bdd <= U`; `cover` is a sum of products (consistent cubes) whose function is
/// `bdd`; the cover is irredundant (Z-9).
///
/// > "Computes an ISOP in ZDD form from BDDs." / "Computes an irredundant sum of products
/// > (ISOP) in ZDD form from BDDs. The two BDDs L and U represent the lower bound and the
/// > upper bound, respectively, of the function. The ISOP uses two ZDD variables for each
/// > BDD variable: One for the positive literal, and one for the negative literal. [...]
/// > The two ZDD variables corresponding to BDD variable i should have indices 2i and
/// > 2i+1. The result of this procedure depends on the variable order. If successful,
/// > Cudd_zddIsop returns the BDD for the function chosen from the interval. The ZDD
/// > representing the irredundant cover is returned as a side effect in zdd_I."
/// > (src_c/cudd/cuddZddIsop.c:87-100)
/// > "Cudd_zddIsop builds a ZDD representing an irredundant sum of products for the
/// > incompletely specified function defined by the two BDDs L and U."
/// > (src_c/doc/cudd.tex.in:643-645)
pub fn zdd_isop_ok(l: &Tt, u: &Tt, bdd: &Tt, cover: &Family) -> bool {
    let n = l.n();
    l.leq(bdd) && bdd.leq(u) && is_consistent_cover(cover) && cover_fn(cover, n) == *bdd && is_irredundant_cover(cover, n, l)
}

/// `Cudd_bddIsop` (relation; precondition `L <= U`, Z-17): `L <= result <= U`.
/// (The doc's "similar to Cudd_zddIsop" is checked separately: same BDD as zddIsop, Z-18.)
///
/// > "Computes a BDD in the interval between L and U with a simple sum-of-product cover."
/// > / "This procedure is similar to Cudd_zddIsop, but it does not return the ZDD for the
/// > cover." (src_c/cudd/cuddZddIsop.c:137-141)
pub fn bdd_isop_ok(l: &Tt, u: &Tt, result: &Tt) -> bool {
    l.leq(result) && result.leq(u)
}

/// `Cudd_MakeBddFromZddCover`: the function of a cover over `2n` ZDD variables, as a BDD
/// over `n` variables ([`cover_fn`], Z-2).
///
/// > "Converts a ZDD cover to a BDD." / "Converts a ZDD cover to a BDD for the function
/// > represented by the cover." (src_c/cudd/cuddZddIsop.c:171-174)
pub fn make_bdd_from_zdd_cover(f: &Family, n: usize) -> Tt {
    cover_fn(f, n)
}

// ---------------------------------------------------------------------------
// Counting and size
// ---------------------------------------------------------------------------

/// `Cudd_zddCount`: the number of sets in the family (Z-19).
///
/// > "Counts the number of minterms in a ZDD." / "Returns an integer representing the
/// > number of minterms in a ZDD." (src_c/cudd/cuddZddCount.c:92-95)
/// > "(The number of minterms is also the number of combinations in the set.)"
/// > (src_c/cudd/cuddZddUtil.c:162-163)
pub fn zdd_count(p: &Family) -> i64 {
    p.len() as i64
}

/// `Cudd_zddCountDouble`: the number of sets, as a double.
///
/// > "Counts the number of minterms of a ZDD." (src_c/cudd/cuddZddCount.c:128)
pub fn zdd_count_double(p: &Family) -> f64 {
    p.len() as f64
}

/// `Cudd_zddCountMinterm(dd, node, path)`: `|P| / 2^(nz - path)` (Z-20).
///
/// > "Counts the number of minterms of the ZDD rooted at node. This procedure takes a
/// > parameter path that specifies how many variables are in the support of the
/// > function." (src_c/cudd/cuddZddMisc.c:120-123)
pub fn zdd_count_minterm(p: &Family, path: i32) -> f64 {
    p.len() as f64 / 2f64.powf(p.nz() as f64 - path as f64)
}

/// `Cudd_zddDagSize`: per its documentation, the same number as `Cudd_DagSize` (all
/// nodes, terminals included: [`Family::dag_size`]) (Z-21; C deviates, see REPORT).
///
/// > "Counts the number of nodes in a ZDD." / "@deprecated This function duplicates
/// > Cudd_DagSize and is only retained for compatibility." (src_c/cudd/cuddZddMisc.c:91-94)
pub fn zdd_dag_size(p: &Family, order: &[usize]) -> usize {
    p.dag_size(order)
}

/// Number of *internal* ZDD nodes (terminals excluded): what C's `Cudd_zddDagSize`
/// actually returns (src_c/cudd/cuddZddMisc.c:226-231). Not a spec item; used to describe
/// the deviation Z-21.
pub fn zdd_internal_node_count(p: &Family, order: &[usize]) -> usize {
    let terminals = usize::from(p.is_empty() || has_empty_else(p, order)) + usize::from(!p.is_empty());
    p.dag_size(order) - terminals
}

/// `true` iff the empty-family terminal is reachable from a non-empty family's ZDD
/// (some node has an empty else-family).
fn has_empty_else(p: &Family, order: &[usize]) -> bool {
    fn rec(f: &BTreeSet<u32>, lvl: usize, order: &[usize]) -> bool {
        let mut l = lvl;
        while l < order.len() && !f.iter().any(|s| s >> order[l] & 1 == 1) {
            l += 1;
        }
        if l == order.len() {
            return false;
        }
        let v = order[l];
        let hi: BTreeSet<u32> = f.iter().filter(|s| *s >> v & 1 == 1).map(|s| s & !(1 << v)).collect();
        let lo: BTreeSet<u32> = f.iter().filter(|s| *s >> v & 1 == 0).copied().collect();
        lo.is_empty() || rec(&hi, l + 1, order) || rec(&lo, l + 1, order)
    }
    !p.is_empty() && rec(p.sets(), 0, order)
}

// ---------------------------------------------------------------------------
// BDD <-> ZDD (cuddZddPort.c, cuddZddUtil.c)
// ---------------------------------------------------------------------------

/// `Cudd_zddPortFromBdd` (precondition: one ZDD variable per BDD variable, same order,
/// `nz == n`): the family of the minterms of `f` (Z-22).
///
/// > "Converts a BDD into a ZDD." / "This function assumes that there is a one-to-one
/// > correspondence between the BDD variables and the ZDD variables, and that the variable
/// > order is the same for both types of variables." (src_c/cudd/cuddZddPort.c:91-96)
/// > "Simply put, given a BDD for f, a ZDD for f is requested." (src_c/doc/cudd.tex.in:687-688)
pub fn zdd_port_from_bdd(f: &Tt) -> Family {
    Family::from_tt(f)
}

/// `Cudd_zddPortToBdd`: the characteristic function of the family as a BDD over the BDD
/// variables with the same indices (precondition `n == nz`) (Z-22).
///
/// > "Converts a ZDD into a BDD." (src_c/cudd/cuddZddPort.c:127)
/// > "The inverse transformation is performed by Cudd_zddPortToBdd."
/// > (src_c/doc/cudd.tex.in:694-695)
pub fn zdd_port_to_bdd(p: &Family) -> Tt {
    p.to_tt()
}

/// `Cudd_zddSupport`: the positive cube, over the BDD variables with the same indices
/// (precondition `n >= nz`), of the ZDD variables occurring in some set (Z-23).
///
/// > "Finds the variables on which a ZDD depends." / "@return a BDD consisting of the
/// > product of the variables if successful; NULL otherwise." (src_c/cudd/cuddZddUtil.c:484-487)
pub fn zdd_support(p: &Family, n: usize) -> Tt {
    Cube::positive(p.support()).to_tt(n)
}

/// The path of set `s ∈ P` in the ZDD of `P` under `order`, in the encoding of
/// `Cudd_zddFirstPath`: entry `v` is 1 (then arc out of the node of `v`), 0 (else arc
/// out of the node of `v`) or 2 (no node of `v` on the path) (Z-24).
pub fn zdd_path_of(p: &Family, s: u32, order: &[usize]) -> Vec<u8> {
    assert!(p.contains(s));
    let mut path = vec![2u8; p.nz()];
    let mut g: BTreeSet<u32> = p.sets().clone();
    for &v in order {
        if g.iter().any(|t| t >> v & 1 == 1) {
            if s >> v & 1 == 1 {
                path[v] = 1;
                g = g.iter().filter(|t| *t >> v & 1 == 1).map(|t| t & !(1 << v)).collect();
            } else {
                path[v] = 0;
                g.retain(|t| t >> v & 1 == 0);
            }
        }
    }
    path
}

/// `Cudd_zddFirstPath` / `Cudd_zddNextPath` (`Cudd_zddForeachPath`) (relation): the
/// enumerated paths are, without repetition and in any order, exactly the paths of the
/// sets of `P` ([`zdd_path_of`]); paths to the empty terminal are not enumerated (Z-24).
///
/// > "Defines an iterator on the paths of a ZDD and finds its first path. A path is
/// > represented as an array of literals, which are integers in {0, 1, 2}; 0 represents an
/// > else arc out of a node, 1 represents a then arc out of a node, and 2 stands for the
/// > absence of a node. The size of the array equals the number of variables in the
/// > manager at the time Cudd_zddFirstCube is called. The paths that end in the empty
/// > terminal are not enumerated." (src_c/cudd/cuddZddUtil.c:219-226)
/// > "Generates the next path of a ZDD onset, using generator gen."
/// > (src_c/cudd/cuddZddUtil.c:337-338)
pub fn zdd_foreach_path_ok(p: &Family, order: &[usize], paths: &[Vec<u8>]) -> bool {
    let got: BTreeSet<&Vec<u8>> = paths.iter().collect();
    let want: BTreeSet<Vec<u8>> = p.sets().iter().map(|&s| zdd_path_of(p, s, order)).collect();
    got.len() == paths.len() && got.len() == want.len() && want.iter().all(|w| got.contains(w))
}

/// `Cudd_zddCoverPathToString`: for a path over `nz` ZDD variables (`nz` even), one
/// character per BDD variable `i`: `'1'` if the positive literal `2i` is on the path (then
/// arc) and the negative one is not, `'0'` if only the negative literal `2i+1` is, `'-'` if
/// neither, `'?'` if both; `None` (NULL) if `nz` is odd (Z-25).
///
/// > "Converts a path of a ZDD representing a cover to a string." / "The string represents
/// > an implicant of the cover. The path is typically produced by Cudd_zddForeachPath."
/// > (src_c/cudd/cuddZddUtil.c:422-425)
pub fn zdd_cover_path_to_string(path: &[u8]) -> Option<String> {
    if path.len() % 2 == 1 {
        return None;
    }
    Some(
        path.chunks(2)
            .map(|c| match (c[0] == 1, c[1] == 1) {
                (true, false) => '1',
                (false, true) => '0',
                (false, false) => '-',
                (true, true) => '?',
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_and_division() {
        // x0 x1' + x1 : sets {0,3} and {2}
        let f = Family::from_sets(4, [0b1001, 0b0100]);
        assert_eq!(cover_fn(&f, 2), Tt::var(2, 0).and(&Tt::var(2, 1).not()).or(&Tt::var(2, 1)));
        // (ab + ac) / a = b + c
        let f = Family::from_sets(3, [0b011, 0b101]);
        let g = Family::from_sets(3, [0b001]);
        assert_eq!(family_quotient(&f, &g), Family::from_sets(3, [0b010, 0b100]));
        assert_eq!(family_quotient(&f, &f), Family::base(3));
        // product drops contradictory cubes: x0 * x0' = 0
        let a = Family::from_sets(2, [0b01]);
        let b = Family::from_sets(2, [0b10]);
        assert!(zdd_product(&a, &b).is_empty());
        assert_eq!(zdd_unate_product(&a, &b), Family::from_sets(2, [0b11]));
    }

    #[test]
    fn paths_and_sizes() {
        let id = crate::identity_order(3);
        let p = Family::from_sets(3, [0b001, 0b100]);
        assert_eq!(zdd_path_of(&p, 0b001, &id), vec![1, 2, 2]);
        assert_eq!(zdd_path_of(&p, 0b100, &id), vec![0, 2, 1]);
        // nodes: x0 (T={∅}, E={{2}}), x2 node; terminals 0 and 1
        assert_eq!(p.dag_size(&id), 4);
        assert_eq!(zdd_internal_node_count(&p, &id), 2);
        assert_eq!(zdd_internal_node_count(&Family::base(3), &id), 0);
        assert_eq!(zdd_internal_node_count(&Family::empty(3), &id), 0);
        assert_eq!(zdd_cover_path_to_string(&[1, 0, 2, 1, 0, 2]), Some("10-".into()));
    }
}
