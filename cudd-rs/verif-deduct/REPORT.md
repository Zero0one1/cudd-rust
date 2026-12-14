# V-deduct: deductive verification of cudd-rs kernels (Verus)

Date: 2026-12-14. Branch `trans-v2-deduct`. Journal: `cudd-rs/journal/deduct.md`.
*(Written by the V-deduct agent; the manager saved it here because subagents cannot write report files.)*

This was a feasibility study: can we prove functional specs about the port's own code for all inputs and all sizes,
with no bounds? VERIF-1 (`verif/REPORT.md`) showed that Kani is exhaustive for pure kernels at small sizes but cannot
reach the manager.

## Summary
- Tool: Verus 0.2026.12.06.d8ac11a (bundled Z3 4.16.0, pinned rustc 1.100.1). The prebuilt release installed in about
  5 minutes.
- 183 proof obligations, 0 errors, for all inputs and all lengths. About 5 s for the whole crate (about 50 s under
  machine load), under 0.47 GB.
- The proved code is a token-for-token copy of the port. `check_sync.py` strips the Verus annotations and requires each
  of 63 items to match the port. Its `--selftest` detects all 2593 single-token mutations.
- The exception is ApaIntDivision. Verus has no floating-point semantics, so it only proves memory safety there.
  Exactness (iff divisor <= 2^21, tight) rests on a paper proof plus tests; the Kani proof timed out.
- No port bug was found and the library is unchanged.
- Findings: a seed quirk in Cudd_Srandom (confirmed on libcudd.a) and a list of preconditions where C has undefined
  behaviour and the port panics.

## Tool choice and installation

| Candidate | Outcome |
|---|---|
| Verus (chosen) | Release zip (40 MB) in `.temp/tools/verus-dl/`. rustc 1.100.1 installed into a separate `RUSTUP_HOME=.temp/tools/rustup` (minimal profile), so the shared toolchains are untouched. About 5 minutes. Side effect: the shared `~/.cargo/bin/rustup` self-updated from 1.29.1 to 1.29.3; use `--no-self-update` next time. |
| Creusot, Prusti, Aeneas, hax | Not tried, since Verus worked first time. Creusot and Aeneas need opam with Why3 or Lean, a heavier install. Prusti does not track recent rustc. |

## Method: verified copies, checked against the port
Verus needs code inside `verus!{}`, and the crate uses I/O, `dyn Write` and traits, so the `cudd` crate cannot be
verified in place. `verif-deduct/src/*.rs` holds copies of the target items with annotations. `check_sync.py`:

1. tokenizes the port item and the copy, dropping comments and attributes;
2. erases from the copy: `requires`/`ensures`/`invariant`/`decreases` clauses, `proof { }` blocks, `let ghost`
   statements, named returns `-> (r: T)` (which become `-> T`) and ghost loop bindings `for x in it: e`;
3. requires identical token streams. Each item name must occur exactly once in its port file.

Usage:

    python3 -I verif-deduct/check_sync.py --selftest   # 63 items, "all copies in sync"
    verif-deduct/run_verus.sh                          # "183 verified, 0 errors"
    verif-deduct/run_kani.sh [harness]                 # ApaIntDivision harnesses (bounded)
    (cd verif-deduct/kani && cargo test --release)     # ApaIntDivision boundary tests

Stand-ins the script does not compare:
- **The `DdNode` derives.** The copy states DdNode's `PartialEq`/`PartialOrd` as verified hand-written impls with
  `PartialEqSpecImpl`/`PartialOrdSpecImpl`, because Verus gives derived comparisons no meaning. For a one-field `u32`
  tuple struct they equal the derive.
- **Reduced `DdManager` structs.** random.rs has the 4 generator fields; unique.rs has `nodes{next,t,e}` and
  `subtables.nodelist`. Because the identical bodies type-check against them, they touch no other field. The generator
  fields are written only by cuddInitTable and util.rs (checked by grep).

Trusted, beyond Verus, Z3 and vstd:
- an `assume_specification` for `i32::wrapping_neg`, which vstd lacks;
- `#[verifier::external_body]` on `c_double_to_uint`, which uses f64 only and cannot panic.

## Results
"Proved" means for all inputs of the stated domain and any length. All exec code is also free of overflow and
out-of-bounds indexing.

### (a) APA (`apa.rs`; spec and lemmas in `bignum.rs`)
`val(s)` is the big-endian base-2^32 value of a digit array; `n = max(digits, 0)`.

