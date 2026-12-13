//! ADD operations: apply operators, abstraction, ITE, negation/rounding, Walsh / residue, matrix operations, ADD<->BDD conversion, ADD composition.
//!
//! Conventions of this module (see `AMBIGUITIES.md`, IDs `A-n`):
//! * every ADD is an [`AddFn`] over the manager's `n` variables; BDD results are [`Tt`]s;
//! * apply operators act pointwise on the discriminants: the value of the result at a
//!   minterm is the operator's *terminal case* applied to the two leaf values reached by
//!   that minterm (the identities C checks on whole diagrams, e.g. `F == G` in
//!   `Cudd_addMinus`, also hold pointwise, so they are part of the terminal rule) (A-1);
//! * the "cube" of an abstraction is a 0-1 ADD; it must be a positive cube, else the
//!   result is `None` (C's `NULL`) (A-2);
//! * arrays of variables (`x`, `y`, `z`, ...) are passed as slices of variable indices;
//! * operations whose result depends on the variable order take `order`
//!   (`order[level] = index`).

use crate::addfn::{approx_eq_f64, AddFn};
use crate::tt::{Cube, Tt};

/// CUDD's default `epsilon` (`Cudd_ReadEpsilon` after `Cudd_Init`).
///
/// > "Epsilon: This constant, initially set to 10^-12, is used in comparing floating point
/// > values for equality." (src_c/doc/cudd.tex.in:385-386)
pub const DEFAULT_EPSILON: f64 = 1e-12;

/// The values an implementation with constant-identification tolerance `epsilon` can
/// represent: every discriminant whose magnitude is below `epsilon` is 0 (A-1;
/// `cuddUniqueConst`, src_c/cudd/cuddTable.c:1542-1544). Spec results are compared after
/// applying this map.
pub fn flush_epsilon(f: &AddFn, epsilon: f64) -> AddFn {
    f.map(|v| if v.abs() < epsilon { 0.0 } else { v })
}

// ---------------------------------------------------------------------------
// Variables and constants (cuddAPI.c)
// ---------------------------------------------------------------------------

/// `Cudd_addIthVar`.
///
/// > "Returns the ADD variable with index i." (src_c/cudd/cuddAPI.c:247)
///
/// > "An ADD variable differs from a BDD variable because it points to the arithmetic
/// > zero, instead of having a complement pointer to 1." (src_c/cudd/cuddAPI.c:250-252)
///
/// So the function is 1 where `x_i = 1` and 0 elsewhere.
pub fn add_ith_var(n: usize, i: usize) -> AddFn {
    AddFn::var(n, i)
}

/// `Cudd_addNewVar`: returns `(index, function)` of the new variable, given that the
/// manager had `n` variables (indices `0..n`) before the call; the function is over
/// `n + 1` variables.
///
/// > "Returns a new ADD variable." (src_c/cudd/cuddAPI.c:89)
///
/// > "The new variable has an index equal to the largest previous index plus 1."
/// > (src_c/cudd/cuddAPI.c:91-92)
pub fn add_new_var(n: usize) -> (usize, AddFn) {
    (n, AddFn::var(n + 1, n))
}

/// `Cudd_addNewVarAtLevel`: as [`add_new_var`]; additionally the new variable is at
/// `level` in the order (clamped to the number of levels, A-24).
///
/// > "The new variable has an index equal to the largest previous index plus 1 and is
/// > positioned at the specified level in the order." (src_c/cudd/cuddAPI.c:130-131)
pub fn add_new_var_at_level(n: usize, level: usize) -> (usize, AddFn, usize) {
    (n, AddFn::var(n + 1, n), level.min(n))
}

/// `Cudd_addConst`.
///
/// > "Returns the ADD for constant c." (src_c/cudd/cuddAPI.c:519)
pub fn add_const(n: usize, c: f64) -> AddFn {
    AddFn::constant(n, c)
}

// ---------------------------------------------------------------------------
// Abstraction (cuddAddAbs.c)
// ---------------------------------------------------------------------------

/// The set of variables of a positive cube given as a 0-1 ADD, or `None` if `cube` is not
/// the 0-1 ADD of a conjunction of positive literals (the constant 1 is the empty cube).
pub fn add_positive_cube_vars(cube: &AddFn) -> Option<u32> {
    let t = cube.as_01()?;
    let c = Cube::from_tt(&t)?;
    if c.neg == 0 {
        Some(c.pos)
    } else {
        None
    }
}

fn fold_abstract(f: &AddFn, vars: u32, op: impl Fn(f64, f64) -> f64) -> AddFn {
    let mut r = f.clone();
    for i in 0..f.n() {
        if vars >> i & 1 == 1 {
            r = r.cofactor(i, true).zip(&r.cofactor(i, false), &op);
        }
    }
    r
}

/// `Cudd_addExistAbstract`.
///
/// > "Existentially Abstracts all the variables in cube from f." (src_c/cudd/cuddAddAbs.c:89)
///
/// > "Abstracts all the variables in cube from f by summing over all possible values
/// > taken by the variables." (src_c/cudd/cuddAddAbs.c:91-92)
///
/// `None` if `cube` is not a positive cube (A-2).
pub fn add_exist_abstract(f: &AddFn, cube: &AddFn) -> Option<AddFn> {
    let vars = add_positive_cube_vars(cube)?;
    Some(fold_abstract(f, vars, add_plus_val))
}

/// `Cudd_addUnivAbstract`.
///
/// > "Universally Abstracts all the variables in cube from f." (src_c/cudd/cuddAddAbs.c:129)
///
/// > "Abstracts all the variables in cube from f by taking the product over all possible
/// > values taken by the variable." (src_c/cudd/cuddAddAbs.c:131-132)
///
/// `None` if `cube` is not a positive cube (A-2).
pub fn add_univ_abstract(f: &AddFn, cube: &AddFn) -> Option<AddFn> {
    let vars = add_positive_cube_vars(cube)?;
    Some(fold_abstract(f, vars, add_times_val))
}

