//! Core BDD operations: ITE and Boolean connectives, abstraction, cofactor, composition and substitution, literals, essential variables, correlation, clipping, priority / arithmetic relations, equation solving.
//!
//! Conventions shared by this module (see `AMBIGUITIES.md`):
//! * all functions are over the same `n` variables (`Tt::n()`), indices are CUDD indices;
//! * a "cube" of variables to abstract is passed as a bitmask `vars` (the set of variables
//!   of the positive cube CUDD expects, B-1);
//! * `*_limit_ok` relations take the result as `Option<&Tt>` (`None` = C's `NULL`);
//! * N-bit numbers given as arrays of variable indices `x[0..N]` have `x[0]` as the most
//!   significant bit (B-14); [`num`] evaluates them.

use crate::tt::{Cube, Tt};

// ---------------------------------------------------------------------------
// Constants and variables (cuddAPI.c, cuddBridge.c)
// ---------------------------------------------------------------------------

/// `Cudd_ReadOne` (as a BDD).
///
/// > "Returns the one constant of the manager." (src_c/cudd/cuddAPI.c:1276)
/// > "The constant 1 ... represents the constant 1 function for ADDs and BDDs."
/// > (src_c/doc/cudd.tex.in:352-357)
pub fn read_one(n: usize) -> Tt {
    Tt::one(n)
}

/// `Cudd_ReadLogicZero`.
///
/// > "Returns the logic zero constant of the manager. The logic zero constant is the
/// > complement of the one constant, and is distinct from the arithmetic zero."
/// > (src_c/cudd/cuddAPI.c:1341-1344)
pub fn read_logic_zero(n: usize) -> Tt {
    Tt::zero(n)
}

/// `Cudd_bddIthVar`.
///
/// > "Returns the BDD variable with index i." (src_c/cudd/cuddAPI.c:287)
/// > "Returns the projection function with index i." (src_c/doc/cudd.tex.in:455-456)
pub fn bdd_ith_var(n: usize, i: usize) -> Tt {
    Tt::var(n, i)
}

/// `Cudd_bddNewVar`: the index of the created variable, given the number of variables
/// `size` in the manager before the call (indices `0..size` in use).
///
/// > "Returns a new BDD variable. The new variable has an index equal to the largest
/// > previous index plus 1." (src_c/cudd/cuddAPI.c:167-170)
///
/// The returned BDD is the projection function of that index (see [`bdd_ith_var`]).
/// With no variable yet, "largest previous index plus 1" is read as 0 (B-20).
pub fn bdd_new_var(size: usize) -> usize {
    size
}

/// `Cudd_bddIsVar`.
///
/// > "Returns 1 if the given node is a BDD variable; 0 otherwise." (src_c/cudd/cuddAPI.c:230)
///
/// "BDD variable" = a projection function `x_i` (not its complement, B-21).
pub fn bdd_is_var(f: &Tt) -> bool {
    (0..f.n()).any(|i| *f == Tt::var(f.n(), i))
}

/// `Cudd_bddTransfer`: the function is unchanged (variables are matched by index, B-23).
///
/// > "Convert a BDD from a manager to another one. The orders of the variables in the two
/// > managers may be different." (src_c/cudd/cuddBridge.c:367-370)
pub fn bdd_transfer(f: &Tt) -> Tt {
    f.clone()
}

// ---------------------------------------------------------------------------
// ITE and connectives (cuddBddIte.c)
// ---------------------------------------------------------------------------

/// `Cudd_bddIte`.
///
/// > "Implements ITE(f,g,h)." (src_c/cudd/cuddBddIte.c:93)
///
/// > "This function takes three BDDs, f, g, and h, as arguments and computes
/// > f·g + f'·h." (src_c/doc/cudd.tex.in:489-490)
pub fn bdd_ite(f: &Tt, g: &Tt, h: &Tt) -> Tt {
    f.ite(g, h)
}

/// Shared relation of the `*Limit` variants: `NULL` or the unlimited result.
fn limit_ok(want: &Tt, res: Option<&Tt>) -> bool {
    res.is_none_or(|r| r == want)
}

/// `Cudd_bddIteLimit`.
///
/// > "Implements ITE(f,g,h) unless too many nodes are required. ... NULL if the
/// > intermediate result blows up or more new nodes than `limit` are required."
/// > (src_c/cudd/cuddBddIte.c:125-129)
///
/// Relation: `NULL`, or exactly ITE(f,g,h). The limit is a resource bound that the
/// spec cannot observe (B-3); the harness additionally requires success for a huge limit.
pub fn bdd_ite_limit_ok(f: &Tt, g: &Tt, h: &Tt, res: Option<&Tt>) -> bool {
    limit_ok(&bdd_ite(f, g, h), res)
}

