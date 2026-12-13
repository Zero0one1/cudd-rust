//! Port of `epd/epd.c`: extended-precision doubles.
//!
//! An [`EpDouble`] is a `double` mantissa plus an `int` binary exponent. C
//! inspects and modifies the IEEE-754 bit fields of the mantissa through a
//! union of bit-field structs (little-endian layout); here the same fields are
//! read and written through `f64::to_bits`/`from_bits`, so every result is
//! bit-identical to C, including the unusual cases (zero normalises to
//! `1.0 * 2^-1023`, only the negative quiet NaN with zero payload counts as
//! NaN, and so on).
//!
//! The C functions take pointers to `EpDouble`. Here functions that update
//! their first argument take `&mut EpDouble`, inputs are `&EpDouble`, and the
//! `*3` functions write their third argument. C callers that pass the same
//! struct twice (`EpdMultiply2(&x, &x)`) copy it first (`EpDouble` is `Copy`).
//! `assert`s of the C code are `debug_assert!`s.

use crate::util::cfmt;

/// Largest binary exponent field (`EPD_MAX_BIN`).
pub const EPD_MAX_BIN: i32 = 1023;
/// Largest decimal exponent (`EPD_MAX_DEC`).
pub const EPD_MAX_DEC: i32 = 308;
/// Exponent field of infinities and NaNs (`EPD_EXP_INF`).
pub const EPD_EXP_INF: i32 = 0x7ff;

/// Extended precision double (`struct EpDoubleStruct`).
#[doc(alias = "EpDoubleStruct")]
#[derive(Clone, Copy, Debug, Default)]
pub struct EpDouble {
    /// The mantissa (C `type.value`).
    pub value: f64,
    /// The binary (or, for the `*Decimal` functions, decimal) exponent.
    pub exponent: i32,
}

impl EpDouble {
    /// Creates an `EpDouble` from a double (`EpdConvert`).
    pub fn from_f64(value: f64) -> Self {
        let mut e = EpDouble::default();
        epd_convert(value, &mut e);
        e
    }

    /// Bit pattern of the mantissa and the exponent, for exact comparisons.
    pub fn to_bits(&self) -> (u64, i32) {
        (self.value.to_bits(), self.exponent)
    }

    /// `type.bits.sign`
    #[inline]
    pub fn sign(&self) -> i32 {
        bits_sign(self.value)
    }

    /// `type.bits.exponent`
    #[inline]
    pub fn bits_exponent(&self) -> i32 {
        bits_exponent(self.value)
    }
}

/// `type.bits.sign` of a double.
#[inline]
fn bits_sign(v: f64) -> i32 {
    (v.to_bits() >> 63) as i32
}

/// `type.bits.exponent` of a double.
#[inline]
fn bits_exponent(v: f64) -> i32 {
    ((v.to_bits() >> 52) & 0x7ff) as i32
}

/// `type.bits.mantissa0` (20 bits) and `mantissa1` (32 bits).
#[inline]
fn bits_mantissa(v: f64) -> (u64, u64) {
    let b = v.to_bits();
    ((b >> 32) & 0xf_ffff, b & 0xffff_ffff)
}

/// `type.nan.mantissa0` (19 bits), `quiet_bit`.
#[inline]
fn nan_fields(v: f64) -> (u64, u64) {
    let b = v.to_bits();
    ((b >> 32) & 0x7_ffff, (b >> 51) & 1)
}

/// Sets `type.bits.exponent`.
#[inline]
fn set_bits_exponent(v: f64, e: i32) -> f64 {
    let b = v.to_bits() & !(0x7ff_u64 << 52);
    f64::from_bits(b | (((e as u64) & 0x7ff) << 52))
}

/// `pow(2.0, x)`
#[inline]
fn pow2f(x: i32) -> f64 {
    2.0_f64.powf(x as f64)
}

/// Compares two `EpDouble`s: 0 if they hold the same value (with C `double`
/// equality on the mantissa), 1 otherwise.
#[doc(alias = "EpdCmp")]
pub fn epd_cmp(key1: &EpDouble, key2: &EpDouble) -> i32 {
    if key1.value != key2.value || key1.exponent != key2.exponent {
        1
    } else {
        0
    }
}

