//! Approximation, subsetting and decomposition: under/over approximations, heavy-branch and short-path subsetting, compression, conjunctive/disjunctive decompositions.
//!
//! Every operation here is heuristic: the documentation only *constrains* the result, so
//! every item is a **relation** `..._ok(inputs.., result) -> bool`, plus (for the
//! superset/"over" variants) a **function** expressing the documented duality with the
//! subset variant ("identical ... except that it works on the complement").
//!
//! Conventions (see `AMBIGUITIES.md`, IDs `P-n`):
//! * sizes are BDD sizes with complement arcs, counting the constant node, i.e.
//!   `Cudd_DagSize` = [`Tt::dag_size`] under the manager's current `order`;
//! * C `int` parameters are passed unchanged (`i32`), so that 0 / negative values keep
//!   their C meaning;
//! * parameters that, per the documentation, only tune the heuristic (`numVars`,
//!   `quality`, `safe`, the bias function, `maxDepth`) are accepted but do not constrain
//!   the result; their documented meaning is recorded in the item.

use crate::tt::Tt;

fn size(f: &Tt, order: &[usize]) -> i64 {
    f.dag_size(order) as i64
}

// ---------------------------------------------------------------------------
// Shiple / remapping / biased under- and over-approximation (cuddApprox.c)
// ---------------------------------------------------------------------------

/// `Cudd_UnderApprox` (relation).
///
/// > "Extracts a dense subset from a BDD with Shiple's underapproximation method."
/// > (src_c/cudd/cuddApprox.c:174-175)
///
/// > "The parameter numVars is the maximum number of variables to be used in minterm
/// > calculation. [...] If a 0 parameter is passed then the procedure will compute a
/// > value which will avoid overflow" (src_c/cudd/cuddApprox.c:179-187)
///
/// > `threshold` "when to stop approximation", `safe` "enforce safe approximation",
/// > `quality` "minimum improvement for accepted changes" (src_c/cudd/cuddApprox.c:202-204)
///
/// Promised: `r <= f` (subset). Threshold semantics (P-1): approximation stops once the
/// size is at most `threshold`, so if `Cudd_DagSize(f) <= threshold` no approximation
/// happens and `r == f`. Constants are returned unchanged (P-2). `numVars`, `safe` and
/// `quality` only steer the heuristic (P-3, P-4); no size bound is promised (P-1).
pub fn under_approx_ok(
    f: &Tt,
    _num_vars: i32,
    threshold: i32,
    _safe: bool,
    _quality: f64,
    order: &[usize],
    r: &Tt,
) -> bool {
    subset_with_stop_ok(f, threshold, order, r)
}

/// `Cudd_OverApprox` (relation).
///
/// > "Extracts a dense superset from a BDD with Shiple's underapproximation method."
/// > (src_c/cudd/cuddApprox.c:222-223)
///
/// > "The procedure is identical to the underapproximation procedure except for the fact
/// > that it works on the complement of the given function. Extracting the subset of the
/// > complement function is equivalent to extracting the superset of the function."
/// > (src_c/cudd/cuddApprox.c:225-228)
///
/// Promised: `f <= r`, and `r'` satisfies [`under_approx_ok`] for `f'` (same parameters;
/// `f` and `f'` have the same size). The exact duality is [`over_approx`].
pub fn over_approx_ok(
    f: &Tt,
    num_vars: i32,
    threshold: i32,
    safe: bool,
    quality: f64,
    order: &[usize],
    r: &Tt,
) -> bool {
    under_approx_ok(&f.not(), num_vars, threshold, safe, quality, order, &r.not())
}

/// `Cudd_OverApprox` as a function of the subset procedure (duality, P-5).
///
/// > "The procedure is identical to the underapproximation procedure except for the fact
/// > that it works on the complement of the given function." (src_c/cudd/cuddApprox.c:225-227)
///
/// Given `u = Cudd_UnderApprox(f', numVars, threshold, safe, quality)`,
/// `Cudd_OverApprox(f, numVars, threshold, safe, quality) == u'`.
pub fn over_approx(under_approx_of_not_f: &Tt) -> Tt {
    under_approx_of_not_f.not()
}