/// `Cudd_addOrAbstract` (for 0-1 `f`).
///
/// > "Disjunctively abstracts all the variables in cube from the 0-1 ADD f."
/// > (src_c/cudd/cuddAddAbs.c:169-170)
///
/// > "Abstracts all the variables in cube from the 0-1 ADD f by taking the disjunction
/// > over all possible values taken by the variables." (src_c/cudd/cuddAddAbs.c:172-174)
///
/// `None` if `cube` is not a positive cube (A-2).
pub fn add_or_abstract(f: &AddFn, cube: &AddFn) -> Option<AddFn> {
    let vars = add_positive_cube_vars(cube)?;
    Some(fold_abstract(f, vars, |a, b| if a == 1.0 || b == 1.0 { 1.0 } else { 0.0 }))
}

// ---------------------------------------------------------------------------
// Apply and its operators (cuddAddApply.c)
// ---------------------------------------------------------------------------

/// `Cudd_addApply` with an arbitrary pointwise operator on discriminants.
///
/// > "Applies op to the corresponding discriminants of f and g." (src_c/cudd/cuddAddApply.c:87)
pub fn add_apply(op: impl Fn(f64, f64) -> f64, f: &AddFn, g: &AddFn) -> AddFn {
    f.zip(g, op)
}

/// `Cudd_addMonadicApply` with an arbitrary pointwise operator.
///
/// > "Applies op to the discriminants of f." (src_c/cudd/cuddAddApply.c:680)
pub fn add_monadic_apply(op: impl Fn(f64) -> f64, f: &AddFn) -> AddFn {
    f.map(op)
}

/// Terminal rule of `Cudd_addPlus`.
pub fn add_plus_val(a: f64, b: f64) -> f64 {
    a + b
}
/// `Cudd_addApply(Cudd_addPlus)`.
///
/// > "Integer and floating point addition." (src_c/cudd/cuddAddApply.c:122)
/// > "f+g" (src_c/cudd/cuddAddApply.c:124)
pub fn add_plus(f: &AddFn, g: &AddFn) -> AddFn {
    f.zip(g, add_plus_val)
}

/// Terminal rule of `Cudd_addTimes`: a zero operand gives 0 (also against infinities, A-3).
pub fn add_times_val(a: f64, b: f64) -> f64 {
    if a == 0.0 || b == 0.0 {
        0.0
    } else {
        a * b
    }
}
/// `Cudd_addApply(Cudd_addTimes)`.
///
/// > "Integer and floating point multiplication." (src_c/cudd/cuddAddApply.c:159)
/// > "This function can be used also to take the AND of two 0-1 ADDs."
/// > (src_c/cudd/cuddAddApply.c:161-162) "f * g" (src_c/cudd/cuddAddApply.c:164)
pub fn add_times(f: &AddFn, g: &AddFn) -> AddFn {
    f.zip(g, add_times_val)
}

/// `Cudd_addApply(Cudd_addThreshold)`.
///
/// > "f if f≥g; 0 if f<g." (src_c/cudd/cuddAddApply.c:200)
pub fn add_threshold(f: &AddFn, g: &AddFn) -> AddFn {
    f.zip(g, |a, b| if a >= b { a } else { 0.0 })
}

/// `Cudd_addApply(Cudd_addSetNZ)`.
///
/// > "This operator sets f to the value of g wherever g != 0." (src_c/cudd/cuddAddApply.c:234)
pub fn add_set_nz(f: &AddFn, g: &AddFn) -> AddFn {
    f.zip(g, |a, b| if b != 0.0 { b } else { a })
}

/// `Cudd_addApply(Cudd_addDivide)`. A zero dividend gives 0 (also `0/0`), A-4.
///
/// > "Integer and floating point division." (src_c/cudd/cuddAddApply.c:262)
/// > "f / g" (src_c/cudd/cuddAddApply.c:264)
pub fn add_divide(f: &AddFn, g: &AddFn) -> AddFn {
    f.zip(g, |a, b| if a == 0.0 { 0.0 } else { a / b })
}

/// `Cudd_addApply(Cudd_addMinus)`. Equal operands give 0 (also `∞ - ∞`), A-3.
///
/// > "Integer and floating point subtraction." (src_c/cudd/cuddAddApply.c:297)
/// > "f - g" (src_c/cudd/cuddAddApply.c:299)
pub fn add_minus(f: &AddFn, g: &AddFn) -> AddFn {
    f.zip(g, |a, b| if a == b { 0.0 } else { a - b })
}

/// `Cudd_addApply(Cudd_addMinimum)`.
///
/// > "Integer and floating point min." (src_c/cudd/cuddAddApply.c:331)
/// > "min(f,g)" (src_c/cudd/cuddAddApply.c:335)
pub fn add_minimum(f: &AddFn, g: &AddFn) -> AddFn {
    f.zip(g, |a, b| if a <= b { a } else { b })
}

/// `Cudd_addApply(Cudd_addMaximum)`.
///
/// > "Integer and floating point max." (src_c/cudd/cuddAddApply.c:376)
/// > "max(f,g)" (src_c/cudd/cuddAddApply.c:380)
pub fn add_maximum(f: &AddFn, g: &AddFn) -> AddFn {
    f.zip(g, |a, b| if a >= b { a } else { b })
}

/// `Cudd_addApply(Cudd_addOneZeroMaximum)`.
///
/// > "Returns 1 if f > g and 0 otherwise." (src_c/cudd/cuddAddApply.c:421)
pub fn add_one_zero_maximum(f: &AddFn, g: &AddFn) -> AddFn {
    f.zip(g, |a, b| if a > b { 1.0 } else { 0.0 })
}

/// `Cudd_addApply(Cudd_addDiff)`.
///
/// > "Returns plusinfinity if f=g; returns min(f,g) if f!=g." (src_c/cudd/cuddAddApply.c:456)
pub fn add_diff(f: &AddFn, g: &AddFn) -> AddFn {
    f.zip(g, |a, b| if a == b { f64::INFINITY } else { a.min(b) })
}

