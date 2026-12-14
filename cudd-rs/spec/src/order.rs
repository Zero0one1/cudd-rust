//! Variable reordering and the order API: `Cudd_ReduceHeap`, `Cudd_ShuffleHeap`,
//! `Cudd_ReadPerm` / `Cudd_ReadInvPerm` (and the ZDD versions), variable groups
//! (`Cudd_MakeTreeNode`, `Cudd_MakeZddTreeNode`), automatic dynamic reordering
//! (`Cudd_AutodynEnable`, `Cudd_SetNextReordering`, `Cudd_SetMaxReorderings`), the
//! reordering counter (`Cudd_ReadReorderings`) and BDD/ZDD order realignment
//! (`Cudd_zddRealignEnable`, `Cudd_bddRealignEnable`).
//!
//! The documentation never promises a particular order (it only names heuristics), so
//! every item here is a *property* of the order or of the functions, never a specific
//! order (`O-n` entries of `AMBIGUITIES.md`).
//!
//! Conventions: an order is `order[level] = index` (as everywhere in this crate); `perm`
//! is its inverse (`perm[index] = level`). Functions are identified by variable *index*
//! ([`crate::Tt`], [`crate::AddFn`], [`crate::Family`]), so "reordering preserves the
//! functions" is plain equality of the models before and after.

use std::collections::BTreeSet;

use crate::tt::Tt;

/// Names of the members of `Cudd_ReorderingType` (cudd.h), in enum order
/// (`CUDD_REORDER_SAME` = 0 ... `CUDD_REORDER_EXACT` = 21). Used as spec item suffixes.
pub const METHODS: [&str; 22] = [
    "same",
    "none",
    "random",
    "random_pivot",
    "sift",
    "sift_converge",
    "symm_sift",
    "symm_sift_conv",
    "window2",
    "window3",
    "window4",
    "window2_conv",
    "window3_conv",
    "window4_conv",
    "group_sift",
    "group_sift_conv",
    "annealing",
    "genetic",
    "linear",
    "linear_converge",
    "lazy_sift",
    "exact",
];

/// `CUDD_CONST_INDEX` as seen through the `int` API on LP64 (`CUDD_MAXINDEX`,
/// cuddInt.h:177-187).
pub const CONST_INDEX: i64 = (u32::MAX >> 1) as i64;

/// Whether method `m` (index into [`METHODS`]) is one of the BDD/ADD methods the user
/// manual documents.
///
/// > "Each method is identified by a constant of the enumerated type Cudd_ReorderingType
/// > ... CUDD_REORDER_NONE ... CUDD_REORDER_EXACT" (src_c/doc/cudd.tex.in:760-863)
///
/// The list does not contain `CUDD_REORDER_LINEAR`, `CUDD_REORDER_LINEAR_CONVERGE` and
/// `CUDD_REORDER_LAZY_SIFT` (they exist in cudd.h only; `O-2`).
pub fn documented_method(m: usize) -> bool {
    m <= 17 || m == 21
}

/// Whether method `m` is available for ZDDs.
///
/// > "In the current implementation, however, the choice of reordering methods for ZDDs is
/// > more limited. Specifically, these methods are available: CUDD_REORDER_NONE;
/// > CUDD_REORDER_SAME; CUDD_REORDER_RANDOM; CUDD_REORDER_RANDOM_PIVOT; CUDD_REORDER_SIFT;
/// > CUDD_REORDER_SIFT_CONVERGE; CUDD_REORDER_SYMM_SIFT; CUDD_REORDER_SYMM_SIFT_CONV."
/// > (src_c/doc/cudd.tex.in:948-961)
///
/// (`O-9`: C also accepts the two linear methods.)
pub fn zdd_documented_method(m: usize) -> bool {
    m <= 7
}

/// `true` iff `order` is a permutation of `0..n`.
pub fn is_permutation(order: &[usize], n: usize) -> bool {
    order.len() == n && order.iter().copied().collect::<BTreeSet<_>>() == (0..n).collect()
}

/// The inverse of an order: `perm[index] = level`.
pub fn inverse(order: &[usize]) -> Vec<usize> {
    let mut p = vec![0; order.len()];
    for (l, &i) in order.iter().enumerate() {
        p[i] = l;
    }
    p
}

/// `Cudd_ReadPerm` / `Cudd_ReadPermZdd` on a manager whose order is `order`.
///
/// > "Returns the current position of the i-th variable in the order. If the index is
/// > CUDD_CONST_INDEX, returns CUDD_CONST_INDEX; otherwise, if the index is out of bounds
/// > returns -1." (src_c/cudd/cuddAPI.c:2515-2519; ZDD: 2539-2543)
pub fn read_perm(order: &[usize], i: i64) -> i64 {
    if i == CONST_INDEX {
        CONST_INDEX
    } else if i < 0 || i >= order.len() as i64 {
        -1
    } else {
        inverse(order)[i as usize] as i64
    }
}

