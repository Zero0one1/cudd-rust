# VERIF-1: bounded formal verification of cudd-rs (Kani 0.68 / CBMC 6.11)

Date: 2026-12-13. Branch `trans-v2-verif`. The VERIF-1 agent did this work; the manager saved its report here, because subagents can't write report files.

## Layout
- `cudd/src/verif_kani.rs`, compiled only under `cargo kani` via `#[cfg(kani)] pub mod verif_kani` in `lib.rs`. It holds the Rust-only harnesses and an `exports` module that exposes crate-internal pure functions to the FFI crate.
- `verif/` is a standalone crate (its own `[workspace]`, so normal builds never see it). It holds the C-vs-Rust harnesses; `csrc/c_side.c` uses the real `cuddInt.h` macros, and `cuddTable.c` and `cuddApa.c` are linked through Kani's `-Z c-ffi`.
- Runners:
  - `verif/run_kani.sh <module::harness>` runs a Rust-only harness. It applies a 20-min timeout, an 8 GiB `ulimit -v`, unlimited stack, `-Z stubbing`, and `--max-field-sensitivity-array-size 4096`.
  - `verif/run_ffi.sh <harness>` runs a C-vs-Rust harness. It preprocesses the C files with the reference `config.h` first.
- Environment stub: `util_cpu_time` reads `/proc/self/stat`. In every manager harness it is replaced by a value from `kani::any()`; no time limit is set, so this only affects statistics.
- Kani-only hook: `DD_MEM_CHUNK = 16` under `cfg(kani)`, 1022 otherwise. Only chunk-granular memory accounting changes, and that only matters for table-growth policies far beyond the bounded scenarios.

## Results

All results are after merging `trans-v2` (handle layout `index<<4 | complement`, u32 cache entries, `CacheOp::h = d<<20`). "All inputs" means all `u32`/`u64` values unless a bound is stated. Wall times include the incremental build; peak RSS is about 0.4 GB unless noted.

| # | Harness | Property | Result | Time |
|---|---|---|---|---|
| 1 | `handles::not_involution` | `!!x = x`, `!x ≠ x`, `!` flips only the complement bit, same node index | verified | 0.3 s (24 s wall) |
| 1 | `handles::regular_complement_laws` | `regular` and `complement` are idempotent; `x ∈ {reg(x), !reg(x)}`; `is_complement(x) ⇔ x ≠ reg(x)`; `complement` and `not` agree only on regular handles; `reg(x) ≤ x` | verified | 0.5 s |
| 1 | `handles::not_cond_laws` | `not_cond` laws, including `NotCond(Regular(f), IsComplement(f)) = f` | verified | 0.1 s |
| 1 | `handles::ptr_encoding` | For valid handles: bits 1..3 are free for cache tags, `from_ptr`/`from_idx` round-trip, handle order equals pseudo-pointer order, index < 2^28 | verified | 0.4 s |
| 1 | `handles::ops_preserve_validity` | `not`/`regular`/`complement`/`not_cond` keep bits 1..3 clear and keep the node index | verified | 1.0 s |
| 2 | `hashes::dd_hash_in_bounds`, `dd_chash2_in_bounds`, `dd_chash_in_bounds` | For all operands and every shift 1..31: hash < 2^(32−shift), the slot count. This rules out index panics in the unique table and cache hot paths, given the invariant `slots = 2^(32−shift)` | verified | 0.2 s each |
| 2 | `hashes::dd_hash_rehash_split` | `ddHash(f,g,s−1) >> 1 = ddHash(f,g,s)`. This is the assumption behind `cuddRehash` splitting bucket j into 2j/2j+1, and behind `cuddShrinkSubtable` | verified | 15 s |
| 2b | `cache_keys::key3_injective` | 3-operand keys `(f\|tag&0xe, g\|tag>>4, h)` are injective over all 21 tags and all valid handles | verified | 0.2 s |
| 2b | `cache_keys::key3_disjoint_from_key2` | A 3-operand key never equals a 2- or 1-operand key, for any `CacheOp` discriminant | verified | 0.1 s |
| 2b | `cache_keys::tags_distinct` | All 21 `DD_*_TAG` values are distinct | verified | 0.04 s |
| 6 | `ddhash_c_eq_rust_any_pointer` | C `ddHash` on any 64-bit pointers = Rust `dd_hash` on their u32 truncation, shifts 0..31 | verified | 29 s |
| 6 | `ddhash_c_eq_rust_handles` | Unique-table slot, C vs Rust, all handles | verified | 17 s |
| 6 | `cache_posn2_c_eq_rust` / `cache_posn3_c_eq_rust` | Cache slot of `cuddCacheLookup2` / `cuddCacheLookup` (tags < 0x100), C vs Rust | verified | 16 s / 11 s |
| 6 | `cudd_prime_c_eq_rust_small` | Real C `Cudd_Prime` = Rust `cudd_prime` for p < 2^8 (unwind 18 is complete) | verified | 36 s, 0.55 GB |
| 6 | `apa_{add,subtract,shift_right,power_of_two}_c_eq_rust`, `apa_compare_c_eq_rust` | `cuddApa.c` vs port, 2-digit numbers, all digit values (compare also with mixed 1/2-digit lengths) | verified | 0.1–1.1 s each |
| 6 | `apa_int_division_exact` (Rust only) | Port's `Cudd_ApaIntDivision` = exact integer division | **FAILED** (real defect, below) | 91 s |
| 6 | `apa_short_division_c_eq_rust[_small_divisor]`, `apa_int_division_c_eq_rust[_small_divisor]` | Division equivalence, C vs Rust | timeout at 20 min, even with divisor < 2^8 | — |
| 6 | `cudd_prime_c_eq_rust_small` with p < 2^10, unwind 40 | (earlier, larger bound) | timeout at 20 min | — |
| base | `baseline::init_manager_2vars` | Concrete `Cudd_Init(2,0,…)` and table invariants | verified only with chunk 16 + field sensitivity 4096 (see lessons) | 213 s, 3.7 GB |
| 3 | `unique::canonicity_*` | Equal (index,T,E) ⇔ equal handle; T regular; T ≠ E; sorted chains; correct bucket; key/dead counts | **intractable**: one symbolic `cuddUniqueInter` step (2 vars) runs out of memory at the 8 GiB cap in all three configurations tried (397 s / 340 s / 446 s) | — |
| 4 | `ite::bdd_{and,ite}_{2,3}vars`, `tt::build_matches_table_2vars` | Truth-table correctness and canonicity against a reference builder | not run: strictly larger than level 3 | — |
| 5 | `refcount::gc_safety_{2,3}vars` | Live roots survive GC, dead nodes are swept, counts stay right, rebuild gives the same handles | not run: strictly larger than level 3 | — |