/// `Cudd_addApply(Cudd_addAgreement)`; `background` is the manager's background value
/// (0 unless changed with `Cudd_SetBackground`), A-5.
///
/// > "f if f==g; background if f!=g." (src_c/cudd/cuddAddApply.c:495)
pub fn add_agreement(f: &AddFn, g: &AddFn, background: f64) -> AddFn {
    f.zip(g, |a, b| if a == b { a } else { background })
}

fn b01(b: bool) -> f64 {
    if b {
        1.0
    } else {
        0.0
    }
}

/// `Cudd_addApply(Cudd_addOr)` on 0-1 ADDs (A-6: other inputs are outside the spec).
///
/// > "Disjunction of two 0-1 ADDs." (src_c/cudd/cuddAddApply.c:524)
pub fn add_or(f: &AddFn, g: &AddFn) -> AddFn {
    f.zip(g, |a, b| b01(a == 1.0 || b == 1.0))
}

/// `Cudd_addApply(Cudd_addNand)` on 0-1 ADDs (A-6).
///
/// > "NAND of two 0-1 ADDs." (src_c/cudd/cuddAddApply.c:556)
pub fn add_nand(f: &AddFn, g: &AddFn) -> AddFn {
    f.zip(g, |a, b| b01(!(a == 1.0 && b == 1.0)))
}

/// `Cudd_addApply(Cudd_addNor)` on 0-1 ADDs (A-6).
///
/// > "NOR of two 0-1 ADDs." (src_c/cudd/cuddAddApply.c:586)
pub fn add_nor(f: &AddFn, g: &AddFn) -> AddFn {
    f.zip(g, |a, b| b01(!(a == 1.0 || b == 1.0)))
}

/// `Cudd_addApply(Cudd_addXor)` on 0-1 ADDs (A-6).
///
/// > "XOR of two 0-1 ADDs." (src_c/cudd/cuddAddApply.c:616)
pub fn add_xor(f: &AddFn, g: &AddFn) -> AddFn {
    f.zip(g, |a, b| b01((a == 1.0) != (b == 1.0)))
}

/// `Cudd_addApply(Cudd_addXnor)` on 0-1 ADDs (A-6).
///
/// > "XNOR of two 0-1 ADDs." (src_c/cudd/cuddAddApply.c:648)
pub fn add_xnor(f: &AddFn, g: &AddFn) -> AddFn {
    f.zip(g, |a, b| b01((a == 1.0) == (b == 1.0)))
}

/// `Cudd_addMonadicApply(Cudd_addLog)` (positive discriminants).
///
/// > "Natural logarithm of an ADD." (src_c/cudd/cuddAddApply.c:711)
/// > "The discriminants of f must be positive double's." (src_c/cudd/cuddAddApply.c:713)
pub fn add_log(f: &AddFn) -> AddFn {
    f.map(f64::ln)
}

// ---------------------------------------------------------------------------
// Find (cuddAddFind.c) and inverse (cuddAddInv.c)
// ---------------------------------------------------------------------------

/// `Cudd_addFindMax`.
///
/// > "Finds the maximum discriminant of f." (src_c/cudd/cuddAddFind.c:89)
/// > "a pointer to a constant ADD." (src_c/cudd/cuddAddFind.c:91)
pub fn add_find_max(f: &AddFn) -> AddFn {
    let m = f.values().iter().copied().fold(f64::NEG_INFINITY, f64::max);
    AddFn::constant(f.n(), m)
}

/// `Cudd_addFindMin`.
///
/// > "Finds the minimum discriminant of f." (src_c/cudd/cuddAddFind.c:130)
/// > "a pointer to a constant ADD." (src_c/cudd/cuddAddFind.c:132)
pub fn add_find_min(f: &AddFn) -> AddFn {
    let m = f.values().iter().copied().fold(f64::INFINITY, f64::min);
    AddFn::constant(f.n(), m)
}

/// The `bit`-th bit of the integer representation of `v` (fraction dropped by truncation
/// toward zero; negative values in two's complement; bit 0 is the least significant), A-7.
/// Defined for `|v| < 2^31` and `bit < 32`.
pub fn ith_bit(v: f64, bit: u32) -> bool {
    ((v.trunc() as i32 as u32) >> bit) & 1 == 1
}

/// `Cudd_addIthBit`.
///
/// > "Produces an ADD from another ADD by replacing all discriminants whose i-th bit is
/// > equal to 1 with 1, and all other discriminants with 0. The i-th bit refers to the
/// > integer representation of the leaf value. If the value has a fractional part, it is
/// > ignored." (src_c/cudd/cuddAddFind.c:173-177)
pub fn add_ith_bit(f: &AddFn, bit: u32) -> AddFn {
    f.map(|v| b01(ith_bit(v, bit)))
}

/// `Cudd_addScalarInverse`: `None` iff some discriminant has absolute value below the
/// constant `epsilon` (A-8); otherwise the pointwise inverse.
///
/// > "Computes an n ADD where the discriminants are the multiplicative inverses of the
/// > corresponding discriminants of the argument ADD." (src_c/cudd/cuddAddInv.c:91-93)
/// > "Returns NULL if any discriminants smaller than epsilon is encountered."
/// > (src_c/cudd/cuddAddInv.c:95-96)
pub fn add_scalar_inverse(f: &AddFn, epsilon: f64) -> Option<AddFn> {
    if f.values().iter().any(|v| v.abs() < epsilon) {
        None
    } else {
        Some(f.map(|v| 1.0 / v))
    }
}

// ---------------------------------------------------------------------------
// ITE family (cuddAddIte.c)
// ---------------------------------------------------------------------------

/// `Cudd_addIte` (for 0-1 `f`).
///
/// > "Implements ITE(f,g,h)." (src_c/cudd/cuddAddIte.c:90)
/// > "This procedure assumes that f is a 0-1 ADD." (src_c/cudd/cuddAddIte.c:92)
pub fn add_ite(f: &AddFn, g: &AddFn, h: &AddFn) -> AddFn {
    AddFn::from_fn(f.n(), |m| if f.get(m) == 1.0 { g.get(m) } else { h.get(m) })
}

