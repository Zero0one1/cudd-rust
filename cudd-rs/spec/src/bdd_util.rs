//! BDD utilities and analysis: counting, support, evaluation, cube/minterm picking, shortest paths, unateness, generalized cofactors (constrain/restrict/minimize/squeeze ...).
//!
//! Conventions shared by this module (see `AMBIGUITIES.md`, IDs `U-n`):
//! * every function is over the manager's `n` variables (`Tt::n()`); indices are CUDD
//!   variable indices; `order[level] = index` is the variable order;
//! * sizes, node sets and paths are those of CUDD's canonical representation: a reduced
//!   ordered BDD **with complement arcs** and a single constant node (`G-1`); a *path* is a
//!   sequence of decisions from the root that ends at the constant node, and it ends "at
//!   one" when the parity of the complement arcs makes the function value 1;
//! * cube arrays ("positional arrays") use `0` = complemented literal, `1` = positive
//!   literal, `2` = variable absent (`U-6`), indexed by variable index.

use std::collections::{BTreeSet, HashSet};

use crate::tt::{Cube, Tt};

// ---------------------------------------------------------------------------
// Representation helpers (shared by the items below)
// ---------------------------------------------------------------------------

/// The variable at the smallest level on which `g` depends (`None` for constants).
pub fn top_var(g: &Tt, order: &[usize]) -> Option<usize> {
    order.iter().copied().find(|&v| g.depends_on(v))
}

/// Canonical representative of `{g, g'}`: the one that is 0 on minterm 0.
fn canon(g: &Tt) -> Tt {
    if g.get(0) {
        g.not()
    } else {
        g.clone()
    }
}

/// The nodes of the complement-arc BDD of `f` under `order`, each identified by the
/// canonical representative of the subfunction pair `{g, g'}` it denotes; the constant
/// node is identified by the constant 0 function. `bdd_node_set(f).len() == f.dag_size()`.
pub fn bdd_node_set(f: &Tt, order: &[usize]) -> BTreeSet<Tt> {
    fn rec(g: &Tt, order: &[usize], acc: &mut BTreeSet<Tt>) {
        let c = canon(g);
        if !acc.insert(c) {
            return;
        }
        if let Some(v) = top_var(g, order) {
            rec(&g.cofactor(v, true), order, acc);
            rec(&g.cofactor(v, false), order, acc);
        }
    }
    let mut acc = BTreeSet::new();
    rec(f, order, &mut acc);
    acc
}

/// All root-to-terminal paths of the BDD of `f` under `order`, as (cube of the decisions,
/// value of the function at the end of the path).
pub fn bdd_paths(f: &Tt, order: &[usize]) -> Vec<(Cube, bool)> {
    fn rec(g: &Tt, order: &[usize], c: Cube, out: &mut Vec<(Cube, bool)>) {
        match top_var(g, order) {
            None => out.push((c, g.is_one())),
            Some(v) => {
                rec(&g.cofactor(v, true), order, Cube { pos: c.pos | 1 << v, neg: c.neg }, out);
                rec(&g.cofactor(v, false), order, Cube { pos: c.pos, neg: c.neg | 1 << v }, out);
            }
        }
    }
    let mut out = Vec::new();
    rec(f, order, Cube::default(), &mut out);
    out
}

/// `true` iff the literals of `c` are exactly the decisions of a path of the BDD of `f`
/// (under `order`) that ends with value 1.
pub fn is_path_to_one(f: &Tt, order: &[usize], c: &Cube) -> bool {
    bdd_paths(f, order).iter().any(|(p, v)| *v && p == c)
}

/// Converts a positional cube array (`0`, `1`, other = absent) to a cube.
pub fn cube_from_array(a: &[i32]) -> Cube {
    let mut c = Cube::default();
    for (i, &x) in a.iter().enumerate() {
        match x {
            0 => c.neg |= 1 << i,
            1 => c.pos |= 1 << i,
            _ => {}
        }
    }
    c
}

/// Converts a cube to a positional array of length `n` (`0`, `1`, `2`).
pub fn cube_to_array(c: &Cube, n: usize) -> Vec<i32> {
    (0..n)
        .map(|i| {
            if c.pos >> i & 1 == 1 {
                1
            } else if c.neg >> i & 1 == 1 {
                0
            } else {
                2
            }
        })
        .collect()
}

/// `true` iff `c` is an implicant of `f` and no literal can be removed from it while
/// remaining an implicant.
pub fn is_prime_implicant(c: &Cube, f: &Tt) -> bool {
    let n = f.n();
    if !c.to_tt(n).leq(f) {
        return false;
    }
    (0..n).filter(|&i| c.vars() >> i & 1 == 1).all(|i| {
        let d = Cube { pos: c.pos & !(1 << i), neg: c.neg & !(1 << i) };
        !d.to_tt(n).leq(f)
    })
}

/// All cubes over `n` variables (`3^n` of them; use for small `n` only).
pub fn all_cubes(n: usize) -> Vec<Cube> {
    let mut out = vec![Cube::default()];
    for i in 0..n {
        let mut next = Vec::with_capacity(out.len() * 3);
        for c in &out {
            next.push(*c);
            next.push(Cube { pos: c.pos | 1 << i, neg: c.neg });
            next.push(Cube { pos: c.pos, neg: c.neg | 1 << i });
        }
        out = next;
    }
    out
}

/// Number of minterms of `f` counted over the variables in `vars` when `f` depends only
/// on them, i.e. `|f| * 2^|vars| / 2^n`.
fn minterms_over(f: &Tt, nvars: u32) -> f64 {
    f.count() as f64 * 2f64.powi(nvars as i32) / 2f64.powi(f.n() as i32)
}

// ---------------------------------------------------------------------------
// Sizes and counts
// ---------------------------------------------------------------------------

/// `Cudd_DagSize` (on a BDD).
///
/// > "Counts the number of nodes in a DD." / "@return the number of nodes in the graph
/// > rooted at node." (src_c/cudd/cuddUtil.c:426-428)
///
/// The node count of CUDD's canonical complement-arc BDD, constant node included (`G-1`,
/// `U-1`).
pub fn dag_size(f: &Tt, order: &[usize]) -> usize {
    f.dag_size(order)
}

/// `Cudd_SharingSize`.
///
/// > "Counts the number of nodes in an array of DDs." "Shared nodes are counted only
/// > once." (src_c/cudd/cuddUtil.c:530-532)
pub fn sharing_size(fs: &[Tt], order: &[usize]) -> usize {
    let mut all = BTreeSet::new();
    for f in fs {
        all.extend(bdd_node_set(f, order));
    }
    all.len()
}