| Function | Spec | Status |
|---|---|---|
| apa_add, apa_add_in_place | `val(sum) + carry·B^n = val(a) + val(b|old sum)`; `carry ≤ 1`; `sum[n..]` untouched | proved |
| apa_subtract | `val(diff) + val(b) = val(a) + (borrow ? B^n : 0)`; `borrow ∈ {0, 0xffffffff}`; `borrow == 0 ⇔ val(a) ≥ val(b)` | proved |
| apa_short_division (+ in_place) | `val(dividend) = val(q)·d + r`, `r < d` (needs `d > 0`) | proved |
| apa_shift_right (+ in_place) | `2·val(b) + (a[n-1]&1) = val(a) + (in&1)·B^n` (needs `digits ≥ 1`) | proved |
| apa_compare | sign of `val(first) − val(second)`, for mixed lengths and leading zeros (needs digit counts ≥ 0) | proved |
| apa_set_to_literal | `val = literal` (needs `digits ≥ 1`) | proved |
| apa_power_of_two | `val = 2^power` if `power < 32·digits`, else 0 (needs `digits, power ≥ 0`) | proved |
| dd_lsdigit, dd_msdigit, DD_APA_* | `x mod 2^32`, `x div 2^32` | proved |
| apa_int_division | memory safety and no panics for every input, including divisor 0 | partial |

ApaIntDivision is exact iff `divisor ≤ 2^21`:
- **Paper proof.** `partial < D·2^32 ≤ 2^53` is an exact double. The exact quotient `Q ≤ q + 1 − 1/D`, and
  `1/D ≥ 2^-21` is more than half the double spacing near `q+1 ≤ 2^32` (which is at most 2^-22). So rounding never
  reaches `q+1`, and truncation gives `q`. Then `q·D` and `partial − q·D` are exact.
- **Tests** (`kani/src/lib.rs`, plain `cargo test`):
  - 5,986,741 steps exact, covering all D < 4096, all D within 4096 of 2^21, every rem in {0, 1, D/2, D-2, D-1},
    extreme digits, and 5M random steps;
  - the first adversarial failure is exactly D = 2^21+1;
  - reproducer: `0x00200000_ffffffff / 0x200001` gives q=0, r=0 (exact: q=0xffffffff, r=0x200000);
  - VERIF-1's reproducer `0xfffffffe_ffffffff / 0xffffffff → q=0, r=0` is pinned by a harness (SUCCESSFUL, 0.2 s).
- **Machine proof.** The Kani step harness timed out at 30 minutes on f64 division; a second harness, which ties the
  step to the real loop, was stopped after about 26 minutes with no verdict.
- The only caller in CUDD is Cudd_ApaCompareRatios, which inherits the bound.

### (b) Handle encoding (`handles.rs`, 17 items; 49 VCs)
Every method has an exact bit-level postcondition. The laws below are exec functions that call the copied methods:
- `Not∘Not = id`, `Not x ≠ x`, and Not keeps the index and validity;
- Regular and Complement are idempotent; `x ∈ {Reg x, Not(Reg x)}`; `IsComplement x ⇔ x ≠ Reg x`;
  `Reg(Not x) = Reg x`; `Reg x ≤ x`;
- `NotCond(Reg f, IsComplement f) = f`;
- for every `i < 2^28` and bit `c`, the handle decodes back to `(i, c)` and is valid;
- `from_ptr(ptr x) = x`; `cudd_clean(ptr x) = ptr(Reg x)`; handle order equals pointer order;
- the 2^28 cap is tight: index 2^28 would alias index 0.

Status: proved.

### (c) Hashing (`hashes.rs`; 19 VCs)
- ddHash, ddCHash and ddCHash2 are `< 2^(32−s)` for every `s ∈ 0..=31`; `s ≥ 32` panics in Rust and is undefined in C.
- Rehash split: `ddHash(s−1) >> 1 = ddHash(s)`.
- cuddComputeFloorLog2: `value >> r == 1`.
- Combined: for `slots = 2^k`, `1 ≤ k ≤ 31`, the shift `32 − floorlog2(slots)` is in 1..=31 and all three hashes are
  `< slots`.

Status: proved.

### (d) Cudd_Random / Cudd_Srandom (`random.rs`; 16 VCs)
- Invariant: `cudd_rand == 0` (not yet seeded), or the state is in range: `shuffle_select ∈ [1, M1−1]` and every table
  entry is in `[0, M1)`. `cudd_rand2` is unconstrained.
- random(): keeps the invariant; output in [0, 2147483561]; no i32 overflow for any `cudd_rand2`; shuffle index < 64
  (`STAB_DIV = 33554431`); exact steps `40014·z mod M1`, and `40692·z mod M2` for any `z ≥ 0`.
- srandom(): every i32 seed, including INT_MIN, establishes the invariant.
- Period: not attempted (needs primality and multiplicative orders).

Status: proved.