/// `Cudd_addIteConstant` (relation; `res == None` stands for `DD_NON_CONSTANT`).
///
/// > "Implements ITEconstant for ADDs." (src_c/cudd/cuddAddIte.c:124)
/// > "f must be a 0-1 ADD. No new nodes are created. This function can be used, for
/// > instance, to check that g has a constant value (specified by h) whenever f is 1."
/// > (src_c/cudd/cuddAddIte.c:126-128)
/// > "a pointer to the resulting ADD (which may or may not be constant) or
/// > DD_NON_CONSTANT." (src_c/cudd/cuddAddIte.c:131-132)
///
/// Properties: a returned ADD equals `ITE(f,g,h)`; `DD_NON_CONSTANT` only if `ITE(f,g,h)`
/// is not constant; if `ITE(f,g,h)` is constant, that constant is returned (A-9).
pub fn add_ite_constant_ok(f: &AddFn, g: &AddFn, h: &AddFn, res: Option<&AddFn>) -> bool {
    let ite = add_ite(f, g, h);
    match res {
        Some(r) => *r == ite,
        None => ite.as_const().is_none(),
    }
}

/// `Cudd_addEvalConst` (relation; `res == None` stands for `DD_NON_CONSTANT`).
///
/// > "Checks whether ADD g is constant whenever ADD f is 1." (src_c/cudd/cuddAddIte.c:222)
/// > "f must be a 0-1 ADD. If f is identically 0, the check is assumed to be successful,
/// > and the background value is returned." (src_c/cudd/cuddAddIte.c:224-225)
/// > "a pointer to the resulting ADD (which may or may not be constant) or
/// > DD_NON_CONSTANT." (src_c/cudd/cuddAddIte.c:228-229)
///
/// Properties (A-10): if `f ≡ 0` the result is the constant `background`; if `g` takes a
/// single value `c` on the on-set of `f`, the result is the constant `c`; otherwise the
/// result is `DD_NON_CONSTANT` or an ADD agreeing with `g` on the on-set of `f`.
pub fn add_eval_const_ok(f: &AddFn, g: &AddFn, background: f64, res: Option<&AddFn>) -> bool {
    let n = f.n();
    let on: Vec<u32> = (0..(1u32 << n)).filter(|&m| f.get(m) == 1.0).collect();
    if on.is_empty() {
        return res == Some(&AddFn::constant(n, background));
    }
    let c = g.get(on[0]);
    if on.iter().all(|&m| g.get(m) == c) {
        return res == Some(&AddFn::constant(n, c));
    }
    match res {
        None => true,
        Some(r) => on.iter().all(|&m| r.get(m) == g.get(m)),
    }
}

/// `Cudd_addCmpl`.
///
/// > "Computes the complement of an ADD a la C language." (src_c/cudd/cuddAddIte.c:311)
/// > "The complement of 0 is 1 and the complement of everything else is 0."
/// > (src_c/cudd/cuddAddIte.c:313-314)
pub fn add_cmpl(f: &AddFn) -> AddFn {
    f.map(|v| b01(v == 0.0))
}

/// `Cudd_addLeq`.
///
/// > "Determines whether f is less than or equal to g." (src_c/cudd/cuddAddIte.c:343)
/// > "This procedure works for arbitrary ADDs." (src_c/cudd/cuddAddIte.c:345)
pub fn add_leq(f: &AddFn, g: &AddFn) -> bool {
    f.values().iter().zip(g.values()).all(|(a, b)| a <= b)
}

// ---------------------------------------------------------------------------
// Negation and rounding (cuddAddNeg.c)
// ---------------------------------------------------------------------------

/// `Cudd_addNegate`.
///
/// > "Computes the additive inverse of an ADD." (src_c/cudd/cuddAddNeg.c:88)
pub fn add_negate(f: &AddFn) -> AddFn {
    f.map(|v| -v)
}

/// `Cudd_addRoundOff` (relation; the rounding direction is not documented, A-11).
///
/// > "Rounds off the discriminants of an ADD." (src_c/cudd/cuddAddNeg.c:117)
/// > "The discriminants are rounded off to N digits after the decimal."
/// > (src_c/cudd/cuddAddNeg.c:119-120)
///
/// Property: every discriminant of `res` is `k / 10^N` for an integer `k` and lies within
/// `10^-N` of the corresponding discriminant of `f` (i.e. it is the value rounded down or
/// up to `N` decimals; tolerance `1e-9` relative for the floating point division).
pub fn add_round_off_ok(f: &AddFn, n_digits: i32, res: &AddFn) -> bool {
    let scale = 10f64.powi(n_digits);
    f.values().iter().zip(res.values()).all(|(&v, &r)| {
        let k = (r * scale).round();
        let on_grid = approx_eq_f64(k / scale, r, 1e-9);
        let lo = (v * scale).floor() / scale;
        let hi = (v * scale).ceil() / scale;
        on_grid && (approx_eq_f64(r, lo, 1e-9) || approx_eq_f64(r, hi, 1e-9))
    })
}

/// The rounding C actually performs (`ceil(v * 10^N) / 10^N`, src_c/cudd/cuddAddNeg.c:234);
/// documented here for reference, not part of the spec (A-11).
pub fn add_round_off_c_reference(f: &AddFn, n_digits: i32) -> AddFn {
    let t = 10f64.powi(n_digits);
    f.map(|v| (v * t).ceil() / t)
}

// ---------------------------------------------------------------------------
// Walsh and residue (cuddAddWalsh.c)
// ---------------------------------------------------------------------------

/// `Cudd_addWalsh`: the `2^k x 2^k` Walsh (Sylvester-Hadamard) matrix with row variables
/// `x` and column variables `y` (`x[i]` paired with `y[i]`): entry `(-1)^(Σ_i x_i y_i)`
/// (A-12).
///
/// > "Generates a Walsh matrix in ADD form." (src_c/cudd/cuddAddWalsh.c:92)
pub fn add_walsh(n: usize, x: &[usize], y: &[usize]) -> AddFn {
    assert_eq!(x.len(), y.len());
    AddFn::from_fn(n, |m| {
        let k = x.iter().zip(y).filter(|(&a, &b)| m >> a & 1 == 1 && m >> b & 1 == 1).count();
        if k % 2 == 0 {
            1.0
        } else {
            -1.0
        }
    })
}