/// `Cudd_CountMinterm`.
///
/// > "Counts the minterms of an ADD or BDD." "The function is assumed to depend on
/// > `nvars` variables." (src_c/cudd/cuddUtil.c:561-563)
///
/// For `f` over the manager's `n` variables: `|f| * 2^nvars / 2^n` (`U-2`: when `nvars` is
/// smaller than the support size the result is the scaled fraction, possibly non-integer).
pub fn count_minterm(f: &Tt, nvars: u32) -> f64 {
    minterms_over(f, nvars)
}

/// `Cudd_ApaCountMinterm`.
///
/// > "Counts the number of minterms of a DD." "The function is assumed to depend on
/// > nvars variables. The minterm count is represented as an arbitrary precision unsigned
/// > integer" (src_c/cudd/cuddApa.c:746-750)
///
/// Requires `nvars >= f.support().count_ones()` so that the count is an integer (`U-2`).
pub fn apa_count_minterm(f: &Tt, nvars: u32) -> u128 {
    let n = f.n() as u32;
    if nvars >= n {
        (f.count() as u128) << (nvars - n)
    } else {
        (f.count() as u128) >> (n - nvars)
    }
}

/// `Cudd_EpdCountMinterm`.
///
/// > "Counts the minterms of an ADD or BDD with extended range." "The function is assumed
/// > to depend on `nvars` variables." (src_c/cudd/cuddUtil.c:658-660)
pub fn epd_count_minterm(f: &Tt, nvars: u32) -> f64 {
    minterms_over(f, nvars)
}

/// `Cudd_CountPath` (on a BDD).
///
/// > "Counts the paths of a DD." "Paths to all terminal nodes are counted."
/// > (src_c/cudd/cuddUtil.c:624-626)
///
/// Number of root-to-constant paths of the BDD under `order` (`U-3`).
pub fn count_path(f: &Tt, order: &[usize]) -> f64 {
    bdd_paths(f, order).len() as f64
}

/// `Cudd_CountPathsToNonZero` (on a BDD).
///
/// > "Counts the paths to a non-zero terminal of a DD." (src_c/cudd/cuddUtil.c:788)
///
/// For a BDD, the paths along which the function value is 1 (`U-3`).
pub fn count_paths_to_non_zero(f: &Tt, order: &[usize]) -> f64 {
    bdd_paths(f, order).iter().filter(|(_, v)| *v).count() as f64
}

/// `Cudd_CountLeaves` (on a BDD).
///
/// > "Counts the number of leaves in a DD." (src_c/cudd/cuddUtil.c:1271)
///
/// A CUDD BDD has a single constant node, so the answer is always 1 (`G-1`, `U-4`).
pub fn count_leaves(_f: &Tt) -> usize {
    1
}

/// `Cudd_Density`.
///
/// > "The density is the ratio of the number of minterms to the number of nodes. If 0 is
/// > passed as number of variables, the number of variables existing in the manager is
/// > used." (src_c/cudd/cuddUtil.c:2847-2849)
pub fn density(f: &Tt, nvars: u32, order: &[usize]) -> f64 {
    let nv = if nvars == 0 { f.n() as u32 } else { nvars };
    count_minterm(f, nv) / dag_size(f, order) as f64
}

/// `Cudd_CofMinterm` (on a BDD).
///
/// > "Computes the fraction of minterms in the on-set of all the positive cofactors of a
/// > BDD or ADD." "The array has as many positions as there are BDD variables in the
/// > manager plus one. The last position of the array contains the fraction of the
/// > minterms in the ON-set of the function represented by the BDD or ADD. The other
/// > positions of the array hold the variable signatures." (src_c/cudd/cuddSign.c:85-92)
///
/// Position `i` (a variable index, `U-5`) holds `|f|_{x_i=1}| / 2^n`, position `n` holds
/// `|f| / 2^n`.
pub fn cof_minterm(f: &Tt) -> Vec<f64> {
    let n = f.n();
    let total = (1u64 << n) as f64;
    let mut v: Vec<f64> = (0..n).map(|i| f.cofactor(i, true).count() as f64 / total).collect();
    v.push(f.count() as f64 / total);
    v
}

// ---------------------------------------------------------------------------
// Support
// ---------------------------------------------------------------------------

/// `Cudd_Support`.
///
/// > "Finds the variables on which a DD depends." "@return a BDD consisting of the
/// > product of the variables" (src_c/cudd/cuddUtil.c:865-867)
///
/// The positive cube of the support.
pub fn support(f: &Tt) -> Tt {
    Cube::positive(f.support()).to_tt(f.n())
}

/// `Cudd_SupportIndex`.
///
/// > "The size of the array equals the number of variables in the manager. Each entry of
/// > the array is 1 if the corresponding variable is in the support of the DD and 0
/// > otherwise." (src_c/cudd/cuddUtil.c:917-919)
pub fn support_index(f: &Tt) -> Vec<i32> {
    let s = f.support();
    (0..f.n()).map(|i| (s >> i & 1) as i32).collect()
}

/// `Cudd_SupportIndices`.
///
/// > "Finds the variables on which a DD depends." "@return the number of variables"
/// > "The indices of the support variables are returned as side effects. If the function
/// > is constant, no array is allocated." (src_c/cudd/cuddUtil.c:821-827)
///
/// The indices in increasing order (`U-7`).
pub fn support_indices(f: &Tt) -> Vec<usize> {
    let s = f.support();
    (0..f.n()).filter(|i| s >> i & 1 == 1).collect()
}

/// `Cudd_SupportSize`.
///
/// > "Counts the variables on which a DD depends." (src_c/cudd/cuddUtil.c:956)
pub fn support_size(f: &Tt) -> usize {
    f.support().count_ones() as usize
}

fn vec_support_mask(fs: &[Tt]) -> u32 {
    fs.iter().fold(0, |a, f| a | f.support())
}

/// `Cudd_VectorSupport`.
///
/// > "Finds the variables on which a set of DDs depends." "@return a BDD consisting of the
/// > product of the variables" (src_c/cudd/cuddUtil.c:1035-1039)
pub fn vector_support(fs: &[Tt], n: usize) -> Tt {
    Cube::positive(vec_support_mask(fs)).to_tt(n)
}

/// `Cudd_VectorSupportIndex`.
///
/// > "Finds the variables on which a set of DDs depends." "@return an index array of the
/// > variables" (src_c/cudd/cuddUtil.c:1086-1090); entries as in [`support_index`] (`U-7`).
pub fn vector_support_index(fs: &[Tt], n: usize) -> Vec<i32> {
    let s = vec_support_mask(fs);
    (0..n).map(|i| (s >> i & 1) as i32).collect()
}