/// `Cudd_bddIteConstant`. `res = None` stands for the special return value
/// `DD_NON_CONSTANT`.
///
/// > "Implements ITEconstant(f,g,h). ... a pointer to the resulting BDD (which may or may
/// > not be constant) or DD_NON_CONSTANT. No new nodes are created."
/// > (src_c/cudd/cuddBddIte.c:162-167)
///
/// Relation (B-2): a returned BDD is ITE(f,g,h); `DD_NON_CONSTANT` may only be returned
/// when ITE(f,g,h) is not constant.
pub fn bdd_ite_constant_ok(f: &Tt, g: &Tt, h: &Tt, res: Option<&Tt>) -> bool {
    let want = bdd_ite(f, g, h);
    match res {
        Some(r) => *r == want,
        None => want.as_const().is_none(),
    }
}

/// `Cudd_bddIntersect`.
///
/// > "Returns a function included in the intersection of f and g. The function computed
/// > (if not zero) is a witness that the intersection is not empty."
/// > (src_c/cudd/cuddBddIte.c:268-271)
///
/// Relation: `r <= f·g`, and `r` is zero only if `f·g` is zero (B-4).
pub fn bdd_intersect_ok(f: &Tt, g: &Tt, r: &Tt) -> bool {
    let fg = f.and(g);
    r.leq(&fg) && (r.is_zero() == fg.is_zero())
}

/// `Cudd_bddAnd`.
///
/// > "Computes the conjunction of two BDDs f and g." (src_c/cudd/cuddBddIte.c:302)
pub fn bdd_and(f: &Tt, g: &Tt) -> Tt {
    f.and(g)
}

/// `Cudd_bddAndLimit`.
///
/// > "Computes the conjunction of two BDDs f and g unless too many nodes are required.
/// > ... NULL if the intermediate result blows up or more new nodes than `limit` are
/// > required." (src_c/cudd/cuddBddIte.c:334-339)
///
/// Relation: `NULL` or `f·g` (B-3).
pub fn bdd_and_limit_ok(f: &Tt, g: &Tt, res: Option<&Tt>) -> bool {
    limit_ok(&bdd_and(f, g), res)
}

/// `Cudd_bddOr`.
///
/// > "Computes the disjunction of two BDDs f and g." (src_c/cudd/cuddBddIte.c:371)
pub fn bdd_or(f: &Tt, g: &Tt) -> Tt {
    f.or(g)
}

/// `Cudd_bddOrLimit`.
///
/// > "Computes the disjunction of two BDDs f and g unless too many nodes are required."
/// > (src_c/cudd/cuddBddIte.c:404-409)
///
/// Relation: `NULL` or `f+g` (B-3).
pub fn bdd_or_limit_ok(f: &Tt, g: &Tt, res: Option<&Tt>) -> bool {
    limit_ok(&bdd_or(f, g), res)
}

/// `Cudd_bddNand`.
///
/// > "Computes the NAND of two BDDs f and g." (src_c/cudd/cuddBddIte.c:442)
pub fn bdd_nand(f: &Tt, g: &Tt) -> Tt {
    f.and(g).not()
}

/// `Cudd_bddNor`.
///
/// > "Computes the NOR of two BDDs f and g." (src_c/cudd/cuddBddIte.c:475)
pub fn bdd_nor(f: &Tt, g: &Tt) -> Tt {
    f.or(g).not()
}

/// `Cudd_bddXor`.
///
/// > "Computes the exclusive OR of two BDDs f and g." (src_c/cudd/cuddBddIte.c:507)
pub fn bdd_xor(f: &Tt, g: &Tt) -> Tt {
    f.xor(g)
}

/// `Cudd_bddXnor`.
///
/// > "Computes the exclusive NOR of two BDDs f and g." (src_c/cudd/cuddBddIte.c:539)
pub fn bdd_xnor(f: &Tt, g: &Tt) -> Tt {
    f.xnor(g)
}

/// `Cudd_bddXnorLimit`.
///
/// > "Computes the exclusive NOR of two BDDs f and g unless too many nodes are required."
/// > (src_c/cudd/cuddBddIte.c:571-576)
///
/// Relation: `NULL` or `f ≡ g` (B-3).
pub fn bdd_xnor_limit_ok(f: &Tt, g: &Tt, res: Option<&Tt>) -> bool {
    limit_ok(&bdd_xnor(f, g), res)
}

/// `Cudd_bddLeq`.
///
/// > "Checks whether f is less than or equal to g. ... 1 if f is less than or equal to g;
/// > 0 otherwise." (src_c/cudd/cuddBddIte.c:608-610)
pub fn bdd_leq(f: &Tt, g: &Tt) -> bool {
    f.leq(g)
}

// ---------------------------------------------------------------------------
// Abstraction (cuddBddAbs.c, cuddAndAbs.c)
// ---------------------------------------------------------------------------

