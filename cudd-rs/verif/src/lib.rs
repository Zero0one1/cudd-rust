//! C-vs-Rust equivalence harnesses (VERIF-1, level 6).
//!
//! Each harness calls a function of the CUDD C sources (compiled by Kani's
//! `goto-cc` from `csrc/c_side.c` and `../src_c/cudd/cuddTable.c`, see
//! `run_ffi.sh`) and the Rust port on the same symbolic inputs, and asserts
//! that the results are equal for *all* inputs in the stated domain.
//! Compiled only under `cargo kani` (`-Z c-ffi`).

#[cfg(kani)]
mod harnesses {
    use cudd::verif_kani::exports::{cache_posn2, cache_posn3, dd_hash_u32, ptr_of};

    extern "C" {
        fn c_ddHash(f: u64, g: u64, s: i32) -> u32;
        fn c_cache_posn2(op: u64, f: u64, g: u64, shift: i32) -> u32;
        fn c_cache_posn3(op: u64, f: u64, g: u64, h: u64, shift: i32) -> u32;
        fn Cudd_Prime(p: u32) -> u32;
    }

    fn any_shift() -> i32 {
        let s: i32 = kani::any();
        kani::assume((0..=31).contains(&s));
        s
    }

    /// `ddHash(f, g, s)` of cuddInt.h on arbitrary 64-bit pointers equals the
    /// Rust `dd_hash(uptr(f), uptr(g), s)` (truncation to `unsigned` included).
    #[kani::proof]
    fn ddhash_c_eq_rust_any_pointer() {
        let (p, q): (u64, u64) = (kani::any(), kani::any());
        let s = any_shift();
        let c = unsafe { c_ddHash(p, q, s) };
        assert_eq!(c, dd_hash_u32(p as u32, q as u32, s));
    }

    /// The unique-table slot of `cuddUniqueInter` for children `T`, `E`:
    /// C on the pseudo pointers, Rust on the handles.
    #[kani::proof]
    fn ddhash_c_eq_rust_handles() {
        let (t, e): (u32, u32) = (kani::any(), kani::any());
        let s = any_shift();
        let c = unsafe { c_ddHash(ptr_of(t), ptr_of(e), s) };
        assert_eq!(c, dd_hash_u32(ptr_of(t) as u32, ptr_of(e) as u32, s));
    }

    /// Cache slot of a two-operand entry (`cuddCacheLookup2`), for every
    /// operator word `h` and all handles.
    #[kani::proof]
    fn cache_posn2_c_eq_rust() {
        let (h, f, g): (u64, u32, u32) = (kani::any(), kani::any(), kani::any());
        let s = any_shift();
        let c = unsafe { c_cache_posn2(h, ptr_of(f), ptr_of(g), s) };
        assert_eq!(c, cache_posn2(h, f, g, s));
    }

    /// Cache slot of a three-operand entry (`cuddCacheLookup`), for every
    /// tag below 0x100 and all handles.
    #[kani::proof]
    fn cache_posn3_c_eq_rust() {
        let op: u64 = kani::any();
        kani::assume(op < 0x100);
        let (f, g, h): (u32, u32, u32) = (kani::any(), kani::any(), kani::any());
        let s = any_shift();
        let c = unsafe { c_cache_posn3(op, ptr_of(f), ptr_of(g), ptr_of(h), s) };
        assert_eq!(c, cache_posn3(op, f, g, h, s));
    }

    /// `Cudd_Prime` (cuddTable.c, real C body) equals `cudd_prime` for all
    /// `p < 2^8`. Both are nested loops: the outer one runs at most the
    /// largest prime gap below 2^8 plus one (15), the inner one at most
    /// `sqrt(257) / 2 + 1` times, so unwinding 18 is complete (Kani checks
    /// the unwinding assertions).
    #[kani::proof]
    #[kani::unwind(18)]
    fn cudd_prime_c_eq_rust_small() {
        let p: u32 = kani::any();
        kani::assume(p < 1 << 8);
        let c = unsafe { Cudd_Prime(p) };
        assert_eq!(c, cudd::cudd::table::cudd_prime(p));
    }

    /* ----- cuddApa.c: arbitrary-precision arithmetic, 2-digit numbers ----- */

    use cudd::cudd::apa;

    extern "C" {
        fn Cudd_ApaAdd(digits: i32, a: *const u32, b: *const u32, sum: *mut u32) -> u32;
        fn Cudd_ApaSubtract(digits: i32, a: *const u32, b: *const u32, diff: *mut u32) -> u32;
        fn Cudd_ApaShortDivision(digits: i32, dividend: *const u32, divisor: u32, quotient: *mut u32) -> u32;
        fn Cudd_ApaIntDivision(digits: i32, dividend: *const u32, divisor: u32, quotient: *mut u32) -> u32;
        fn c_ApaShiftRight(digits: i32, in_: u32, a: *const u32, b: *mut u32) -> i32;
        fn Cudd_ApaCompare(df: i32, first: *const u32, ds: i32, second: *const u32) -> i32;
        fn c_ApaPowerOfTwo(digits: i32, number: *mut u32, power: i32) -> i32;
    }

    const D: usize = 2;

    // Arrays are compared element by element: `assert_eq!` on arrays calls
    // `memcmp`, whose loop would need a larger unwinding bound.
    fn any_apa() -> [u32; D] {
        [kani::any(), kani::any()]
    }