/// `Cudd_VectorSupportIndices`.
///
/// > "Finds the variables on which a set of DDs depends." "@return the number of
/// > variables" (src_c/cudd/cuddUtil.c:982-986); indices increasing (`U-7`).
pub fn vector_support_indices(fs: &[Tt], n: usize) -> Vec<usize> {
    let s = vec_support_mask(fs);
    (0..n).filter(|i| s >> i & 1 == 1).collect()
}

/// `Cudd_VectorSupportSize`.
///
/// > "Counts the variables on which a set of DDs depends." (src_c/cudd/cuddUtil.c:1133)
pub fn vector_support_size(fs: &[Tt]) -> usize {
    vec_support_mask(fs).count_ones() as usize
}

/// `Cudd_ClassifySupport`: returns the cubes `(common, onlyF, onlyG)`.
///
/// > "Classifies the variables in the support of two DDs f and g, depending on whether
/// > they appear in both DDs, only in f, or only in g." "The cubes of the three classes of
/// > variables are returned as side effects." (src_c/cudd/cuddUtil.c:1170-1177)
pub fn classify_support(f: &Tt, g: &Tt) -> (Tt, Tt, Tt) {
    let n = f.n();
    let (sf, sg) = (f.support(), g.support());
    (
        Cube::positive(sf & sg).to_tt(n),
        Cube::positive(sf & !sg).to_tt(n),
        Cube::positive(sg & !sf).to_tt(n),
    )
}

// ---------------------------------------------------------------------------
// Cubes
// ---------------------------------------------------------------------------

/// `Cudd_bddComputeCube`.
///
/// > "Computes the cube of an array of BDD variables." "If non-null, the phase argument
/// > indicates which literal of each variable should appear in the cube. If phase\[i\] is
/// > nonzero, then the positive literal is used. If phase is NULL, the cube is positive
/// > unate." (src_c/cudd/cuddUtil.c:2257-2262)
pub fn bdd_compute_cube(n: usize, vars: &[usize], phase: Option<&[i32]>) -> Tt {
    let mut t = Tt::one(n);
    for (k, &v) in vars.iter().enumerate() {
        let p = phase.map_or(true, |ph| ph[k] != 0);
        t = t.and(&Tt::literal(n, v, p));
    }
    t
}

/// `Cudd_CubeArrayToBdd`.
///
/// > "The array must have one integer entry for each BDD variable. If the i-th entry is
/// > 1, the variable of index i appears in true form in the cube; If the i-th entry is 0,
/// > the variable of index i appears complemented in the cube; otherwise the variable does
/// > not appear in the cube." (src_c/cudd/cuddUtil.c:2360-2364)
pub fn cube_array_to_bdd(array: &[i32]) -> Tt {
    cube_from_array(array).to_tt(array.len())
}

/// `Cudd_BddToCubeArray`: `None` when `f` is not a cube (C returns 0).
///
/// > "The positional array has 1 in i-th position if the variable of index i appears in
/// > true form in the cube; it has 0 in i-th position if the variable of index i appears in
/// > complemented form in the cube; finally, it has 2 in i-th position if the variable of
/// > index i does not appear in the cube." "@return 1 if successful (the BDD is indeed a
/// > cube); 0 otherwise." (src_c/cudd/cuddUtil.c:2407-2414)
///
/// The constant 1 is the empty cube; the constant 0 is not a cube (`U-8`).
pub fn bdd_to_cube_array(f: &Tt) -> Option<Vec<i32>> {
    Cube::from_tt(f).map(|c| cube_to_array(&c, f.n()))
}

/// `Cudd_IndicesToCube`.
///
/// > "Builds a cube of BDD variables from an array of indices." (src_c/cudd/cuddUtil.c:2611)
///
/// The positive cube of the listed variables (`U-9`).
pub fn indices_to_cube(n: usize, indices: &[usize]) -> Tt {
    bdd_compute_cube(n, indices, None)
}

/// `Cudd_Eval` (on a BDD): `inputs[i] == 1` means variable `i` is 1, any other value 0
/// (`U-10`).
///
/// > "Returns the value of a DD for a given variable assignment." "The variable assignment
/// > is passed in an array of int's, that should specify a zero or a one for each variable
/// > in the support of the function." (src_c/cudd/cuddSat.c:105-109)
pub fn eval(f: &Tt, inputs: &[i32]) -> bool {
    let m = inputs.iter().enumerate().take(f.n()).fold(0u32, |m, (i, &x)| if x == 1 { m | 1 << i } else { m });
    f.get(m)
}

// ---------------------------------------------------------------------------
// Picking cubes and minterms
// ---------------------------------------------------------------------------

/// `Cudd_bddPickOneCube` relation. `result` is the character array (`None` when C returns
/// 0).
///
/// > "Picks one on-set cube randomly from the given DD." "The cube is written into an
/// > array of characters. The array must have at least as many entries as there are
/// > variables." "@return 1 if successful; 0 otherwise." (src_c/cudd/cuddUtil.c:1295-1300)
///
/// Properties: `f == 0` ⇒ failure (`U-11`); otherwise success with an array of `n` entries
/// in `{0,1,2}` (`U-6`) whose cube is non-empty and contained in `f`.
pub fn bdd_pick_one_cube_ok(f: &Tt, result: Option<&[i32]>) -> bool {
    match result {
        None => f.is_zero(),
        Some(a) => {
            !f.is_zero()
                && a.len() == f.n()
                && a.iter().all(|&x| (0..=2).contains(&x))
                && cube_from_array(a).to_tt(f.n()).leq(f)
        }
    }
}

/// `Cudd_bddPickOneMinterm` relation (`vars` is the bitmask of the variables in the
/// `vars` array).
///
/// > "Picks one on-set minterm randomly from the given DD." "The minterm is in terms of
/// > vars. The array vars should contain at least all variables in the support of f; if
/// > this condition is not met the minterm built by this procedure may not be contained in
/// > f." "@return a pointer to the BDD for the minterm if successful; NULL otherwise. There
/// > are three reasons why the procedure may fail: It may run out of memory; the function f
/// > may be the constant 0; the minterm may not be contained in f."
/// > (src_c/cudd/cuddUtil.c:1358-1370)
///
/// Properties: `f == 0` ⇒ `None`; when `supp(f) ⊆ vars`, a result exists, is a cube whose
/// variables are exactly `vars`, and is contained in `f`. When `supp(f) ⊄ vars` the doc
/// contradicts itself (`U-12`): any cube over exactly `vars` or `None` is accepted.
pub fn bdd_pick_one_minterm_ok(f: &Tt, vars: u32, result: Option<&Tt>) -> bool {
    if f.is_zero() {
        return result.is_none();
    }
    let covers = f.support() & !vars == 0;
    match result {
        None => !covers,
        Some(r) => match Cube::from_tt(r) {
            Some(c) => c.vars() == vars && (!covers || r.leq(f)),
            None => false,
        },
    }
}