/// Converts an extended precision double value to a string (C writes it to
/// a caller-provided buffer): `NaN`, `inf`, `-inf`, or `%e` of the decimal
/// mantissa followed by the decimal exponent with sign and at least two
/// digits.
#[doc(alias = "EpdGetString")]
pub fn epd_get_string(epd: &EpDouble) -> String {
    if is_nan_double(epd.value) != 0 {
        return "NaN".to_string();
    } else if is_inf_double(epd.value) != 0 {
        return if epd.sign() == 1 { "-inf" } else { "inf" }.to_string();
    }
    debug_assert!(epd.bits_exponent() == EPD_MAX_BIN || epd.bits_exponent() == 0);

    let (value, exponent) = epd_get_value_and_decimal_exponent(epd);
    let mut s = cfmt::fmt_e(value, 6, false);
    // C overwrites everything after the 'e'. (If `%e` produced no 'e',
    // which only happens for NaN mantissas that C does not recognise, C
    // dereferences NULL; the string is returned unchanged here.)
    let Some(pos) = s.find('e') else { return s };
    s.truncate(pos + 1);
    if exponent >= 0 {
        if exponent < 10 {
            s.push_str(&format!("+0{}", exponent));
        } else {
            s.push_str(&format!("+{}", exponent));
        }
    } else {
        let exponent = exponent.wrapping_neg();
        if exponent < 10 {
            s.push_str(&format!("-0{}", exponent));
        } else {
            s.push_str(&format!("-{}", exponent));
        }
    }
    s
}

/// Converts a double to an `EpDouble`.
#[doc(alias = "EpdConvert")]
pub fn epd_convert(value: f64, epd: &mut EpDouble) {
    epd.value = value;
    epd.exponent = 0;
    epd_normalize(epd);
}

/// Multiplies an extended precision double by a double.
#[doc(alias = "EpdMultiply")]
pub fn epd_multiply(epd1: &mut EpDouble, value: f64) {
    let mut epd2 = EpDouble::default();
    if epd_is_nan(epd1) != 0 || is_nan_double(value) != 0 {
        epd_make_nan(epd1);
        return;
    } else if epd_is_inf(epd1) != 0 || is_inf_double(value) != 0 {
        epd_convert(value, &mut epd2);
        let sign = epd1.sign() ^ epd2.sign();
        epd_make_inf(epd1, sign);
        return;
    }
    debug_assert!(epd1.bits_exponent() == EPD_MAX_BIN);

    epd_convert(value, &mut epd2);
    let tmp = epd1.value * epd2.value;
    let exponent = epd1.exponent.wrapping_add(epd2.exponent);
    epd1.value = tmp;
    epd1.exponent = exponent;
    epd_normalize(epd1);
}

/// Multiplies an extended precision double by another.
#[doc(alias = "EpdMultiply2")]
pub fn epd_multiply2(epd1: &mut EpDouble, epd2: &EpDouble) {
    if epd_is_nan(epd1) != 0 || epd_is_nan(epd2) != 0 {
        epd_make_nan(epd1);
        return;
    } else if epd_is_inf(epd1) != 0 || epd_is_inf(epd2) != 0 {
        let sign = epd1.sign() ^ epd2.sign();
        epd_make_inf(epd1, sign);
        return;
    }
    debug_assert!(epd1.bits_exponent() == EPD_MAX_BIN);
    debug_assert!(epd2.bits_exponent() == EPD_MAX_BIN);

    let value = epd1.value * epd2.value;
    let exponent = epd1.exponent.wrapping_add(epd2.exponent);
    epd1.value = value;
    epd1.exponent = exponent;
    epd_normalize(epd1);
}

