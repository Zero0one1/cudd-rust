//! TEMPORARY ports of the two CUDD functions dddmp needs that belong to
//! other work packages and are not in the core yet:
//!
//! * `Cudd_addIte` (`cuddAddIte.c`, work package G3), used by the ADD loader;
//! * `Cudd_bddExistAbstract` (`cuddBddAbs.c`, work package G1), used by the
//!   CNF loader.
//!
//! They are faithful translations of the C functions (same terminal cases,
//! same cache tags), kept private to dddmp under other names so that they
//! cannot clash with the real ports. Replace the calls with
//! `DdManager::add_ite` / `DdManager::bdd_exist_abstract` once those land.

use std::io::Write;

use crate::cudd::cudd_h::CuddErrorType;
use crate::cudd::cudd_int::{DdManager, DdNode, DD_ADD_ITE_TAG};

/// Key standing for the operator `Cudd_bddExistAbstract` in the cache.
///
/// The core `CacheOp` enum has no variant for it yet (adding one here would
/// conflict with work package G1), so the shim stores its entries through
/// the three-operand cache interface with tag 0: the cache entry then has
/// the same layout as a two-operand entry (`f`, `g` untagged, `h` = operator
/// key), and the key `ptr()` (index `0x7fffffff`) differs from every
/// `CacheOp::h()` and is never dereferenced by the garbage collector (it
/// only looks at `h` when `f` carries a three-operand tag).
const EXIST_ABSTRACT_KEY: DdNode = DdNode(0xffff_fffe);

/// `cuddCacheLookup2(manager, Cudd_bddExistAbstract, f, cube)`.
fn exist_cache_lookup(manager: &mut DdManager, f: DdNode, cube: DdNode) -> Option<DdNode> {
    manager.cudd_cache_lookup(0, f, cube, EXIST_ABSTRACT_KEY)
}

/// `cuddCacheInsert2(manager, Cudd_bddExistAbstract, f, cube, res)`.
fn exist_cache_insert(manager: &mut DdManager, f: DdNode, cube: DdNode, res: DdNode) {
    manager.cudd_cache_insert(0, f, cube, EXIST_ABSTRACT_KEY, res);
}

/// Temporary port of `Cudd_addIte`: implements ITE(f,g,h) for ADDs (`f`
/// must be a 0-1 ADD).
pub(crate) fn add_ite(dd: &mut DdManager, f: DdNode, g: DdNode, h: DdNode) -> Option<DdNode> {
    let mut res;
    loop {
        dd.reordered = 0;
        res = cudd_add_ite_recur(dd, f, g, h);
        if dd.reordered != 1 {
            break;
        }
    }
    dd.timeout_handler_check();
    res
}

/// Temporary port of `cuddAddIteRecur`.
fn cudd_add_ite_recur(dd: &mut DdManager, f: DdNode, g: DdNode, h: DdNode) -> Option<DdNode> {
    let mut g = g;
    let mut h = h;

    /* Trivial cases. */

    /* One variable cases. */
    let one = dd.dd_one();
    if f == one {
        /* ITE(1,G,H) = G */
        return Some(g);
    }
    let zero = dd.dd_zero();
    if f == zero {
        /* ITE(0,G,H) = H */
        return Some(h);
    }

    /* From now on, f is known to not be a constant. */
    add_var_to_const(f, &mut g, &mut h, one, zero);

    /* Check remaining one variable cases. */
    if g == h {
        /* ITE(F,G,G) = G */
        return Some(g);
    }

    if g == one {
        /* ITE(F,1,0) = F */
        if h == zero {
            return Some(f);
        }
    }

    let topf = dd.cudd_i(dd.index_of(f));
    let topg = dd.cudd_i(dd.index_of(g));
    let toph = dd.cudd_i(dd.index_of(h));
    let mut v = std::cmp::min(topg, toph);

    /* A shortcut: ITE(F,G,H) = (x,G,H) if F=(x,1,0), x < top(G,H). */
    if topf < v && dd.cudd_t(f) == one && dd.cudd_e(f) == zero {
        return dd.cudd_unique_inter(dd.index_of(f) as i32, g, h);
    }
    if topf < v && dd.cudd_t(f) == zero && dd.cudd_e(f) == one {
        return dd.cudd_unique_inter(dd.index_of(f) as i32, h, g);
    }

    /* Check cache. */
    if let Some(r) = dd.cudd_cache_lookup(DD_ADD_ITE_TAG, f, g, h) {
        return Some(r);
    }

    if dd.check_whether_to_give_up() {
        return None;
    }

    /* Compute cofactors. */
    let mut index = dd.index_of(f);
    let (fv, fnv);
    if topf <= v {
        v = std::cmp::min(topf, v); /* v = top_var(F,G,H) */
        fv = dd.cudd_t(f);
        fnv = dd.cudd_e(f);
    } else {
        fv = f;
        fnv = f;
    }
    let (gv, gnv);
    if topg == v {
        index = dd.index_of(g);
        gv = dd.cudd_t(g);
        gnv = dd.cudd_e(g);
    } else {
        gv = g;
        gnv = g;
    }
    let (hv, hnv);
    if toph == v {
        index = dd.index_of(h);
        hv = dd.cudd_t(h);
        hnv = dd.cudd_e(h);
    } else {
        hv = h;
        hnv = h;
    }

    /* Recursive step. */
    let t = cudd_add_ite_recur(dd, fv, gv, hv)?;
    dd.cudd_ref(t);

    let e = match cudd_add_ite_recur(dd, fnv, gnv, hnv) {
        Some(e) => e,
        None => {
            dd.recursive_deref(t);
            return None;
        }
    };
    dd.cudd_ref(e);

    let r = if t == e {
        t
    } else {
        match dd.cudd_unique_inter(index as i32, t, e) {
            Some(r) => r,
            None => {
                dd.recursive_deref(t);
                dd.recursive_deref(e);
                return None;
            }
        }
    };
    dd.cudd_deref(t);
    dd.cudd_deref(e);

    dd.cudd_cache_insert(DD_ADD_ITE_TAG, f, g, h, r);

    Some(r)
}