/// `Cudd_bddPickArbitraryMinterms` relation, for `supp(f) ⊆ vars` (`vars` bitmask of the
/// `vars` array).
///
/// > "Picks k on-set minterms evenly distributed from given DD." "The minterms are in terms
/// > of vars." "@return an array of BDDs for the minterms if successful; NULL otherwise.
/// > There are three reasons why the procedure may fail: It may run out of memory; the
/// > function f may be the constant 0; the minterms may not be contained in f."
/// > (src_c/cudd/cuddUtil.c:1458-1471)
///
/// Properties: `None` iff `f == 0` or `k` exceeds the number of minterms of `f` over
/// `vars` (`U-13`); otherwise `k` pairwise distinct minterms over exactly `vars`, each
/// contained in `f` ("evenly distributed" is not formalised, `U-13`).
pub fn bdd_pick_arbitrary_minterms_ok(f: &Tt, vars: u32, k: usize, result: Option<&[Tt]>) -> bool {
    let avail = minterms_over(f, vars.count_ones());
    let must_fail = f.is_zero() || k as f64 > avail;
    match result {
        None => must_fail,
        Some(rs) => {
            !must_fail
                && rs.len() == k
                && rs.iter().all(|r| Cube::from_tt(r).is_some_and(|c| c.vars() == vars) && r.leq(f))
                && rs.iter().collect::<HashSet<_>>().len() == k
        }
    }
}

/// `Cudd_SubsetWithMaskVars` (`vars`, `mask_vars` are the index lists of the two arrays).
///
/// > "Extracts a subset from a BDD in the following procedure.
/// > 1. Compute the weight for each mask variable by counting the number of minterms for
/// >    both positive and negative cofactors of the BDD with respect to each mask variable.
/// >    (weight = # positive - # negative)
/// > 2. Find a representative cube of the BDD by using the weight. From the top variable of
/// >    the BDD, for each variable, if the weight is greater than 0.0, choose THEN branch,
/// >    othereise ELSE branch, until meeting the constant 1.
/// > 3. Quantify out the variables not in maskVars from the representative cube and if a
/// >    variable in maskVars is don't care, replace the variable with a constant(1 or 0)
/// >    depending on the weight.
/// > 4. Make a subset of the BDD by multiplying with the modified cube."
/// > (src_c/cudd/cuddUtil.c:1668-1679)
///
/// Relation (`U-14`). The doc fixes the weights and the rule for mask variables with
/// non-zero weight; it leaves open (a) the branch taken at variables that are not mask
/// variables (they have no weight), (b) what happens when the preferred branch is the
/// constant 0 (the walk must reach the constant 1, so the other branch is taken), (c) the
/// value given in step 3 to a don't-care mask variable of weight exactly 0, and (d) the role
/// of the `vars` array (precondition here: `mask_vars ⊆ vars`). Step 2 is read literally:
/// weight `> 0` prefers THEN, weight `<= 0` prefers ELSE. Properties: `f == 0` ⇒ `None`;
/// otherwise `result = f & cube` where `cube` is obtained from some path to 1 of the BDD of
/// `f` (under `order`) consistent with these rules, restricted to the mask variables, with
/// don't-care mask variables set to 1 if weight `> 0`, 0 if `< 0`, either if `= 0`.
pub fn subset_with_mask_vars_ok(f: &Tt, order: &[usize], mask_vars: &[usize], result: Option<&Tt>) -> bool {
    let n = f.n();
    if f.is_zero() {
        return result.is_none();
    }
    let Some(r) = result else { return false };
    let mut weight: Vec<Option<f64>> = vec![None; n];
    for &m in mask_vars {
        weight[m] = Some(f.cofactor(m, true).count() as f64 - f.cofactor(m, false).count() as f64);
    }
    for (path, val) in bdd_paths(f, order) {
        if !val {
            continue;
        }
        // is the path consistent with step 2?
        let mut g = f.clone();
        let mut ok = true;
        while let Some(v) = top_var(&g, order) {
            let then = path.pos >> v & 1 == 1;
            let (t, e) = (g.cofactor(v, true), g.cofactor(v, false));
            if let Some(w) = weight[v] {
                let prefer_then = w > 0.0;
                let forced = if prefer_then { t.is_zero() } else { e.is_zero() };
                if then != prefer_then && !forced {
                    ok = false;
                    break;
                }
            }
            g = if then { t } else { e };
        }
        if !ok {
            continue;
        }
        // step 3: the free don't-care mask variables (weight 0)
        let mut fixed = Cube::default();
        let mut free = Vec::new();
        for &m in mask_vars {
            if path.vars() >> m & 1 == 1 {
                fixed.pos |= path.pos & (1 << m);
                fixed.neg |= path.neg & (1 << m);
            } else {
                match weight[m] {
                    Some(w) if w > 0.0 => fixed.pos |= 1 << m,
                    Some(w) if w < 0.0 => fixed.neg |= 1 << m,
                    _ => free.push(m),
                }
            }
        }
        for s in 0u32..(1 << free.len()) {
            let mut c = fixed;
            for (k, &m) in free.iter().enumerate() {
                if s >> k & 1 == 1 {
                    c.pos |= 1 << m;
                } else {
                    c.neg |= 1 << m;
                }
            }
            if f.and(&c.to_tt(n)) == *r {
                return true;
            }
        }
    }
    false
}

/// `Cudd_SplitSet` relation (`xvars` bitmask of the `xVars` array, `m` minterm target).
///
/// > "Returns m minterms from a BDD whose support has n variables at most. The procedure
/// > tries to create as few extra nodes as possible. The function represented by S depends
/// > on at most n of the variables in xVars." "@return a BDD with m minterms of the on-set
/// > of S if successful; NULL otherwise." (src_c/cudd/cuddSplit.c:93-99)
///
/// Properties (`supp(S) ⊆ xvars`): when `m` is a non-negative integer not larger than the
/// number of minterms of `S` over `xvars`, the result exists, is contained in `S` and has
/// exactly `m` minterms over `xvars`; when `S = 0` and `m > 0` the result is `None`; when
/// `m` exceeds the minterms of `S` the doc is silent (`U-15`), `None` is required.
pub fn split_set_ok(s: &Tt, xvars: u32, m: f64, result: Option<&Tt>) -> bool {
    let avail = minterms_over(s, xvars.count_ones());
    let feasible = m == 0.0 || (!s.is_zero() && m <= avail);
    match result {
        None => !feasible,
        Some(r) => feasible && r.leq(s) && minterms_over(r, xvars.count_ones()) == m,
    }
}