/// `options` bit of `Cudd_addResidue`: MSB on top.
pub const RESIDUE_MSB: i32 = 1;
/// `options` bit of `Cudd_addResidue`: two's complement.
pub const RESIDUE_TC: i32 = 2;

/// `Cudd_addResidue` over `n` manager variables: the residue modulo `m` (in `0..m`) of the
/// `bits`-bit number held in variables `top .. top+bits-1` (A-13).
///
/// > "Builds an ADD for the residue modulo m of an n-bit number."
/// > (src_c/cudd/cuddAddWalsh.c:121-122)
/// > "The modulus must be at least 2, and the number of bits at least 1. Parameter
/// > options specifies whether the MSB should be on top or the LSB; and whther the number
/// > whose residue is computed is in two's complement notation or not. The macro
/// > CUDD_RESIDUE_DEFAULT specifies LSB on top and unsigned number. The macro
/// > CUDD_RESIDUE_MSB specifies MSB on top, and the macro CUDD_RESIDUE_TC specifies two's
/// > complement residue." (src_c/cudd/cuddAddWalsh.c:124-130)
///
/// "On top" refers to the variable with index `top` (the top one in the identity order):
/// with LSB on top, bit `k` (weight `2^k`) is variable `top + k`; with MSB on top it is
/// variable `top + bits - 1 - k`. In two's complement the MSB has weight `-2^(bits-1)`.
pub fn add_residue(n: usize, bits: usize, modulus: u32, options: i32, top: usize) -> AddFn {
    assert!(bits >= 1 && modulus >= 2 && top + bits <= n);
    let msb = options & RESIDUE_MSB != 0;
    let tc = options & RESIDUE_TC != 0;
    AddFn::from_fn(n, |mt| {
        let mut val: i64 = 0;
        for k in 0..bits {
            let idx = if msb { top + bits - 1 - k } else { top + k };
            if mt >> idx & 1 == 1 {
                let w = 1i64 << k;
                val += if tc && k == bits - 1 { -w } else { w };
            }
        }
        val.rem_euclid(modulus as i64) as f64
    })
}

// ---------------------------------------------------------------------------
// Matrix operations (cuddMatMult.c)
// ---------------------------------------------------------------------------

fn mask_of(vs: &[usize]) -> u32 {
    vs.iter().fold(0, |m, &i| m | (1 << i))
}

/// `Cudd_addMatrixMultiply`: `Σ_z A(x,z)·B(z,y)`, i.e. the product abstracted by summation
/// over the `z` variables (A-14).
///
/// > "Calculates the product of two matrices represented as ADDs."
/// > (src_c/cudd/cuddMatMult.c:92-93)
/// > "A is assumed to depend on variables x (rows) and z (columns). B is assumed to depend
/// > on variables z (rows) and y (columns). The product of A and B then depends on x
/// > (rows) and y (columns). Only the z variables have to be explicitly identified; they
/// > are the "summation" variables." (src_c/cudd/cuddMatMult.c:96-100)
pub fn add_matrix_multiply(a: &AddFn, b: &AddFn, z: &[usize]) -> AddFn {
    fold_abstract(&add_times(a, b), mask_of(z), add_plus_val)
}

/// `Cudd_addTimesPlus`: the same product as [`add_matrix_multiply`].
///
/// > "Calculates the product of two matrices, A and B, represented as ADDs, using the CMU
/// > matrix by matrix multiplication procedure by Clarke et al.. Matrix A has x's as row
/// > variables and z's as column variables, while matrix B has z's as row variables and
/// > y's as column variables. The resulting matrix has x's as row variables and y's as
/// > column variables." (src_c/cudd/cuddMatMult.c:151-156)
pub fn add_times_plus(a: &AddFn, b: &AddFn, z: &[usize]) -> AddFn {
    add_matrix_multiply(a, b, z)
}

/// `Cudd_addTriangle`: the (min,+) semiring product `min_z (f(x,z) + g(z,y))`, where
/// `+∞` is absorbing (A-15).
///
/// > "Implements the semiring multiplication algorithm used in the triangulation step for
/// > the shortest path computation. f is assumed to depend on variables x (rows) and z
/// > (columns). g is assumed to depend on variables z (rows) and y (columns). The product
/// > of f and g then depends on x (rows) and y (columns). Only the z variables have to be
/// > explicitly identified; they are the "abstraction" variables."
/// > (src_c/cudd/cuddMatMult.c:208-214)
pub fn add_triangle(f: &AddFn, g: &AddFn, z: &[usize]) -> AddFn {
    let sum = f.zip(g, |a, b| if a == f64::INFINITY || b == f64::INFINITY { f64::INFINITY } else { a + b });
    fold_abstract(&sum, mask_of(z), |a, b| if a <= b { a } else { b })
}

/// `Cudd_addOuterSum`: pointwise `min(M, r + c)` (A-16).
///
/// > "Takes the pointwise minimum of a matrix and the outer sum of two vectors."
/// > (src_c/cudd/cuddMatMult.c:268-269)
pub fn add_outer_sum(m: &AddFn, r: &AddFn, c: &AddFn) -> AddFn {
    AddFn::from_fn(m.n(), |x| {
        let (rv, cv) = (r.get(x), c.get(x));
        if rv == f64::INFINITY || cv == f64::INFINITY {
            return m.get(x);
        }
        let s = rv + cv;
        if m.get(x) <= s {
            m.get(x)
        } else {
            s
        }
    })
}

// ---------------------------------------------------------------------------
// ADD <-> BDD (cuddBridge.c)
// ---------------------------------------------------------------------------

/// `Cudd_addBddThreshold`.
///
/// > "Converts an ADD to a BDD." (src_c/cudd/cuddBridge.c:95)
/// > "Replaces all discriminants greater than or equal to value with 1, and all other
/// > discriminants with 0." (src_c/cudd/cuddBridge.c:97-98)
pub fn add_bdd_threshold(f: &AddFn, value: f64) -> Tt {
    f.to_tt_by(|v| v >= value)
}