/// `Cudd_ReadInvPerm` / `Cudd_ReadInvPermZdd`.
///
/// > "Returns the index of the variable currently in the i-th position of the order. If the
/// > index is CUDD_CONST_INDEX, returns CUDD_CONST_INDEX; otherwise, if the index is out of
/// > bounds returns -1." (src_c/cudd/cuddAPI.c:2563-2567; ZDD: 2587-2591)
pub fn read_inv_perm(order: &[usize], l: i64) -> i64 {
    if l == CONST_INDEX {
        CONST_INDEX
    } else if l < 0 || l >= order.len() as i64 {
        -1
    } else {
        order[l as usize] as i64
    }
}

/// `Cudd_ReduceHeap` / `Cudd_zddReduceHeap` with a real method (not NONE/SAME), as a
/// relation on the return value and the functions before and after.
///
/// > "@return 1 in case of success; 0 otherwise. In the case of symmetric sifting (with and
/// > without convergence) returns 1 plus the number of symmetric variables, in case of
/// > success. @sideeffect Changes the variable order for all diagrams and clears the
/// > cache." (src_c/cudd/cuddReorder.c:118-123; ZDD: cuddZddReord.c:119-124)
///
/// Reordering changes how functions are represented, never which function a referenced
/// DD denotes (manual, src_c/doc/cudd.tex.in:734-736: "BDDs and ADDs, which share the
/// same unique table are simultaneously reordered"). Required: `ret >= 1`, the new order
/// is a permutation, and every model is unchanged (`before == after`). The symmetric
/// sifting return value is a separate item ([`reduce_heap_symm_return`]).
pub fn reduce_heap_ok<T: PartialEq>(ret: i32, n: usize, order_after: &[usize], before: &[T], after: &[T]) -> bool {
    ret >= 1 && is_permutation(order_after, n) && before == after
}

/// `true` iff `f` is totally symmetric (its value depends only on the number of ones of
/// the minterm) and depends on all of its `n` variables.
pub fn totally_symmetric_full_support(f: &Tt) -> bool {
    let n = f.n();
    f.support().count_ones() as usize == n
        && (0..f.size()).all(|m| {
            let k = m.count_ones();
            // compare with the minterm whose lowest k bits are set
            f.get(m) == f.get(if k == 0 { 0 } else { (1u32 << k) - 1 })
        })
}

/// `Cudd_ReduceHeap(CUDD_REORDER_SYMM_SIFT[_CONV])` on a manager whose only functions are
/// totally symmetric in all `n` variables ([`totally_symmetric_full_support`]).
///
/// > "In the case of symmetric sifting (with and without convergence) returns 1 plus the
/// > number of symmetric variables, in case of success." (src_c/cudd/cuddReorder.c:119-121;
/// > ZDD: cuddZddReord.c:120-122)
///
/// Every pair of variables is symmetric, every pair is adjacent at some point, so every
/// symmetric sifting finds all of them: the number of symmetric variables is `n` (`O-3`).
pub fn reduce_heap_symm_return(n: usize) -> i32 {
    if n >= 2 {
        1 + n as i32
    } else {
        1
    }
}

/// `Cudd_ShuffleHeap` / `Cudd_zddShuffleHeap`: the order after the call.
///
/// > "The i-th entry of the permutation array contains the index of the variable that should
/// > be brought to the i-th level. ... @return 1 in case of success; 0 otherwise."
/// > (src_c/cudd/cuddReorder.c:279-284; ZDD: cuddZddReord.c:245-250)
///
/// Without group constraints the new order is exactly `permutation`. With a group tree, C
/// refuses permutations that break a group (`O-5`): see [`shuffle_heap_with_groups_ok`].
pub fn shuffle_heap(permutation: &[usize]) -> Vec<usize> {
    permutation.to_vec()
}

/// A variable group (`Cudd_MakeTreeNode` / `Cudd_MakeZddTreeNode`), resolved at creation
/// time to the set of variable indices it covers.
///
/// > "The group starts at variable low and contains size variables. The parameter low is
/// > the index of the first variable. If the variable already exists, its current position
/// > in the order is known to the manager." (src_c/cudd/cuddGroup.c:121-124)
///
/// i.e. the group holds the `size` variables at levels `perm[low] .. perm[low]+size-1` of
/// the order in effect when it is created (manual: "The result obviously depends on the
/// variable order in effect at creation time", src_c/doc/cudd.tex.in:918-920).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// The member indices, in the order (by level) at creation time.
    pub vars: Vec<usize>,
    /// `MTR_FIXED`: the relative order of the children (and, for a group with no children,
    /// of the variables) must not change.
    pub fixed: bool,
}