/// `Cudd_ForeachCube` / `Cudd_FirstCube` / `Cudd_NextCube` relation on a BDD: the list of
/// `(cube array, value)` pairs produced by the iteration.
///
/// > "Defines an iterator on the onset of a decision diagram and finds its first cube. A
/// > cube is represented as an array of literals, which are integers in {0, 1, 2}; 0
/// > represents a complemented literal, 1 represents an uncomplemented literal, and 2
/// > stands for don't care. The enumeration produces a disjoint cover of the function
/// > associated with the diagram. The size of the array equals the number of variables in
/// > the manager at the time Cudd_FirstCube is called. For each cube, a value is also
/// > returned. This value is always 1 for a BDD [...] For BDDs, the offset is the set of
/// > cubes whose value is the logical zero. [...] The cubes of the offset are not
/// > enumerated." (src_c/cudd/cuddUtil.c:1857-1869)
pub fn foreach_cube_ok(f: &Tt, cubes: &[(Vec<i32>, f64)]) -> bool {
    let n = f.n();
    let mut covered = Tt::zero(n);
    for (a, v) in cubes {
        if a.len() != n || *v != 1.0 || !a.iter().all(|&x| (0..=2).contains(&x)) {
            return false;
        }
        let c = cube_from_array(a).to_tt(n);
        if c.intersects(&covered) {
            return false;
        }
        covered = covered.or(&c);
    }
    covered == *f
}

/// `Cudd_ForeachPrime` / `Cudd_FirstPrime` / `Cudd_NextPrime` relation: `cubes` is the
/// enumerated list for the interval `[l, u]` (requires `l <= u`).
///
/// > "Defines an iterator on a pair of BDDs describing a (possibly incompletely specified)
/// > Boolean functions and finds the first cube of a cover of the function. The two
/// > argument BDDs are the lower and upper bounds of an interval." "A cube is represented
/// > as an array of literals, which are integers in {0, 1, 2}" "The enumeration produces a
/// > prime and irredundant cover of the function associated with the two BDDs."
/// > (src_c/cudd/cuddUtil.c:2079-2091)
/// >
/// > "Iterates over the primes of a Boolean function producing a prime, but not
/// > necessarily irredundant, cover." (src_c/cudd/cudd.h:403-404)
///
/// The two documents disagree on irredundancy (`U-16`); this relation requires a prime
/// cover (`l <= ∪ cubes <= u`, every cube a prime implicant of `u`, arrays well formed).
/// Irredundancy is the separate predicate [`is_irredundant_cover`].
pub fn foreach_prime_ok(l: &Tt, u: &Tt, cubes: &[Vec<i32>]) -> bool {
    let n = l.n();
    let mut cover = Tt::zero(n);
    for a in cubes {
        if a.len() != n || !a.iter().all(|&x| (0..=2).contains(&x)) {
            return false;
        }
        let c = cube_from_array(a);
        if !is_prime_implicant(&c, u) {
            return false;
        }
        cover = cover.or(&c.to_tt(n));
    }
    l.leq(&cover) && cover.leq(u)
}

/// Irredundancy of a cover of `l`: no cube can be dropped while still covering `l`.
pub fn is_irredundant_cover(l: &Tt, cubes: &[Vec<i32>]) -> bool {
    let n = l.n();
    let tts: Vec<Tt> = cubes.iter().map(|a| cube_from_array(a).to_tt(n)).collect();
    (0..tts.len()).all(|k| {
        let rest = tts.iter().enumerate().filter(|(j, _)| *j != k).fold(Tt::zero(n), |acc, (_, t)| acc.or(t));
        !l.leq(&rest)
    })
}

/// A node reported by a node iterator: an opaque identifier plus its contents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeDesc {
    /// A constant node with its Boolean value.
    Const {
        /// Opaque node identifier.
        id: u64,
        /// Value of the constant.
        value: bool,
    },
    /// An internal node.
    Inner {
        /// Opaque node identifier.
        id: u64,
        /// Variable index labelling the node.
        var: usize,
        /// Then child: (identifier, complemented arc).
        then_: (u64, bool),
        /// Else child: (identifier, complemented arc).
        else_: (u64, bool),
    },
}

/// `Cudd_ForeachNode` / `Cudd_FirstNode` / `Cudd_NextNode` relation: `root` is the
/// (identifier, complemented) of `f`'s handle and `nodes` the enumeration.
///
/// > "Defines an iterator on the nodes of a decision diagram and finds its first node. The
/// > nodes are enumerated in a reverse topological order, so that a node is always preceded
/// > in the enumeration by its descendants." (src_c/cudd/cuddUtil.c:2461-2464)
/// >
/// > "The nodes are returned in a seemingly random order." (src_c/cudd/cudd.h:441)
///
/// Properties: identifiers are distinct; every child appears before its parent; the
/// root's node appears; the nodes reconstruct `f`; and there are exactly
/// [`dag_size`]`(f)` of them (every node of the DD is enumerated once, `U-17`).
pub fn foreach_node_ok(f: &Tt, order: &[usize], root: (u64, bool), nodes: &[NodeDesc]) -> bool {
    use std::collections::HashMap;
    let n = f.n();
    let mut val: HashMap<u64, Tt> = HashMap::new();
    for d in nodes {
        let (id, t) = match d {
            NodeDesc::Const { id, value } => (*id, Tt::constant(n, *value)),
            NodeDesc::Inner { id, var, then_, else_ } => {
                if *var >= n {
                    return false;
                }
                let (Some(t), Some(e)) = (val.get(&then_.0), val.get(&else_.0)) else {
                    return false;
                };
                let t = if then_.1 { t.not() } else { t.clone() };
                let e = if else_.1 { e.not() } else { e.clone() };
                (*id, Tt::var(n, *var).ite(&t, &e))
            }
        };
        if val.insert(id, t).is_some() {
            return false;
        }
    }
    let Some(r) = val.get(&root.0) else { return false };
    let r = if root.1 { r.not() } else { r.clone() };
    r == *f && nodes.len() == dag_size(f, order)
}

// ---------------------------------------------------------------------------
// Paths
// ---------------------------------------------------------------------------