/// `Cudd_addBddStrictThreshold`.
///
/// > "Replaces all discriminants STRICTLY greater than value with 1, and all other
/// > discriminants with 0." (src_c/cudd/cuddBridge.c:145-146)
pub fn add_bdd_strict_threshold(f: &AddFn, value: f64) -> Tt {
    f.to_tt_by(|v| v > value)
}

/// `Cudd_addBddInterval`.
///
/// > "Replaces all discriminants greater than or equal to lower and less than or equal to
/// > upper with 1, and all other discriminants with 0." (src_c/cudd/cuddBridge.c:193-195)
pub fn add_bdd_interval(f: &AddFn, lower: f64, upper: f64) -> Tt {
    f.to_tt_by(|v| v >= lower && v <= upper)
}

/// `Cudd_addBddIthBit` (bit numbering as [`ith_bit`], A-7).
///
/// > "Converts an ADD to a BDD by replacing all discriminants whose i-th bit is equal to 1
/// > with 1, and all other discriminants with 0. The i-th bit refers to the integer
/// > representation of the leaf value. If the value has a fractional part, it is
/// > ignored." (src_c/cudd/cuddBridge.c:256-260)
pub fn add_bdd_ith_bit(f: &AddFn, bit: u32) -> Tt {
    f.to_tt_by(|v| ith_bit(v, bit))
}

/// `Cudd_BddToAdd`.
///
/// > "Converts a BDD to a 0-1 ADD." (src_c/cudd/cuddBridge.c:306)
///
/// > "The conversion from BDDs to ADDs (Cudd_BddToAdd) is based on the simple principle of
/// > mapping the logical 0 and 1 on the arithmetic 0 and 1." (src_c/doc/cudd.tex.in:665-668)
pub fn bdd_to_add(f: &Tt) -> AddFn {
    AddFn::from_tt(f)
}

/// `Cudd_addBddPattern`.
///
/// > "Replaces all discriminants different from 0 with 1." (src_c/cudd/cuddBridge.c:336)
pub fn add_bdd_pattern(f: &AddFn) -> Tt {
    f.to_tt_by(|v| v != 0.0)
}

// ---------------------------------------------------------------------------
// Composition and substitution (cuddCompose.c)
// ---------------------------------------------------------------------------

/// `Cudd_addCompose` (`g` a 0-1 ADD): `f[x_v := g]`.
///
/// > "Substitutes g for x_v in the ADD for f." (src_c/cudd/cuddCompose.c:141)
/// > "v is the index of the variable to be substituted. g must be a 0-1 ADD."
/// > (src_c/cudd/cuddCompose.c:143-144)
pub fn add_compose(f: &AddFn, g: &AddFn, v: usize) -> AddFn {
    let (f1, f0) = (f.cofactor(v, true), f.cofactor(v, false));
    AddFn::from_fn(f.n(), |m| if g.get(m) == 1.0 { f1.get(m) } else { f0.get(m) })
}

/// `Cudd_addPermute`: `result(x) = f(y)` with `y_i = x_{permut[i]}`.
///
/// > "Given a permutation in array permut, creates a new ADD with permuted variables.
/// > There should be an entry in array permut for each variable in the manager. The i-th
/// > entry of permut holds the index of the variable that is to substitute the i-th
/// > variable." (src_c/cudd/cuddCompose.c:182-186)
pub fn add_permute(f: &AddFn, permut: &[usize]) -> AddFn {
    AddFn::from_fn(f.n(), |m| {
        let y = (0..f.n()).filter(|&i| m >> permut[i] & 1 == 1).fold(0u32, |a, i| a | (1 << i));
        f.get(y)
    })
}

/// `Cudd_addSwapVariables`: exchanges `x[i]` and `y[i]` for every `i`.
///
/// > "Swaps two sets of variables of the same size (x and y) in the ADD f."
/// > (src_c/cudd/cuddCompose.c:226-227) "The size is given by n. The two sets of variables
/// > are assumed to be disjoint." (src_c/cudd/cuddCompose.c:229-230)
pub fn add_swap_variables(f: &AddFn, x: &[usize], y: &[usize]) -> AddFn {
    let mut p: Vec<usize> = (0..f.n()).collect();
    for (&a, &b) in x.iter().zip(y) {
        p[a] = b;
        p[b] = a;
    }
    add_permute(f, &p)
}

/// `Cudd_addVectorCompose`: simultaneous substitution of the 0-1 ADDs `vector[i]` for
/// `x_i`.
///
/// > "Given a vector of 0-1 ADDs, creates a new ADD by substituting the 0-1 ADDs for the
/// > variables of the ADD f. There should be an entry in vector for each variable in the
/// > manager. If no substitution is sought for a given variable, the corresponding
/// > projection function should be specified in the vector. This function implements
/// > simultaneous composition." (src_c/cudd/cuddCompose.c:509-514)
pub fn add_vector_compose(f: &AddFn, vector: &[AddFn]) -> AddFn {
    AddFn::from_fn(f.n(), |m| {
        let y = (0..f.n()).filter(|&i| vector[i].get(m) == 1.0).fold(0u32, |a, i| a | (1 << i));
        f.get(y)
    })
}

/// `Cudd_addGeneralVectorCompose`: replaces each Shannon expansion `x_v·T + x_v'·E` of the
/// reduced ADD of `f` (under `order`) by `vectorOn[v]·T' + vectorOff[v]·E'`, recursively
/// (A-17: for non-complementary on/off pairs the result depends on the diagram, hence on
/// the order).
///
/// > "Given a vector of ADDs, creates a new ADD by substituting the ADDs for the variables
/// > of the ADD f. vectorOn contains ADDs to be substituted for the x_v and vectorOff the
/// > ADDs to be substituted for x_v'. There should be an entry in vector for each variable
/// > in the manager. If no substitution is sought for a given variable, the corresponding
/// > projection function should be specified in the vector. This function implements
/// > simultaneous composition." (src_c/cudd/cuddCompose.c:570-576)
pub fn add_general_vector_compose(f: &AddFn, on: &[AddFn], off: &[AddFn], order: &[usize]) -> AddFn {
    fn rec(g: &AddFn, level: usize, on: &[AddFn], off: &[AddFn], order: &[usize]) -> AddFn {
        let mut l = level;
        while l < order.len() && !g.depends_on(order[l]) {
            l += 1;
        }
        if l == order.len() {
            return g.clone();
        }
        let v = order[l];
        let t = rec(&g.cofactor(v, true), l + 1, on, off, order);
        let e = rec(&g.cofactor(v, false), l + 1, on, off, order);
        add_plus(&add_times(&on[v], &t), &add_times(&off[v], &e))
    }
    rec(f, 0, on, off, order)
}