## Defects found

Both are C defects that the faithful port reproduces. They are kept, listed in PROGRESS.md under Deviations, and pinned in `cudd/tests/verif_c_defects.rs`.

1. **`Cudd_Prime`** checks divisors while `(unsigned)(i*i) <= p`. Above 65535² = 4294836225 the 32-bit square wraps (65537² mod 2³² = 131073), so every prime in that range is rejected. The search then wraps past 2³² and returns 1.
   - Reproducer: `Cudd_Prime(4294967291)` returns 1 in libcudd.a and in Rust; 4294967291 is the largest 32-bit prime. It takes about 2³¹ iterations, roughly 6–8 s.
   - Smaller quirks: `Cudd_Prime(2) = 3` and `Cudd_Prime(0) = 1`.
   - I found this by reviewing the wrapping multiply while writing the harness; Kani cannot reach it within a tractable unwinding bound.
2. **`Cudd_ApaIntDivision`** divides through `double` (the C header already marks it deprecated). Kani produced the counterexample class.
   - Once remainder·2³² exceeds 2⁵³, results are wrong, and a quotient digit can round up to 2³² and wrap to 0.
   - Reproducer: `0xfffffffe_ffffffff / 0xffffffff` gives q = 0, r = 0; the exact answer is q = 0xffffffff, r = 0xfffffffe.
   - Reproducer: `0xfffffffe_12345679 / 0xffffffff` gives r = 0x12345800; the exact remainder is 0x12345678.
   - libcudd.a gives identical results. CUDD itself only calls it from `Cudd_ApaCompareRatios`.

No defect specific to the Rust port was found.

## Tractability lessons
- **Pure functions scale.** Handle algebra, hashes, cache-key encoding and the C-vs-Rust equivalence of hash macros and Apa add/sub/compare/shift all verify for all inputs in seconds. Multiplication-heavy hash laws such as the rehash split take about 15 s.
- **Division does not scale.** Proving C and Rust 64-bit division (integer or floating-point) equal is classically hard for SAT, and timed out even with a small divisor.
- **The full manager is the wall.**
  - Concrete `Cudd_Init` needs four workarounds:
    - a stub for `util_cpu_time`, because parsing `/proc` makes symbolic execution unroll `memchr` without bound;
    - unlimited stack, because CBMC segfaulted with status 139;
    - a chunk size of 16 instead of 1022;
    - `--max-field-sensitivity-array-size 4096`.
  - Without the last flag, CBMC does not constant-propagate through `Vec` heap buffers. Even a concrete init then explores rehash, resize and allocation-failure paths symbolically and times out at 20 min (over 5.5 GB).
  - With all four, a concrete init costs 177 s of CBMC time and 3.7 GB.
- **Symbolic execution does not prune with `kani::assume`.** A symbolic variable index drives it into `ddResizeTable`. I picked the index as a constant per branch and replaced table resize, rehash, GC, cache resize and reordering with `assert!(false)` stubs. Those stubs keep the proof sound (a reachable stub fails the proof) and are only valid because these paths are unreachable at these bounds.
- **Even with all that, one symbolic `cuddUniqueInter` call exceeds 8 GB** during bit-blasting. It fails the same way without memory-safety and overflow checks and with field sensitivity reduced to 1024. Field-sensitive heap arrays turn every symbolic-index write into per-byte if-then-else chains.
- **Kani c-ffi pitfalls:**
  - `void` C functions cannot be declared from Rust; they need int-returning C wrappers.
  - `assert_eq!` on arrays calls `memcmp`, whose loop needs a larger unwinding bound; compare element by element instead.
  - Headers must be preprocessed, because `--c-lib` passes no `-I` flags.

## Suggested next steps
1. **Unbounded proofs of pure kernels** with Verus or Creusot: the hash and rehash laws for all shifts, cache-key injectivity, and Apa arithmetic, including correct `ApaShortDivision`.
2. **For unique-table and ITE properties, prove an abstract model and refine to it.** Specify `cuddUniqueInter` over a functional map, prove canonicity there, and link it to the code by differential and spec-based testing (the `spec` crate).
3. **Kani on extracted algorithms.** If the core ever splits the find-insertion-point logic or the `ite` terminal cases into small pure functions over slices, Kani can cover them exhaustively for small tables.
4. **Exhaustive testing for levels 3–5.** Use the spec crate's truth-table oracle over all 2- and 3-variable functions (2⁸ and 2²⁴ triples are cheap to enumerate concretely) as the practical substitute.
5. **C-vs-Rust proofs of other pure C functions**, e.g. `Cudd_Random` once a manager-free entry point exists, `cuddComputeFloorLog2`, and the Epd arithmetic, which needs floating point and should be bounded.