fn path_weight(c: &Cube, weight: Option<&[i32]>) -> i64 {
    (0..32).filter(|i| c.pos >> i & 1 == 1).map(|i| weight.map_or(1, |w| w[i] as i64)).sum()
}

/// `Cudd_ShortestLength`: `None` stands for "a large number" (f identically 0, `U-18`).
///
/// > "Find the length of the shortest path(s) in a DD." "weight\[i\] is the weight of the
/// > THEN edge coming from the node whose index is i. All ELSE edges have 0 weight."
/// > "@return the length of the shortest path(s) if such a path is found; a large number
/// > if the function is identically 0" (src_c/cudd/cuddSat.c:315-322)
///
/// Paths are paths to 1 of the BDD under `order`; `weight == None` means unit THEN weights
/// (as documented for `Cudd_ShortestPath`, `U-18`).
pub fn shortest_length(f: &Tt, order: &[usize], weight: Option<&[i32]>) -> Option<i64> {
    bdd_paths(f, order).iter().filter(|(_, v)| *v).map(|(c, _)| path_weight(c, weight)).min()
}

/// `Cudd_ShortestPath` relation: `result` the returned BDD, `support` the support array
/// filled in, `length` the reported length.
///
/// > "Finds a shortest path in a DD." "weight\[i\] is the weight of the THEN arc coming
/// > from the node whose index is i. If weight is NULL, then unit weights are assumed for
/// > all THEN arcs. All ELSE arcs have 0 weight." "@return the shortest path as the BDD of
/// > a cube." "support contains on return the true support of f. [...] length contains the
/// > length of the path." (src_c/cudd/cuddSat.c:145-158)
///
/// Properties: for `f != 0`, `result` is the cube of a path to 1 of the BDD of `f` whose
/// weight is [`shortest_length`] and `length` equals it; for `f == 0` the result is the
/// zero BDD and `length` is "a large number" (`> Σ|w|`, `U-18`); `support` is the support
/// of `f` as a 0/1 array (`U-19`).
pub fn shortest_path_ok(
    f: &Tt,
    order: &[usize],
    weight: Option<&[i32]>,
    result: &Tt,
    support: &[i32],
    length: i64,
) -> bool {
    if support != support_index(f).as_slice() {
        return false;
    }
    match shortest_length(f, order, weight) {
        None => result.is_zero() && length > large_bound(f.n(), weight),
        Some(best) => match Cube::from_tt(result) {
            Some(c) => is_path_to_one(f, order, &c) && path_weight(&c, weight) == best && length == best,
            None => false,
        },
    }
}

fn large_bound(n: usize, weight: Option<&[i32]>) -> i64 {
    (0..n).map(|i| weight.map_or(1, |w| (w[i] as i64).abs())).sum()
}

/// `Cudd_LargestCube` relation (`length` the reported number of literals, `None` if the
/// caller passed NULL).
///
/// > "Finds a largest cube in a DD." "The problem is translated into the one of finding a
/// > shortest path in f, when both THEN and ELSE arcs are assumed to have unit length. This
/// > yields a largest cube in the disjoint cover corresponding to the DD. Therefore, it is
/// > not necessarily the largest implicant of f." "@return the largest cube as a BDD."
/// > "The number of literals of the cube is returned in the location pointed by length if
/// > it is non-null." (src_c/cudd/cuddSat.c:235-246)
///
/// Properties: for `f != 0` the result is the cube of a path to 1 with the fewest
/// literals among such paths, and `length` is its literal count; for `f == 0` the zero BDD
/// (`length` "large", `U-18`).
pub fn largest_cube_ok(f: &Tt, order: &[usize], result: &Tt, length: Option<i64>) -> bool {
    let best = bdd_paths(f, order).iter().filter(|(_, v)| *v).map(|(c, _)| c.len()).min();
    match best {
        None => result.is_zero() && length.map_or(true, |l| l > f.n() as i64),
        Some(b) => match Cube::from_tt(result) {
            Some(c) => is_path_to_one(f, order, &c) && c.len() == b && length.map_or(true, |l| l == b as i64),
            None => false,
        },
    }
}

// ---------------------------------------------------------------------------
// Unateness, comparisons, primes
// ---------------------------------------------------------------------------

/// `Cudd_Decreasing`: `true` stands for the constant one, `false` for logical zero.
///
/// > "Determines whether the function represented by BDD f is negative unate (monotonic
/// > decreasing) in variable i." "@return the constant one is f is unate and the (logical)
/// > constant zero if it is not." (src_c/cudd/cuddSat.c:379-384)
pub fn decreasing(f: &Tt, i: usize) -> bool {
    f.cofactor(i, true).leq(&f.cofactor(i, false))
}

/// `Cudd_Increasing`.
///
/// > "Determines whether the function represented by BDD f is positive unate (monotonic
/// > increasing) in variable i." (src_c/cudd/cuddSat.c:461-462); return convention as
/// > [`decreasing`].
pub fn increasing(f: &Tt, i: usize) -> bool {
    f.cofactor(i, false).leq(&f.cofactor(i, true))
}

/// `Cudd_EquivDC` (on BDDs).
///
/// > "Tells whether F and G are identical wherever D is 0." (src_c/cudd/cuddSat.c:483)
pub fn equiv_dc(f: &Tt, g: &Tt, d: &Tt) -> bool {
    f.xor(g).leq(d)
}

/// `Cudd_bddLeqUnless`.
///
/// > "Tells whether f is less than of equal to G unless D is 1." (src_c/cudd/cuddSat.c:583)
pub fn bdd_leq_unless(f: &Tt, g: &Tt, d: &Tt) -> bool {
    f.and_not(d).leq(g)
}

/// `Cudd_bddMakePrime` relation.
///
/// > "Expands cube to a prime implicant of f." "@return the prime if successful; NULL
/// > otherwise. In particular, NULL is returned if cube is not a real cube or is not an
/// > implicant of f." (src_c/cudd/cuddSat.c:821-825)
///
/// Properties: `None` iff `cube` is not a cube or not contained in `f`; otherwise a prime
/// implicant of `f` containing `cube` (`U-20`: the constant 0 is not a cube).
pub fn bdd_make_prime_ok(cube: &Tt, f: &Tt, result: Option<&Tt>) -> bool {
    let valid = Cube::from_tt(cube).is_some() && cube.leq(f);
    match result {
        None => !valid,
        Some(r) => valid && cube.leq(r) && Cube::from_tt(r).is_some_and(|c| is_prime_implicant(&c, f)),
    }
}

