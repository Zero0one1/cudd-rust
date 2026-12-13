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
    /// `p < 2^10`. Both are loops; the bound covers the largest prime gap.
    #[kani::proof]
    #[kani::unwind(40)]
    fn cudd_prime_c_eq_rust_small() {
        let p: u32 = kani::any();
        kani::assume(p < 1 << 10);
        let c = unsafe { Cudd_Prime(p) };
        assert_eq!(c, cudd::cudd::table::cudd_prime(p));
    }
}