/// `Cudd_RemapUnderApprox` (relation).
///
/// > "Extracts a dense subset from a BDD with the remapping underapproximation method."
/// > (src_c/cudd/cuddApprox.c:272-273)
///
/// > "This procedure uses a remapping technique and density as the cost function. The
/// > parameter numVars is the maximum number of variables to be used in minterm
/// > calculation." (src_c/cudd/cuddApprox.c:275-277)
///
/// > `threshold` "when to stop approximation", `quality` "minimum improvement for accepted
/// > changes" (src_c/cudd/cuddApprox.c:298-299)
///
/// Promised: `r <= f`; `Cudd_DagSize(f) <= threshold` implies `r == f` (P-1);
/// constants unchanged (P-2).
pub fn remap_under_approx_ok(f: &Tt, _num_vars: i32, threshold: i32, _quality: f64, order: &[usize], r: &Tt) -> bool {
    subset_with_stop_ok(f, threshold, order, r)
}

/// `Cudd_RemapOverApprox` (relation).
///
/// > "Extracts a dense superset from a BDD with the remapping underapproximation method."
/// > (src_c/cudd/cuddApprox.c:317-318)
///
/// > "The procedure is identical to the underapproximation procedure except for the fact
/// > that it works on the complement of the given function." (src_c/cudd/cuddApprox.c:320-322)
///
/// Promised: `f <= r`, and `r'` satisfies [`remap_under_approx_ok`] for `f'`.
pub fn remap_over_approx_ok(f: &Tt, num_vars: i32, threshold: i32, quality: f64, order: &[usize], r: &Tt) -> bool {
    remap_under_approx_ok(&f.not(), num_vars, threshold, quality, order, &r.not())
}

/// `Cudd_RemapOverApprox` from `u = Cudd_RemapUnderApprox(f', ..)` (duality, P-5):
/// the result is `u'`.
///
/// > "The procedure is identical to the underapproximation procedure except for the fact
/// > that it works on the complement of the given function." (src_c/cudd/cuddApprox.c:320-322)
pub fn remap_over_approx(remap_under_approx_of_not_f: &Tt) -> Tt {
    remap_under_approx_of_not_f.not()
}

/// `Cudd_BiasedUnderApprox` (relation).
///
/// > "Extracts a dense subset from a BDD with the biased underapproximation method."
/// > (src_c/cudd/cuddApprox.c:366-367)
///
/// > "This procedure uses a biased remapping technique and density as the cost function.
/// > The bias is a function. This procedure tries to approximate where the bias is 0 and
/// > preserve the given function where the bias is 1." (src_c/cudd/cuddApprox.c:369-372)
///
/// > `quality1` "minimum improvement for accepted changes when b=1", `quality0` "... when
/// > b=0" (src_c/cudd/cuddApprox.c:397-398)
///
/// Promised: `r <= f`; `Cudd_DagSize(f) <= threshold` implies `r == f` (P-1); constants
/// unchanged (P-2). "tries to [...] preserve the given function where the bias is 1" is
/// a goal, not a guarantee (P-6): `r == f` on `b` is *not* required.
#[allow(clippy::too_many_arguments)]
pub fn biased_under_approx_ok(
    f: &Tt,
    _b: &Tt,
    _num_vars: i32,
    threshold: i32,
    _quality1: f64,
    _quality0: f64,
    order: &[usize],
    r: &Tt,
) -> bool {
    subset_with_stop_ok(f, threshold, order, r)
}

/// `Cudd_BiasedOverApprox` (relation).
///
/// > "Extracts a dense superset from a BDD with the biased underapproximation method."
/// > (src_c/cudd/cuddApprox.c:417-418)
///
/// > "The procedure is identical to the underapproximation procedure except for the fact
/// > that it works on the complement of the given function." (src_c/cudd/cuddApprox.c:420-422)
///
/// Promised: `f <= r`, and `r'` satisfies [`biased_under_approx_ok`] for `f'` with the
/// *same* bias `b` (P-6: the bias is not complemented).
#[allow(clippy::too_many_arguments)]
pub fn biased_over_approx_ok(
    f: &Tt,
    b: &Tt,
    num_vars: i32,
    threshold: i32,
    quality1: f64,
    quality0: f64,
    order: &[usize],
    r: &Tt,
) -> bool {
    biased_under_approx_ok(&f.not(), b, num_vars, threshold, quality1, quality0, order, &r.not())
}

