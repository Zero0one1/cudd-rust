//! Differential test of `epd` against `epd/epd.c`: every function on random
//! and edge-case operands, comparing the bit patterns of the results and the
//! strings printed by `EpdGetString`.
//!
//! The C library is built with assertions enabled, and several functions
//! dereference NULL for NaNs they do not recognise; an operation is only run
//! when the preconditions that C asserts hold (see `ok_norm`).

use std::os::raw::c_void;

use cudd::epd::*;
use support_difftest::*;

fn to_c(e: &EpDouble) -> CEpDouble {
    CEpDouble { value: e.value, exponent: e.exponent }
}

fn same(c: &CEpDouble, r: &EpDouble) -> bool {
    c.value.to_bits() == r.value.to_bits() && c.exponent == r.exponent
}

/// A NaN that `IsNanDouble` does not recognise.
fn foreign_nan(v: f64) -> bool {
    v.is_nan() && is_nan_double(v) == 0
}

/// Operand acceptable where C asserts `type.bits.exponent == EPD_MAX_BIN`
/// after the NaN/Inf shortcuts.
fn ok_norm(e: &EpDouble) -> bool {
    epd_is_nan(e) != 0 || epd_is_inf(e) != 0 || e.bits_exponent() == EPD_MAX_BIN
}

/// Whether the NaN/Inf shortcut of a two-operand function is taken.
fn shortcut(a: &EpDouble, b: &EpDouble) -> bool {
    epd_is_nan(a) != 0 || epd_is_nan(b) != 0 || epd_is_inf(a) != 0 || epd_is_inf(b) != 0
}

/// Whether C's `EpdGetString` can print `e`: its assertion holds and the
/// decimal mantissa is finite (otherwise `%e` has no 'e' and C dereferences
/// NULL; this only happens for raw subnormal mantissas, which EPD arithmetic
/// never produces).
fn printable(e: &EpDouble) -> bool {
    if foreign_nan(e.value) || e.exponent.abs() >= 1 << 28 {
        return false;
    }
    if epd_is_nan(e) != 0 || epd_is_inf(e) != 0 {
        return true;
    }
    (e.bits_exponent() == EPD_MAX_BIN || e.bits_exponent() == 0)
        && epd_get_value_and_decimal_exponent(e).0.is_finite()
}

fn gen_double(rng: &mut Rng) -> f64 {
    match rng.below(12) {
        0 => {
            let specials = [
                0.0,
                -0.0,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::from_bits(0xfff8_0000_0000_0000), // C NaN
                f64::from_bits(0x7ff8_0000_0000_0000), // positive NaN
                f64::from_bits(0xfff8_0000_0000_0001),
                f64::from_bits(0x7ff0_0000_0000_0001),
                f64::MIN_POSITIVE,
                5e-324,
                -5e-324,
                f64::MAX,
                -f64::MAX,
                1.0,
                0.5,
                2.0,
                9.9999995,
                9.9999994999999,
                0.99999995,
            ];
            specials[rng.below(specials.len() as u64) as usize]
        }
        1 | 2 => f64::from_bits(rng.next_u64()),
        3 | 4 => (rng.range(-1000, 1000)) as f64,
        5 => 2.0_f64.powi(rng.range(-1080, 1030) as i32) * if rng.chance(1, 2) { -1.0 } else { 1.0 },
        6 => {
            // Values close to decimal rounding boundaries of %e.
            let d = rng.range(1, 9) as f64 + 0.9999995 + (rng.range(-3, 3) as f64) * 1e-9;
            d * 10.0_f64.powi(rng.range(-300, 300) as i32)
        }
        _ => {
            let m = 1.0 + (rng.next_u64() >> 12) as f64 / (1u64 << 52) as f64;
            let e = rng.range(-1022, 1023) as i32;
            m * 2.0_f64.powi(e) * if rng.chance(1, 3) { -1.0 } else { 1.0 }
        }
    }
}