/// `Cudd_bddExistAbstract`. `vars` = the variables of the (positive) cube argument (B-1).
///
/// > "Existentially abstracts all the variables in cube from f."
/// > (src_c/cudd/cuddBddAbs.c:91)
///
/// A cube argument that is not a positive cube makes C return `NULL` (B-1); see
/// [`bdd_abstract_cube_valid`].
pub fn bdd_exist_abstract(f: &Tt, vars: u32) -> Tt {
    f.exists(vars)
}

/// Validity of the `cube` argument of `Cudd_bddExistAbstract`, `Cudd_bddExistAbstractLimit`,
/// `Cudd_bddXorExistAbstract` and `Cudd_bddUnivAbstract`: it must be a positive cube
/// (the constant 1 included). Otherwise these functions return `NULL` (B-1, from C code).
pub fn bdd_abstract_cube_valid(cube: &Tt) -> bool {
    matches!(Cube::from_tt(cube), Some(c) if c.neg == 0)
}

/// `Cudd_bddExistAbstractLimit`.
///
/// > "Existentially abstracts all the variables in cube from f. ... NULL if the
/// > intermediate result blows up or more new nodes than `limit` are required."
/// > (src_c/cudd/cuddBddAbs.c:129-133)
///
/// Relation: `NULL` or `∃vars. f` (B-3).
pub fn bdd_exist_abstract_limit_ok(f: &Tt, vars: u32, res: Option<&Tt>) -> bool {
    limit_ok(&bdd_exist_abstract(f, vars), res)
}

/// `Cudd_bddXorExistAbstract`.
///
/// > "Takes the exclusive OR of two BDDs and simultaneously abstracts the variables in
/// > cube. The variables are existentially abstracted." (src_c/cudd/cuddBddAbs.c:174-177)
pub fn bdd_xor_exist_abstract(f: &Tt, g: &Tt, vars: u32) -> Tt {
    f.xor(g).exists(vars)
}

/// `Cudd_bddUnivAbstract`.
///
/// > "Universally abstracts all the variables in cube from f."
/// > (src_c/cudd/cuddBddAbs.c:216)
pub fn bdd_univ_abstract(f: &Tt, vars: u32) -> Tt {
    f.forall(vars)
}

/// `Cudd_bddBooleanDiff`: `f|x=1 ⊕ f|x=0`.
///
/// > "Computes the boolean difference of f with respect to the variable with index x."
/// > (src_c/cudd/cuddBddAbs.c:257-258)
///
/// For an index not in the manager the result is 0 (B-5).
pub fn bdd_boolean_diff(f: &Tt, x: usize) -> Tt {
    if x >= f.n() {
        return Tt::zero(f.n());
    }
    f.cofactor(x, true).xor(&f.cofactor(x, false))
}

/// `Cudd_bddVarIsDependent`.
///
/// > "Checks whether a variable is dependent on others in a function. ... 1 if the
/// > variable is dependent; 0 otherwise." (src_c/cudd/cuddBddAbs.c:294-299)
///
/// Meaning (B-6, from C code): on the on-set of `f`, `x_i` is a function of the other
/// variables, i.e. `f|x_i=1 · f|x_i=0 = 0`. (So the constant 0 yields 1.)
pub fn bdd_var_is_dependent(f: &Tt, i: usize) -> bool {
    f.cofactor(i, true).and(&f.cofactor(i, false)).is_zero()
}

/// `Cudd_bddAndAbstract`.
///
/// > "Takes the AND of two BDDs and simultaneously abstracts the variables in cube. The
/// > variables are existentially abstracted." (src_c/cudd/cuddAndAbs.c:89-92)
///
/// The cube must be a positive cube; C does not validate it (B-1).
pub fn bdd_and_abstract(f: &Tt, g: &Tt, vars: u32) -> Tt {
    f.and(g).exists(vars)
}

/// `Cudd_bddAndAbstractLimit`.
///
/// > "Takes the AND of two BDDs and simultaneously abstracts variables unless too many
/// > nodes are needed. ... if the number of new nodes created exceeds limit, this
/// > function returns NULL." (src_c/cudd/cuddAndAbs.c:125-132)
///
/// Relation: `NULL` or `∃vars. f·g` (B-3).
pub fn bdd_and_abstract_limit_ok(f: &Tt, g: &Tt, vars: u32, res: Option<&Tt>) -> bool {
    limit_ok(&bdd_and_abstract(f, g, vars), res)
}

// ---------------------------------------------------------------------------
// Cofactors and cube checks (cuddCof.c)
// ---------------------------------------------------------------------------

/// `Cudd_Cofactor`: the generalized cofactor of `f` with respect to the cube `g`.
///
/// > "Computes the cofactor of f with respect to g. g must be the BDD or the ADD of a
/// > cube." (src_c/cudd/cuddCof.c:91-93)
///
/// The result does not depend on the variables of the cube. For `g = 0` C returns `NULL`
/// ("Invalid restriction 1"); for non-cube `g` the result is unspecified (B-7).
pub fn cofactor(f: &Tt, g: &Cube) -> Tt {
    f.cofactor_cube(g)
}