### (d) cuddUniqueInter insertion walk (`unique.rs`; 11 VCs)
`find_insertion_point` is specified against a ghost list taken from an `exists` in the precondition, so the signature
is unchanged. Proved:
- termination: the NULL-T sentinel stops the first loop, and `t ≠ NULL` stops the second;
- previous and looking are adjacent;
- every skipped node is greater than `(t, e)`;
- on a sorted list, `looking ≤ (t, e)`, so inserting there keeps the list sorted (the prover showed this is false on
  unsorted lists);
- on a sorted list, if `(t, e)` is present, looking is that node (canonicity);
- the list is unique.

Status: proved.

## Findings
1. **`Cudd_Srandom(±2147483563)` is silently seed 1.** The generator reaches the fixed point 0 and the next
   Cudd_Random reseeds with 1. Proved as a postcondition. On libcudd.a, the first outputs for seeds 1, 2147483563 and
   −2147483563 are identical (1902191391, 688417274, …).
2. **Preconditions where C has undefined behaviour and the port panics:**
   - ApaShiftRight with 0 digits;
   - ApaSetToLiteral with 0 digits;
   - ApaPowerOfTwo with power < 0 (C writes `number[digits]`);
   - ApaShortDivision with divisor 0;
   - ApaCompare with negative digit counts (wrong sign, no crash);
   - hash shifts ≥ 32.

   No CUDD caller violates them.
3. **ApaIntDivision** is exact iff divisor ≤ 2^21, and the bound is tight. This is new; VERIF-1 had only the
   counterexample.
4. **No port bug.** No core-fix commit.

## Effort (agent wall time from commit timestamps; a human should expect several times this)

| Target | Port code (lines/items) | Annotation lines (ratio) | VCs | Time |
|---|---|---|---|---|
| Setup: install + checker | — | check_sync 300 | — | ~10 min |
| (a) APA | 161 / 19 | ~1090, of which 289 are reusable lemmas (6.8×) | 88 | ~15 min |
| (b) handles | 46 / 17 | ~275, of which ~150 are law functions (6×) | 49 | ~4 min |
| (c) hashes | 25 / 7 | ~145 (5.8×) | 19 | ~3 min |
| (d) random | 68 / 12 | ~225 (3.3×) | 16 | ~6 min |
| (d) unique walk | 20 / 2 | ~330 (incl. Eq/Ord impls) | 11 | ~8 min |
| Total | ~320 / 57 (+3 Kani copies) | ~2080 | 183 | ~45 min |

Obstacles, all handled locally:
- a const cannot use `1 << BITS` from another const: fixed with a bit-vector lemma, `broadcast use` and a separate
  module;
- `final()`/`old()` syntax for `&mut` parameters;
- visibility rules: `open(crate)` spec view `bits()` and `pub(crate)` law functions;
- `bit_vector` limits: no sequence indexing, premises in `requires`, unsigned shift amounts, and `u32*u32` is int in
  spec;
- nonlinear arithmetic needs explicit `by(nonlinear_arith)` steps;
- two resource-limit blow-ups, fixed by ghost pinning and named predicates;
- f64 is uninterpreted;
- vstd has no spec for `wrapping_neg`;
- derived comparisons have no meaning in Verus.

Accepted unchanged: `.rev()` ranges, `max`, slice IndexMut, `wrapping_*` ops, casts, isize loops, `break`/`return` in
loops, arrays in structs, `debug_assert!`, `Vec` indexing and `&mut self`.

## Comparison with Kani (VERIF-1)
- Kani is cheap, links the real C, and is exhaustive at small bounds, but it stalls on division and on the heap.
- Verus is unbounded and handles division and loops of any length, at roughly 5 annotation lines per code line, and
  cannot link C.
- They are complementary.

## Recommendation
Yes for small pure functions; no for verifying the manager in place.
- **Next targets:** util_qsort (permutation + sorted, tie order), st tables (as a map), cache-key encoding for all tags,
  Cudd_Prime (partial).
- **Unique table / ITE / GC:** do not verify `cudd` in place; that is weeks to months of work. Instead, have the core
  extract small pure kernels, as find_insertion_point already is, plus the ITE terminal and normalisation cases. Prove
  those with this method, and leave manager-level properties to the spec and difftest suites.
- **Gate:** add `check_sync.py --selftest` and `run_verus.sh` to the integrator gate (about 10 s). Pin the Verus
  release (the syntax changes).

## Files
- `verif-deduct/src/{bignum,apa_consts,apa,handles,hashes,random,unique}.rs`
- `verif-deduct/kani/` (int-division harnesses and boundary tests)
- `verif-deduct/check_sync.py`, `run_verus.sh`, `run_kani.sh`