fn gen_epd(rng: &mut Rng) -> EpDouble {
    match rng.below(10) {
        0 => {
            let mut e = EpDouble::default();
            match rng.below(4) {
                0 => epd_make_nan(&mut e),
                1 => epd_make_inf(&mut e, rng.below(2) as i32),
                2 => epd_make_zero(&mut e, rng.below(2) as i32),
                _ => epd_pow2(rng.range(-3000, 5000) as i32, &mut e),
            }
            e
        }
        1 => EpDouble { value: gen_double(rng), exponent: rng.range(-5000, 5000) as i32 },
        _ => {
            let mut e = EpDouble::from_f64(gen_double(rng));
            e.exponent = e.exponent.wrapping_add(rng.range(-3000, 3000) as i32);
            e
        }
    }
}

#[test]
fn epd_random_operations_match_c() {
    let mut rng = Rng::seeded(2024);
    let mut pool: Vec<EpDouble> = (0..64).map(|_| gen_epd(&mut rng)).collect();
    let mut counts = [0usize; 24];
    let mut skipped = [0usize; 24];
    let n_ops = scaled(400_000);
    for step in 0..n_ops {
        let ia = rng.below(pool.len() as u64) as usize;
        let ib = rng.below(pool.len() as u64) as usize;
        let a = pool[ia];
        let b = pool[ib];
        let v = gen_double(&mut rng);
        let (ca, cb) = (to_c(&a), to_c(&b));
        let op = rng.below(24) as usize;
        let ctx = format!("step {} op {} a {:?} b {:?} v {:?}", step, op, a.to_bits(), b.to_bits(), v.to_bits());
        let mut r = a;
        let mut c = ca;
        counts[op] += 1;
        let ran = unsafe {
            match op {
                0 => {
                    epd_convert(v, &mut r);
                    EpdConvert(v, &mut c);
                    true
                }
                1 if ok_norm(&a) || is_nan_double(v) != 0 || is_inf_double(v) != 0 => {
                    epd_multiply(&mut r, v);
                    EpdMultiply(&mut c, v);
                    true
                }
                2 if shortcut(&a, &b) || (ok_norm(&a) && ok_norm(&b)) => {
                    epd_multiply2(&mut r, &b);
                    EpdMultiply2(&mut c, &cb);
                    true
                }
                3 if !foreign_nan(a.value) && !foreign_nan(b.value) && a.exponent.abs() < 1 << 28 && b.exponent.abs() < 1 << 28 => {
                    epd_multiply2_decimal(&mut r, &b);
                    EpdMultiply2Decimal(&mut c, &cb);
                    true
                }
                4 if shortcut(&a, &b) || (ok_norm(&a) && ok_norm(&b)) => {
                    epd_multiply3(&a, &b, &mut r);
                    EpdMultiply3(&ca, &cb, &mut c);
                    true
                }
                5 if !foreign_nan(a.value) && !foreign_nan(b.value) && a.exponent.abs() < 1 << 28 && b.exponent.abs() < 1 << 28 => {
                    epd_multiply3_decimal(&a, &b, &mut r);
                    EpdMultiply3Decimal(&ca, &cb, &mut c);
                    true
                }
                6 if epd_is_nan(&a) != 0 || is_nan_double(v) != 0 || epd_is_inf(&a) != 0 || is_inf_double(v) != 0 || v == 0.0 || ok_norm(&a) => {
                    epd_divide(&mut r, v);
                    EpdDivide(&mut c, v);
                    true
                }
                7 if shortcut(&a, &b) || b.value == 0.0 || (ok_norm(&a) && ok_norm(&b)) => {
                    epd_divide2(&mut r, &b);
                    EpdDivide2(&mut c, &cb);
                    true
                }
                8 if shortcut(&a, &b) || b.value == 0.0 || (ok_norm(&a) && ok_norm(&b)) => {
                    epd_divide3(&a, &b, &mut r);
                    EpdDivide3(&ca, &cb, &mut c);
                    true
                }
                9 if epd_is_nan(&a) != 0 || is_nan_double(v) != 0 || epd_is_inf(&a) != 0 || is_inf_double(v) != 0 || ok_norm(&a) => {
                    epd_add(&mut r, v);
                    EpdAdd(&mut c, v);
                    true
                }
                10 if shortcut(&a, &b) || (ok_norm(&a) && ok_norm(&b)) => {
                    epd_add2(&mut r, &b);
                    EpdAdd2(&mut c, &cb);
                    true
                }
                11 if shortcut(&a, &b) || (ok_norm(&a) && ok_norm(&b)) => {
                    epd_add3(&a, &b, &mut r);
                    EpdAdd3(&ca, &cb, &mut c);
                    true
                }
                12 if epd_is_nan(&a) != 0 || is_nan_double(v) != 0 || epd_is_inf(&a) != 0 || is_inf_double(v) != 0 || ok_norm(&a) => {
                    epd_subtract(&mut r, v);
                    EpdSubtract(&mut c, v);
                    true
                }
                13 if shortcut(&a, &b) || (ok_norm(&a) && ok_norm(&b)) => {
                    epd_subtract2(&mut r, &b);
                    EpdSubtract2(&mut c, &cb);
                    true
                }
                14 if shortcut(&a, &b) || (ok_norm(&a) && ok_norm(&b)) => {
                    epd_subtract3(&a, &b, &mut r);
                    EpdSubtract3(&ca, &cb, &mut c);
                    true
                }
                15 => {
                    let n = rng.range(-3000, 20000) as i32;
                    epd_pow2(n, &mut r);
                    EpdPow2(n, &mut c);
                    true
                }
                16 => {
                    let n = rng.range(-3000, 20000) as i32;
                    epd_pow2_decimal(n, &mut r);
                    EpdPow2Decimal(n, &mut c);
                    true
                }
                17 => {
                    epd_normalize(&mut r);
                    EpdNormalize(&mut c);
                    true
                }
                18 if !foreign_nan(a.value) => {
                    epd_normalize_decimal(&mut r);
                    EpdNormalizeDecimal(&mut c);
                    true
                }
                19 if !foreign_nan(a.value) && a.exponent.abs() < 1 << 28 => {
                    let (rv, re) = epd_get_value_and_decimal_exponent(&a);
                    let (mut cv, mut ce) = (0.0f64, 0i32);
                    EpdGetValueAndDecimalExponent(&ca, &mut cv, &mut ce);
                    assert_eq!((rv.to_bits(), re), (cv.to_bits(), ce), "value/exp {}", ctx);
                    false
                }
                20 if printable(&a) && a.exponent.abs() < 1 << 28 => {
                    assert_eq!(epd_get_string(&a), c_epd_get_string(&ca), "string {}", ctx);
                    false
                }
                21 => {
                    assert_eq!(epd_cmp(&a, &b), EpdCmp(&ca as *const _ as *const c_void, &cb as *const _ as *const c_void), "cmp {}", ctx);
                    assert_eq!(epd_is_inf(&a), EpdIsInf(&ca), "isinf {}", ctx);
                    assert_eq!(epd_is_zero(&a), EpdIsZero(&ca), "iszero {}", ctx);
                    assert_eq!(epd_is_nan(&a), EpdIsNan(&ca), "isnan {}", ctx);
                    assert_eq!(epd_is_nan_or_inf(&a), EpdIsNanOrInf(&ca), "isnanorinf {}", ctx);
                    assert_eq!(is_inf_double(v), IsInfDouble(v), "IsInfDouble {}", ctx);
                    assert_eq!(is_nan_double(v), IsNanDouble(v), "IsNanDouble {}", ctx);
                    assert_eq!(is_nan_or_inf_double(v), IsNanOrInfDouble(v), "IsNanOrInfDouble {}", ctx);
                    assert_eq!(epd_get_exponent(v), EpdGetExponent(v), "GetExponent {}", ctx);
                    if v.is_finite() {
                        assert_eq!(epd_get_exponent_decimal(v), EpdGetExponentDecimal(v), "GetExponentDecimal {}", ctx);
                    }
                    false
                }
                22 => {
                    let s = rng.below(2) as i32;
                    match rng.below(3) {
                        0 => {
                            epd_make_inf(&mut r, s);
                            EpdMakeInf(&mut c, s);
                        }
                        1 => {
                            epd_make_zero(&mut r, s);
                            EpdMakeZero(&mut c, s);
                        }
                        _ => {
                            epd_make_nan(&mut r);
                            EpdMakeNan(&mut c);
                        }
                    }
                    true
                }
                _ => {
                    // Fresh operand (op 23, or an operation whose C
                    // preconditions do not hold for these operands).
                    if op != 23 {
                        skipped[op] += 1;
                        counts[op] -= 1;
                    }
                    r = gen_epd(&mut rng);
                    c = to_c(&r);
                    true
                }
            }
        };
        if ran {
            assert!(same(&c, &r), "result {}: C {:?} Rust {:?}", ctx, (c.value.to_bits(), c.exponent), r.to_bits());
            if r.exponent.abs() < 1 << 28 {
                pool[ia] = r;
            } else {
                pool[ia] = gen_epd(&mut rng);
            }
            if printable(&r) && r.exponent.abs() < 1 << 28 {
                assert_eq!(epd_get_string(&r), c_epd_get_string(&c), "string of result {}", ctx);
            }
        }
    }
    eprintln!(
        "epd difftest: {} random operations, executed per op {:?}, skipped (C preconditions) {:?}",
        n_ops, counts, skipped
    );
    for (op, &k) in counts.iter().enumerate() {
        assert!(k > 1000, "operation {} exercised only {} times", op, k);
    }
}