/// Temporary port of `addVarToConst`: replaces variables with constants if
/// possible (part of canonical form).
fn add_var_to_const(f: DdNode, gp: &mut DdNode, hp: &mut DdNode, one: DdNode, zero: DdNode) {
    let g = *gp;
    let h = *hp;

    if f == g {
        /* ITE(F,F,H) = ITE(F,1,H) = F + H */
        *gp = one;
    }

    if f == h {
        /* ITE(F,G,F) = ITE(F,G,0) = F * G */
        *hp = zero;
    }
}

/// Temporary port of `Cudd_bddExistAbstract`: existentially abstracts all
/// the variables in `cube` from `f`.
pub(crate) fn bdd_exist_abstract(manager: &mut DdManager, f: DdNode, cube: DdNode) -> Option<DdNode> {
    if !bdd_check_positive_cube(manager, cube) {
        let _ = writeln!(manager.err, "Error: Can only abstract positive cubes");
        manager.error_code = CuddErrorType::InvalidArg;
        return None;
    }

    let mut res;
    loop {
        manager.reordered = 0;
        res = cudd_bdd_exist_abstract_recur(manager, f, cube);
        if manager.reordered != 1 {
            break;
        }
    }
    manager.timeout_handler_check();
    res
}

/// Temporary port of `cuddBddExistAbstractRecur`.
fn cudd_bdd_exist_abstract_recur(manager: &mut DdManager, f: DdNode, cube: DdNode) -> Option<DdNode> {
    let one = manager.dd_one();
    let ff = f.regular();
    let mut cube = cube;

    /* Cube is guaranteed to be a cube at this point. */
    if cube == one || ff == one {
        return Some(f);
    }
    /* From now on, f and cube are non-constant. */

    /* Abstract a variable that does not appear in f. */
    while manager.perm[manager.index_of(ff) as usize] > manager.perm[manager.index_of(cube) as usize] {
        cube = manager.cudd_t(cube);
        if cube == one {
            return Some(f);
        }
    }

    /* Check the cache. */
    if manager.node(ff).ref_ != 1 {
        if let Some(res) = exist_cache_lookup(manager, f, cube) {
            return Some(res);
        }
    }

    if manager.check_whether_to_give_up() {
        return None;
    }

    /* Compute the cofactors of f. */
    let mut t = manager.cudd_t(ff);
    let mut e = manager.cudd_e(ff);
    if f != ff {
        t = t.not();
        e = e.not();
    }

    /* If the two indices are the same, so are their levels. */
    if manager.index_of(ff) == manager.index_of(cube) {
        if t == one || e == one || t == e.not() {
            return Some(one);
        }
        let ct = manager.cudd_t(cube);
        let res1 = cudd_bdd_exist_abstract_recur(manager, t, ct)?;
        if res1 == one {
            if manager.node(ff).ref_ != 1 {
                exist_cache_insert(manager, f, cube, one);
            }
            return Some(one);
        }
        manager.cudd_ref(res1);
        let res2 = match cudd_bdd_exist_abstract_recur(manager, e, ct) {
            Some(r) => r,
            None => {
                manager.iter_deref_bdd(res1);
                return None;
            }
        };
        manager.cudd_ref(res2);
        let res = match manager.cudd_bdd_and_recur(res1.not(), res2.not()) {
            Some(r) => r,
            None => {
                manager.iter_deref_bdd(res1);
                manager.iter_deref_bdd(res2);
                return None;
            }
        };
        let res = res.not();
        manager.cudd_ref(res);
        manager.iter_deref_bdd(res1);
        manager.iter_deref_bdd(res2);
        if manager.node(ff).ref_ != 1 {
            exist_cache_insert(manager, f, cube, res);
        }
        manager.cudd_deref(res);
        Some(res)
    } else {
        /* if (cuddI(manager,F->index) < cuddI(manager,cube->index)) */
        let res1 = cudd_bdd_exist_abstract_recur(manager, t, cube)?;
        manager.cudd_ref(res1);
        let res2 = match cudd_bdd_exist_abstract_recur(manager, e, cube) {
            Some(r) => r,
            None => {
                manager.iter_deref_bdd(res1);
                return None;
            }
        };
        manager.cudd_ref(res2);
        /* ITE takes care of possible complementation of res1 and of the
         ** case in which res1 == res2. */
        let v = manager.vars[manager.index_of(ff) as usize];
        let res = match manager.cudd_bdd_ite_recur(v, res1, res2) {
            Some(r) => r,
            None => {
                manager.iter_deref_bdd(res1);
                manager.iter_deref_bdd(res2);
                return None;
            }
        };
        manager.cudd_deref(res1);
        manager.cudd_deref(res2);
        if manager.node(ff).ref_ != 1 {
            exist_cache_insert(manager, f, cube, res);
        }
        Some(res)
    }
}

/// Temporary port of `bddCheckPositiveCube`: checks whether `cube` is a
/// BDD representing the product of positive literals.
fn bdd_check_positive_cube(manager: &DdManager, cube: DdNode) -> bool {
    if cube.is_complement() {
        return false;
    }
    if cube == manager.dd_one() {
        return true;
    }
    if manager.is_constant_int(cube) {
        return false;
    }
    if manager.cudd_e(cube) == manager.dd_one().not() {
        return bdd_check_positive_cube(manager, manager.cudd_t(cube));
    }
    false
}