/// `Cudd_CheckCube`.
///
/// > "Checks whether g is the BDD of a cube. The constant 1 is a valid cube, but all
/// > other constant functions cause cuddCheckCube to return 0."
/// > (src_c/cudd/cuddCof.c:129-132)
pub fn check_cube(g: &Tt) -> bool {
    Cube::from_tt(g).is_some()
}

/// `Cudd_VarsAreSymmetric`: `f|x_i=1,x_j=0 = f|x_i=0,x_j=1`. Indices `>= n` denote
/// variables `f` does not depend on.
///
/// > "Checks whether two variables are symmetric in a BDD. ... 1 if the variables are
/// > symmetric; 0 if they are not." (src_c/cudd/cuddCof.c:165-167)
///
/// "Symmetric" is classical (non-equivalence) symmetry (B-8, from C code).
pub fn vars_are_symmetric(f: &Tt, i: usize, j: usize) -> bool {
    if i == j {
        return true;
    }
    let n = f.n();
    let cof = |v: usize, b: bool, t: &Tt| if v < n { t.cofactor(v, b) } else { t.clone() };
    let a = cof(j, false, &cof(i, true, f));
    let b = cof(j, true, &cof(i, false, f));
    a == b
}

// ---------------------------------------------------------------------------
// Composition and variable substitution (cuddCompose.c)
// ---------------------------------------------------------------------------

/// `Cudd_bddCompose`: `f[x_v := g]`.
///
/// > "Substitutes g for x_v in the BDD for f. v is the index of the variable to be
/// > substituted." (src_c/cudd/cuddCompose.c:102-104)
///
/// `v` outside the manager makes C return `NULL` (B-9).
pub fn bdd_compose(f: &Tt, g: &Tt, v: usize) -> Tt {
    f.compose(v, g)
}

/// `Cudd_bddPermute`: `result(m) = f(m')` with `m'_i = m_{permut[i]}`.
///
/// > "Given a permutation in array permut, creates a new BDD with permuted variables.
/// > There should be an entry in array permut for each variable in the manager. The
/// > i-th entry of permut holds the index of the variable that is to substitute the
/// > i-th variable." (src_c/cudd/cuddCompose.c:276-279)
pub fn bdd_permute(f: &Tt, permut: &[usize]) -> Tt {
    assert_eq!(permut.len(), f.n());
    Tt::from_fn(f.n(), |m| {
        let mp = (0..f.n()).filter(|&i| m >> permut[i] & 1 == 1).fold(0u32, |a, i| a | 1 << i);
        f.get(mp)
    })
}

/// `Cudd_SetVarMap`: the variable map it registers, as a permutation array for
/// [`bdd_permute`] (`map[i]` = index substituted for `x_i`).
///
/// > "Registers with the manager a variable mapping described by two sets of variables.
/// > ... The two sets of variables (x and y) must have the same size (x and y). ... The
/// > two sets of variables are normally disjoint, but this restriction is not imposeded
/// > by the function." (src_c/cudd/cuddCompose.c:356-366)
///
/// The mapping is a *swap* `x[k] <-> y[k]`, applied in order `k = 0..` (later pairs
/// override earlier ones), identity elsewhere (B-10, from C code).
pub fn set_var_map(n: usize, x: &[usize], y: &[usize]) -> Vec<usize> {
    assert_eq!(x.len(), y.len());
    let mut map: Vec<usize> = (0..n).collect();
    for (&a, &b) in x.iter().zip(y) {
        map[a] = b;
        map[b] = a;
    }
    map
}

/// `Cudd_bddVarMap`: `f` with variables renamed by the registered map `map`
/// (see [`set_var_map`]).
///
/// > "Remaps the variables of a BDD using the default variable map. A typical use of
/// > this function is to swap two sets of variables. The variable map must be registered
/// > with Cudd_SetVarMap." (src_c/cudd/cuddCompose.c:319-322)
pub fn bdd_var_map(f: &Tt, map: &[usize]) -> Tt {
    bdd_permute(f, map)
}

/// `Cudd_bddSwapVariables`.
///
/// > "Swaps two sets of variables of the same size (x and y) in the BDD f. The size is
/// > given by n. The two sets of variables are assumed to be disjoint."
/// > (src_c/cudd/cuddCompose.c:413-417)
pub fn bdd_swap_variables(f: &Tt, x: &[usize], y: &[usize]) -> Tt {
    bdd_permute(f, &set_var_map(f.n(), x, y))
}