/// `EpdGetString` of powers of two and of converted doubles over the whole
/// range, and of `EpdPow2` results far beyond the double range.
#[test]
fn epd_strings_match_c() {
    let mut rng = Rng::seeded(7);
    let mut n = 0;
    for k in -1100..1100 {
        let e = EpDouble::from_f64(2.0_f64.powi(k));
        assert_eq!(epd_get_string(&e), c_epd_get_string(&to_c(&e)), "2^{}", k);
        n += 1;
    }
    for k in (-5000..50000).step_by(37) {
        let mut e = EpDouble::default();
        epd_pow2(k, &mut e);
        let mut c = CEpDouble::default();
        unsafe { EpdPow2(k, &mut c) };
        assert!(same(&c, &e));
        assert_eq!(epd_get_string(&e), c_epd_get_string(&c), "pow2 {}", k);
        n += 1;
    }
    for _ in 0..scaled(200_000) {
        let v = gen_double(&mut rng);
        if foreign_nan(v) {
            continue;
        }
        let e = EpDouble::from_f64(v);
        let mut c = CEpDouble::default();
        unsafe { EpdConvert(v, &mut c) };
        assert!(same(&c, &e), "convert {:?}", v.to_bits());
        assert_eq!(epd_get_string(&e), c_epd_get_string(&c), "string of {:?} ({})", v, v.to_bits());
        n += 1;
    }
    eprintln!("epd string difftest: {} values", n);
}

