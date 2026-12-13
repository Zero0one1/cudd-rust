//! C `printf` floating-point conversions (`%e`, `%E`, `%f`, `%g`, `%G`).
//!
//! CUDD prints numbers with `printf`, and several outputs (EPD strings,
//! `Cudd_PrintInfo`, nanotrav golden files) must match C byte for byte. Rust's
//! `{:.*e}` / `{:.*}` produce the exact, correctly rounded decimal expansion
//! with ties-to-even, which is what glibc does in the default rounding mode, so
//! these helpers only have to reproduce C's layout (sign, exponent with at
//! least two digits, `%g` style selection and trailing-zero removal, and the
//! `inf`/`nan` spellings). The differential tests check them against
//! `snprintf`.

/// Sign prefix used by C for a value (also for `-0.0` and negative NaNs).
fn sign_prefix(v: f64) -> &'static str {
    if v.is_sign_negative() {
        "-"
    } else {
        ""
    }
}

/// Spelling of a non-finite value (`inf`, `-inf`, `nan`, `-nan`), as glibc.
fn non_finite(v: f64, upper: bool) -> String {
    let body = if v.is_nan() { "nan" } else { "inf" };
    let s = format!("{}{}", sign_prefix(v), body);
    if upper {
        s.to_uppercase()
    } else {
        s
    }
}

/// Splits Rust's `{:.*e}` output of a non-negative finite value into the
/// mantissa digits and the decimal exponent.
fn rust_exp_parts(abs: f64, prec: usize) -> (String, i32) {
    let s = format!("{:.*e}", prec, abs);
    let pos = s.find('e').expect("exponential format contains 'e'");
    let exp: i32 = s[pos + 1..].parse().expect("valid exponent");
    (s[..pos].to_string(), exp)
}

/// Decimal exponent of a non-zero finite value before any rounding
/// (`floor(log10(abs))`, from the shortest round-trip representation).
fn unrounded_exponent(abs: f64) -> i32 {
    let s = format!("{:e}", abs);
    s[s.find('e').expect("exponential format") + 1..]
        .parse()
        .expect("valid exponent")
}

/// Formats an exponent the way C does: sign and at least two digits.
fn c_exponent(exp: i32, upper: bool) -> String {
    format!(
        "{}{}{:02}",
        if upper { 'E' } else { 'e' },
        if exp < 0 { '-' } else { '+' },
        exp.unsigned_abs()
    )
}

/// C `%.<prec>e` (or `%.<prec>E` when `upper`).
pub fn fmt_e(v: f64, prec: usize, upper: bool) -> String {
    if !v.is_finite() {
        return non_finite(v, upper);
    }
    let (mant, exp) = rust_exp_parts(v.abs(), prec);
    format!("{}{}{}", sign_prefix(v), mant, c_exponent(exp, upper))
}

/// C `%.<prec>f`.
pub fn fmt_f(v: f64, prec: usize) -> String {
    if !v.is_finite() {
        return non_finite(v, false);
    }
    format!("{}{:.*}", sign_prefix(v), prec, v.abs())
}

/// Removes trailing zeros of the fractional part (and a dangling point).
fn strip_fraction_zeros(s: &str) -> &str {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        s
    }
}

/// C `%.<prec>g` (`%#.<prec>g` when `alt`, `%G` when `upper`).
pub fn fmt_g(v: f64, prec: usize, alt: bool, upper: bool) -> String {
    if !v.is_finite() {
        return non_finite(v, upper);
    }
    let p = if prec == 0 { 1 } else { prec };
    let abs = v.abs();
    // Exponent X of the %e conversion with precision P - 1.
    let (mant, x) = rust_exp_parts(abs, p - 1);
    let x = if abs == 0.0 { 0 } else { x };
    let sign = sign_prefix(v);
    if (p as i64) > x as i64 && x >= -4 {
        let fprec = (p as i64 - 1 - x as i64) as usize;
        let body = format!("{:.*}", fprec, abs);
        let body = if alt {
            if body.contains('.') {
                body
            } else {
                format!("{}.", body)
            }
        } else {
            strip_fraction_zeros(&body).to_string()
        };
        format!("{}{}", sign, body)
    } else {
        // glibc quirk (visible only with '#'): when the unrounded exponent
        // is P - 1 and rounding carries it to P, glibc keeps the number of
        // fraction digits planned for the %f style (zero) in the %e output,
        // e.g. `%#.2g` of 99.96 is "1.e+02", not "1.0e+02".
        let mant = if alt && abs != 0.0 && x as i64 == p as i64 && unrounded_exponent(abs) as i64 == p as i64 - 1 {
            rust_exp_parts(abs, 0).0
        } else {
            mant
        };
        let mant = if alt {
            if mant.contains('.') {
                mant
            } else {
                format!("{}.", mant)
            }
        } else {
            strip_fraction_zeros(&mant).to_string()
        };
        format!("{}{}{}", sign, mant, c_exponent(x, upper))
    }
}

/// C `%g` (precision 6).
pub fn fmt_g6(v: f64) -> String {
    fmt_g(v, 6, false, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_layouts() {
        assert_eq!(fmt_e(1.25, 1, false), "1.2e+00");
        assert_eq!(fmt_e(-0.0, 6, false), "-0.000000e+00");
        assert_eq!(fmt_e(1e300, 6, true), "1.000000E+300");
        assert_eq!(fmt_e(5e-324, 2, false), "4.94e-324");
        assert_eq!(fmt_g6(0.125), "0.125");
        assert_eq!(fmt_g6(123456789.0), "1.23457e+08");
        assert_eq!(fmt_g6(9.9999995), "10");
        assert_eq!(fmt_g6(1e-5), "1e-05");
        assert_eq!(fmt_g6(0.0001), "0.0001");
        assert_eq!(fmt_g6(100000.0), "100000");
        assert_eq!(fmt_g6(1000000.0), "1e+06");
        assert_eq!(fmt_g6(-0.0), "-0");
        assert_eq!(fmt_g(1.0, 3, true, false), "1.00");
        assert_eq!(fmt_g(99.96, 2, true, false), "1.e+02"); // glibc quirk
        assert_eq!(fmt_g(99.96, 3, true, false), "100.");
        assert_eq!(fmt_g6(f64::NEG_INFINITY), "-inf");
        assert_eq!(fmt_e(f64::INFINITY, 6, true), "INF");
        assert_eq!(fmt_f(2.5, 0), "2");
        assert_eq!(fmt_f(-1.0e-9, 3), "-0.000");
    }
}