/// `Cudd_BiasedOverApprox` from `u = Cudd_BiasedUnderApprox(f', b, ..)` (duality, P-5, P-6):
/// the result is `u'`.
///
/// > "The procedure is identical to the underapproximation procedure except for the fact
/// > that it works on the complement of the given function." (src_c/cudd/cuddApprox.c:420-422)
pub fn biased_over_approx(biased_under_approx_of_not_f: &Tt) -> Tt {
    biased_under_approx_of_not_f.not()
}

/// Shared core of the `cuddApprox.c` relations: subset, and no approximation when the
/// input is already small enough (or constant).
fn subset_with_stop_ok(f: &Tt, threshold: i32, order: &[usize], r: &Tt) -> bool {
    if !r.leq(f) {
        return false;
    }
    if f.as_const().is_some() || size(f, order) <= threshold as i64 {
        return r == f;
    }
    true
}

// ---------------------------------------------------------------------------
// Heavy-branch subsetting (cuddSubsetHB.c)
// ---------------------------------------------------------------------------

/// `Cudd_SubsetHeavyBranch` (relation).
///
/// > "Extracts a dense subset from a BDD with the heavy branch heuristic."
/// > (src_c/cudd/cuddSubsetHB.c:155-156)
///
/// > "This procedure builds a subset by throwing away one of the children of each node,
/// > starting from the root, until the result is small enough. The child that is
/// > eliminated from the result is the one that contributes the fewer minterms. The
/// > parameter numVars is the maximum number of variables to be used in minterm
/// > calculation and node count calculation." (src_c/cudd/cuddSubsetHB.c:158-163)
///
/// > `threshold` "maximum number of nodes in the subset" (src_c/cudd/cuddSubsetHB.c:184)
///
/// Promised: `r <= f`; constants unchanged; if `f` already has at most `threshold`
/// nodes then `r == f` ("until the result is small enough"), where nodes are counted
/// without the constant node, i.e. `Cudd_DagSize(f) - 1 <= threshold` (P-7). The size
/// bound "maximum number of nodes in the subset" is *not* part of the relation: it cannot
/// hold for every threshold (the heavy-branch construction always keeps at least one path
/// of `f`, which may be longer than `threshold`), and the C code only tracks an estimate
/// (P-7).
pub fn subset_heavy_branch_ok(f: &Tt, _num_vars: i32, threshold: i32, order: &[usize], r: &Tt) -> bool {
    if !r.leq(f) {
        return false;
    }
    if f.as_const().is_some() || size(f, order) - 1 <= threshold as i64 {
        return r == f;
    }
    true
}

/// `Cudd_SupersetHeavyBranch` (relation).
///
/// > "Extracts a dense superset from a BDD with the heavy branch heuristic."
/// > (src_c/cudd/cuddSubsetHB.c:202-203)
///
/// > "The procedure is identical to the subset procedure except for the fact that it
/// > receives the complement of the given function. Extracting the subset of the
/// > complement function is equivalent to extracting the superset of the function."
/// > (src_c/cudd/cuddSubsetHB.c:205-208)
///
/// Promised: `f <= r`, and `r'` satisfies [`subset_heavy_branch_ok`] for `f'`.
pub fn superset_heavy_branch_ok(f: &Tt, num_vars: i32, threshold: i32, order: &[usize], r: &Tt) -> bool {
    subset_heavy_branch_ok(&f.not(), num_vars, threshold, order, &r.not())
}

/// `Cudd_SupersetHeavyBranch` from `u = Cudd_SubsetHeavyBranch(f', ..)` (duality, P-5).
///
/// > "The procedure is identical to the subset procedure except for the fact that it
/// > receives the complement of the given function." (src_c/cudd/cuddSubsetHB.c:205-207)
pub fn superset_heavy_branch(subset_heavy_branch_of_not_f: &Tt) -> Tt {
    subset_heavy_branch_of_not_f.not()
}