/// `Cudd_addNonSimCompose`: sequential substitution of the 0-1 ADDs `vector[i]`, the
/// variables deepest in `order` first (A-18).
///
/// > "This function implements non-simultaneous composition. If any of the functions being
/// > composed depends on any of the variables being substituted, then the result depends
/// > on the order of composition, which in turn depends on the variable order: The
/// > variables farther from the roots in the order are substituted first."
/// > (src_c/cudd/cuddCompose.c:637-641)
pub fn add_non_sim_compose(f: &AddFn, vector: &[AddFn], order: &[usize]) -> AddFn {
    let mut r = f.clone();
    for &v in order.iter().rev() {
        r = add_compose(&r, &vector[v], v);
    }
    r
}

// ---------------------------------------------------------------------------
// Generalized cofactors (cuddGenCof.c)
// ---------------------------------------------------------------------------

/// `Cudd_addConstrain` (`c` a 0-1 ADD): the generalized cofactor of Coudert and Madre,
/// `f @ c (x) = f(π_c(x))` where `π_c(x)` is the minterm of `c` closest to `x` in the
/// distance `Σ_i [x_i ≠ y_i]·2^(n-1-level(i))`; `f @ 0 = 0` (A-19).
///
/// > "Computes f constrain c (f @ c), for f an ADD and c a 0-1 ADD. List of special cases:
/// > F @ 0 = 0, F @ 1 = F, 0 @ c = 0, 1 @ c = 1, F @ F = 1" (src_c/cudd/cuddGenCof.c:279-287)
pub fn add_constrain(f: &AddFn, c: &AddFn, order: &[usize]) -> AddFn {
    let n = f.n();
    let care: Vec<u32> = (0..(1u32 << n)).filter(|&m| c.get(m) == 1.0).collect();
    if care.is_empty() {
        return AddFn::constant(n, 0.0);
    }
    let weight = |d: u32| -> u64 {
        order.iter().enumerate().filter(|(_, &i)| d >> i & 1 == 1).map(|(l, _)| 1u64 << (n - 1 - l)).sum()
    };
    AddFn::from_fn(n, |x| {
        let y = *care.iter().min_by_key(|&&y| weight(x ^ y)).unwrap();
        f.get(y)
    })
}

/// `Cudd_addRestrict` (relation).
///
/// > "ADD restrict according to Coudert and Madre's algorithm (ICCAD90)."
/// > (src_c/cudd/cuddGenCof.c:382-383)
/// > "If application of restrict results in an ADD larger than the input ADD, the input
/// > ADD is returned." (src_c/cudd/cuddGenCof.c:385-386)
///
/// Properties (A-20): `res` agrees with `f` wherever `c` is 1, and its reduced ADD under
/// `order` is no larger than that of `f`. If `c` is identically 0 any `res` of size at most
/// that of `f` is accepted.
pub fn add_restrict_ok(f: &AddFn, c: &AddFn, res: &AddFn, order: &[usize]) -> bool {
    let agrees = (0..(1u32 << f.n())).all(|m| c.get(m) != 1.0 || res.get(m) == f.get(m));
    agrees && res.dag_size(order) <= f.dag_size(order)
}

// ---------------------------------------------------------------------------
// Arithmetic relations (cuddPriority.c), sup norm (cuddSat.c), cubes (cuddUtil.c)
// ---------------------------------------------------------------------------

/// `Cudd_addXeqy`: 1 where the `N`-bit vectors `x` and `y` are equal, 0 elsewhere.
///
/// > "This function generates an ADD for the function x==y. Both x and y are N-bit
/// > numbers, x\[0\] x\[1\] ... x\[N-1\] and y\[0\] y\[1\] ... y\[N-1\]." (src_c/cudd/cuddPriority.c:352-354)
pub fn add_xeqy(n: usize, x: &[usize], y: &[usize]) -> AddFn {
    AddFn::from_fn(n, |m| b01(x.iter().zip(y).all(|(&a, &b)| (m >> a & 1) == (m >> b & 1))))
}

/// `Cudd_addHamming`: the number of positions `i` with `x_i ≠ y_i` (A-21).
///
/// > "Computes the Hamming distance ADD." (src_c/cudd/cuddPriority.c:1195)
/// > "The two vectors xVars and yVars identify the variables that form the two arguments."
/// > (src_c/cudd/cuddPriority.c:1197-1198)
pub fn add_hamming(n: usize, x: &[usize], y: &[usize]) -> AddFn {
    AddFn::from_fn(n, |m| x.iter().zip(y).filter(|(&a, &b)| (m >> a & 1) != (m >> b & 1)).count() as f64)
}

/// `Cudd_EqualSupNorm`.
///
/// > "Two ADDs are reported to be equal if the maximum difference between them (the sup
/// > norm of their difference) is less than or equal to the tolerance parameter."
/// > (src_c/cudd/cuddSat.c:755-757)
pub fn equal_sup_norm(f: &AddFn, g: &AddFn, tolerance: f64) -> bool {
    f.values().iter().zip(g.values()).all(|(&a, &b)| a == b || (a - b).abs() <= tolerance)
}