/// Multiplies two extended precision double values (decimal exponents).
#[doc(alias = "EpdMultiply2Decimal")]
pub fn epd_multiply2_decimal(epd1: &mut EpDouble, epd2: &EpDouble) {
    if epd_is_nan(epd1) != 0 || epd_is_nan(epd2) != 0 {
        epd_make_nan(epd1);
        return;
    } else if epd_is_inf(epd1) != 0 || epd_is_inf(epd2) != 0 {
        let sign = epd1.sign() ^ epd2.sign();
        epd_make_inf(epd1, sign);
        return;
    }
    let value = epd1.value * epd2.value;
    let exponent = epd1.exponent.wrapping_add(epd2.exponent);
    epd1.value = value;
    epd1.exponent = exponent;
    epd_normalize_decimal(epd1);
}

/// Multiplies two extended precision double values; the result goes in the
/// third operand.
#[doc(alias = "EpdMultiply3")]
pub fn epd_multiply3(epd1: &EpDouble, epd2: &EpDouble, epd3: &mut EpDouble) {
    if epd_is_nan(epd1) != 0 || epd_is_nan(epd2) != 0 {
        epd_make_nan(epd3);
        return;
    } else if epd_is_inf(epd1) != 0 || epd_is_inf(epd2) != 0 {
        let sign = epd1.sign() ^ epd2.sign();
        epd_make_inf(epd3, sign);
        return;
    }
    debug_assert!(epd1.bits_exponent() == EPD_MAX_BIN);
    debug_assert!(epd2.bits_exponent() == EPD_MAX_BIN);

    epd3.value = epd1.value * epd2.value;
    epd3.exponent = epd1.exponent.wrapping_add(epd2.exponent);
    epd_normalize(epd3);
}

/// Multiplies two extended precision double values (decimal exponents).
#[doc(alias = "EpdMultiply3Decimal")]
pub fn epd_multiply3_decimal(epd1: &EpDouble, epd2: &EpDouble, epd3: &mut EpDouble) {
    if epd_is_nan(epd1) != 0 || epd_is_nan(epd2) != 0 {
        epd_make_nan(epd3);
        return;
    } else if epd_is_inf(epd1) != 0 || epd_is_inf(epd2) != 0 {
        let sign = epd1.sign() ^ epd2.sign();
        epd_make_inf(epd3, sign);
        return;
    }
    epd3.value = epd1.value * epd2.value;
    epd3.exponent = epd1.exponent.wrapping_add(epd2.exponent);
    epd_normalize_decimal(epd3);
}

/// Divides an extended precision double by a double.
#[doc(alias = "EpdDivide")]
pub fn epd_divide(epd1: &mut EpDouble, value: f64) {
    let mut epd2 = EpDouble::default();
    if epd_is_nan(epd1) != 0 || is_nan_double(value) != 0 {
        epd_make_nan(epd1);
        return;
    } else if epd_is_inf(epd1) != 0 || is_inf_double(value) != 0 {
        epd_convert(value, &mut epd2);
        if epd_is_inf(epd1) != 0 && is_inf_double(value) != 0 {
            epd_make_nan(epd1);
        } else if epd_is_inf(epd1) != 0 {
            let sign = epd1.sign() ^ epd2.sign();
            epd_make_inf(epd1, sign);
        } else {
            let sign = epd1.sign() ^ epd2.sign();
            epd_make_zero(epd1, sign);
        }
        return;
    }
    if value == 0.0 {
        epd_make_nan(epd1);
        return;
    }
    debug_assert!(epd1.bits_exponent() == EPD_MAX_BIN);

    epd_convert(value, &mut epd2);
    let tmp = epd1.value / epd2.value;
    let exponent = epd1.exponent.wrapping_sub(epd2.exponent);
    epd1.value = tmp;
    epd1.exponent = exponent;
    epd_normalize(epd1);
}

