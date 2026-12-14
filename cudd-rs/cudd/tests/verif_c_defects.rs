//! C defects found by VERIF-1 and kept by the faithful port (pinned here so
//! that a "fix" on one side only is noticed). See PROGRESS.md, Deviations.

use cudd::cudd::table::cudd_prime;

/// `Cudd_Prime` tests divisors while `(unsigned)(i * i) <= p`. Above
/// 65535^2 = 4294836225 the 32-bit square wraps (65537^2 mod 2^32 = 131073),
/// so trial division runs on until `i == p` and every prime is rejected; the
/// search then wraps past 2^32 and stops at 1. libcudd.a gives the same
/// result: `Cudd_Prime(4294967291) == 1` (4294967291 is the largest 32-bit
/// prime). About 2^31 loop iterations: a few seconds even in debug builds.
#[test]
fn cudd_prime_wraps_above_65535_squared() {
    assert_eq!(cudd_prime(4294967291), 1);
}

/// Below the threshold the function is correct (Kani + CBMC prove C == Rust
/// for all p < 2^10, see verif/REPORT.md; here a few spot checks).
#[test]
fn cudd_prime_small_values() {
    let expect = [(0u32, 1u32), (1, 1), (2, 3), (3, 3), (8, 11), (65520, 65521), (65536, 65537)];
    for (p, q) in expect {
        assert_eq!(cudd_prime(p), q, "cudd_prime({p})");
    }
}

/// `Cudd_ApaIntDivision` divides through `double` (C marks it deprecated:
/// its correctness assumption fails on 64-bit CPUs). Once the running
/// remainder times 2^32 exceeds 2^53, results are wrong; the quotient digit
/// can even round up to 2^32 and wrap to 0. libcudd.a gives exactly these
/// values (q = 0, r = 0 for the first case). Found by the Kani harness
/// `apa_int_division_exact` (verif/src/lib.rs).
#[test]
fn apa_int_division_inexact_like_c() {
    use cudd::cudd::apa::apa_int_division;
    let mut q = [0u32; 2];
    // 0xfffffffe_ffffffff / 0xffffffff: exact q = 0xffffffff, r = 0xfffffffe.
    let r = apa_int_division(2, &[0xFFFF_FFFE, 0xFFFF_FFFF], 0xFFFF_FFFF, &mut q);
    assert_eq!((q, r), ([0, 0], 0));
    // 0xfffffffe_12345679 / 0xffffffff: exact r = 0x12345678.
    let r = apa_int_division(2, &[0xFFFF_FFFE, 0x1234_5679], 0xFFFF_FFFF, &mut q);
    assert_eq!((q, r), ([0, 0xFFFF_FFFF], 0x1234_5800));
    // Small operands are exact.
    let r = apa_int_division(2, &[1, 0], 3, &mut q);
    assert_eq!((q, r), ([0, 0x5555_5555], 1));
}
