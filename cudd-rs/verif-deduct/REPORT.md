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

## Round 2

**Setup.** Same method and tools as round 1: Verus 0.2026.12.06, with annotated copies of port items kept token-identical by `check_sync.py`.
- `check_sync.py` gained two item kinds:
  - `enum`;
  - `snippet`: a statement restated in a proof must occur verbatim in the port.
- Full run: 261 VCs, 0 errors, about 10 s, 0.5 GB.
- Bounded and exhaustive checks live in `verif-deduct/kani`. That crate now depends on the `cudd` crate by path, so those checks run against the library code itself, not a copy.

### R2.1 util_qsort (`src/qsort.rs`, copies of THRESH, MTHRESH, util_qsort, qst)

**Proved for all inputs:**
- No panic and no out-of-bounds access, given `len <= isize::MAX`.
- Every loop terminates.
- The output is a permutation of the input (multiset equality).
- If the comparator is deterministic and asymmetric (`cmp(a,b) > 0` excludes `cmp(b,a) > 0`), the output is sorted. Sortedness follows from the final guarded insertion pass alone.

**Spec:** prophetic spec functions over `FnMut::requires/ensures`.

**Tie order = C (tested, not proved).** A C driver (`qsort_diff_driver.c`) builds the unmodified `src_c/util/ucbqsort.c` with `USE_SYSTEM_QSORT` off, as in the reference build. It sorts (key, index) records on the key alone. `kani/src/qsort_diff.rs` does the same with the library's `util_qsort`.
- Inputs: every array of length ≤ 9 over 3 keys, plus 20000 random arrays (length < 200, 1–6 distinct keys); 49524 in total.
- The outputs are identical (sha256 1fd2b8dd…).
- The test does tell orders apart: 26841 of the 29524 exhaustive inputs leave an order that differs from a stable sort.

**Obstacles and TCB:**
- Verus cannot check termination of the recursive `qst`. When a `mut` parameter is reassigned inside a loop before a recursive call, its decreases check fails; the minimal repro is `.temp/scratch-deduct/probe8.rs`. Workaround: `exec_allows_no_decreases_clause` plus an asserted strict decrease of the range length (`j-base`, `max-i` < `m0-b0`) before each call.
- Verus treats a call of an `FnMut` as leaving the closure's spec value unchanged. This is a TCB assumption.

**Effort:** about 45 min.

### R2.2 Cache-key encoding (`src/cache_keys.rs`)

**Copies:** the 21 `DD_*_TAG` constants, the `CacheOp` enum (78 variants) and `CacheOp::h`. The three key lines of `cuddCacheInsert`/`Lookup` are snippet-checked, and each occurs 4 times in cache.rs:

```rust
let uf = uptr(f.ptr()) | (op & 0xe) as u32;
let ug = uptr(g.ptr()) | (op >> 4) as u32;
let uh = uptr(h.ptr());
```

**Proved.** "Valid handle" means bits 1–3 are clear (round 1). "Well-shaped tag" means `t < 0x100 && t & 0x11 == 0 && t & 2 != 0`.
- **Tags:** all 21 are well-shaped and pairwise distinct.
- **3-op key:** injective. `key3(t1,f1,g1,h1) == key3(t2,f2,g2,h2)` implies equal tags and equal f, g, h, for well-shaped tags and valid f, g.
- **3-op vs 1-/2-op keys:** a 3-op key differs from every 2-op and 1-op key already in component `f`, because bit 1 is set by the tag. So even `lookup1`, which skips `g`, can never hit a 3-op entry.
- **2-op key:** `(f, g, uptr(op.h()))` is injective in (op, f, g). Every discriminant is < 4096, so `op << 20` does not lose bits in u32.
- **Slot range:** `ddCHash2(.., shift) < 2^(32-shift)`. With `cuddInitCache`'s `slots = 1 << log_size` and `shift = 32 - log_size` (1 ≤ log_size ≤ 31), every slot index is in range.
- **Resize:** `cuddCacheResize`'s step (`slots << 1`, `shift - 1`) keeps `slots = 2^(32-shift)` while log_size ≤ 30.