/// Divides an extended precision double by another.
#[doc(alias = "EpdDivide2")]
pub fn epd_divide2(epd1: &mut EpDouble, epd2: &EpDouble) {
    if epd_is_nan(epd1) != 0 || epd_is_nan(epd2) != 0 {
        epd_make_nan(epd1);
        return;
    } else if epd_is_inf(epd1) != 0 || epd_is_inf(epd2) != 0 {
        if epd_is_inf(epd1) != 0 && epd_is_inf(epd2) != 0 {
            epd_make_nan(epd1);
        } else if epd_is_inf(epd1) != 0 {
            let sign = epd1.sign() ^ epd2.sign();
            epd_make_inf(epd1, sign);
        } else {
            let sign = epd1.sign() ^ epd2.sign();
            epd_make_zero(epd1, sign);
        }
        return;
    }
    if epd2.value == 0.0 {
        epd_make_nan(epd1);
        return;
    }
    debug_assert!(epd1.bits_exponent() == EPD_MAX_BIN);
    debug_assert!(epd2.bits_exponent() == EPD_MAX_BIN);

    let value = epd1.value / epd2.value;
    let exponent = epd1.exponent.wrapping_sub(epd2.exponent);
    epd1.value = value;
    epd1.exponent = exponent;
    epd_normalize(epd1);
}

/// Divides two extended precision double values; the result goes in the
/// third operand.
#[doc(alias = "EpdDivide3")]
pub fn epd_divide3(epd1: &EpDouble, epd2: &EpDouble, epd3: &mut EpDouble) {
    if epd_is_nan(epd1) != 0 || epd_is_nan(epd2) != 0 {
        epd_make_nan(epd3);
        return;
    } else if epd_is_inf(epd1) != 0 || epd_is_inf(epd2) != 0 {
        if epd_is_inf(epd1) != 0 && epd_is_inf(epd2) != 0 {
            epd_make_nan(epd3);
        } else if epd_is_inf(epd1) != 0 {
            let sign = epd1.sign() ^ epd2.sign();
            epd_make_inf(epd3, sign);
        } else {
            let sign = epd1.sign() ^ epd2.sign();
            epd_make_zero(epd3, sign);
        }
        return;
    }
    if epd2.value == 0.0 {
        epd_make_nan(epd3);
        return;
    }
    debug_assert!(epd1.bits_exponent() == EPD_MAX_BIN);
    debug_assert!(epd2.bits_exponent() == EPD_MAX_BIN);

    epd3.value = epd1.value / epd2.value;
    epd3.exponent = epd1.exponent.wrapping_sub(epd2.exponent);
    epd_normalize(epd3);
}

/// Aligns two normalised operands and combines their mantissas with `op`
/// (the shared body of the finite case of the Add/Subtract functions).
/// `neg_far` is the result when the second operand dominates by more than
/// `EPD_MAX_BIN` binary places (`v2` for addition, `v2 * -1.0` for
/// subtraction).
#[inline]
fn aligned(
    v1: f64,
    e1: i32,
    v2: f64,
    e2: i32,
    op: fn(f64, f64) -> f64,
    neg_far: fn(f64) -> f64,
) -> (f64, i32) {
    if e1 > e2 {
        let diff = e1.wrapping_sub(e2);
        let value = if diff <= EPD_MAX_BIN {
            op(v1, v2 / pow2f(diff))
        } else {
            v1
        };
        (value, e1)
    } else if e1 < e2 {
        let diff = e2.wrapping_sub(e1);
        let value = if diff <= EPD_MAX_BIN {
            op(v1 / pow2f(diff), v2)
        } else {
            neg_far(v2)
        };
        (value, e2)
    } else {
        (op(v1, v2), e1)
    }
}

#[inline]
fn add_op(a: f64, b: f64) -> f64 {
    a + b
}

#[inline]
fn sub_op(a: f64, b: f64) -> f64 {
    a - b
}

#[inline]
fn keep(v: f64) -> f64 {
    v
}

#[inline]
fn negate(v: f64) -> f64 {
    v * -1.0
}