    #[kani::proof]
    #[kani::unwind(3)]
    fn apa_add_c_eq_rust() {
        let (a, b) = (any_apa(), any_apa());
        let (mut sc, mut sr) = ([0u32; D], [0u32; D]);
        let cc = unsafe { Cudd_ApaAdd(D as i32, a.as_ptr(), b.as_ptr(), sc.as_mut_ptr()) };
        let cr = apa::apa_add(D as i32, &a, &b, &mut sr);
        assert_eq!(cc, cr);
        assert!(sc[0] == sr[0] && sc[1] == sr[1]);
    }

    #[kani::proof]
    #[kani::unwind(3)]
    fn apa_subtract_c_eq_rust() {
        let (a, b) = (any_apa(), any_apa());
        let (mut dc, mut dr) = ([0u32; D], [0u32; D]);
        let bc = unsafe { Cudd_ApaSubtract(D as i32, a.as_ptr(), b.as_ptr(), dc.as_mut_ptr()) };
        let br = apa::apa_subtract(D as i32, &a, &b, &mut dr);
        assert_eq!(bc, br);
        assert!(dc[0] == dr[0] && dc[1] == dr[1]);
    }

    /// 64-by-32-bit division equivalence is hard for SAT: with an unbounded
    /// divisor this did not finish in 20 min, so the divisor is < 2^8.
    #[kani::proof]
    #[kani::unwind(3)]
    fn apa_short_division_c_eq_rust_small_divisor() {
        let a = any_apa();
        let d: u32 = kani::any();
        kani::assume(d != 0 && d < 1 << 8);
        let (mut qc, mut qr) = ([0u32; D], [0u32; D]);
        let rc = unsafe { Cudd_ApaShortDivision(D as i32, a.as_ptr(), d, qc.as_mut_ptr()) };
        let rr = apa::apa_short_division(D as i32, &a, d, &mut qr);
        assert_eq!(rc, rr);
        assert!(qc[0] == qr[0] && qc[1] == qr[1]);
    }

    #[kani::proof]
    #[kani::unwind(3)]
    fn apa_shift_right_c_eq_rust() {
        let a = any_apa();
        let inb: u32 = kani::any();
        let (mut bc, mut br) = ([0u32; D], [0u32; D]);
        unsafe { c_ApaShiftRight(D as i32, inb, a.as_ptr(), bc.as_mut_ptr()) };
        apa::apa_shift_right(D as i32, inb, &a, &mut br);
        assert!(bc[0] == br[0] && bc[1] == br[1]);
    }

    /// Compare numbers of 1 or 2 digits (different lengths included).
    #[kani::proof]
    #[kani::unwind(3)]
    fn apa_compare_c_eq_rust() {
        let (a, b) = (any_apa(), any_apa());
        let (da, db): (i32, i32) = (kani::any(), kani::any());
        kani::assume((1..=2).contains(&da) && (1..=2).contains(&db));
        let c = unsafe { Cudd_ApaCompare(da, a.as_ptr(), db, b.as_ptr()) };
        let r = apa::apa_compare(da, &a, db, &b);
        assert_eq!(c, r);
    }

    #[kani::proof]
    #[kani::unwind(3)]
    fn apa_power_of_two_c_eq_rust() {
        let p: i32 = kani::any();
        kani::assume((0..128).contains(&p)); // >= 64: no bit set
        let (mut nc, mut nr) = ([7u32; D], [7u32; D]);
        unsafe { c_ApaPowerOfTwo(D as i32, nc.as_mut_ptr(), p) };
        apa::apa_power_of_two(D as i32, &mut nr, p);
        assert!(nc[0] == nr[0] && nc[1] == nr[1]);
    }

    /// `Cudd_ApaIntDivision` divides through `double`. Equivalence with the
    /// port (whose `c_double_to_uint` emulates the x86-64 conversion). With
    /// two free digits and any divisor this did not finish in 20 min
    /// (floating-point division), so the divisor is < 2^8.
    #[kani::proof]
    #[kani::unwind(3)]
    fn apa_int_division_c_eq_rust_small_divisor() {
        let a = any_apa();
        let d: u32 = kani::any();
        kani::assume(d != 0 && d < 1 << 8);
        let (mut qc, mut qr) = ([0u32; D], [0u32; D]);
        let rc = unsafe { Cudd_ApaIntDivision(D as i32, a.as_ptr(), d, qc.as_mut_ptr()) };
        let rr = apa::apa_int_division(D as i32, &a, d, &mut qr);
        assert_eq!(rc, rr);
        assert!(qc[0] == qr[0] && qc[1] == qr[1]);
    }

    /// Correctness of the port's `apa_int_division` against exact integer
    /// arithmetic (Rust only). C documents the function as deprecated ("the
    /// assumption on which [its] correctness rests is not satisfied by
    /// modern-day 64-bit CPUs"); this harness is expected to FAIL and its
    /// counterexample is a concrete input where the quotient is wrong.
    #[kani::proof]
    #[kani::unwind(3)]
    fn apa_int_division_exact() {
        let a = any_apa();
        let d: u32 = kani::any();
        kani::assume(d != 0);
        let mut q = [0u32; D];
        let r = apa::apa_int_division(D as i32, &a, d, &mut q);
        let n = ((a[0] as u64) << 32) | a[1] as u64;
        let qq = ((q[0] as u64) << 32) | q[1] as u64;
        assert_eq!(qq, n / d as u64);
        assert_eq!(r as u64, n % d as u64);
    }
}