impl Group {
    /// The group created by `MakeTreeNode(low, size)` under `order`.
    pub fn at_creation(order: &[usize], low: usize, size: usize, fixed: bool) -> Group {
        let start = inverse(order)[low];
        Group { vars: order[start..start + size].to_vec(), fixed }
    }
}

/// Group constraints after any reordering.
///
/// > "It is possible to request that a group of contiguous variables be kept contiguous by
/// > the reordering procedures. It is also possible to request that the relative order of
/// > some groups of variables be left unchanged. ... The variables in each range are kept
/// > contiguous. Furthermore, if a node is marked with the MTR_FIXED flag, then the
/// > relative order of the variable ranges associated to its children is not changed."
/// > (src_c/doc/cudd.tex.in:871-897); "If we want to keep the order within each group of
/// > variables fixed (i.e., x before y before z) we need to change MTR_DEFAULT into
/// > MTR_FIXED." (cudd.tex.in:911-913); "When constraints are imposed on the relative
/// > position of variables (see Section 3.13) the reordering methods apply inside the
/// > groups." (cudd.tex.in:757-759)
///
/// `groups` form a laminar family (nested or disjoint). Required, for every group: its
/// variables are contiguous in `order_after`; for a fixed group, its *blocks* (maximal
/// proper subgroups, and single variables not covered by one) keep their relative order
/// from `order_before` (`O-4`).
pub fn groups_respected(groups: &[Group], order_before: &[usize], order_after: &[usize]) -> bool {
    let pb = inverse(order_before);
    let pa = inverse(order_after);
    for g in groups {
        let levels: Vec<usize> = g.vars.iter().map(|&v| pa[v]).collect();
        let (lo, hi) = (levels.iter().min().copied().unwrap_or(0), levels.iter().max().copied().unwrap_or(0));
        if !g.vars.is_empty() && hi - lo + 1 != g.vars.len() {
            return false;
        }
        if g.fixed {
            let set: BTreeSet<usize> = g.vars.iter().copied().collect();
            // maximal proper subgroups
            let subs: Vec<BTreeSet<usize>> = groups
                .iter()
                .map(|h| h.vars.iter().copied().collect::<BTreeSet<usize>>())
                .filter(|h| h.len() < set.len() && h.is_subset(&set))
                .collect();
            let maximal: Vec<&BTreeSet<usize>> =
                subs.iter().filter(|h| !subs.iter().any(|k| k.len() > h.len() && h.is_subset(k))).collect();
            let mut blocks: Vec<BTreeSet<usize>> = maximal.into_iter().cloned().collect();
            blocks.dedup();
            for &v in &set {
                if !blocks.iter().any(|b| b.contains(&v)) {
                    blocks.push(std::iter::once(v).collect());
                }
            }
            // order of blocks by their first level, before and after
            let key = |p: &[usize], b: &BTreeSet<usize>| b.iter().map(|&v| p[v]).min().unwrap_or(0);
            let mut bb = blocks.clone();
            bb.sort_by_key(|b| key(&pb, b));
            let mut ba = blocks;
            ba.sort_by_key(|b| key(&pa, b));
            if bb != ba {
                return false;
            }
        }
    }
    true
}

/// `Cudd_ShuffleHeap` under a group tree (`O-5`): either the call succeeds and the order
/// is exactly `permutation`, or it returns 0, leaves the order unchanged, and
/// `permutation` violates a group constraint ([`groups_respected`] fails for it).
pub fn shuffle_heap_with_groups_ok(
    ret: i32,
    groups: &[Group],
    order_before: &[usize],
    permutation: &[usize],
    order_after: &[usize],
) -> bool {
    if ret == 1 {
        order_after == permutation
    } else {
        ret == 0 && order_after == order_before && !groups_respected(groups, order_before, permutation)
    }
}