/// Adds a double to an extended precision double.
#[doc(alias = "EpdAdd")]
pub fn epd_add(epd1: &mut EpDouble, value: f64) {
    let mut epd2 = EpDouble::default();
    if epd_is_nan(epd1) != 0 || is_nan_double(value) != 0 {
        epd_make_nan(epd1);
        return;
    } else if epd_is_inf(epd1) != 0 || is_inf_double(value) != 0 {
        epd_convert(value, &mut epd2);
        if epd_is_inf(epd1) != 0 && is_inf_double(value) != 0 {
            let sign = epd1.sign() ^ epd2.sign();
            if sign == 1 {
                epd_make_nan(epd1);
            }
        } else if epd_is_inf(&epd2) != 0 {
            epd_copy(&epd2, epd1);
        }
        return;
    }
    debug_assert!(epd1.bits_exponent() == EPD_MAX_BIN);

    epd_convert(value, &mut epd2);
    let (tmp, exponent) = aligned(epd1.value, epd1.exponent, epd2.value, epd2.exponent, add_op, keep);
    epd1.value = tmp;
    epd1.exponent = exponent;
    epd_normalize(epd1);
}

/// Adds an extended precision double to another; the sum goes in the first
/// argument.
#[doc(alias = "EpdAdd2")]
pub fn epd_add2(epd1: &mut EpDouble, epd2: &EpDouble) {
    if epd_is_nan(epd1) != 0 || epd_is_nan(epd2) != 0 {
        epd_make_nan(epd1);
        return;
    } else if epd_is_inf(epd1) != 0 || epd_is_inf(epd2) != 0 {
        if epd_is_inf(epd1) != 0 && epd_is_inf(epd2) != 0 {
            let sign = epd1.sign() ^ epd2.sign();
            if sign == 1 {
                epd_make_nan(epd1);
            }
        } else if epd_is_inf(epd2) != 0 {
            epd_copy(epd2, epd1);
        }
        return;
    }
    debug_assert!(epd1.bits_exponent() == EPD_MAX_BIN);
    debug_assert!(epd2.bits_exponent() == EPD_MAX_BIN);

    let (value, exponent) = aligned(epd1.value, epd1.exponent, epd2.value, epd2.exponent, add_op, keep);
    epd1.value = value;
    epd1.exponent = exponent;
    epd_normalize(epd1);
}

/// Adds two extended precision double values; the result goes in the third
/// operand.
#[doc(alias = "EpdAdd3")]
pub fn epd_add3(epd1: &EpDouble, epd2: &EpDouble, epd3: &mut EpDouble) {
    if epd_is_nan(epd1) != 0 || epd_is_nan(epd2) != 0 {
        epd_make_nan(epd3);
        return;
    } else if epd_is_inf(epd1) != 0 || epd_is_inf(epd2) != 0 {
        if epd_is_inf(epd1) != 0 && epd_is_inf(epd2) != 0 {
            let sign = epd1.sign() ^ epd2.sign();
            if sign == 1 {
                epd_make_nan(epd3);
            } else {
                epd_copy(epd1, epd3);
            }
        } else if epd_is_inf(epd1) != 0 {
            epd_copy(epd1, epd3);
        } else {
            epd_copy(epd2, epd3);
        }
        return;
    }
    debug_assert!(epd1.bits_exponent() == EPD_MAX_BIN);
    debug_assert!(epd2.bits_exponent() == EPD_MAX_BIN);

    let (value, exponent) = aligned(epd1.value, epd1.exponent, epd2.value, epd2.exponent, add_op, keep);
    epd3.value = value;
    epd3.exponent = exponent;
    epd_normalize(epd3);
}

/// Subtracts a double from an extended precision double.
#[doc(alias = "EpdSubtract")]
pub fn epd_subtract(epd1: &mut EpDouble, value: f64) {
    let mut epd2 = EpDouble::default();
    if epd_is_nan(epd1) != 0 || is_nan_double(value) != 0 {
        epd_make_nan(epd1);
        return;
    } else if epd_is_inf(epd1) != 0 || is_inf_double(value) != 0 {
        epd_convert(value, &mut epd2);
        if epd_is_inf(epd1) != 0 && is_inf_double(value) != 0 {
            let sign = epd1.sign() ^ epd2.sign();
            if sign == 0 {
                epd_make_nan(epd1);
            }
        } else if epd_is_inf(&epd2) != 0 {
            epd_copy(&epd2, epd1);
        }
        return;
    }
    debug_assert!(epd1.bits_exponent() == EPD_MAX_BIN);

    epd_convert(value, &mut epd2);
    let (tmp, exponent) = aligned(epd1.value, epd1.exponent, epd2.value, epd2.exponent, sub_op, negate);
    epd1.value = tmp;
    epd1.exponent = exponent;
    epd_normalize(epd1);
}