**Arity discipline (script-checked, not proved).** Because `cuddCacheLookup1` compares only `f` and `h`, as in C, a `CacheOp` used with both arities could return a 2-operand result for a 1-operand query.
- `check_arity.py` scans the whole port. All 78 variants are in use and each has exactly one arity.
- 54 variants appear at static call sites.
- 24 flow through variables (add_apply `DdAop`/`DdMaop`, mat_mult, zdd_isop, zdd_divide, clip, add_neg). These were reviewed by hand and are whitelisted with their arity. Any new unreviewed use fails the check.

**Effort:** about 35 min.

### R2.3 st table as a map (bounded only)

**No deductive proof.** Verus cannot take a token-identical copy of `cudd/src/st/mod.rs`:
- links are `Cell<u32>` mutated through `&self` (move-to-front in lookups);
- the functions are `Rc<dyn Fn>`;
- the growth factor is `f64`;
- `K` and `V` are generic.

A deductive proof would need either a model not tied to the code, or a port refactor (plain `u32` links with `&mut self` lookups, a fixed hash). That would also need ghost per-bin chains with distinctness and the bucket invariant, plus the rehash re-threading proof. My estimate is 1–2 days.

**What was checked instead** (`kani/src/st_map.rs`, against the library's `StTable` itself):
- **Setup:** `st_numcmp`/`st_numhash`, initial size 1, density 1, grow factor 2.0. Inserts therefore resize the table 1 → 3 → 7 → 15 → … bins.
- **Each step** runs `insert`, `lookup`, `delete`, `find_or_add` or `find` (with a write through the returned reference). It checks the return value against an array map, and checks that `count` equals the map size.
- **At the end:** every key looks up to its map value, and the generator yields each map entry exactly once.
- **Coverage:** both `reorder_flag` values, which covers move-to-front and the port's corrected delete after move-to-front.

**Results:**
- **Exhaustive:** every sequence of 5 steps (5 ops × 4 keys × 2 values), both flags: 204.8M replays pass in about 76 s release. They cover every reachable table with up to 4 entries and bins 1, 3 and 7. Records are opaque to the table, so 2 values are enough to detect a wrong record.
- **Random:** 4000 runs of 400 steps over 64 keys, resizing up to 127 bins, pass.
- **Kani did not finish:**
  - the 4 inserts + 2 ops harness was still in symbolic execution at the 30-min cap;
  - even 2 keys × 3 steps ran CBMC out of memory under the 6 GB cap (about 4 min).

**Effort:** about 40 min.

### R2.4 Cudd_Prime (`src/prime.rs`, copy of `cudd_prime`)

C's loop accepts a candidate `c` when `c` is odd and no odd `i ≥ 3` with `i*i ≤ c` divides it. So 1 counts as "prime" and 2 is never returned.

**Proved, for `p ≤ P_MAX = 4294836197`** (the largest prime below 65535² = 4294836225):
- **No overflow:** `i ≤ 65535`, so `i.wrapping_mul(i)` never wraps and `i += 2` never overflows.
- **Termination:** the outer loop terminates because P_MAX is accepted (`decreases P_MAX - candidate`). P_MAX's primality is shown by `by (compute)` trial division in 64 chunks.
- **Result:** the first accepted candidate ≥ p (`r ≥ p`, `c_accepts(r)`, and no accepted c in `[p, r)`).
- **In terms of primes:** for `p ≥ 2` the result is the smallest odd prime ≥ p (`lemma_accepts_iff_odd_prime`); for `p ≤ 1` it is 1.

**The wrap range (exhaustive test of the library function, `kani/src/prime_wrap.rs`).** For every p in [65535², 2^32), `i*i` can wrap in the trial loop.
- Results stay correct (the next odd prime) for all `p ≤ 4294967279`, the second-largest u32 prime.
- The largest u32 prime, 4294967291, is rejected: `i` runs on with wrapped squares until `i == p` divides p, about 7 s per call.
- So every `p > 4294967279` returns **1**, because the candidate wraps to 0 and then to 1.
- C behaves the same way in practice (`unsigned p++` wraps), but its `int i*i` and `i += 2` overflow is undefined behaviour there.
- The test takes about 3 min in release.

**Effort:** about 30 min.

### Round 2 findings
- **Cudd_Prime:** returns 1 for every `p > 4294967279`, and returns 3 for p = 2 (2 is never returned), both as in C. Its only caller (obj/manager.rs:1188) is not affected unless it passes such huge values.
- **Cache keys:** correctness depends on the arity discipline, because lookup1 ignores `g`. It holds today and is now script-checked.
- **Verus limitation:** `mut` params plus recursion break termination checking (repro `probe8.rs`).
- **Kani limitation:** it cannot handle `StTable` (`Rc<dyn Fn>` plus the Vec slab plus `f64`) within 6 GB.

## Round 3: correctness logic of the BDD core (`src/ite.rs`)

Totals after round 3: 287 VCs, 0 errors, about 18 s with `--num-threads 4`.
`check_sync.py`: 101 items, and its self-test detects all 5357 single-token mutations.

### Model and TCB
A handle denotes a Boolean function of an assignment `env: Seq<bool>`:

```
sem(n, env) = if comp_of(n) { !rsem(n.bits() & !1, env) } else { rsem(n.bits() & !1, env) }
```

`rsem` is an uninterpreted spec function of the regular part's bits. So complement means negation by construction, and nothing else about node structure is assumed. The assumptions are:

- **A1 (`one_ok`, a precondition).** `DD_ONE` is regular and denotes `true`. ZERO is `!ONE`.
- **A2 (`canon_a2`, target 3 only).** Every regular handle is `true` at the all-ones assignment `ones()`. This is the semantic form of CUDD's canonical-form invariant: then-edges are regular and the only terminal, ONE, is regular.
- **A3 (target 3 only).** `cuddUniqueInter(i, t, e)` denotes `if x_i then t else e`, where `var_sem` is the uninterpreted projection.
- **Stable meaning.** Handles keep their meaning during a call, i.e. no arena slot of a live node is reused. That is what referencing guarantees.
- **Non-terminal remainders (targets 1–2).** The unverified remainder of each recursive function (`*_rest`, external_body) is assumed to meet the same spec. This is the inductive hypothesis of a modular proof, not a proof of the recursion.
- **Standard TCB.** vstd's specs for `Option::map` and `std::mem::swap`, and the manual `DdNode` `PartialEq`/`PartialOrd` impls from round 1, which are `u32` comparisons.

The results hold for every interpretation of `rsem` and `var_sem`, so they do not depend on what the unique table builds.

**Non-vacuity check.** I hand-mutated four semantic points and each one breaks verification:
- `ITE(1,G,H)` returning H;
- `ITE(F,0,1)` returning F;
- XOR of complements returning ZERO;
- `h = r` instead of `h = r.not()` in the `ITE(F,G,!G)` swap.

### R3.1 bddVarToCanonical / bddVarToCanonicalSimple: proved
These are token-identical copies, together with `index_of`, `cudd_i`, `dd_one`, `CUDD_MAXINDEX` and `CUDD_CONST_INDEX` from cudd_int.rs. For all handles:

- **Semantics preserved.** For every `env`, `ite(f',g',h')` XOR `comple` equals `ite(f,g,h)`, where `comple` is the returned flag. This covers every rewrite in the C comments:
  - `ITE(F,1,H)=ITE(H,1,F)`;
  - `ITE(F,0,H)=ITE(!H,0,!F)`;
  - `ITE(F,G,0)=ITE(G,F,0)`;
  - `ITE(F,G,1)=ITE(!G,!F,1)`;
  - `ITE(F,G,!G)=ITE(G,F,!F)`;
  - `ITE(!F,G,H)=ITE(F,H,G)`;
  - `ITE(F,!G,H)=!ITE(F,G,!H)`.
- **Canonical form.** `f'` and `g'` are regular on every path.
- **Memory safety.** Arena and `perm` indexing are in bounds, given that the handles point into the arena (`hok`/`hok_var`). In the non-constant case `bddVarToCanonicalSimple` indexes `perm` directly.
- **A1 is genuinely needed.** The `g == !ONE` and `h == ONE` rewrites hold only because ONE denotes `true`.

**Not proved:** C's ordering condition, i.e. that the result is the *unique* representative of its equivalence class (`topf ≤ topg`, ties broken by pointer). Only "a semantically equal triple with f and g regular" is proved.

### R3.2 Terminal cases of cuddBddIteRecur / cuddBddAndRecur / cuddBddXorRecur: proved
Each port function is copied verbatim up to its first non-terminal statement:
- ITE: up to `bddVarToCanonicalSimple`;
- AND: up to `if f > g`;
- XOR: up to the cache lookup.

The copy then calls the assumed remainder. A new `check_sync.py` kind, `prefix`, checks the copy against the port prefix token by token. The closures in `res.map(|r| r.not())` carry Verus annotations that a new erasure rule strips.

Every terminal `return` is proved semantically correct, given A1 and the callee specs:
- **ITE:** returns `= ite(f,g,h)`:
  - `ITE(1,G,H)`, `ITE(0,G,H)`;
  - `F+H` through `!AND(!F,!H)`, `ITE(F,1,0)=F`;
  - `!F*H`, `ITE(F,0,1)=!F`;
  - `F*G`, `!F+G` through `!AND(F,!G)`;
  - `ITE(F,G,G)=G`, `ITE(F,G,!G)=XOR(F,H)`.
- **AND:** returns `= f∧g`: equal operands, complementary operands (ZERO), and ONE/ZERO operands on either side.
- **XOR:** returns `= f⊕g`, including the swap and the double-complement normalisation before the remaining constant tests.

The calls from ITE's terminal cases into AND and XOR use the verified AND/XOR copies, whose own non-terminal remainders are assumed.

### R3.3 Regular then-edge at the cuddUniqueInter calls: proved as model laws, not token-checked
- **ITE combine step** (`law_ite_then_regular`). The port, like C, calls `cuddUniqueInter(index, t, e)` with **no complement push**, where `t = ite(fv, gv, hv)`.
  - fv and gv are regular: then-cofactors of regular nodes, or f and g themselves, which R3.1 proved regular.
  - Under A2, any correct result `t` is then true at `ones()`, hence **regular**. So the then-edge invariant holds there without an explicit check.
  - The link "fv, gv regular" is by inspection of the cofactor code, not by proof.
- **ITE shortcut.** `ITE(F,G,H) = (v,G,H)` passes `g` as the then-edge, and `g` is regular by the R3.1 ensures.
- **AND and XOR combine steps** (`law_complement_push`). The pattern `if t complemented { !UniqueInter(i,!t,!e) } else { UniqueInter(i,t,e) }`:
  - always passes a regular then-edge (the `unique_inter_model` precondition holds);
  - denotes `if x_i then t else e` (A3).
  - This is a restatement of the port's code, not a checked copy.
- **The `T==E` shortcut** (`r = t`) is trivially semantically correct under A3. It was not separately mechanised.

### Obstacles
- **Item 3 is not tied to the code.** Copying the non-terminal parts of the recursive functions means stubbing about 10 manager methods (cofactors, cache, ref/deref, give-up check, unique table). That did not fit the time box, so item 3 is proved as laws over the model.
- **Closures need annotations.** Verus gives closures no specification unless one is written. `check_sync.py` was extended to erase `|x: T| -> (o: T) ensures … { body }` back to `|x| body`.
- **Broadcast trigger choice matters.** The bit lemmas needed explicit `#![trigger x ^ 1u32]` and `#![trigger x & !1u32]`. With the default trigger, index facts about `f.not()` were not found.
- **Thread limit.** With the full crate, Verus's `by(compute)` interpreter panicked (EAGAIN on thread spawn) under the 6 GiB `ulimit -v`. `run_verus.sh` now passes `--num-threads 4`.

### Effort
About 55 minutes in total:
- R3.1: about 15 min;
- R3.2: about 20 min, including the check_sync extensions;
- R3.3: about 10 min;
- the rest was the report.

No port bug was found; the library is unchanged.