/// BDD/ZDD order consistency maintained by realignment.
///
/// > "Enables realignment of the ZDD variable order to the BDD variable order after the
/// > BDDs and ADDs have been reordered. The number of ZDD variables must be a multiple of
/// > the number of BDD variables for realignment to make sense. If this condition is not
/// > met, Cudd_ReduceHeap will return 0. Let M be the ratio of the two numbers. For the
/// > purpose of realignment, the ZDD variables from M*i to (M+1)*i-1 are reagarded as
/// > corresponding to BDD variable i." (src_c/cudd/cuddAPI.c:1158-1166);
/// > `Cudd_bddRealignEnable`: "Enables realignment of the BDD variable order to the ZDD
/// > variable order after the ZDDs have been reordered." (cuddAPI.c:1229-1231); manual: "it
/// > is often desirable that the groups of ZDD variables be in the same order as the
/// > corresponding BDD variables" (src_c/doc/cudd.tex.in:972-974).
///
/// The ZDD variables of BDD variable `i` are `M*i .. M*i+M-1` (`O-7`: the doc's
/// `(M+1)*i-1` is a typo). Aligned means: the ZDD levels `M*l .. M*l+M-1` hold exactly the
/// ZDD variables of the BDD variable at level `l`, for every BDD level `l`.
pub fn orders_aligned(order: &[usize], zorder: &[usize], m: usize) -> bool {
    if zorder.len() != m * order.len() {
        return false;
    }
    order.iter().enumerate().all(|(l, &i)| {
        let got: BTreeSet<usize> = zorder[m * l..m * l + m].iter().copied().collect();
        got == (m * i..m * i + m).collect()
    })
}

/// `Cudd_ReadReorderings` after one call (`O-6`).
///
/// > "Returns the number of times reordering has occurred. The number includes both the
/// > calls to Cudd_ReduceHeap from the application program and those automatically
/// > performed by the package. However, calls that do not even initiate reordering are not
/// > counted. A call may not initiate reordering if there are fewer than minsize live nodes
/// > in the manager, or if CUDD_REORDER_NONE is specified as reordering method. The calls
/// > to Cudd_ShuffleHeap are not counted." (src_c/cudd/cuddAPI.c:1917-1923)
///
/// `initiates`: the call was a `Cudd_ReduceHeap` with a real method and at least `minsize`
/// live nodes. The counter grows by exactly 1 for such a call and stays unchanged for
/// every other kind of call listed.
pub fn reorderings_after(before: u32, initiates: bool) -> u32 {
    before + initiates as u32
}

/// Automatic reordering is triggered by the documented threshold only.
///
/// > "\[reordering\] can be automatically triggered by the package when the number of nodes
/// > has reached a given threshold." (src_c/doc/cudd.tex.in:741-743); "The threshold is in
/// > terms of number of nodes and is in effect only if reordering is enabled. The count
/// > does not include the dead nodes, unless the countDead parameter of the manager has
/// > been changed from its default setting." (src_c/cudd/cuddAPI.c:4086-4089)
///
/// Relation on an automatic reordering observed by a pre-reordering hook: the live node
/// count (`keys - dead`) at that moment has reached the threshold in effect (`O-8`).
pub fn autodyn_trigger_ok(live: u64, threshold: u64) -> bool {
    live >= threshold
}

/// `Cudd_SetMaxReorderings`: the number of reorderings performed automatically after
/// `Cudd_SetMaxReorderings(dd, max)`.
///
/// > "Sets the maximum number of times reordering may be invoked. The default value is
/// > (practically) infinite." (src_c/cudd/cuddAPI.c:1958-1960)
///
/// Relation: automatic reorderings `<= max` (`O-10`: explicit `Cudd_ReduceHeap` calls are
/// not limited; the limit applies to BDD and ZDD reorderings alike).
pub fn max_reorderings_ok(auto_reorderings: u32, max: u32) -> bool {
    auto_reorderings <= max
}

/// `Cudd_ReorderingStatus` / `Cudd_ReorderingStatusZdd` after a sequence of
/// `Cudd_AutodynEnable[Zdd](m)` (`Some(m)`) and `Cudd_AutodynDisable[Zdd]` (`None`) calls,
/// starting from the initial state `(false, initial)`. Methods are indices into
/// [`METHODS`].
///
/// > "Parameter method is used to determine the method used for reordering. If
/// > CUDD_REORDER_SAME is passed, the method is unchanged." (src_c/cudd/cuddAPI.c:977-979);
/// > "@return 1 if automatic reordering is enabled; 0 otherwise. ... The location pointed by
/// > parameter method is set to the reordering method currently selected"
/// > (cuddAPI.c:1036-1041)
pub fn reordering_status(initial: usize, calls: &[Option<usize>]) -> (bool, usize) {
    let mut st = (false, initial);
    for c in calls {
        match c {
            Some(m) => {
                st.0 = true;
                if *m != 0 {
                    st.1 = *m;
                }
            }
            None => st.0 = false,
        }
    }
    st
}