/// Subtracts an extended precision double from another.
#[doc(alias = "EpdSubtract2")]
pub fn epd_subtract2(epd1: &mut EpDouble, epd2: &EpDouble) {
    if epd_is_nan(epd1) != 0 || epd_is_nan(epd2) != 0 {
        epd_make_nan(epd1);
        return;
    } else if epd_is_inf(epd1) != 0 || epd_is_inf(epd2) != 0 {
        if epd_is_inf(epd1) != 0 && epd_is_inf(epd2) != 0 {
            let sign = epd1.sign() ^ epd2.sign();
            if sign == 0 {
                epd_make_nan(epd1);
            }
        } else if epd_is_inf(epd2) != 0 {
            epd_copy(epd2, epd1);
        }
        return;
    }
    debug_assert!(epd1.bits_exponent() == EPD_MAX_BIN);
    debug_assert!(epd2.bits_exponent() == EPD_MAX_BIN);

    let (value, exponent) = aligned(epd1.value, epd1.exponent, epd2.value, epd2.exponent, sub_op, negate);
    epd1.value = value;
    epd1.exponent = exponent;
    epd_normalize(epd1);
}

/// Subtracts two extended precision double values; the result goes in the
/// third operand.
#[doc(alias = "EpdSubtract3")]
pub fn epd_subtract3(epd1: &EpDouble, epd2: &EpDouble, epd3: &mut EpDouble) {
    if epd_is_nan(epd1) != 0 || epd_is_nan(epd2) != 0 {
        epd_make_nan(epd3);
        return;
    } else if epd_is_inf(epd1) != 0 || epd_is_inf(epd2) != 0 {
        if epd_is_inf(epd1) != 0 && epd_is_inf(epd2) != 0 {
            let sign = epd1.sign() ^ epd2.sign();
            if sign == 0 {
                epd_copy(epd1, epd3);
            } else {
                epd_make_nan(epd3);
            }
        } else if epd_is_inf(epd1) != 0 {
            epd_copy(epd1, epd3);
        } else {
            let sign = epd2.sign() ^ 0x1;
            epd_make_inf(epd3, sign);
        }
        return;
    }
    debug_assert!(epd1.bits_exponent() == EPD_MAX_BIN);
    debug_assert!(epd2.bits_exponent() == EPD_MAX_BIN);

    let (value, exponent) = aligned(epd1.value, epd1.exponent, epd2.value, epd2.exponent, sub_op, negate);
    epd3.value = value;
    epd3.exponent = exponent;
    epd_normalize(epd3);
}

/// Computes `2^n` in extended precision.
#[doc(alias = "EpdPow2")]
pub fn epd_pow2(n: i32, epd: &mut EpDouble) {
    if n <= EPD_MAX_BIN {
        epd_convert(pow2f(n), epd);
    } else {
        let mut epd1 = EpDouble::default();
        let mut epd2 = EpDouble::default();
        let n1 = n / 2;
        let n2 = n - n1;
        epd_pow2(n1, &mut epd1);
        epd_pow2(n2, &mut epd2);
        epd_multiply3(&epd1, &epd2, epd);
    }
}

/// Computes `2^n` in extended precision with a decimal exponent.
#[doc(alias = "EpdPow2Decimal")]
pub fn epd_pow2_decimal(n: i32, epd: &mut EpDouble) {
    if n <= EPD_MAX_BIN {
        epd.value = pow2f(n);
        epd.exponent = 0;
        epd_normalize_decimal(epd);
    } else {
        let mut epd1 = EpDouble::default();
        let mut epd2 = EpDouble::default();
        let n1 = n / 2;
        let n2 = n - n1;
        epd_pow2_decimal(n1, &mut epd1);
        epd_pow2_decimal(n2, &mut epd2);
        epd_multiply3_decimal(&epd1, &epd2, epd);
    }
}

