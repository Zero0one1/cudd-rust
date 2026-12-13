//! Thin adapters from the core to the `util` port (P0-support).
//!
//! The core stores times as C's `unsigned long`, hence `u64`; number printing
//! goes through [`crate::util::cfmt`] (byte-identical to glibc). Only the
//! printf flags the core needs on top of `%g` (`% g`, `%-9g`) live here.

use crate::util::cfmt;

pub(crate) use crate::util::get_soft_data_limit;

/// `util_cpu_time()` as stored by CUDD (`unsigned long`).
pub(crate) fn util_cpu_time() -> u64 {
    crate::util::util_cpu_time() as u64
}

/// C `printf("%g", x)`.
pub(crate) fn fmt_g(x: f64) -> String {
    cfmt::fmt_g6(x)
}

/// C `printf("% g", x)` (space flag: a blank before non-negative values;
/// glibc also puts it before `nan`/`inf`).
pub(crate) fn fmt_g_space(x: f64) -> String {
    let s = fmt_g(x);
    if s.starts_with('-') {
        s
    } else {
        format!(" {}", s)
    }
}

/// C `printf("%-9g", x)`.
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
        assert_eq!(fmt_g_space(-1.0), "-1");
        assert_eq!(fmt_g_left9(1.0), "1        ");
    }
}