/// `Cudd_addComputeCube`: the 0-1 ADD of the product of the literals `(vars[i], phase[i])`
/// (all positive when `phase` is `None`); the empty product is 1.
///
/// > "Computes the cube of an array of ADD variables." (src_c/cudd/cuddUtil.c:2307)
/// > "If non-null, the phase argument indicates which literal of each variable should
/// > appear in the cube. If phase\[i\] is nonzero, then the positive literal is used. If
/// > phase is NULL, the cube is positive unate." (src_c/cudd/cuddUtil.c:2309-2312)
pub fn add_compute_cube(n: usize, vars: &[usize], phase: Option<&[bool]>) -> AddFn {
    AddFn::from_fn(n, |m| {
        b01(vars.iter().enumerate().all(|(k, &v)| {
            let p = phase.map_or(true, |ph| ph[k]);
            (m >> v & 1 == 1) == p
        }))
    })
}

/// `Cudd_Eval` on an ADD: the constant value at the assignment `m`.
///
/// > "Returns the value of a DD for a given variable assignment." (src_c/cudd/cuddSat.c:105)
/// > "a pointer to a constant node." (src_c/cudd/cuddSat.c:111)
pub fn eval_add(f: &AddFn, m: u32) -> f64 {
    f.get(m)
}

// ---------------------------------------------------------------------------
// Counting on ADDs (cuddUtil.c)
// ---------------------------------------------------------------------------

/// `Cudd_CountMinterm` on an ADD: the number of minterms over `nvars` variables on which
/// `f` differs from the background value (A-22). `f` must depend only on the first
/// `nvars` variables.
///
/// > "Counts the minterms of an ADD or BDD." (src_c/cudd/cuddUtil.c:561)
/// > "The function is assumed to depend on `nvars` variables." (src_c/cudd/cuddUtil.c:563)
///
/// > "The background value affects procedures that ... count minterms
/// > (Cudd_CountMinterm)." (src_c/doc/cudd.tex.in:412-419)
pub fn count_minterm_add(f: &AddFn, nvars: usize, background: f64) -> f64 {
    let k = f.values().iter().filter(|&&v| v != background).count() as f64;
    k * 2f64.powi(nvars as i32 - f.n() as i32)
}

fn count_paths(f: &AddFn, order: &[usize], leaf: &dyn Fn(f64) -> bool) -> f64 {
    fn rec(g: &AddFn, level: usize, order: &[usize], leaf: &dyn Fn(f64) -> bool) -> f64 {
        let mut l = level;
        while l < order.len() && !g.depends_on(order[l]) {
            l += 1;
        }
        if l == order.len() {
            return if leaf(g.get(0)) { 1.0 } else { 0.0 };
        }
        let v = order[l];
        rec(&g.cofactor(v, true), l + 1, order, leaf) + rec(&g.cofactor(v, false), l + 1, order, leaf)
    }
    rec(f, 0, order, leaf)
}

/// `Cudd_CountPath` on an ADD: number of root-to-leaf paths of the reduced ADD under
/// `order`.
///
/// > "Counts the paths of a DD." (src_c/cudd/cuddUtil.c:624)
/// > "Paths to all terminal nodes are counted." (src_c/cudd/cuddUtil.c:626)
pub fn count_path_add(f: &AddFn, order: &[usize]) -> f64 {
    count_paths(f, order, &|_| true)
}

/// `Cudd_CountPathsToNonZero` on an ADD: paths of the reduced ADD (under `order`) that
/// end in a leaf different from 0.
///
/// > "Counts the paths to a non-zero terminal of a DD." (src_c/cudd/cuddUtil.c:788)
pub fn count_paths_to_non_zero_add(f: &AddFn, order: &[usize]) -> f64 {
    count_paths(f, order, &|v| v != 0.0)
}

/// `Cudd_CountLeaves` on an ADD: the number of distinct discriminants.
///
/// > "Counts the number of leaves in a DD." (src_c/cudd/cuddUtil.c:1271)
pub fn count_leaves_add(f: &AddFn) -> usize {
    let mut vs: Vec<u64> = f.values().iter().map(|&v| if v == 0.0 { 0 } else { v.to_bits() }).collect();
    vs.sort_unstable();
    vs.dedup();
    vs.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walsh_and_residue() {
        let w = add_walsh(2, &[0], &[1]);
        assert_eq!(w.values(), &[1.0, 1.0, 1.0, -1.0]);
        // 2-bit numbers, mod 3, LSB at index 0
        let r = add_residue(2, 2, 3, 0, 0);
        assert_eq!(r.values(), &[0.0, 1.0, 2.0, 0.0]);
        // two's complement: 0b10 = -2 -> 1 (mod 3); 0b11 = -1 -> 2
        let r = add_residue(2, 2, 3, RESIDUE_TC, 0);
        assert_eq!(r.values(), &[0.0, 1.0, 1.0, 2.0]);
        let r = add_residue(2, 2, 3, RESIDUE_MSB, 0);
        assert_eq!(r.values(), &[0.0, 2.0, 1.0, 0.0]);
    }

    #[test]
    fn constrain_special_cases() {
        let id = crate::identity_order(2);
        let x0 = AddFn::var(2, 0);
        assert_eq!(add_constrain(&x0, &x0, &id), AddFn::constant(2, 1.0));
        let f = AddFn::from_fn(2, |m| m as f64);
        assert_eq!(add_constrain(&f, &AddFn::constant(2, 1.0), &id), f);
        assert_eq!(add_constrain(&f, &AddFn::constant(2, 0.0), &id), AddFn::constant(2, 0.0));
        // f @ x0 = f|x0=1, independent of x0
        assert_eq!(add_constrain(&f, &x0, &id), AddFn::from_fn(2, |m| (m | 1) as f64));
    }

    #[test]
    fn counts() {
        let id = crate::identity_order(2);
        let f = AddFn::from_fn(2, |m| if m == 3 { 2.0 } else { 0.0 });
        assert_eq!(count_path_add(&f, &id), 3.0);
        assert_eq!(count_paths_to_non_zero_add(&f, &id), 1.0);
        assert_eq!(count_leaves_add(&f), 2);
        assert_eq!(count_minterm_add(&f, 3, 0.0), 2.0);
        assert!(ith_bit(-1.0, 5));
        assert!(!ith_bit(2.7, 0));
        assert!(ith_bit(2.7, 1));
    }
}
