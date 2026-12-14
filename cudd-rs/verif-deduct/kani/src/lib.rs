//! Bounded (Kani) complement to the Verus proofs: `Cudd_ApaIntDivision`
//! divides through `f64`, which Verus cannot reason about. The two
//! functions below are verbatim copies of `cudd/src/cudd/apa.rs`
//! (`../check_sync.py` checks them).
#![allow(dead_code)]

pub type DdApaDigit = u32;
pub type DdApaDoubleDigit = u64;
pub const DD_APA_BITS: i32 = 32;
pub const DD_APA_BASE: DdApaDoubleDigit = 1 << DD_APA_BITS;

#[inline]
fn c_double_to_uint(x: f64) -> u32 {
    const TWO_63: f64 = 9_223_372_036_854_775_808.0; // 2^63, exact
    if x.is_nan() || !(-TWO_63..TWO_63).contains(&x) {
        0
    } else {
        (x as i64) as u32
    }
}

pub fn apa_int_division(
    digits: i32,
    dividend: &[DdApaDigit],
    divisor: u32,
    quotient: &mut [DdApaDigit],
) -> u32 {
    let mut remainder: u32 = 0;
    let ddiv = divisor as f64;
    for i in 0..digits.max(0) as usize {
        let partial = remainder as f64 * DD_APA_BASE as f64 + dividend[i] as f64;
        quotient[i] = c_double_to_uint(partial / ddiv);
        remainder = c_double_to_uint(partial - (quotient[i] as f64 * ddiv));
    }
    remainder
}

/// One step of the loop body, isolated (same expressions as above).
fn int_division_step(remainder: u32, digit: u32, ddiv: f64) -> (u32, u32) {
    let partial = remainder as f64 * DD_APA_BASE as f64 + digit as f64;
    let q = c_double_to_uint(partial / ddiv);
    let r = c_double_to_uint(partial - (q as f64 * ddiv));
    (q, r)
}

#[cfg(kani)]
mod harness {
    use super::*;

    /// The precise positive statement: for every divisor in 1..=2^21, every
    /// incoming remainder < divisor and every digit, one step is exact
    /// (q*D + r == remainder*2^32 + digit and r < D). By induction over the
    /// digits (the loop carries only `remainder`), the whole division is
    /// exact for divisors <= 2^21 and any number of digits.
    #[kani::proof]
    fn int_division_step_exact_divisor_le_2_21() {
        let d: u32 = kani::any();
        let rem: u32 = kani::any();
        let x: u32 = kani::any();
        kani::assume(d >= 1 && d <= (1 << 21));
        kani::assume(rem < d);
        let (q, r) = int_division_step(rem, x, d as f64);
        let partial = ((rem as u64) << 32) | x as u64;
        assert!(r < d);
        assert!((q as u64) * (d as u64) + r as u64 == partial);
    }

    /// The step harness uses the isolated copy; this one ties it to the
    /// real loop for one digit.
    #[kani::proof]
    fn int_division_one_digit_matches_step() {
        let d: u32 = kani::any();
        let x: u32 = kani::any();
        kani::assume(d >= 1);
        let mut q = [0u32; 1];
        let r = apa_int_division(1, &[x], d, &mut q);
        let (q1, r1) = int_division_step(0, x, d as f64);
        assert!(q[0] == q1 && r == r1);
    }

    /// Known failure (VERIF-1): 0xfffffffe_ffffffff / 0xffffffff gives
    /// q = 0, r = 0 instead of q = 0xffffffff, r = 0xfffffffe.
    #[kani::proof]
    fn int_division_known_counterexample() {
        let mut q = [0u32; 2];
        let r = apa_int_division(2, &[0xffff_fffe, 0xffff_ffff], 0xffff_ffff, &mut q);
        assert!(q == [0, 0] && r == 0);
    }
}