// ---------------------------------------------------------------------------
// Short-path subsetting (cuddSubsetSP.c)
// ---------------------------------------------------------------------------

/// `Cudd_SubsetShortPaths` (relation).
///
/// > "Extracts a dense subset from a BDD with the shortest paths heuristic."
/// > (src_c/cudd/cuddSubsetSP.c:158-159)
///
/// > "This procedure may increase the number of nodes in trying to create the subset or
/// > reduce the number of nodes due to recombination as compared to the original BDD.
/// > Hence the threshold may not be strictly adhered to. [...] The hardlimit specifies
/// > whether threshold needs to be strictly adhered to. If it is set to 1, the procedure
/// > ensures that result is never larger than the specified limit but may be
/// > considerably less than the threshold." (src_c/cudd/cuddSubsetSP.c:163-171)
///
/// > "If 0 is passed, then the value returned by Cudd_ReadSize is used."
/// > (src_c/cudd/cuddSubsetSP.c:174-175)
///
/// Promised: `r <= f`; constants unchanged (P-2); with `hardlimit != 0`, the result has
/// at most `threshold` nodes. "Nodes" is read in the most lenient way (P-8): internal
/// (non-constant) nodes, i.e. `Cudd_DagSize(r) - 1 <= threshold`, which is what the C
/// code counts. The bound is always achievable (the constant 0 is a subset with no
/// internal node). With `hardlimit == 0` no size bound is promised.
pub fn subset_short_paths_ok(f: &Tt, _num_vars: i32, threshold: i32, hardlimit: bool, order: &[usize], r: &Tt) -> bool {
    if !r.leq(f) {
        return false;
    }
    if f.as_const().is_some() {
        return r == f;
    }
    if hardlimit && size(r, order) - 1 > threshold as i64 {
        return false;
    }
    true
}

/// `Cudd_SupersetShortPaths` (relation).
///
/// > "Extracts a dense superset from a BDD with the shortest paths heuristic."
/// > (src_c/cudd/cuddSubsetSP.c:206-207)
///
/// > "The procedure is identical to the subset procedure except for the fact that it
/// > receives the complement of the given function." (src_c/cudd/cuddSubsetSP.c:209-211)
///
/// > "If it is set to 1, the procedure ensures that result is never larger than the
/// > specified limit" (src_c/cudd/cuddSubsetSP.c:221-223)
///
/// Promised: `f <= r`, and `r'` satisfies [`subset_short_paths_ok`] for `f'` (sizes of
/// `r` and `r'` are equal).
pub fn superset_short_paths_ok(f: &Tt, num_vars: i32, threshold: i32, hardlimit: bool, order: &[usize], r: &Tt) -> bool {
    subset_short_paths_ok(&f.not(), num_vars, threshold, hardlimit, order, &r.not())
}

/// `Cudd_SupersetShortPaths` from `u = Cudd_SubsetShortPaths(f', ..)` (duality, P-5).
///
/// > "The procedure is identical to the subset procedure except for the fact that it
/// > receives the complement of the given function." (src_c/cudd/cuddSubsetSP.c:209-211)
pub fn superset_short_paths(subset_short_paths_of_not_f: &Tt) -> Tt {
    subset_short_paths_of_not_f.not()
}

// ---------------------------------------------------------------------------
// Compression (cuddGenCof.c)
// ---------------------------------------------------------------------------

/// `Cudd_SubsetCompress` (relation).
///
/// > "Find a dense subset of BDD `f`." (src_c/cudd/cuddGenCof.c:694)
///
/// > "Density is the ratio of number of minterms to number of nodes. Uses several
/// > techniques in series. [...] See Cudd_SubsetShortPaths for a description of the
/// > threshold and nvars parameters." (src_c/cudd/cuddGenCof.c:696-700)
///
/// Promised: `r <= f`; constants unchanged (P-9). The threshold has the
/// `Cudd_SubsetShortPaths` meaning with no hard limit, hence no size bound (P-9).
pub fn subset_compress_ok(f: &Tt, nvars: i32, threshold: i32, order: &[usize], r: &Tt) -> bool {
    subset_short_paths_ok(f, nvars, threshold, false, order, r)
}