/// Addition and subtraction with exponent differences around the alignment
/// limits (mantissa width and `EPD_MAX_BIN`).
#[test]
fn epd_add_subtract_alignment_match_c() {
    let mut rng = Rng::seeded(31337);
    let mut n = 0;
    let diffs: Vec<i32> = (-70..=70).chain(1015..=1030).chain(-1030..=-1015).collect();
    for &d in &diffs {
        for _ in 0..scaled(40) {
            let mut a = EpDouble::from_f64(gen_double(&mut rng));
            let mut b = EpDouble::from_f64(gen_double(&mut rng));
            if !ok_norm(&a) || !ok_norm(&b) || epd_is_nan_or_inf(&a) != 0 || epd_is_nan_or_inf(&b) != 0 {
                continue;
            }
            a.exponent = rng.range(-2000, 2000) as i32;
            b.exponent = a.exponent + d;
            let (ca, cb) = (to_c(&a), to_c(&b));
            let (mut r, mut c) = (EpDouble::default(), CEpDouble::default());
            unsafe {
                epd_add3(&a, &b, &mut r);
                EpdAdd3(&ca, &cb, &mut c);
                assert!(same(&c, &r), "add3 d={}", d);
                epd_subtract3(&a, &b, &mut r);
                EpdSubtract3(&ca, &cb, &mut c);
                assert!(same(&c, &r), "subtract3 d={}", d);
                let (mut r2, mut c2) = (a, ca);
                epd_add2(&mut r2, &b);
                EpdAdd2(&mut c2, &cb);
                assert!(same(&c2, &r2), "add2 d={}", d);
                let (mut r2, mut c2) = (a, ca);
                epd_subtract2(&mut r2, &b);
                EpdSubtract2(&mut c2, &cb);
                assert!(same(&c2, &r2), "subtract2 d={}", d);
                if printable(&r2) {
                    assert_eq!(epd_get_string(&r2), c_epd_get_string(&c2));
                }
            }
            n += 1;
        }
    }
    eprintln!("epd alignment difftest: {} operand pairs", n);
    assert!(n > 5000);
}
