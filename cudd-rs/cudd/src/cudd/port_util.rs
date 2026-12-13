//! Minimal stand-ins for the parts of `util/` that the core needs.
//!
//! TODO(P0-support): replace with the real port of `util/` (cpu_time.c,
//! datalimit.c) once it lands; the semantics here follow those C files.

use std::sync::OnceLock;

/// `RLIMIT_DATA_DEFAULT` of `util/datalimit.c` (256MB).
pub(crate) const RLIMIT_DATA_DEFAULT: usize = 268435456;

/// `getSoftDataLimit` (util/datalimit.c): the soft data size limit, or
/// `RLIMIT_DATA_DEFAULT` if it is unlimited or cannot be determined.
///
/// Safe Rust cannot call `getrlimit`; on Linux the same value is read from
/// `/proc/self/limits`.
pub(crate) fn get_soft_data_limit() -> usize {
    if let Ok(s) = std::fs::read_to_string("/proc/self/limits") {
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("Max data size") {
                let soft = rest.split_whitespace().next().unwrap_or("unlimited");
                return match soft.parse::<usize>() {
                    Ok(v) => v,
                    Err(_) => RLIMIT_DATA_DEFAULT,
                };
            }
        }
    }
    RLIMIT_DATA_DEFAULT
}

/// `util_cpu_time` (util/cpu_time.c): processor time used by the process in
/// milliseconds (user + system).
///
/// Safe Rust cannot call `times`; on Linux the value is read from
/// `/proc/self/stat` (assuming the usual 100 clock ticks per second). If that
/// fails, wall-clock time since the first call is used.
pub(crate) fn util_cpu_time() -> u64 {
    if let Ok(s) = std::fs::read_to_string("/proc/self/stat") {
        // The command name (field 2) may contain spaces; skip past ')'.
        if let Some(pos) = s.rfind(')') {
            let fields: Vec<&str> = s[pos + 1..].split_whitespace().collect();
            // fields[0] is field 3 (state); utime is field 14, stime field 15.
            if fields.len() > 13 {
                if let (Ok(u), Ok(st)) = (fields[11].parse::<u64>(), fields[12].parse::<u64>()) {
                    return ((u + st) as f64 * (1000.0 / 100.0)) as u64;
                }
            }
        }
    }
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
}

/// Formats `x` like C's `printf("%.{prec}g", x)` (without width or flags).
pub(crate) fn fmt_g_prec(x: f64, prec: usize) -> String {
    if x.is_nan() {
        return if x.is_sign_negative() { "-nan".to_string() } else { "nan".to_string() };
    }
    if x.is_infinite() {
        return if x < 0.0 { "-inf".to_string() } else { "inf".to_string() };
    }
    let p = if prec == 0 { 1 } else { prec };
    if x == 0.0 {
        return if x.is_sign_negative() { "-0".to_string() } else { "0".to_string() };
    }
    // Determine the exponent after rounding to p significant digits.
    let e_repr = format!("{:.*e}", p - 1, x);
    let epos = e_repr.find('e').unwrap();
    let exp: i32 = e_repr[epos + 1..].parse().unwrap();
    let s = if exp < -4 || exp >= p as i32 {
        // Exponential notation with trailing zeros removed.
        let mant = strip_trailing_zeros(&e_repr[..epos]);
        let sign = if exp < 0 { '-' } else { '+' };
        format!("{}e{}{:02}", mant, sign, exp.abs())
    } else {
        let decimals = (p as i32 - 1 - exp).max(0) as usize;
        strip_trailing_zeros(&format!("{:.*}", decimals, x))
    };
    s
}

fn strip_trailing_zeros(s: &str) -> String {
    if s.contains('.') {
        let t = s.trim_end_matches('0');
        t.trim_end_matches('.').to_string()
    } else {
        s.to_string()
    }
}

/// Formats `x` like C's `printf("%g", x)`.
pub(crate) fn fmt_g(x: f64) -> String {
    fmt_g_prec(x, 6)
}

/// Formats `x` like C's `printf("% g", x)` (space flag).
pub(crate) fn fmt_g_space(x: f64) -> String {
    let s = fmt_g(x);
    if s.starts_with('-') {
        s
    } else {
        format!(" {}", s)
    }
}

/// Formats `x` like C's `printf("%-9g", x)`.
pub(crate) fn fmt_g_left9(x: f64) -> String {
    format!("{:<9}", fmt_g(x))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn g_format_matches_c() {
        assert_eq!(fmt_g(0.0), "0");
        assert_eq!(fmt_g(1.0), "1");
        assert_eq!(fmt_g(16.0), "16");
        assert_eq!(fmt_g(0.5), "0.5");
        assert_eq!(fmt_g(123456.0), "123456");
        assert_eq!(fmt_g(1234567.0), "1.23457e+06");
        assert_eq!(fmt_g(0.0001), "0.0001");
        assert_eq!(fmt_g(0.00001), "1e-05");
        assert_eq!(fmt_g(1e100), "1e+100");
        assert_eq!(fmt_g(2.5e-7), "2.5e-07");
        assert_eq!(fmt_g(999999.5), "1e+06");
        assert_eq!(fmt_g(f64::INFINITY), "inf");
        assert_eq!(fmt_g(-3.25), "-3.25");
        assert_eq!(fmt_g_space(1.0), " 1");
        assert_eq!(fmt_g_left9(1.0), "1        ");
        assert_eq!(fmt_g_prec(0.333333333, 3), "0.333");
    }
}