/// `Cudd_bddMaximallyExpand`: `None` is NULL.
///
/// > "Expands lb to prime implicants of (f and ub)." "Expands lb to all prime implicants of
/// > (f and ub) that contain lb. Assumes that lb is contained in ub." "@return the
/// > disjunction of the primes if lb is contained in f; returns the zero BDD if lb is not
/// > contained in f; returns NULL in case of failure." (src_c/cudd/cuddSat.c:855-861)
///
/// For cubes `lb <= ub`: the union of all cubes `c` with `lb <= c <= f & ub` (the union of
/// the primes containing `lb`), or 0 if `lb` is not contained in `f`. If `lb` is not
/// contained in `ub` the result is `None` (`U-21`, from the C code).
pub fn bdd_maximally_expand(lb: &Tt, ub: &Tt, f: &Tt) -> Option<Tt> {
    let n = f.n();
    if !lb.leq(ub) {
        return None;
    }
    let h = f.and(ub);
    if !lb.leq(f) {
        return Some(Tt::zero(n));
    }
    let lc = Cube::from_tt(lb)?;
    let lits: Vec<usize> = (0..n).filter(|&i| lc.vars() >> i & 1 == 1).collect();
    let mut acc = Tt::zero(n);
    for s in 0u32..(1 << lits.len()) {
        let keep: u32 = lits.iter().enumerate().filter(|(k, _)| s >> k & 1 == 1).fold(0, |m, (_, &v)| m | 1 << v);
        let c = Cube { pos: lc.pos & keep, neg: lc.neg & keep }.to_tt(n);
        if c.leq(&h) {
            acc = acc.or(&c);
        }
    }
    Some(acc)
}

/// `Cudd_bddLargestPrimeUnate` relation; `phase` is the phase cube.
///
/// > "Find a largest prime implicant of a unate function." "The behavior is undefined if f
/// > is not unate. The third argument is used to determine whether f is unate positive
/// > (increasing) or negative (decreasing) in each of the variables in its support."
/// > (src_c/cudd/cuddSat.c:895-900)
///
/// Precondition (`U-22`): `f` is unate and `phase` is a cube that, for every variable of
/// `supp(f)`, has the positive literal iff `f` is increasing in it (and is not decreasing).
/// Property: the result is a prime implicant of `f` with the fewest literals among all
/// prime implicants (for `f == 0`: the zero BDD, `U-22`).
pub fn bdd_largest_prime_unate_ok(f: &Tt, result: Option<&Tt>) -> bool {
    let Some(r) = result else { return false };
    if f.is_zero() {
        return r.is_zero();
    }
    let best = all_cubes(f.n()).into_iter().filter(|c| c.to_tt(f.n()).leq(f)).map(|c| c.len()).min();
    match Cube::from_tt(r) {
        Some(c) => is_prime_implicant(&c, f) && Some(c.len()) == best,
        None => false,
    }
}

// ---------------------------------------------------------------------------
// Generalized cofactors and minimization
// ---------------------------------------------------------------------------

/// `Cudd_bddConstrain`.
///
/// > "Computes f constrain c (f @ c). Uses a canonical form: (f' @ c) = (f @ c)'. [...]
/// > List of special cases: f @ 0 = 0; f @ 1 = f; 0 @ c = 0; 1 @ c = 1; f @ f = 1;
/// > f @ f'= 0" (src_c/cudd/cuddGenCof.c:112-121)
///
/// The generalized cofactor of Coudert and Madre (`U-23`): for `c != 0`,
/// `(f @ c)(x) = f(π(x))` where `π(x)` is the minterm of `c` closest to `x` in the
/// distance `Σ_i |x_i - y_i| 2^(n-1-level(i))` (variables near the top weigh most);
/// `f @ 0 = 0`.
pub fn bdd_constrain(f: &Tt, c: &Tt, order: &[usize]) -> Tt {
    let n = f.n();
    if c.is_zero() {
        return Tt::zero(n);
    }
    let cm: Vec<u32> = c.minterms().collect();
    let dist = |x: u32, y: u32| -> u64 {
        order.iter().enumerate().filter(|(_, &v)| (x ^ y) >> v & 1 == 1).map(|(l, _)| 1u64 << (n - 1 - l)).sum()
    };
    Tt::from_fn(n, |x| {
        let y = *cm.iter().min_by_key(|&&y| dist(x, y)).expect("non-empty");
        f.get(y)
    })
}

/// `Cudd_bddRestrict` relation.
///
/// > "BDD restrict according to Coudert and Madre's algorithm (ICCAD90)." "If application
/// > of restrict results in a BDD larger than the input BDD, the input BDD is returned."
/// > (src_c/cudd/cuddGenCof.c:154-158)
///
/// Properties (`U-24`): the result agrees with `f` wherever `c` is 1, and is not larger
/// than `f`.
pub fn bdd_restrict_ok(f: &Tt, c: &Tt, order: &[usize], result: &Tt) -> bool {
    result.and(c) == f.and(c) && dag_size(result, order) <= dag_size(f, order)
}

/// `Cudd_bddNPAnd` relation.
///
/// > "The non-polluting AND of f and g is a hybrid of AND and Restrict. From Restrict,
/// > this operation takes the idea of existentially quantifying the top variable of the
/// > second operand if it does not appear in the first. Therefore, the variables that
/// > appear in the result also appear in f. For the rest, the function behaves like AND."
/// > (src_c/cudd/cuddGenCof.c:241-246)
///
/// Properties (`U-25`): `supp(result) ⊆ supp(f)` and `f & g <= result <= f` (quantifying
/// variables out of `g` can only enlarge it).
pub fn bdd_np_and_ok(f: &Tt, g: &Tt, result: &Tt) -> bool {
    result.support() & !f.support() == 0 && f.and(g).leq(result) && result.leq(f)
}

/// McMillan's conjunctive decomposition along `order` (see [`bdd_constrain_decomp_ok`]):
/// with `A_0 = f` and `A_{k+1} = ∃x_{order[k]}. A_k`, component `order[k]` is
/// `A_k @ A_{k+1}` when `A_k` depends on `order[k]`, and 1 otherwise.
pub fn bdd_constrain_decomp(f: &Tt, order: &[usize]) -> Vec<Tt> {
    let n = f.n();
    let mut comps = vec![Tt::one(n); n];
    let mut a = f.clone();
    for &v in order {
        if a.depends_on(v) {
            let next = a.exists(1 << v);
            comps[v] = bdd_constrain(&a, &next, order);
            a = next;
        }
    }
    comps
}