/// `Cudd_SupersetCompress` (relation).
///
/// > "Find a dense superset of BDD `f`." (src_c/cudd/cuddGenCof.c:743)
///
/// > "See Cudd_SupersetShortPaths for a description of the threshold and nvars
/// > parameters." (src_c/cudd/cuddGenCof.c:748-749)
///
/// Promised: `f <= r`, and `r'` satisfies [`subset_compress_ok`] for `f'` (P-9).
pub fn superset_compress_ok(f: &Tt, nvars: i32, threshold: i32, order: &[usize], r: &Tt) -> bool {
    subset_compress_ok(&f.not(), nvars, threshold, order, &r.not())
}

/// `Cudd_SupersetCompress` from `u = Cudd_SubsetCompress(f', ..)` (duality, P-5, P-9).
/// Not stated by the documentation of `Cudd_SupersetCompress` itself, which only says
/// it finds "a dense superset" (src_c/cudd/cuddGenCof.c:743); it is the documented
/// pattern of every other superset procedure and what the C code does
/// (src_c/cudd/cuddGenCof.c:768-769). Checked as informative only.
pub fn superset_compress(subset_compress_of_not_f: &Tt) -> Tt {
    subset_compress_of_not_f.not()
}

// ---------------------------------------------------------------------------
// Clipping (cuddClip.c)
// ---------------------------------------------------------------------------

/// `Cudd_bddClippingAnd` (relation).
///
/// > "Approximates the conjunction of two BDDs f and g." (src_c/cudd/cuddClip.c:91)
///
/// > `maxDepth` "maximum recursion depth", `direction` "under (0) or over (1)
/// > approximation" (src_c/cudd/cuddClip.c:106-107)
///
/// Promised: `direction == 0`: `r <= f & g`; `direction == 1`: `f & g <= r` (P-10).
/// `maxDepth` only controls precision; exactness for large `maxDepth` is not promised
/// (P-11).
pub fn bdd_clipping_and_ok(f: &Tt, g: &Tt, _max_depth: i32, direction: i32, r: &Tt) -> bool {
    approx_dir_ok(&f.and(g), direction, r)
}

/// `Cudd_bddClippingAndAbstract` (relation).
///
/// > "Approximates the conjunction of two BDDs f and g and simultaneously abstracts the
/// > variables in cube." (src_c/cudd/cuddClip.c:124-125)
///
/// > "The variables are existentially abstracted." (src_c/cudd/cuddClip.c:127)
///
/// > `cube` "cube of variables to be abstracted", `maxDepth` "maximum recursion depth",
/// > `direction` "under (0) or over (1) approximation" (src_c/cudd/cuddClip.c:142-144)
///
/// `vars` is the set of variables of the (positive) cube. Promised: `direction == 0`:
/// `r <= ∃vars. f & g`; `direction == 1`: `∃vars. f & g <= r` (P-10, P-12).
pub fn bdd_clipping_and_abstract_ok(f: &Tt, g: &Tt, vars: u32, _max_depth: i32, direction: i32, r: &Tt) -> bool {
    approx_dir_ok(&f.and(g).exists(vars), direction, r)
}

fn approx_dir_ok(exact: &Tt, direction: i32, r: &Tt) -> bool {
    if direction == 0 {
        r.leq(exact)
    } else {
        exact.leq(r)
    }
}

// ---------------------------------------------------------------------------
// Two-way decompositions (cuddDecomp.c)
// ---------------------------------------------------------------------------