/// Normalizes an extended precision double value: the exponent field of the
/// mantissa is set to `EPD_MAX_BIN` (mantissa in `[1, 2)`) and the
/// difference is moved to `exponent`.
#[doc(alias = "EpdNormalize")]
pub fn epd_normalize(epd: &mut EpDouble) {
    if is_nan_or_inf_double(epd.value) != 0 {
        epd.exponent = 0;
        return;
    }
    let mut exponent = epd_get_exponent(epd.value);
    if exponent == EPD_MAX_BIN {
        return;
    }
    exponent -= EPD_MAX_BIN;
    epd.value = set_bits_exponent(epd.value, EPD_MAX_BIN);
    epd.exponent = epd.exponent.wrapping_add(exponent);
}

/// Normalizes an extended precision double value to a decimal exponent.
#[doc(alias = "EpdNormalizeDecimal")]
pub fn epd_normalize_decimal(epd: &mut EpDouble) {
    if is_nan_or_inf_double(epd.value) != 0 {
        epd.exponent = 0;
        return;
    }
    let exponent = epd_get_exponent_decimal(epd.value);
    epd.value /= 10.0_f64.powf(exponent as f64);
    epd.exponent = epd.exponent.wrapping_add(exponent);
}

/// Returns the value and decimal exponent of an `EpDouble` (C: out
/// parameters).
#[doc(alias = "EpdGetValueAndDecimalExponent")]
pub fn epd_get_value_and_decimal_exponent(epd: &EpDouble) -> (f64, i32) {
    if epd_is_nan_or_inf(epd) != 0 {
        return (0.0, EPD_EXP_INF);
    }
    if epd_is_zero(epd) != 0 {
        return (0.0, 0);
    }
    let mut epd1 = EpDouble {
        value: epd.value,
        exponent: 0,
    };
    let mut epd2 = EpDouble::default();
    epd_pow2_decimal(epd.exponent, &mut epd2);
    epd_multiply2_decimal(&mut epd1, &epd2);
    (epd1.value, epd1.exponent)
}

/// Returns the exponent field of a double.
#[doc(alias = "EpdGetExponent")]
pub fn epd_get_exponent(value: f64) -> i32 {
    bits_exponent(value)
}

/// Returns the decimal exponent of a double, as printed by `%E`. (For NaN
/// and infinity `%E` has no exponent and C dereferences NULL; 0 is returned
/// here.)
#[doc(alias = "EpdGetExponentDecimal")]
pub fn epd_get_exponent_decimal(value: f64) -> i32 {
    let s = cfmt::fmt_e(value, 6, true);
    match s.find('E') {
        Some(pos) => s[pos + 1..].parse().unwrap_or(0),
        None => 0,
    }
}

/// Makes an `EpDouble` infinite with the given sign bit.
#[doc(alias = "EpdMakeInf")]
pub fn epd_make_inf(epd: &mut EpDouble, sign: i32) {
    epd.value = f64::from_bits(((sign as u64 & 1) << 63) | (0x7ff_u64 << 52));
    epd.exponent = 0;
}

/// Makes an `EpDouble` zero with the given sign bit.
#[doc(alias = "EpdMakeZero")]
pub fn epd_make_zero(epd: &mut EpDouble, sign: i32) {
    epd.value = f64::from_bits((sign as u64 & 1) << 63);
    epd.exponent = 0;
}

/// Makes an `EpDouble` NaN (the negative quiet NaN with zero payload).
#[doc(alias = "EpdMakeNan")]
pub fn epd_make_nan(epd: &mut EpDouble) {
    epd.value = f64::from_bits((1_u64 << 63) | (0x7ff_u64 << 52) | (1_u64 << 51));
    epd.exponent = 0;
}