/// `Cudd_bddConstrainDecomp` relation.
///
/// > "BDD conjunctive decomposition as in McMillan's CAV96 paper." "The decomposition is
/// > canonical only for a given variable order." "@return an array with one entry for each
/// > BDD variable in the manager" (src_c/cudd/cuddGenCof.c:317-326)
///
/// Properties (`U-26`): one component per variable index, their conjunction is `f`, and
/// for `f != 0` the components are McMillan's ([`bdd_constrain_decomp`]).
pub fn bdd_constrain_decomp_ok(f: &Tt, order: &[usize], comps: &[Tt]) -> bool {
    let n = f.n();
    if comps.len() != n {
        return false;
    }
    let prod = comps.iter().fold(Tt::one(n), |a, c| a.and(c));
    prod == *f && (f.is_zero() || comps == bdd_constrain_decomp(f, order).as_slice())
}

/// `Cudd_bddCharToVect` relation (`comps` indexed by variable index; `None` = NULL).
///
/// > "Computes a vector of BDDs whose image equals a non-zero function. The result
/// > depends on the variable order. The i-th component of the vector depends only on the
/// > first i variables in the order. Each BDD in the vector is not larger than the BDD of
/// > the given characteristic function." "@return a pointer to an array containing the
/// > result if successful; NULL otherwise. The size of the array equals the number of
/// > variables in the manager." (src_c/cudd/cuddGenCof.c:461-470)
///
/// Properties (`U-27`): `f == 0` ⇒ `None`; otherwise `n` components; the image
/// `{ (F_0(x), .., F_{n-1}(x)) : x }` (component `i` giving variable index `i`) equals the
/// on-set of `f`; the component of the variable at level `k` depends only on the variables
/// at levels `0..=k`; each component's BDD is not larger than `f`'s.
pub fn bdd_char_to_vect_ok(f: &Tt, order: &[usize], comps: Option<&[Tt]>) -> bool {
    let n = f.n();
    let Some(cs) = comps else { return f.is_zero() };
    if f.is_zero() || cs.len() != n {
        return false;
    }
    let image: BTreeSet<u32> =
        (0..(1u32 << n)).map(|x| (0..n).filter(|&i| cs[i].get(x)).fold(0u32, |m, i| m | 1 << i)).collect();
    let onset: BTreeSet<u32> = f.minterms().collect();
    if image != onset {
        return false;
    }
    order.iter().enumerate().all(|(k, &v)| {
        let allowed: u32 = order[..=k].iter().fold(0, |m, &w| m | 1 << w);
        cs[v].support() & !allowed == 0 && dag_size(&cs[v], order) <= dag_size(f, order)
    })
}

/// `Cudd_bddLICompaction` relation.
///
/// > "Given the BDD `f` of a function to be minimized and a BDD `c` representing the care
/// > set, Cudd_bddLICompaction produces the BDD of a function that agrees with `f` wherever
/// > `c` is 1. Safe minimization means that the size of the result is guaranteed not to
/// > exceed the size of `f`." (src_c/cudd/cuddGenCof.c:526-530)
pub fn bdd_li_compaction_ok(f: &Tt, c: &Tt, order: &[usize], result: &Tt) -> bool {
    result.and(c) == f.and(c) && dag_size(result, order) <= dag_size(f, order)
}

/// `Cudd_bddSqueeze` relation (`l <= u`).
///
/// > "Given BDDs `l` and `u`, representing the lower bound and upper bound of a function
/// > interval, Cudd_bddSqueeze produces the BDD of a function within the interval with a
/// > small BDD." (src_c/cudd/cuddGenCof.c:563-565)
///
/// "Small" is not quantified (`U-28`): the relation is `l <= result <= u`.
pub fn bdd_squeeze_ok(l: &Tt, u: &Tt, result: &Tt) -> bool {
    l.leq(result) && result.leq(u)
}

/// `Cudd_bddInterpolate` relation (`l <= u`).
///
/// > "Given BDDs `l` and `u`, representing the lower bound and upper bound of a function
/// > interval, Cudd_bddInterpolate produces the BDD of a function within the interval that
/// > only depends on the variables common to `l` and `u`." "The function assumes that `l`
/// > implies `u`, but does not check whether that's true." (src_c/cudd/cuddGenCof.c:618-625)
pub fn bdd_interpolate_ok(l: &Tt, u: &Tt, result: &Tt) -> bool {
    l.leq(result) && result.leq(u) && result.support() & !(l.support() & u.support()) == 0
}

/// `Cudd_bddMinimize` relation.
///
/// > "Finds a small BDD that agrees with `f` over `c`." (src_c/cudd/cuddGenCof.c:655)
///
/// "Small" is not quantified (`U-28`): the relation is agreement on `c`.
pub fn bdd_minimize_ok(f: &Tt, c: &Tt, result: &Tt) -> bool {
    result.and(c) == f.and(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_set_matches_dag_size() {
        let order = crate::identity_order(4);
        for seed in 0..200u32 {
            let f = Tt::from_fn(4, |m| (m.wrapping_mul(2654435761u32.wrapping_add(seed)) >> 7) & 1 == 1);
            assert_eq!(bdd_node_set(&f, &order).len(), f.dag_size(&order));
        }
    }

    #[test]
    fn constrain_special_cases() {
        let order = crate::identity_order(3);
        let f = Tt::var(3, 0).and(&Tt::var(3, 1)).or(&Tt::var(3, 2));
        assert_eq!(bdd_constrain(&f, &Tt::one(3), &order), f);
        assert_eq!(bdd_constrain(&f, &f, &order), Tt::one(3));
        assert_eq!(bdd_constrain(&f, &f.not(), &order), Tt::zero(3));
        assert_eq!(bdd_constrain(&f.not(), &Tt::var(3, 1), &order), bdd_constrain(&f, &Tt::var(3, 1), &order).not());
        // constrain by a cube is the cofactor
        assert_eq!(bdd_constrain(&f, &Tt::var(3, 1), &order), f.cofactor(1, true));
    }

    #[test]
    fn paths() {
        let order = crate::identity_order(2);
        let f = Tt::var(2, 0).xor(&Tt::var(2, 1));
        assert_eq!(count_path(&f, &order), 4.0);
        assert_eq!(count_paths_to_non_zero(&f, &order), 2.0);
        assert_eq!(shortest_length(&f, &order, None), Some(1));
        assert_eq!(shortest_length(&Tt::zero(2), &order, None), None);
    }

    #[test]
    fn decomp_is_conjunctive() {
        let order = crate::identity_order(3);
        let f = Tt::var(3, 0).and(&Tt::var(3, 1)).or(&Tt::var(3, 2).and(&Tt::var(3, 0).not()));
        let d = bdd_constrain_decomp(&f, &order);
        assert!(bdd_constrain_decomp_ok(&f, &order, &d));
    }
}