/// Shared contract of the conjunctive decompositions (P-13, P-14):
///
/// > "the number of conjuncts produced, that is, 2 if successful; 1 if no meaningful
/// > decomposition was found; 0 otherwise." (src_c/cudd/cuddDecomp.c:136-137)
///
/// > "If the function returns 1, the only factor equals the function to be
/// > decomposed." (src_c/cudd/cuddDecomp.c:143-144)
///
/// `parts` is the returned array (`parts.len()` = the return value; 0 means failure and
/// is rejected). One part: it equals `f`. Two parts: their conjunction equals `f`
/// ("conjunctive decomposition") and the decomposition is *meaningful*: neither part is
/// the constant 1 (P-14).
pub fn conj_decomp_ok(f: &Tt, parts: &[Tt]) -> bool {
    match parts {
        [g] => g == f,
        [g, h] => g.and(h) == *f && !g.is_one() && !h.is_one(),
        _ => false,
    }
}

/// Shared contract of the disjunctive decompositions: the dual of [`conj_decomp_ok`]
/// (two parts: disjunction equals `f`, neither part is the constant 0).
///
/// > "the number of disjuncts produced, that is, 2 if successful; 1 if no meaningful
/// > decomposition was found; 0 otherwise." (src_c/cudd/cuddDecomp.c:235-236)
///
/// > "If the function returns 1, the only factor equals the function to be
/// > decomposed." (src_c/cudd/cuddDecomp.c:242-243)
pub fn disj_decomp_ok(f: &Tt, parts: &[Tt]) -> bool {
    let neg: Vec<Tt> = parts.iter().map(|p| p.not()).collect();
    conj_decomp_ok(&f.not(), &neg)
}

/// `Cudd_bddApproxConjDecomp` (relation).
///
/// > "Performs two-way conjunctive decomposition of a BDD." (src_c/cudd/cuddDecomp.c:130)
///
/// > "This procedure owes its name to the use of supersetting to obtain an initial factor
/// > of the given function. The conjuncts produced by this procedure tend to be
/// > imbalanced." (src_c/cudd/cuddDecomp.c:132-134)
///
/// Promised: [`conj_decomp_ok`].
pub fn bdd_approx_conj_decomp_ok(f: &Tt, parts: &[Tt]) -> bool {
    conj_decomp_ok(f, parts)
}

/// `Cudd_bddApproxDisjDecomp` (relation).
///
/// > "Performs two-way disjunctive decomposition of a BDD." (src_c/cudd/cuddDecomp.c:230)
///
/// > "The disjuncts produced by this procedure tend to be imbalanced."
/// > (src_c/cudd/cuddDecomp.c:232-233)
///
/// Promised: [`disj_decomp_ok`].
pub fn bdd_approx_disj_decomp_ok(f: &Tt, parts: &[Tt]) -> bool {
    disj_decomp_ok(f, parts)
}

/// `Cudd_bddIterConjDecomp` (relation).
///
/// > "Performs two-way conjunctive decomposition of a BDD." (src_c/cudd/cuddDecomp.c:267)
///
/// > "This procedure owes its name to the iterated use of supersetting to obtain a factor
/// > of the given function. The conjuncts produced by this procedure tend to be
/// > imbalanced." (src_c/cudd/cuddDecomp.c:269-271)
///
/// Promised: [`conj_decomp_ok`].
pub fn bdd_iter_conj_decomp_ok(f: &Tt, parts: &[Tt]) -> bool {
    conj_decomp_ok(f, parts)
}

/// `Cudd_bddIterDisjDecomp` (relation).
///
/// > "Performs two-way disjunctive decomposition of a BDD." (src_c/cudd/cuddDecomp.c:412)
///
/// > "The disjuncts produced by this procedure tend to be imbalanced."
/// > (src_c/cudd/cuddDecomp.c:414-415)
///
/// Promised: [`disj_decomp_ok`].
pub fn bdd_iter_disj_decomp_ok(f: &Tt, parts: &[Tt]) -> bool {
    disj_decomp_ok(f, parts)
}

/// `Cudd_bddGenConjDecomp` (relation).
///
/// > "Performs two-way conjunctive decomposition of a BDD." (src_c/cudd/cuddDecomp.c:449)
///
/// > "This procedure owes its name to the fact tht it generalizes the decomposition based
/// > on the cofactors with respect to one variable. The conjuncts produced by this
/// > procedure tend to be balanced." (src_c/cudd/cuddDecomp.c:451-454)
///
/// Promised: [`conj_decomp_ok`].
pub fn bdd_gen_conj_decomp_ok(f: &Tt, parts: &[Tt]) -> bool {
    conj_decomp_ok(f, parts)
}