/// Copies an `EpDouble`.
#[doc(alias = "EpdCopy")]
pub fn epd_copy(from: &EpDouble, to: &mut EpDouble) {
    to.value = from.value;
    to.exponent = from.exponent;
}

/// Checks whether the value is infinite: 1 for `+inf`, -1 for `-inf`, 0
/// otherwise.
#[doc(alias = "EpdIsInf")]
pub fn epd_is_inf(epd: &EpDouble) -> i32 {
    is_inf_double(epd.value)
}

/// Checks whether the value is zero (1 or 0).
#[doc(alias = "EpdIsZero")]
pub fn epd_is_zero(epd: &EpDouble) -> i32 {
    (epd.value == 0.0) as i32
}

/// Checks whether the value is NaN (1 or 0).
#[doc(alias = "EpdIsNan")]
pub fn epd_is_nan(epd: &EpDouble) -> i32 {
    is_nan_double(epd.value)
}

/// Checks whether the value is NaN or infinite (1 or 0).
#[doc(alias = "EpdIsNanOrInf")]
pub fn epd_is_nan_or_inf(epd: &EpDouble) -> i32 {
    is_nan_or_inf_double(epd.value)
}

/// Checks whether a double is infinite: 1 for `+inf`, -1 for `-inf`, 0
/// otherwise.
#[doc(alias = "IsInfDouble")]
pub fn is_inf_double(value: f64) -> i32 {
    let (m0, m1) = bits_mantissa(value);
    if bits_exponent(value) == EPD_EXP_INF && m0 == 0 && m1 == 0 {
        if bits_sign(value) == 0 {
            1
        } else {
            -1
        }
    } else {
        0
    }
}

/// Checks whether a double is the NaN produced by [`epd_make_nan`] (sign set,
/// quiet bit set, zero payload): 1 or 0. Other NaNs are not recognised, as
/// in C.
#[doc(alias = "IsNanDouble")]
pub fn is_nan_double(value: f64) -> i32 {
    let (m0, quiet) = nan_fields(value);
    let m1 = value.to_bits() & 0xffff_ffff;
    (bits_exponent(value) == EPD_EXP_INF && bits_sign(value) == 1 && quiet == 1 && m0 == 0 && m1 == 0)
        as i32
}

/// Checks whether a double is NaN (in the sense of [`is_nan_double`]) or
/// infinite: 1 or 0.
#[doc(alias = "IsNanOrInfDouble")]
pub fn is_nan_or_inf_double(value: f64) -> i32 {
    let (m0, quiet) = nan_fields(value);
    let m1 = value.to_bits() & 0xffff_ffff;
    (bits_exponent(value) == EPD_EXP_INF
        && m0 == 0
        && m1 == 0
        && (bits_sign(value) == 1 || quiet == 0)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convert_and_print() {
        let e = EpDouble::from_f64(1.0);
        assert_eq!(e.to_bits(), (1.0f64.to_bits(), 0));
        assert_eq!(epd_get_string(&e), "1.000000e+00");
        let z = EpDouble::from_f64(0.0);
        // C quirk: zero normalises to 1.0 * 2^-1023.
        assert_eq!(z.to_bits(), (1.0f64.to_bits(), -1023));
        let mut p = EpDouble::default();
        epd_pow2(2000, &mut p);
        assert_eq!(epd_get_string(&p), "1.148131e+602");
        let mut n = EpDouble::default();
        epd_make_nan(&mut n);
        assert_eq!(epd_get_string(&n), "NaN");
        epd_make_inf(&mut n, 1);
        assert_eq!(epd_get_string(&n), "-inf");
        epd_make_zero(&mut n, 0);
        assert_eq!(epd_get_string(&n), "0.000000e+00");
        let mut x = EpDouble::from_f64(3.0);
        epd_multiply(&mut x, 1e-300);
        epd_multiply(&mut x, 1e-300);
        // C quirk: EpdPow2Decimal underflows for exponents below -1074.
        assert_eq!(epd_get_string(&x), "0.000000e+00");
    }
}