/// `Cudd_bddAdjPermuteX`: swaps `x[3k]` and `x[3k+1]` for every complete triple
/// `x[3k], x[3k+1], x[3k+2]` of the array (B-11, from C code).
///
/// > "Rearranges a set of variables in the BDD B. The size of the set is given by n. This
/// > procedure is intended for the `randomization' of the priority functions."
/// > (src_c/cudd/cuddCompose.c:461-464)
pub fn bdd_adj_permute_x(f: &Tt, x: &[usize]) -> Tt {
    let mut map: Vec<usize> = (0..f.n()).collect();
    let mut i = 0;
    while i + 2 < x.len() {
        map[x[i]] = x[i + 1];
        map[x[i + 1]] = x[i];
        i += 3;
    }
    bdd_permute(f, &map)
}

/// `Cudd_bddVectorCompose`: simultaneous substitution `f[x_i := vector[i]]`.
///
/// > "Given a vector of BDDs, creates a new BDD by substituting the BDDs for the variables
/// > of the BDD f. There should be an entry in vector for each variable in the manager.
/// > ... This function implements simultaneous composition."
/// > (src_c/cudd/cuddCompose.c:748-753)
pub fn bdd_vector_compose(f: &Tt, vector: &[Tt]) -> Tt {
    assert_eq!(vector.len(), f.n());
    Tt::from_fn(f.n(), |m| {
        let mp = (0..f.n()).filter(|&i| vector[i].get(m)).fold(0u32, |a, i| a | 1 << i);
        f.get(mp)
    })
}

// ---------------------------------------------------------------------------
// Literal sets, essential variables, clauses (cuddLiteral.c, cuddEssent.c)
// ---------------------------------------------------------------------------

/// `Cudd_bddLiteralSetIntersection`: the literals common to both cubes.
///
/// > "Computes the intesection of two sets of literals represented as BDDs. Each set is
/// > represented as a cube of the literals in the set. The empty set is represented by
/// > the constant 1. No variable can be simultaneously present in both phases in a set."
/// > (src_c/cudd/cuddLiteral.c:86-91)
pub fn bdd_literal_set_intersection(f: &Cube, g: &Cube) -> Cube {
    Cube { pos: f.pos & g.pos, neg: f.neg & g.neg }
}

/// `Cudd_FindEssential`: the cube of all literals implied by `f`.
///
/// > "Returns the cube of the essential variables. A positive literal means that the
/// > variable must be set to 1 for the function to be 1. A negative literal means that
/// > the variable must be set to 0 for the function to be 1."
/// > (src_c/cudd/cuddEssent.c:161-164)
///
/// For the constant 0 (where every literal is vacuously implied) the result is the
/// empty cube 1 (B-12, from C code).
pub fn find_essential(f: &Tt) -> Cube {
    if f.is_zero() {
        return Cube::default();
    }
    let n = f.n();
    let mut c = Cube::default();
    for i in 0..n {
        if f.leq(&Tt::var(n, i)) {
            c.pos |= 1 << i;
        } else if f.leq(&Tt::var(n, i).not()) {
            c.neg |= 1 << i;
        }
    }
    c
}

/// `Cudd_bddIsVarEssential`: `f <= x_id` (phase 1) or `f <= x_id'` (phase 0).
///
/// > "Determines whether a given variable is essential with a given phase in a BDD. ...
/// > Returns 1 if phase == 1 and f-->x_id, or if phase == 0 and f-->x_id'."
/// > (src_c/cudd/cuddEssent.c:193-197)
pub fn bdd_is_var_essential(f: &Tt, id: usize, phase: bool) -> bool {
    f.leq(&Tt::literal(f.n(), id, phase))
}

/// A one- or two-literal clause. A literal is `(index, positive)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Clause {
    /// First literal.
    pub a: (usize, bool),
    /// Second literal (`None` for a one-literal clause).
    pub b: Option<(usize, bool)>,
}

impl Clause {
    /// The clause as a Boolean function of `n` variables.
    pub fn to_tt(&self, n: usize) -> Tt {
        let l = |(i, p): (usize, bool)| Tt::literal(n, i, p);
        match self.b {
            None => l(self.a),
            Some(b) => l(self.a).or(&l(b)),
        }
    }
}

