//! Bounded (Kani) complement to the Verus proofs: `Cudd_ApaIntDivision`
//! divides through `f64`, which Verus cannot reason about. The two
//! functions below are verbatim copies of `cudd/src/cudd/apa.rs`
//! (`../check_sync.py` checks them).
#![allow(dead_code)]

pub mod st_map;
pub mod prime_wrap;
pub mod qsort_diff;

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

/// Plain tests (`cargo test --release` in this crate): evidence for the
/// D <= 2^21 bound where the Kani proof is too expensive, and the
/// boundary above it.
#[cfg(test)]
mod tests {
    use super::*;

    fn step_ok(rem: u32, x: u32, d: u32) -> bool {
        let (q, r) = int_division_step(rem, x, d as f64);
        let partial = ((rem as u64) << 32) | x as u64;
        r < d && (q as u64) * (d as u64) + r as u64 == partial
    }

    /// xorshift64*, fixed seed.
    fn rng(s: &mut u64) -> u64 {
        *s ^= *s >> 12;
        *s ^= *s << 25;
        *s ^= *s >> 27;
        s.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    #[test]
    fn exact_for_divisors_up_to_2_21() {
        let mut s = 0x9e37_79b9_7f4a_7c15u64;
        let mut n = 0u64;
        // adversarial: largest remainder (fraction (D-1)/D closest to 1),
        // extreme digits, every divisor near the bound and many random ones
        let mut ds: Vec<u32> = (1..=4096).collect();
        ds.extend(((1u32 << 21) - 4096)..=(1u32 << 21));
        for _ in 0..20000 {
            ds.push((rng(&mut s) % (1 << 21)) as u32 + 1);
        }
        for &d in &ds {
            for rem in [0, 1, d / 2, d - 2, d - 1] {
                if rem >= d {
                    continue;
                }
                for x in [0u32, 1, 0x7fff_ffff, 0x8000_0000, 0xffff_fffe, 0xffff_ffff, rng(&mut s) as u32] {
                    assert!(step_ok(rem, x, d), "rem={rem} x={x} d={d}");
                    n += 1;
                }
            }
        }
        for _ in 0..5_000_000 {
            let d = (rng(&mut s) % (1 << 21)) as u32 + 1;
            let rem = (rng(&mut s) % d as u64) as u32;
            let x = rng(&mut s) as u32;
            assert!(step_ok(rem, x, d), "rem={rem} x={x} d={d}");
            n += 1;
        }
        eprintln!("exact_for_divisors_up_to_2_21: {n} steps checked");
    }

    /// 2-digit reproducer at the boundary: 0x00200000_ffffffff / 0x200001.
    #[test]
    fn boundary_reproducer() {
        let n: u64 = 0x0020_0000_ffff_ffff;
        let d: u32 = 0x20_0001;
        let mut q = [0u32; 2];
        let r = apa_int_division(2, &[0x0020_0000, 0xffff_ffff], d, &mut q);
        let got_q = ((q[0] as u64) << 32) | q[1] as u64;
        eprintln!("boundary: got q={got_q:#x} r={r:#x}; exact q={:#x} r={:#x}", n / d as u64, n % d as u64);
        assert!(got_q != n / d as u64 || r as u64 != n % d as u64);
        // one less in the divisor: exact
        let d2 = 0x20_0000u32;
        let mut q2 = [0u32; 2];
        let r2 = apa_int_division(2, &[0x001f_ffff, 0xffff_ffff], d2, &mut q2);
        let n2: u64 = 0x001f_ffff_ffff_ffff;
        assert_eq!((((q2[0] as u64) << 32) | q2[1] as u64, r2 as u64), (n2 / d2 as u64, n2 % d2 as u64));
    }

    /// Where exactness first breaks above 2^21, on the adversarial inputs
    /// rem = D-1, x = 0xffffffff (scanning D upward).
    #[test]
    fn first_failure_above_2_21() {
        let mut first = None;
        for d in (1u32 << 21)..(1u32 << 23) {
            if !step_ok(d - 1, 0xffff_ffff, d) {
                first = Some(d);
                break;
            }
        }
        eprintln!("first failing divisor (rem=D-1, x=0xffffffff): {first:?}");
        let d = first.expect("a failure exists below 2^23");
        assert!(d > (1 << 21));
    }
}