/// `Cudd_bddGenDisjDecomp` (relation).
///
/// > "Performs two-way disjunctive decomposition of a BDD." (src_c/cudd/cuddDecomp.c:530)
///
/// > "The disjuncts produced by this procedure tend to be balanced."
/// > (src_c/cudd/cuddDecomp.c:532-533)
///
/// Promised: [`disj_decomp_ok`].
pub fn bdd_gen_disj_decomp_ok(f: &Tt, parts: &[Tt]) -> bool {
    disj_decomp_ok(f, parts)
}

/// `Cudd_bddVarConjDecomp` (relation).
///
/// > "Conjunctively decomposes one BDD according to a variable. If `f` is the function of
/// > the BDD and `x` is the variable, the decomposition is `(f+x)(f+x')`. The variable is
/// > chosen so as to balance the sizes of the two conjuncts and to keep them small."
/// > (src_c/cudd/cuddDecomp.c:569-573)
///
/// Promised: [`conj_decomp_ok`], and with two parts they are `{f + x, f + x'}` (in some
/// order, P-15) for some variable `x` (one of the `n` variables, P-15).
pub fn bdd_var_conj_decomp_ok(f: &Tt, parts: &[Tt]) -> bool {
    if !conj_decomp_ok(f, parts) {
        return false;
    }
    if let [g, h] = parts {
        (0..f.n()).any(|x| {
            let (a, b) = (f.or(&Tt::var(f.n(), x)), f.or(&Tt::var(f.n(), x).not()));
            (*g == a && *h == b) || (*g == b && *h == a)
        })
    } else {
        true
    }
}

/// `Cudd_bddVarDisjDecomp` (relation).
///
/// > "Performs two-way disjunctive decomposition of a BDD according to a variable. If `f`
/// > is the function of the BDD and `x` is the variable, the decomposition is
/// > `f*x + f*x'`. The variable is chosen so as to balance the sizes of the two disjuncts
/// > and to keep them small." (src_c/cudd/cuddDecomp.c:690-694)
///
/// Promised: [`disj_decomp_ok`], and with two parts they are `{f x, f x'}` (in some order,
/// P-15) for some variable `x`.
pub fn bdd_var_disj_decomp_ok(f: &Tt, parts: &[Tt]) -> bool {
    let neg: Vec<Tt> = parts.iter().map(|p| p.not()).collect();
    bdd_var_conj_decomp_ok(&f.not(), &neg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relations_basic() {
        let n = 3;
        let id = crate::identity_order(n);
        let f = Tt::var(n, 0).or(&Tt::var(n, 1).and(&Tt::var(n, 2)));
        let sub = Tt::var(n, 0);
        assert!(under_approx_ok(&f, 3, 0, false, 1.0, &id, &sub));
        assert!(!under_approx_ok(&f, 3, 100, false, 1.0, &id, &sub)); // must be unchanged
        assert!(!under_approx_ok(&f, 3, 0, false, 1.0, &id, &Tt::one(n)));
        assert!(over_approx_ok(&f, 3, 0, false, 1.0, &id, &Tt::one(n)));
        assert!(subset_short_paths_ok(&f, 3, 1, true, &id, &sub));
        assert!(!subset_short_paths_ok(&f, 3, 0, true, &id, &sub));
        assert!(bdd_clipping_and_ok(&f, &sub, 0, 0, &Tt::zero(n)));
        assert!(bdd_clipping_and_ok(&f, &sub, 0, 1, &Tt::one(n)));
        let x = Tt::var(n, 2);
        assert!(bdd_var_conj_decomp_ok(&f, &[f.or(&x), f.or(&x.not())]));
        assert!(!bdd_var_conj_decomp_ok(&f, &[f.clone(), Tt::one(n)]));
        assert!(bdd_var_disj_decomp_ok(&f, &[f.and(&x), f.and(&x.not())]));
        assert!(conj_decomp_ok(&f, &[f.clone()]));
        assert!(!conj_decomp_ok(&f, &[]));
    }
}