/// `Cudd_FindTwoLiteralClauses` (+ `Cudd_ReadIthClause` to enumerate them).
///
/// > "Returns the one- and two-literal clauses of a DD. For a constant DD, the empty set
/// > of clauses is returned. This is obviously correct for a non-zero constant. For the
/// > constant zero, it is based on the assumption that only those clauses containing
/// > variables in the support of the function are considered."
/// > (src_c/cudd/cuddEssent.c:228-233)
///
/// Relation (B-13): every clause is implied by `f` and mentions only (distinct) support
/// variables; every implied one-literal clause over the support is listed; every implied
/// two-literal clause over the support is listed unless one of its literals is itself
/// a listed (implied) one-literal clause. Constants give the empty list.
pub fn find_two_literal_clauses_ok(f: &Tt, clauses: &[Clause]) -> bool {
    let n = f.n();
    let supp = f.support();
    if f.as_const().is_some() {
        return clauses.is_empty();
    }
    let in_supp = |(i, _): (usize, bool)| i < n && supp >> i & 1 == 1;
    for c in clauses {
        if !in_supp(c.a) || c.b.is_some_and(|b| !in_supp(b) || b.0 == c.a.0) || !f.leq(&c.to_tt(n)) {
            return false;
        }
    }
    let has = |c: &Clause| {
        clauses.iter().any(|d| {
            d == c || (d.b.is_some() && c.b.is_some() && d.a == c.b.unwrap() && d.b == Some(c.a))
        })
    };
    let vars: Vec<usize> = (0..n).filter(|&i| supp >> i & 1 == 1).collect();
    let mut units = Vec::new();
    for &i in &vars {
        for p in [true, false] {
            let c = Clause { a: (i, p), b: None };
            if f.leq(&c.to_tt(n)) {
                if !has(&c) {
                    return false;
                }
                units.push((i, p));
            }
        }
    }
    for (k, &i) in vars.iter().enumerate() {
        for &j in &vars[k + 1..] {
            for p in [true, false] {
                for q in [true, false] {
                    let c = Clause { a: (i, p), b: Some((j, q)) };
                    if units.contains(&(i, p)) || units.contains(&(j, q)) {
                        continue;
                    }
                    if f.leq(&c.to_tt(n)) && !has(&c) {
                        return false;
                    }
                }
            }
        }
    }
    true
}

// ---------------------------------------------------------------------------
// Correlation (cuddBddCorr.c)
// ---------------------------------------------------------------------------

/// `Cudd_bddCorrelation`: fraction of minterms where `f` and `g` agree.
///
/// > "Computes the correlation of f and g. If f == g, their correlation is 1. If f == g',
/// > their correlation is 0. ... the fraction of minterms in the ON-set of the EXNOR of
/// > f and g." (src_c/cudd/cuddBddCorr.c:103-109)
pub fn bdd_correlation(f: &Tt, g: &Tt) -> f64 {
    f.xnor(g).count() as f64 / f.size() as f64
}

/// `Cudd_bddCorrelationWeights`: `P[f = g]` for independent inputs with
/// `P[x_i = 1] = prob[i]`.
///
/// > "Computes the correlation of f and g for given input probabilities. On input,
/// > prob\[i\] is supposed to contain the probability of the i-th input variable to be 1.
/// > If f == g, their correlation is 1. If f == g', their correlation is 0. The
/// > correlation of f and the constant one gives the probability of f. ... the
/// > probability that f and g have the same value." (src_c/cudd/cuddBddCorr.c:140-148)
pub fn bdd_correlation_weights(f: &Tt, g: &Tt, prob: &[f64]) -> f64 {
    assert_eq!(prob.len(), f.n());
    f.xnor(g)
        .minterms()
        .map(|m| (0..f.n()).map(|i| if m >> i & 1 == 1 { prob[i] } else { 1.0 - prob[i] }).product::<f64>())
        .sum()
}

// ---------------------------------------------------------------------------
// Arithmetic relations and priority functions (cuddPriority.c)
// ---------------------------------------------------------------------------

/// The value of the N-bit number `x[0] x[1] ... x[N-1]` (`x[0]` most significant)
/// under minterm `m` (B-14).
pub fn num(m: u32, x: &[usize]) -> u64 {
    x.iter().fold(0u64, |a, &v| (a << 1) | (m >> v & 1) as u64)
}

/// `Cudd_Xgty`: `x > y`. (`z` is unused by C and omitted here.)
///
/// > "Generates a BDD for the function x > y. Both x and y are N-bit numbers,
/// > x\[0\] x\[1\] ... x\[N-1\] and y\[0\] y\[1\] ... y\[N-1\], with 0 the most significant bit. ...
/// > Argument z is not used by Cudd_Xgty" (src_c/cudd/cuddPriority.c:222-231)
pub fn xgty(n: usize, x: &[usize], y: &[usize]) -> Tt {
    Tt::from_fn(n, |m| num(m, x) > num(m, y))
}

/// `Cudd_Xeqy`: `x == y`.
///
/// > "Generates a BDD for the function x==y. Both x and y are N-bit numbers, x\[0\] x\[1\]
/// > ... x\[N-1\] and y\[0\] y\[1\] ... y\[N-1\]." (src_c/cudd/cuddPriority.c:289-293)
pub fn xeqy(n: usize, x: &[usize], y: &[usize]) -> Tt {
    Tt::from_fn(n, |m| num(m, x) == num(m, y))
}

/// `d(a,b) = Σ |a_i - b_i| 2^{N-i-1}` = the number `a XOR b`.
fn dist(m: u32, a: &[usize], b: &[usize]) -> u64 {
    num(m, a) ^ num(m, b)
}

/// `Cudd_Dxygtdxz`: `d(x,y) > d(x,z)`.
///
/// > "Generates a BDD for the function d(x,y) > d(x,z); x, y, and z are N-bit numbers,
/// > ... with 0 the most significant bit. The distance d(x,y) is defined as:
/// > \sum_{i=0}^{N-1}(|x_i - y_i| \cdot 2^{N-i-1})." (src_c/cudd/cuddPriority.c:430-438)
pub fn dxygtdxz(n: usize, x: &[usize], y: &[usize], z: &[usize]) -> Tt {
    Tt::from_fn(n, |m| dist(m, x, y) > dist(m, x, z))
}

/// `Cudd_Dxygtdyz`: `d(x,y) > d(y,z)`.
///
/// > "Generates a BDD for the function d(x,y) > d(y,z); ... The distance d(x,y) is
/// > defined as: \sum_{i=0}^{N-1}(|x_i - y_i| \cdot 2^{N-i-1})."
/// > (src_c/cudd/cuddPriority.c:556-564)
pub fn dxygtdyz(n: usize, x: &[usize], y: &[usize], z: &[usize]) -> Tt {
    Tt::from_fn(n, |m| dist(m, x, y) > dist(m, y, z))
}

/// `Cudd_Inequality`: `x - y >= c` (integer arithmetic).
///
/// > "Generates a BDD for the function x - y ≥ c. Both x and y are N-bit numbers, ...
/// > with 0 the most significant bit." (src_c/cudd/cuddPriority.c:682-686)
///
/// With `N = 0` both numbers are 0, so the result is the constant `0 >= c` (B-19).
pub fn inequality(n: usize, c: i64, x: &[usize], y: &[usize]) -> Tt {
    Tt::from_fn(n, |m| num(m, x) as i64 - num(m, y) as i64 >= c)
}

/// `Cudd_Disequality`: `x - y != c`.
///
/// > "Generates a BDD for the function x - y != c. Both x and y are N-bit numbers, ...
/// > with 0 the most significant bit." (src_c/cudd/cuddPriority.c:869-873)
pub fn disequality(n: usize, c: i64, x: &[usize], y: &[usize]) -> Tt {
    Tt::from_fn(n, |m| num(m, x) as i64 - num(m, y) as i64 != c)
}

/// `Cudd_bddInterval`: `lower <= x <= upper`, bounds truncated to N bits.
///
/// > "Generates a BDD for the function lowerB ≤ x ≤ upperB, where x is an N-bit number,
/// > x\[0\] x\[1\] ... x\[N-1\], with 0 the most significant bit (important!). The number of
/// > variables N should be sufficient to represent the bounds; otherwise, the bounds are
/// > truncated to their N least significant bits." (src_c/cudd/cuddPriority.c:1056-1062)
pub fn bdd_interval(n: usize, x: &[usize], lower: u32, upper: u32) -> Tt {
    let mask = if x.len() >= 32 { u32::MAX } else { (1u32 << x.len()) - 1 };
    let (lo, hi) = ((lower & mask) as u64, (upper & mask) as u64);
    Tt::from_fn(n, |m| (lo..=hi).contains(&num(m, x)))
}

/// `Cudd_CProjection`: the compatible projection of `r` w.r.t. the cube `y`.
///
/// > "Computes the compatible projection of relation R with respect to cube Y."
/// > (src_c/cudd/cuddPriority.c:1139-1140)
///
/// Definition (B-15, from C code and the cited literature): the variables of `y` are the
/// "y" variables, all others are "x". For each x with some `r(x,y)`, keep exactly one y:
/// the one closest to the reference minterm given by the cube's phases, where distance
/// gives the y variable at the highest level (in `order`) the largest weight
/// (i.e. lexicographic comparison of `y XOR ref` along the order).
pub fn c_projection(r: &Tt, y: &Cube, order: &[usize]) -> Tt {
    let n = r.n();
    let yvars: Vec<usize> = order.iter().copied().filter(|&v| y.vars() >> v & 1 == 1).collect();
    let ymask = y.vars();
    let refm = y.pos;
    let key = |m: u32| num(m ^ refm, &yvars);
    Tt::from_fn(n, |m| {
        if !r.get(m) {
            return false;
        }
        let x = m & !ymask;
        // the selected y for this x: minimal key among r-minterms with the same x part
        let best = (0..(1u32 << n))
            .filter(|&k| k & !ymask == x && r.get(k))
            .min_by_key(|&k| key(k))
            .unwrap();
        best == m
    })
}

/// `Cudd_PrioritySelect` with an explicit priority function `pi(x,y,z)`:
/// `r(x,y) · ¬∃z (r(x,z) · pi(x,y,z))` (B-16, from C code).
///
/// > "Selects pairs from a relation R(x,y) (given as a BDD) in such a way that a given x
/// > appears in one pair only. Uses a priority function to determine which y should be
/// > paired to a given x. ... calling Cudd_PrioritySelect with Cudd_Xgty as Pifunc
/// > produces the same result as calling Cudd_CProjection with the all-zero minterm as
/// > reference minterm." (src_c/cudd/cuddPriority.c:94-112)
///
/// `Pifunc` is called as `Pifunc(dd, n, x, y, z)`; for `Cudd_Xgty(dd, N, z, x, y)` this
/// yields `pi = [y > z]` (see [`xgty`]).
pub fn priority_select(r: &Tt, y: &[usize], z: &[usize], pi: &Tt) -> Tt {
    let rxz = bdd_swap_variables(r, y, z);
    let zmask = z.iter().fold(0u32, |a, &v| a | 1 << v);
    r.and(&rxz.and(pi).exists(zmask).not())
}

/// `Cudd_MinHammingDist`: `min(upper, min_{a ∈ f} ham(a, minterm))`
/// (`upper` when `f = 0`, B-22).
///
/// > "Returns the minimum Hamming distance between the minterms of a function f and a
/// > reference minterm. ... the minterm is given as an array of integers, one for each
/// > variable in the manager. ... the minimum distance if it is less than the upper
/// > bound; the upper bound if the minimum distance is at least as large"
/// > (src_c/cudd/cuddPriority.c:1256-1262)
pub fn min_hamming_dist(f: &Tt, minterm: u32, upper: i32) -> i32 {
    let d = f.minterms().map(|a| (a ^ minterm).count_ones() as i32).min();
    match d {
        Some(d) if d < upper => d,
        _ => upper,
    }
}

/// Minimum Hamming distance between the minterms of `f` and `g` (`None` if one is 0).
pub fn hamming_distance_between(f: &Tt, g: &Tt) -> Option<u32> {
    f.minterms().flat_map(|a| g.minterms().map(move |b| (a ^ b).count_ones())).min()
}

/// `Cudd_bddClosestCube`.
///
/// > "Finds a cube of f at minimum Hamming distance from the minterms of g. All the
/// > minterms of the cube are at the minimum distance. If the distance is 0, the cube
/// > belongs to the intersection of f and g. ... The distance is returned as a side
/// > effect." (src_c/cudd/cuddPriority.c:1297-1305)
///
/// Relation, for non-zero `f` and `g` (B-17): `distance` is the minimum distance between
/// `f` and `g`; `cube` is a cube contained in `f`; every minterm of `cube` is at distance
/// `distance` from `g`.
pub fn bdd_closest_cube_ok(f: &Tt, g: &Tt, cube: &Tt, distance: i32) -> bool {
    let Some(d) = hamming_distance_between(f, g) else {
        return true; // unspecified for f = 0 or g = 0
    };
    distance as u32 == d
        && Cube::from_tt(cube).is_some()
        && cube.leq(f)
        && cube.minterms().all(|a| g.minterms().map(|b| (a ^ b).count_ones()).min() == Some(d))
}

// ---------------------------------------------------------------------------
// Boolean equations (cuddSolve.c)
// ---------------------------------------------------------------------------

/// `Cudd_VerifySol`: `F` with `G[j]` substituted for `x_{yIndex[j]}`, one at a time for
/// `j = n-1 down to 0` (B-18, from C code).
///
/// > "Checks the solution of F(x,y) = 0. This procedure substitutes the solution
/// > components for the unknowns of F and returns the resulting BDD for F."
/// > (src_c/cudd/cuddSolve.c:137-140)
pub fn verify_sol(f: &Tt, g: &[Tt], y_index: &[usize]) -> Tt {
    let mut r = f.clone();
    for j in (0..g.len()).rev() {
        r = r.compose(y_index[j], &g[j]);
    }
    r
}

/// `Cudd_SolveEqn`: solving `F(x,y) = 0` for the unknowns `y` (the variables of the
/// positive cube `yvars`).
///
/// > "Implements the solution of F(x,y) = 0. The return value is the consistency
/// > condition. The y variables are the unknowns and the remaining variables are the
/// > parameters. Cudd_SolveEqn allocates an array and fills it with the indices of the
/// > unknowns. ... The solution is returned in G; the indices of the y variables are
/// > returned in yIndex." (src_c/cudd/cuddSolve.c:88-98)
///
/// Relation (B-18): `y_index` lists the variables of `yvars` from the top of the order
/// down; the returned "consistency condition" is `∀y F` (the equation is solvable at x
/// iff it is 0 there); `G` solves the equation wherever it is solvable:
/// `verify_sol(F, G, y_index) <= ∀y F` (equality follows since `∀y F <= F(x, anything)`).
pub fn solve_eqn_ok(f: &Tt, yvars: u32, order: &[usize], consistency: &Tt, g: &[Tt], y_index: &[usize]) -> bool {
    let want_idx: Vec<usize> = order.iter().copied().filter(|&v| yvars >> v & 1 == 1).collect();
    let cons = f.forall(yvars);
    y_index == want_idx.as_slice()
        && g.len() == want_idx.len()
        && *consistency == cons
        && verify_sol(f, g, y_index).leq(&cons)
}
