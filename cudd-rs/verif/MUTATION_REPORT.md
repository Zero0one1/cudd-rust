# Mutation study of the trans-v2 verification suite (VERIF-2)

Question: which kinds of injected bugs does each verification layer of `cudd-rs`
catch, and which survive? Base: branch `trans-v2-mut` = trans-v2 at 406de0d
(core, BDD ops, ADD, reordering, approximation). Date: 2026-12-13.

## 1. Method

**Mutants.** 260 first-order source mutants, stratified by module group and
operator (round-robin over operators within each group, random within an
operator; seed 20261213), drawn from a pool of 6 101 candidates. Group quotas:

| group | files | mutants |
|---|---|---|
| core | `table.rs`, `refs.rs`, `cache.rs`, `bdd_ite.rs` | 85 |
| BDD ops | `bdd_abs.rs`, `and_abs.rs`, `gen_cof.rs`, `compose.rs` | 85 |
| reordering | `reorder.rs`, `group.rs` | 50 |
| ADD | `add_apply.rs` | 40 |

Two generators supplied the candidates:

* `cargo mutants --list --json` (v27.1.0):
  * `ret_const`: the function body is replaced by a constant or default value;
  * `cmp_flip`: `==`, `<`, ... replaced;
  * `logic_flip`: `&&` ↔ `||`;
  * `arith`: `+ - * / += ...` replaced;
  * `unary_del`: `!` or unary `-` deleted;
  * `matcharm`, `matcharmguard`.
* Domain operators (regex plus paren matching):
  * `swap_te`: T and E swapped in `cuddUniqueInter`, or `cuddT` ↔ `cuddE`;
  * `drop_ref`: a `cuddRef` removed;
  * `drop_deref`: a `Cudd_RecursiveDeref`/`Cudd_IterDerefBdd`/`cuddDeref`
    removed;
  * `not_for_regular`: `Cudd_Regular` → `Cudd_Not`;
  * `off_by_one`: a boundary flip `<`↔`<=` or `>`↔`>=`, or a dropped `± 1`,
    on a line about levels, indices or sizes;
  * `skip_cache_insert`;
  * `skip_cache_lookup`: a cache hit is ignored;
  * `drop_reordered_retry`: the `while (dd->reordered == 1)` loop runs only
    once.

Three mutants landed inside `/* */` comments and one did not compile. Both
kinds are excluded, leaving **256 viable mutants**.

**Layers.** Every viable mutant ran against all three layers independently,
so a kill can be attributed to each layer and to combinations of layers:

| layer | what ran (on trans-v2) |
|---|---|
| (b) oracle | all 7 `cudd/tests/oracle_*.rs` binaries (truth tables, canonicity, `assert_invariants`), without the 2 tests counted as golden |
| (a) difftest | the module's own lockstep suite against `libcudd.a`, at the default scale with the committed seeds: core → `lockstep`, BDD ops → `lockstep_g1a`, reordering → `reorder_g2`, ADD → `lockstep_g3` |
| (c) golden | `testcudd_g3` (matches `r7x8.1.out`), `oracle_g1a::testcudd_test_xor` (port of testcudd's `testXor`), `oracle_g2::exact_with_unused_variables` (40 C golden results); trans-v2 has no `ctests` crate |

**Build and limits.**

* Each mutant was applied to a scratch copy of the crate, never to the
  worktree.
* The build profile `mut` is release with `overflow-checks` and
  `debug-assertions` on, as in `cargo test`, plus incremental builds and 256
  codegen units. Rebuilding after a mutation takes about 10 s.
* Timeouts: 60 s per oracle or golden binary (slowest baseline 2.4 s) and
  240 s per difftest suite (slowest baseline 26 s).
* Memory limit: 6 GB per process.
* A hang counts as killed (timeout).

**Survivor phases.**

* **Phase 2a:** all 6 difftest suites at the default scale.
* **Phase 2b:** the module's difftest at `CUDD_DIFFTEST_SCALE=5` with
  `CUDD_DIFFTEST_SALT=4242`. For core this is the `difftest` binary on 115
  fresh seeds in 3 configurations, including 16-slot tables (about 450k
  steps).
* **Phase 2c:** a reachability probe. A `panic!` inserted before the mutated
  statement shows which suites execute that site at all.
* **Phase 3:** all 6 difftest suites on the mutants that oracle or golden
  killed but the module's own difftest did not. This gives the
  "difftest (any suite)" numbers.

Survivors were then classified by hand; the reasoning is in the notes column
of the survivor table (§8). Mutants that inspection or a validated new test
had already settled skipped phase 2 (`n/r` in the table).

**Runtime.** Everything ran on a shared machine at load 25–30 on 20 cores:
2 phase-1 workers plus 2–4 helpers, from 18:52 to about 21:40. Total
single-worker time was about 9 h; phase 1 averaged 62 s per mutant. 8
mutants ran twice because a helper worker overlapped with a phase-1 worker;
both runs gave identical outcomes.

**Files.** Harness: `verif/harness/` (`mutgen.py`, `mutrun.py`,
`survivors.py`, `phase3.py`, `gen_tables.py`, `validate.py`; run with
`python3 -I`). Raw data: `verif/data/` (mutant list, per-phase JSONL,
validation log, manual classification).

## 2. Headline numbers

| | killed / viable | rate |
|---|---|---|
| whole suite as configured (each module's own difftest) | 171 / 256 | **67%** |
| + every difftest suite on every mutant | 178 / 256 | 70% |
| + module difftest at scale ×5 with a fresh salt | 180 / 256 | 70% |
| + the 5 new targeted tests (§5) | 206 / 256 | **80%** |

Each layer run alone on all 256 mutants:

| layer | kills | rate | exclusive kills | mean cost per run | kills per 100 s |
|---|---|---|---|---|---|
| oracle (7 suites) | 142 | 55% | 13 (5%) | 10.5 s | 3.9 |
| difftest (module's own suite) | 156 | 61% | 27 (11%) | 16.1 s (core 5 s, g1a 37 s, g2 14 s, g3 2.5 s) | 2.3 |
| difftest (any of the 6 suites) | 173 | 68% | – | about 45 s | – |
| golden | 51 | 20% | **0** | 0.3 s | 24 |

Overlap: 47 mutants (18%) were killed by all three layers, 80 (31%) by
oracle and difftest only, 2 by oracle and golden, 2 by difftest and golden.
No mutant was killed by golden alone.

Of the 50 mutants that survive even the new tests: 27 are equivalent, 21
are code that no test executes (ZDD paths, out-of-memory clean-up,
diagnostics) and 2 are open gaps with proposed tests; see §4.

## 3. What each layer catches

Per module group (details in §8):

| group | all layers | oracle | difftest (own) | difftest (any) | golden |
|---|---|---|---|---|---|
| reordering | 88% | 46% | 88% | 88% | 32% |
| ADD | 74% | 72% | 74% | 74% | 28% |
| BDD ops | 67% | 62% | 60% | 61% | 2% |
| core | 51% | 47% | 40% | 59% | 26% |

1. **For reordering, only the C differential works.** The reordering oracle
   can only check that functions are preserved, and every variable order
   preserves them. Mutants in `group.rs`/`reorder.rs` that change a sifting
   decision (a bound, a group-size calculation, the order of swaps) leave all
   functions intact, so `oracle_g2` misses them. `reorder_g2` compares the
   order (`perm`), sizes, keys and GC counts with C after every reordering
   and kills them: in `group.rs`, 27 of 30 mutants were killed by the
   difftest and only 10 by the oracle. This is the clearest case for lockstep
   testing. When the specification of a heuristic allows many outputs,
   "same algorithm ⇒ same numbers" is the only strong oracle.
2. **For BDD and ADD operations, oracle and difftest mostly overlap.** Truth
   tables plus canonicity plus `DebugCheck`/`CheckKeys`/zero-ref checks kill
   almost everything the lockstep kills, and vice versa (62% vs 60% in BDD
   ops). The 37 s `lockstep_g1a` run adds few exclusive kills there.
3. **For core, the other modules' suites matter.** The core lockstep test
   (`lockstep.rs`) never reorders. The error paths of `bddAndRecur` and
   `bddXorRecur` (`Cudd_IterDerefBdd` in the NULL branch) only run when a
   reordering aborts an operation, which happens in `reorder_g2` and
   `lockstep_g1a`/`lockstep_g5`. Running all suites raises core from 40% to
   59%.
4. **Golden is cheap but redundant here.** On trans-v2 the golden layer is
   only the ADD part of testcudd, `testXor` and 40 exact-reordering results.
   It kills 20% of the mutants and none exclusively. Its cost is tiny
   (0.3 s), so it is the most efficient layer per second, but its value is
   cross-checking the harnesses, not extra coverage.
5. **How kills show up.** Of the oracle's 142 kills, 42 involved a panic
   inside the library (bounds check, overflow check, `debug_assert`) rather
   than a test assertion; 13 more were hangs and 11 were signals (stack
   overflow). Safe Rust with overflow checks turns many structural bugs
   (dropped refs, swapped children) into immediate panics, whereas in C they
   corrupt memory silently. Running the suite with `debug-assertions` and
   `overflow-checks` (the `cargo test` default) is part of its strength.
6. **Larger scale buys little.** Scale ×5 with a fresh salt killed only 2
   more mutants:
   * M062, an ignored `and` cache hit: the dead-node reclaim that the lookup
     skips eventually changes `keys`/`dead`;
   * M177, `Cudd_Regular` → `Cudd_Not` in `ddExtSymmCheck`: it changes a
     symmetry decision only on rare node shapes ("counters differ" at step
     313 of a ×5 `reorder_g2` seed).

   That cost about 5× the difftest time. Running the other modules' suites
   at the default scale bought 7.

**Per operator** (§8): the operators that change computed functions or the
DAG are almost always killed:

| operator | killed |
|---|---|
| `drop_ref` | 100% |
| `swap_te` | 94% |
| `unary_del` | 87% |
| `arith` | 83% |
| `off_by_one` | 79% |
| `ret_const` | 78% |

The suite is weak on exactly three classes:

* **`drop_reordered_retry`: 19%, 100% with the new tests.** Only `bddAnd`,
  `ite` and `xor` were ever run with a reordering inside the operation.
* **`skip_cache_insert`: 0%, 86% with the new tests.** These mutants give
  the same functions. Cache counters are deliberately "soft" in the difftest,
  because C hashes addresses and Rust hashes indices.
* **`not_for_regular`: 22%.** Almost all survivors are equivalent *in Rust
  only*. The node accessors (`cudd_t`, `index_of`, `node()`, `cudd_ref`)
  index by `idx()`, which masks the complement bit, so forgetting
  `Cudd_Regular` before a field access is harmless. In C the same slip
  (`cuddT(Cudd_Not(f))`) reads through a misaligned pointer. This is a
  structural robustness property of the handle representation. It also means
  a mutation study of the port under-reports how dangerous this kind of slip
  is in C.

## 4. Survivors

All 85 survivors of the default configuration are listed in §8 with their
class and the reasoning.

**(i) Equivalent mutants: 27 (18 strict, 9 performance-only).**

* Strict (18):
  * `Regular` → `Not` where the handle is only used through `idx()` (12);
  * swaps of equal operands (2);
  * the peak-node counter `>` → `>=`;
  * a weakened `debug_assert!`;
  * the Boolean difference of ¬f, which equals that of f;
  * removing the `bddIteConstant` early exit (the recursion gives the same
    answer).
* Performance-only (9):
  * operand normalisation for the cache (`f > g` swaps,
    `bddVarToCanonical`);
  * `ref != 1` cache conditions;
  * a cache resize that keeps no entries;
  * the interpolate and and-abstract cache inserts in rare branches (M120,
    M133), which the new cache test does not reach.

**(ii) Real test gaps: 31, of which 29 are closed by the new tests (§5).**

* Closed: retry loops after reordering (13 mutants), the cache contract (15)
  and cache growth (1).
* Open, with a proposed test:
  * **M170**: wrong `memused` accounting in `cuddDynamicAllocNode`.
    `Cudd_ReadMemoryInUse` is a soft counter in the difftest, although C and
    Rust agreed on it exactly in every run observed. *Proposed test:* make
    `memory_in_use` a hard counter in the counter comparison of
    `difftest::run`.
  * **M251**: `Cudd_addTimes` takes the zero shortcut only when both
    operands are zero. With an infinite leaf, the recursion then gives
    `0 * inf = NaN` instead of 0. *Proposed test:* in `oracle_g3`,
    `Times(0, f)` and `Times(f, 0)` with f having ±inf leaves must give 0.

**(ii-u) Unreached code: 21.** The probe never fired in any suite for these:

* **ZDD paths of the core: 7.** `cuddUniqueInterZdd`, `cuddResizeTableZdd`
  (3), `cuddReclaimZdd`, `cuddCacheLookupZdd`, `cuddCacheLookup2Zdd`. They
  will be covered when the ZDD packages (G4) and their tests are merged.
* **Error and rare paths: 12.**
  * the out-of-memory/abort clean-up `if (r == NULL) { Cudd_IterDerefBdd(t); ... }`
    in `cuddBddInterpolate`, `cuddBddVectorComposeRecur` (2),
    `cuddBddXorExistAbstractRecur`, `cuddAddConstrainRecur`,
    `cuddAddApplyRecur`, `cuddAddMonadicApplyRecur` (2);
  * the group-sifting out-of-memory exit;
  * `cuddDestroySubtables`;
  * the GC-hook failure branch;
  * the `ddResizeTable` slot accounting.

  *Proposed test:* a fault-injection oracle. Run each operation under
  `Cudd_SetMaxLive` or its `*Limit` variant, with limits chosen so the
  operation fails at different recursion depths, then assert
  `Cudd_CheckZeroRef == 0` and `DebugCheck`. Today
  `limit_variants_fail_and_recover` does this for 4 operations and checks
  zero refs only at the end.
* **Diagnostics: 2.** `cuddCacheProfile`, `cuddTimesInDeathRow`.
  *Proposed test:* a difftest op for the `Cudd_PrintInfo` text, with the
  address filter already used for `PrintDebug`.

**Caught by another module's difftest at the default scale: 5.** Error paths
under reordering, caught by `reorder_g2`/`lockstep_g1a`/`lockstep_g5`. The
layer as a whole catches them; only the per-module run misses them.

**(iii) Caught only at a larger scale: 2.** M062 and M177 (§3.6). M062 is
now also killed at the default scale by the cache-contract test. M177 is
open: a lockstep seed that exercises `ddExtSymmCheck` on non-projection
nodes with a complemented else child would catch it at the default scale.

## 5. New tests (`cudd/tests/oracle_mutation_gaps.rs`, 5 tests, 2.6 s in debug)

**`ops_retry_after_forced_reordering`** kills 11 `drop_reordered_retry`
mutants. 38 BDD/ADD entry points are each called right after
`Cudd_SetNextReordering(0)`, so sifting fires inside the call:

* BDD: `Cudd_bddIte/And/Or/Xor/Xnor` and their `Limit` variants,
  `Intersect`, `Exist/Univ/XorExist/AndAbstract` (and `Limit`),
  `BooleanDiff`, `Compose`, `VectorCompose`, `Permute`, `SwapVariables`,
  `VarMap`, `Constrain`, `Restrict`, `LICompaction`, `Minimize`, `NPAnd`,
  `Squeeze`, `Interpolate`;
* ADD: `addApply` (Plus/Times/Max/Min), `addMonadicApply` (Log),
  `addConstrain`, `addGeneralVectorCompose`.

The test checks each result against its truth table or specification, runs
the invariant checks after every op, requires reference counts to return to
zero, and requires every op to have actually reordered inside the call.

| other new test | what it checks | kills |
|---|---|---|
| `char_to_vect_retry_after_forced_reordering` | the same for `Cudd_bddCharToVect`; the result must be the identity on f's minterms. No ref check, see C defect 2 | 1 |
| `add_permute_retry_after_forced_reordering` | the same for `Cudd_addPermute`; no ref check, see C defect 3 | 1 |
| `repeated_call_is_a_cache_hit` | with shared operands (ref > 1), repeating any of 22 operations must return the same handle with exactly 1 cache lookup and 0 misses (`Cudd_bddRestrict`: 0 misses) | 15 (12 `skip_cache_insert`, 3 `skip_cache_lookup`) |
| `cache_grows_under_hits` | a 64-slot cache must grow under a hit-heavy workload (`cuddCacheResize` called from the miss path) | 1 |

**Validation.** Each targeted survivor was re-run on a scratch copy with only
`oracle_mutation_gaps` (`verif/harness/validate.py`; log in
`verif/data/validate_final.txt`). **29 of the 30 targeted survivors are
killed.** The exception is M120, an interpolate cache insert in a branch the
test does not reach. All 5 tests pass on the unmutated tree, in debug and in
release.

The two Rust-only contracts (a cache hit on a repeated call, cache growth)
follow from the C code, which has the same cache policy, and are
deterministic in Rust. They are not compared with C, because C's cache
behaviour depends on addresses.

## 6. C defects found by the new tests

Writing the retry test exposed three defects in CUDD 3.0, which the faithful
port reproduces. All three are on the same path: a reordering, out-of-memory
condition or timeout makes a sub-call return NULL in the middle of an
operation. That is exactly the path the existing suites never exercised
(§3, §4).

1. **`Cudd_addApply(Cudd_addMinus, F, G)` with a reordering inside.**
   * When F is the zero constant, `Cudd_addMinus` returns
     `cuddAddNegateRecur(dd, G)` in its terminal case.
   * If that recursion returns NULL because a reordering happened,
     `cuddAddApplyRecur` reads the NULL as "no terminal case" and keeps
     recursing with the levels of the old order.
   * **C crashes** (SIGSEGV in `cuddAddApplyRecur`); reproduction:
     `verif/minus_reorder.c`. The Rust port returns ADDs with wrong values.
   * No other `addApply` operator calls a recursive function in its terminal
     case.
2. **`Cudd_bddCharToVect`.**
   * After a reordering, the clean-up loop releases `vect[dd->invperm[j]]`
     with the *new* `invperm`, i.e. not the slots it filled.
   * C dereferences uninitialised `malloc` memory there. The port releases
     placeholder slots and leaks the filled ones (4 references in 12 calls).
   * Found by reading the source and confirmed by the Rust leak; not
     reproduced in C.
3. **`cuddAddPermuteRecur`** (also used by `Cudd_addSwapVariables`).
   * `var = cuddUniqueInter(...); if (var == NULL) return(NULL);` returns
     without releasing `T` and `E`.
   * The port leaked 28 references in 12 calls. The result after the retry
     is correct, but the leaked nodes are never freed.

These belong in PROGRESS.md under "Deviations / C defects". That file was not
edited here, because of the shared-file rule; please forward them.

## 7. Recommendation: value per cost

1. **Highest marginal value: small property tests for non-functional
   contracts.** The 5 new tests cost 2.6 s and raised the kill rate from 67%
   to 80%, more than every other addition together, and they found three C
   defects. Two cheap patterns generalise and should be applied to every
   package, including those still to come (ZDD, G1b, approximation):
   * run every entry point with `nextDyn = 0`;
   * repeat every operation and count cache misses.
2. **The oracle layer is the best general-purpose layer** (3.9 kills per
   100 s; 55% on its own). Keep it broad: it catches what a module's own
   difftest misses in neighbouring modules.
3. **The difftest is indispensable for reordering and counters** (88% vs 46%
   on reordering; 27 exclusive kills overall). It is not worth scaling up for
   regression runs, since ×5 scale added 2 kills. Better uses of the same
   time:
   * run **all** suites, not just the module's own (+7 kills at the default
     scale);
   * let the core lockstep enable automatic reordering;
   * turn soft counters that match exactly (`memory_in_use`) into hard ones.

   For BDD and ADD operations the g1a lockstep largely duplicates the oracle;
   if CI time matters, trim it before the oracle.
4. **Golden tests are cheap insurance but add no unique kills on trans-v2.**
   Their value will grow when the full testcudd/testextra/nanotrav ports (G7)
   land; re-run this study then.
5. **Coverage before scale.** 21 survivors are code no test executes. The
   fault-injection test of §4 and the G4 ZDD tests would cover most of them.

**Limitations**

* The operator mix is stratified, not representative of real bug frequencies.
* 260 mutants (about 4% of the pool) give about ±6 points at 95% confidence
  on the overall rate.
* The survivor classification is manual; the reasoning is in the notes, and
  one equivalence judgement (M177) was refuted by the scaled run and
  corrected.
* The golden layer is what trans-v2 has, not the full ported C test
  programs.
* The new tests were written after seeing the survivors, so the 80% figure is
  optimistic for unseen mutants of the same classes.

## 8. Tables (generated by `verif/harness/gen_tables.py`)

Column legend for the survivor table: "other difftests" = suites other than
the module's own that killed it at default scale (phase 2a); "scale x5" =
module difftest with salt 4242 at scale 5 (phase 2b); "reached by" = layers
whose binaries hit the reachability probe (number of binaries), `UNREACHED`
if none, `n/a` if skipped because 2a/2b already killed it, `n/r` = phase 2
not run (classified by inspection or by a validated new test); "new tests" =
result of `oracle_mutation_gaps` on the mutant. Classes: `i-equivalent`,
`i-equivalent (perf only)`, `ii-gap`, `ii-unreached`, `iii-scale`,
`other-suite` (killed by another module's difftest at default scale).

### Totals

- mutants sampled and run: 260; invalid (mutation inside a `/* */` comment): 3; did not compile: 1; viable: 256
- killed by the suite (any layer, default scale): 171 / 256 = 67%
- killed when every difftest suite runs on every mutant: 178 / 256 = 70%
- plus the module's difftest at scale x5 with a fresh salt: 180 / 256 = 70%
- plus the 5 new targeted tests: 206 / 256 = 80%

### Kill rate per layer (each layer run on every viable mutant)

| layer | kills | rate |
|---|---|---|
| oracle | 142 | 55% |
| difftest (module's own suite) | 156 | 61% |
| golden | 51 | 20% |
| difftest (any of the 6 suites) | 173 | 68% |

### Exclusive and overlapping kills (phase 1 layers)

| killed by | mutants | share of viable |
|---|---|---|
| oracle | 13 | 5% |
| difftest | 27 | 11% |
| golden | 0 | 0% |
| oracle + difftest | 80 | 31% |
| oracle + golden | 2 | 1% |
| difftest + golden | 2 | 1% |
| oracle + difftest + golden | 47 | 18% |
| none (survived) | 85 | 33% |

### Cost per layer (wall time of the layer on mutants it did not kill, i.e. full runs; machine load 25-30 on 20 cores)

| layer | mean s | median s | kills per 100 s of layer time |
|---|---|---|---|
| oracle | 10.5 | 8.7 | 3.9 |
| difftest | 16.1 | 6.2 | 2.3 |
| golden | 0.3 | 0.2 | 24.2 |
| difftest (core suite) | 5.3 | 5.2 | |
| difftest (bddops suite) | 37.3 | 36.3 | |
| difftest (reorder suite) | 14.4 | 14.8 | |
| difftest (add suite) | 2.5 | 2.6 | |

### How the killing layer noticed (per layer, a mutant can count in several)

| layer | assertion / mismatch | library panic (bounds, overflow, debug_assert) | timeout (hang) | crash (signal) |
|---|---|---|---|---|
| oracle | 102 | 42 | 13 | 11 |
| difftest | 116 | 19 | 14 | 7 |
| golden | 34 | 18 | 1 | 2 |

### Per module group

| module group | viable | killed | rate | oracle | difftest (own) | difftest (any) | golden |
|---|---|---|---|---|---|---|---|
| add | 39 | 29 | 74% | 72% | 74% | 74% | 28% |
| bddops | 82 | 55 | 67% | 62% | 60% | 61% | 2% |
| core | 85 | 43 | 51% | 47% | 40% | 59% | 26% |
| reorder | 50 | 44 | 88% | 46% | 88% | 88% | 32% |

### Per file

| file | viable | killed | rate | oracle | difftest (own) | difftest (any) | golden |
|---|---|---|---|---|---|---|---|
| add_apply.rs | 39 | 29 | 74% | 72% | 74% | 74% | 28% |
| and_abs.rs | 7 | 3 | 43% | 43% | 29% | 29% | 0% |
| bdd_abs.rs | 12 | 5 | 42% | 42% | 42% | 42% | 17% |
| bdd_ite.rs | 43 | 20 | 47% | 47% | 37% | 60% | 26% |
| cache.rs | 11 | 5 | 45% | 45% | 27% | 45% | 27% |
| compose.rs | 32 | 28 | 88% | 81% | 81% | 81% | 0% |
| gen_cof.rs | 31 | 19 | 61% | 55% | 52% | 55% | 0% |
| group.rs | 30 | 27 | 90% | 33% | 90% | 90% | 3% |
| refs.rs | 8 | 3 | 38% | 38% | 25% | 38% | 38% |
| reorder.rs | 20 | 17 | 85% | 65% | 85% | 85% | 75% |
| table.rs | 23 | 15 | 65% | 52% | 57% | 70% | 22% |

### Per mutation operator

| mutation operator | viable | killed | rate | oracle | difftest (own) | difftest (any) | golden |
|---|---|---|---|---|---|---|---|
| arith | 24 | 20 | 83% | 62% | 79% | 83% | 17% |
| cmp_flip | 24 | 17 | 71% | 50% | 67% | 75% | 8% |
| drop_deref | 23 | 10 | 43% | 43% | 39% | 61% | 26% |
| drop_ref | 23 | 23 | 100% | 100% | 96% | 96% | 61% |
| drop_reordered_retry | 16 | 3 | 19% | 19% | 0% | 31% | 0% |
| logic_flip | 24 | 17 | 71% | 50% | 71% | 71% | 17% |
| matcharm | 4 | 4 | 100% | 100% | 100% | 100% | 25% |
| matcharmguard | 2 | 2 | 100% | 50% | 100% | 100% | 0% |
| not_for_regular | 18 | 4 | 22% | 22% | 22% | 22% | 6% |
| off_by_one | 14 | 11 | 79% | 57% | 79% | 79% | 21% |
| ret_const | 20 | 16 | 80% | 70% | 80% | 80% | 20% |
| skip_cache_insert | 14 | 0 | 0% | 0% | 0% | 0% | 0% |
| skip_cache_lookup | 13 | 10 | 77% | 69% | 46% | 54% | 31% |
| swap_te | 21 | 20 | 95% | 76% | 90% | 95% | 33% |
| unary_del | 16 | 14 | 88% | 69% | 69% | 81% | 6% |

### Survivors (85)

| id | file:line | operator | mutation | other difftests | scale x5 | reached by | new tests | class | note |
|---|---|---|---|---|---|---|---|---|---|
| M006 | bdd_ite.rs:956 | not_for_regular | `.regular()` → `.not()` | - | - | oracle(1), difftest(5) | - | i-equivalent | `ff` only feeds `index_of`, which masks the complement bit |
| M009 | bdd_ite.rs:145 | skip_cache_insert | `self.cudd_cache_insert(DD_BDD_ITE_CONSTA` → `if false { self.cudd_cache_ins` | - | - | oracle(1), difftest(5) | KILLED | ii-gap | skipped ite-constant cache insert: killed by repeated_call_is_a_cache_hit |
| M014 | refs.rs:98 | cmp_flip | `>` → `>=` | - | - | oracle(2), difftest(5) | - | i-equivalent | peak counter: `live >= peak` stores the same value |
| M015 | bdd_ite.rs:916 | drop_deref | `self.iter_deref_bdd(e);` → `if false { self.iter_deref_bdd` | reorder_g2 | - | n/a | - | other-suite |  |
| M017 | bdd_ite.rs:232 | drop_reordered_retry | ` self.reordered != 1 ` → ` true ` | - | - | oracle(1) | KILLED | ii-gap | no retry after reordering: killed by ops_retry_after_forced_reordering |
| M018 | bdd_ite.rs:967 | logic_flip | `\|\|` → `&&` | - | - | oracle(1), difftest(5) | - | i-equivalent (perf only) | operand normalisation in `bddVarToCanonical` (cache efficiency only) |
| M019 | refs.rs:40 | not_for_regular | `.regular()` → `.not()` | - | - | oracle(7), difftest(6), golden(3) | - | i-equivalent | stacked handle is only used through `idx()` |
| M021 | cache.rs:266 | ret_const | `self.cache_misses += 1.0;         if sel` → `()` | - | - | oracle(7), difftest(6), golden(3) | KILLED | ii-gap | cache never resizes (resize only from the miss path; cache size is a soft counter): killed by cache_grows_under_hits |
| M022 | bdd_ite.rs:681 | skip_cache_insert | `self.cudd_cache_insert2(CacheOp::BddInte` → `if false { self.cudd_cache_ins` | - | - | oracle(1), difftest(5) | KILLED | ii-gap | killed by repeated_call_is_a_cache_hit |
| M023 | bdd_ite.rs:375 | skip_cache_lookup | `` → `.filter(\|_\| false)` | - | - | oracle(4), difftest(5) | KILLED | ii-gap | bdd_leq ignores cache hits: killed by repeated_call_is_a_cache_hit |
| M024 | bdd_ite.rs:96 | swap_te | `cudd_t(` → `cudd_e(` | - | - | oracle(1), difftest(4) | - | i-equivalent | disables an early NON_CONSTANT exit of `bddIteConstant`; recursion returns the same answer |
| M025 | table.rs:752 | unary_del | `!` → `` | - | - | UNREACHED | - | ii-unreached |  |
| M026 | refs.rs:331 | arith | `-=` → `/=` | - | - | UNREACHED | - | ii-unreached |  |
| M028 | bdd_ite.rs:925 | drop_deref | `self.iter_deref_bdd(e);` → `if false { self.iter_deref_bdd` | reorder_g2 | - | n/a | - | other-suite |  |
| M031 | cache.rs:370 | logic_flip | `&&` → `\|\|` | - | - | UNREACHED | - | ii-unreached |  |
| M032 | bdd_ite.rs:603 | not_for_regular | `.regular()` → `.not()` | - | - | UNREACHED | - | i-equivalent | handle only used via `index_of`/`cudd_t` (complement bit masked) |
| M033 | table.rs:1409 | off_by_one | `+ 1` → `` | - | - | UNREACHED | - | ii-unreached |  |
| M034 | cache.rs:435 | ret_const | `let slots = self.cache_slots as usize;  ` → `-1` | - | - | UNREACHED | - | ii-unreached |  |
| M035 | bdd_ite.rs:142 | skip_cache_insert | `self.cudd_cache_insert(DD_BDD_ITE_CONSTA` → `if false { self.cudd_cache_ins` | - | - | oracle(1), difftest(5) | KILLED | ii-gap | skipped ite-constant cache insert: killed by repeated_call_is_a_cache_hit |
| M038 | cache.rs:471 | unary_del | `!` → `` | - | - | difftest(3) | - | i-equivalent (perf only) | cache resize keeps only empty entries (cache emptied on resize) |
| M041 | table.rs:1282 | drop_deref | `self.recursive_deref(v);` → `if false { self.recursive_dere` | - | - | UNREACHED | - | ii-unreached |  |
| M043 | bdd_ite.rs:161 | drop_reordered_retry | ` self.reordered != 1 ` → ` true ` | reorder_g2 | - | n/a | KILLED | ii-gap | no retry after reordering: killed by ops_retry_after_forced_reordering (also by reorder_g2) |
| M044 | cache.rs:308 | logic_flip | `&&` → `\|\|` | - | - | UNREACHED | - | ii-unreached |  |
| M045 | bdd_ite.rs:725 | not_for_regular | `.regular()` → `.not()` | - | - | oracle(6), difftest(6), golden(2) | - | i-equivalent | `ff` only used via `node()`/`index_of`/`cudd_t` (complement bit masked) |
| M048 | bdd_ite.rs:932 | skip_cache_insert | `self.cudd_cache_insert2(CacheOp::BddXor,` → `if false { self.cudd_cache_ins` | - | - | oracle(6), difftest(6), golden(1) | KILLED | ii-gap | killed by repeated_call_is_a_cache_hit |
| M053 | table.rs:805 | cmp_flip | `!=` → `==` | lockstep_g5 | - | n/a | - | other-suite |  |
| M054 | bdd_ite.rs:915 | drop_deref | `self.iter_deref_bdd(t);` → `if false { self.iter_deref_bdd` | reorder_g2 | - | n/a | - | other-suite |  |
| M056 | bdd_ite.rs:196 | drop_reordered_retry | ` self.reordered != 1 ` → ` true ` | - | - | oracle(1) | KILLED | ii-gap | no retry after reordering: killed by ops_retry_after_forced_reordering |
| M058 | cache.rs:330 | not_for_regular | `.regular()` → `.not()` | - | - | oracle(7), difftest(6), golden(3) | - | i-equivalent | `data` only used via `idx()` |
| M059 | table.rs:1602 | off_by_one | `+ 1` → `` | - | - | UNREACHED | - | ii-unreached |  |
| M060 | refs.rs:393 | ret_const | `let mut count = 0;         for i in 0..s` → `1` | - | - | UNREACHED | - | ii-unreached |  |
| M061 | bdd_ite.rs:813 | skip_cache_insert | `self.cudd_cache_insert2(CacheOp::BddAnd,` → `if false { self.cudd_cache_ins` | - | - | oracle(6), difftest(6), golden(3) | KILLED | ii-gap | killed by repeated_call_is_a_cache_hit |
| M062 | bdd_ite.rs:592 | skip_cache_lookup | `` → `.filter(\|_\| false)` | - | KILLED | n/a | KILLED | ii-gap | lookup hits ignored; caught by difftest only at scale x5 (keys/dead differ because hits also reclaim dead nodes); killed by repeated_call_is_a_cache_hit |
| M065 | table.rs:1362 | arith | `-` → `/` | - | - | UNREACHED | - | ii-unreached |  |
| M066 | table.rs:362 | cmp_flip | `==` → `!=` | - | - | UNREACHED | - | ii-unreached |  |
| M067 | bdd_ite.rs:805 | drop_deref | `self.iter_deref_bdd(e);` → `if false { self.iter_deref_bdd` | lockstep_g1a,reorder_g2 | - | n/a | - | other-suite |  |
| M069 | bdd_ite.rs:212 | drop_reordered_retry | ` self.reordered != 1 ` → ` true ` | reorder_g2 | - | n/a | KILLED | ii-gap | no retry after reordering: killed by ops_retry_after_forced_reordering (also by reorder_g2) |
| M070 | bdd_ite.rs:812 | logic_flip | `\|\|` → `&&` | - | - | oracle(6), difftest(6), golden(3) | - | i-equivalent (perf only) | changes only when the AND result is cached |
| M071 | bdd_ite.rs:867 | not_for_regular | `.regular()` → `.not()` | - | - | oracle(6), difftest(6), golden(1) | - | i-equivalent | `gg` only used via `index_of`/`cudd_t` |
| M074 | bdd_ite.rs:137 | skip_cache_insert | `self.cudd_cache_insert(DD_BDD_ITE_CONSTA` → `if false { self.cudd_cache_ins` | - | - | oracle(1), difftest(5) | KILLED | ii-gap | skipped ite-constant cache insert: killed by repeated_call_is_a_cache_hit |
| M077 | table.rs:1378 | arith | `*` → `/` | - | - | UNREACHED | - | ii-unreached |  |
| M083 | refs.rs:27 | not_for_regular | `.regular()` → `.not()` | - | - | oracle(7), difftest(6), golden(3) | - | i-equivalent | `nn` only used via `idx()` |
| M086 | and_abs.rs:74 | cmp_flip | `>` → `==` | - | - | oracle(2), difftest(2) | - | i-equivalent (perf only) | `f > g` swap is a cache normalisation |
| M089 | bdd_abs.rs:54 | drop_reordered_retry | ` self.reordered != 1 ` → ` true ` | - | - | oracle(1), difftest(1) | KILLED | ii-gap | no retry after reordering: killed by ops_retry_after_forced_reordering |
| M094 | bdd_abs.rs:229 | skip_cache_insert | `self.cudd_cache_insert2(CacheOp::BddExis` → `if false { self.cudd_cache_ins` | - | - | oracle(2), difftest(2) | KILLED | ii-gap | killed by repeated_call_is_a_cache_hit |
| M095 | gen_cof.rs:781 | skip_cache_lookup | `` → `.filter(\|_\| false)` | - | - | difftest(1) | KILLED | ii-gap | add_constrain ignores cache hits: killed by repeated_call_is_a_cache_hit |
| M100 | gen_cof.rs:840 | drop_deref | `self.recursive_deref(t);` → `if false { self.recursive_dere` | - | - | UNREACHED | - | ii-unreached |  |
| M102 | bdd_abs.rs:26 | drop_reordered_retry | ` self.reordered != 1 ` → ` true ` | - | - | oracle(2), difftest(2) | KILLED | ii-gap | no retry after reordering: killed by ops_retry_after_forced_reordering |
| M103 | gen_cof.rs:652 | logic_flip | `\|\|` → `&&` | - | - | oracle(1), difftest(1) | - | i-equivalent (perf only) | changes only when the NPAnd result is looked up in the cache |
| M104 | bdd_abs.rs:124 | not_for_regular | `.regular()` → `.not()` | - | - | oracle(1), difftest(1), golden(1) | - | i-equivalent | boolean difference of !f equals that of f |
| M107 | gen_cof.rs:619 | skip_cache_insert | `self.cudd_cache_insert2(CacheOp::BddRest` → `if false { self.cudd_cache_ins` | - | - | oracle(2), difftest(2) | KILLED | ii-gap | killed by repeated_call_is_a_cache_hit |
| M112 | and_abs.rs:99 | cmp_flip | `!=` → `==` | - | - | oracle(2), difftest(2) | - | i-equivalent (perf only) | changes only when the and-abstract result is looked up in the cache |
| M113 | gen_cof.rs:1507 | drop_deref | `self.iter_deref_bdd(t);` → `if false { self.iter_deref_bdd` | - | - | UNREACHED | - | ii-unreached |  |
| M115 | gen_cof.rs:246 | drop_reordered_retry | ` self.reordered != 1 ` → ` true ` | n/r | n/r | n/r | KILLED | ii-gap | no retry in bddCharToVect: killed by char_to_vect_retry_after_forced_reordering |
| M117 | gen_cof.rs:1419 | not_for_regular | `.regular()` → `.not()` | n/r | n/r | n/r | - | i-equivalent | `lr` only used via `index_of`/`cudd_t` |
| M120 | gen_cof.rs:1462 | skip_cache_insert | `self.cudd_cache_insert2(CacheOp::BddInte` → `if false { self.cudd_cache_ins` | n/r | n/r | n/r | survives | i-equivalent (perf only) | skips the interpolate cache insert in the `topl < topu` branch; not covered by the cache-contract test |
| M128 | gen_cof.rs:148 | drop_reordered_retry | ` self.reordered != 1 ` → ` true ` | n/r | n/r | n/r | KILLED | ii-gap | no retry in bddNPAnd: killed by ops_retry_after_forced_reordering |
| M129 | and_abs.rs:228 | logic_flip | `\|\|` → `&&` | - | - | oracle(2), difftest(2) | - | i-equivalent (perf only) | changes only when the and-abstract result is cached |
| M133 | and_abs.rs:150 | skip_cache_insert | `self.cudd_cache_insert(DD_BDD_AND_ABSTRA` → `if false { self.cudd_cache_ins` | n/r | n/r | n/r | - | i-equivalent (perf only) | skips one cache insert in a rare branch of and-abstract |
| M139 | compose.rs:719 | drop_deref | `self.iter_deref_bdd(t);` → `if false { self.iter_deref_bdd` | - | - | UNREACHED | - | ii-unreached |  |
| M141 | compose.rs:76 | drop_reordered_retry | ` self.reordered != 1 ` → ` true ` | n/r | n/r | n/r | KILLED | ii-gap | no retry in addPermute: killed by add_permute_retry_after_forced_reordering |
| M143 | gen_cof.rs:1243 | not_for_regular | `.regular()` → `.not()` | n/r | n/r | n/r | - | i-equivalent | `lr` only used via `index_of`/`cudd_t` |
| M146 | gen_cof.rs:753 | skip_cache_insert | `self.cudd_cache_insert2(CacheOp::BddNPAn` → `if false { self.cudd_cache_ins` | n/r | n/r | n/r | KILLED | ii-gap | killed by repeated_call_is_a_cache_hit |
| M152 | bdd_abs.rs:444 | drop_deref | `self.iter_deref_bdd(t);` → `if false { self.iter_deref_bdd` | - | - | UNREACHED | - | ii-unreached |  |
| M154 | compose.rs:286 | drop_reordered_retry | ` self.reordered != 1 ` → ` true ` | n/r | n/r | n/r | KILLED | ii-gap | no retry in addGeneralVectorCompose: killed by ops_retry_after_forced_reordering |
| M156 | gen_cof.rs:381 | not_for_regular | `.regular()` → `.not()` | n/r | n/r | n/r | - | i-equivalent | `cr` only used via `index_of`/`cudd_t` |
| M159 | bdd_abs.rs:453 | skip_cache_insert | `self.cudd_cache_insert(DD_BDD_XOR_EXIST_` → `if false { self.cudd_cache_ins` | n/r | n/r | n/r | KILLED | ii-gap | skipped xor-exist-abstract cache insert: killed by repeated_call_is_a_cache_hit |
| M165 | compose.rs:706 | drop_deref | `self.iter_deref_bdd(t);` → `if false { self.iter_deref_bdd` | - | - | UNREACHED | - | ii-unreached |  |
| M167 | bdd_abs.rs:78 | drop_reordered_retry | ` self.reordered != 1 ` → ` true ` | n/r | n/r | n/r | KILLED | ii-gap | no retry in bddXorExistAbstract: killed by ops_retry_after_forced_reordering |
| M170 | reorder.rs:274 | arith | `+` → `*` | n/r | n/r | n/r | - | ii-gap | `memused` accounting wrong; memory in use is only a soft counter in the difftest although C and Rust agree on it (proposal: make it a hard counter) |
| M177 | group.rs:1258 | not_for_regular | `.regular()` → `.not()` | - | KILLED | n/a | - | iii-scale |  |
| M191 | group.rs:715 | ret_const | `let m = std::mem::take(moves);         s` → `1` | - | - | UNREACHED | - | ii-unreached |  |
| M200 | reorder.rs:713 | not_for_regular | `.regular()` → `.not()` | - | - | oracle(1), difftest(1), golden(1) | - | i-equivalent | `cudd_ref` indexes by `idx()`, complement bit masked |
| M201 | group.rs:1025 | off_by_one | `<` → `<=` | - | - | oracle(1), difftest(1) | - | i-equivalent | weakens `debug_assert!(x < y)` to `x <= y`; never violated |
| M211 | reorder.rs:677 | not_for_regular | `.regular()` → `.not()` | - | - | oracle(1), difftest(1), golden(1) | - | i-equivalent | `cudd_ref` indexes by `idx()`, complement bit masked |
| M224 | add_apply.rs:561 | drop_reordered_retry | ` self.reordered != 1 ` → ` true ` | n/r | n/r | n/r | KILLED | ii-gap | no retry in addMonadicApply: killed by ops_retry_after_forced_reordering |
| M227 | add_apply.rs:655 | skip_cache_insert | `self.cudd_cache_insert2(cache_op, f, g, ` → `if false { self.cudd_cache_ins` | - | - | oracle(3), difftest(4), golden(1) | KILLED | ii-gap | skipped addApply cache insert: killed by repeated_call_is_a_cache_hit |
| M231 | add_apply.rs:544 | cmp_flip | `>` → `>=` | - | - | oracle(2), difftest(2) | - | i-equivalent | swapping equal operands is a no-op |
| M232 | add_apply.rs:646 | drop_deref | `self.recursive_deref(t);` → `if false { self.recursive_dere` | - | - | UNREACHED | - | ii-unreached |  |
| M234 | add_apply.rs:156 | drop_reordered_retry | ` self.reordered != 1 ` → ` true ` | n/r | n/r | n/r | KILLED | ii-gap | no retry in addApply: killed by ops_retry_after_forced_reordering |
| M237 | add_apply.rs:711 | skip_cache_insert | `self.cudd_cache_insert1(cache_op, f, res` → `if false { self.cudd_cache_ins` | - | - | oracle(1), difftest(2) | KILLED | ii-gap | skipped addMonadicApply cache insert: killed by repeated_call_is_a_cache_hit |
| M242 | add_apply.rs:702 | drop_deref | `self.recursive_deref(t);` → `if false { self.recursive_dere` | - | - | UNREACHED | - | ii-unreached |  |
| M248 | add_apply.rs:490 | cmp_flip | `>` → `>=` | n/r | n/r | n/r | - | i-equivalent | swapping equal operands is a no-op |
| M249 | add_apply.rs:703 | drop_deref | `self.recursive_deref(e);` → `if false { self.recursive_dere` | - | - | UNREACHED | - | ii-unreached |  |
| M251 | add_apply.rs:195 | logic_flip | `\|\|` → `&&` | - | - | oracle(2), difftest(2), golden(1) | - | ii-gap | `Cudd_addTimes` zero shortcut needs BOTH operands zero: with an infinite leaf the recursion yields 0*inf = NaN instead of 0; no test multiplies by an ADD with +-inf leaves (proposed: oracle_g3 case Times(0, f) with +-inf leaves) |

**Survivor classes:** {'i-equivalent': 18, 'ii-gap': 31, 'other-suite': 5, 'i-equivalent (perf only)': 9, 'ii-unreached': 21, 'iii-scale': 1}

New tests: 30 targeted survivors validated, 29 killed
CPU-serial runtime of all phases: 567 min (phase 1: 269 min, mean 62 s/mutant)

## Round 2, 2026-12-14 (V-mut2)

Question: how much did the verification work since round 1 improve the tests' ability to catch
injected bugs? Base: trans-v2 at 29083ec (branch `trans-v2-mut2`). The audit and coverage
branches had **not** been merged into trans-v2 yet, so their tests are not measured here.
Journal: `journal/mut2.md`. Data: `verif/data/round2/`.

### R2.1 Method

* **All suites that run the port** (63 targets), staged and kill-fast (`verif/harness/mutrun2.py`):
  1. every `cudd` test target, including the lib unit tests;
  2. every `difftest` target and `support-difftest`, in lockstep against `libcudd.a` at the
     default salt and scale;
  3. spec-vs-c `rust_port`, the ctests goldens, the nanotrav goldens (13) and capi run_diff (the
     `t_*.c` programs linked against `libcudd_capi.a`, compared with the C build).
* A stage is built only for mutants that survive the earlier ones. The round-1 killer, or the
  oracle of the file's package, runs first.
* Build: profile `mut` plus `--features cudd/fault-injection`. Timeout per target: max(60 s,
  6 × baseline). All 63 targets pass on the unmutated copy (`round2/baseline.json`).
* **Cost.** Load was 40–50 on 20 cores. A killed mutant cost 20–150 s. A survivor cost about
  300 s through stages 1–2, and about 500 s with stage 3. Running all 505 mutants would have
  taken about 14 h on 3 workers, so both sets were **sampled**.
* **Relocating the round-1 mutants.** Context matching plus a new whole-line fallback places 246
  of the 256 viable mutants. Ten are unplaceable after code changes: M013, M021, M047, M064, M076,
  M170, M184, M189, M196 and M226. All of them were killed in round 1 except M170, which V-gaps
  could not place either.

### R2.2 Original set: before / after

| | killed / viable | rate |
|---|---|---|
| round 1, suite as configured | 171 / 256 | 67% |
| round 1 + oracle_mutation_gaps | 206 / 256 | 80% |
| **before** (after V-gaps) | 237 / 255 | **93%** |
| **after** (round 2, all suites, the 246 placeable mutants) | 228 / 246 | **93%** |

* **Survivors re-checked.** 6 of the 18 V-gaps survivors (M006, M014, M019, M024, M032, M045)
  were re-run against stage 3, the suites V-gaps never ran. All 6 still survive. The other 12
  were not re-run for lack of time. All 18 are the round-1 equivalents (§4(i)).
* **Kills re-checked.** A random sample of 12 round-1 kills was re-run against all suites: M011,
  M084, M110, M127, M142, M169, M178, M182, M212, M229, M241 and M256. All 12 are still killed.
* **Conclusion: the original set is saturated.** Every non-equivalent mutant that can still be
  placed is killed. The rise from 67% to 93% came from oracle_mutation_gaps and V-gaps; the
  work merged since then (spec3, defects) could not add a kill.

| file | viable | round 1 as configured | before (after V-gaps) | placeable now | after |
|---|---|---|---|---|---|
| add_apply.rs | 39 | 29 (74%) | 37 (95%) | 38 | 36 (95%) |
| and_abs.rs | 7 | 3 (43%) | 7 (100%) | 7 | 7 (100%) |
| bdd_abs.rs | 12 | 5 (42%) | 11 (92%) | 12 | 11 (92%) |
| bdd_ite.rs | 43 | 20 (47%) | 38 (88%) | 43 | 38 (88%) |
| cache.rs | 11 | 5 (45%) | 10 (91%) | 8 | 7 (88%) |
| compose.rs | 32 | 28 (88%) | 32 (100%) | 32 | 32 (100%) |
| gen_cof.rs | 31 | 19 (61%) | 28 (90%) | 31 | 28 (90%) |
| group.rs | 30 | 27 (90%) | 29 (97%) | 30 | 29 (97%) |
| refs.rs | 8 | 3 (38%) | 5 (62%) | 7 | 4 (57%) |
| reorder.rs | 20 | 17 (85%) | 17 (89%) | 16 | 14 (88%) |
| table.rs | 23 | 15 (65%) | 23 (100%) | 22 | 22 (100%) |
| **total** | 256 | 171 (67%) | 237 (93%) | 246 | 228 (93%) |

### R2.3 New set

**The sample.** `verif/harness/mutgen2.py` uses the same operators as mutgen.py, with:
* seed 20261214;
* per-file quotas weighted toward the files where the audits found bugs;
* candidates inside `/* */` comments dropped.

It drew 250 mutants from a pool of 7215:
* table.rs 30, reorder.rs 24, group.rs 22, window.rs 18, compose.rs 18, sat_g1.rs 18, api.rs 16,
  mtr/group.rs 14;
* zdd_reord.rs 12, zdd_symm.rs 10, zdd_group/lin/setop/funcs.rs 8 each, zdd_isop/util.rs 6 each;
* as a control: cache.rs, refs.rs, bdd_ite.rs and symmetry.rs, 6 each.

**What ran.** 78 of the 250 (31%), taken from a queue interleaved by file, so every file had at
least 2 mutants run. All 78 compiled. The first 12 ran against all three stages, the other 66
against stages 1–2 only.

**Result: 66 / 78 killed (85%)**, ±8 points at 95% confidence.
* Of the 12 survivors, 7 are equivalent and 5 are real gaps. None is C-faithful dead code.
* With the new tests: **71 / 78 (91%)**, which is 100% of the non-equivalent mutants.
* Every mutant run in reorder.rs, group.rs, window.rs, mtr/group.rs, compose.rs, sat_g1.rs and
  zdd_reord/symm/group/lin was killed.
* Fourteen kills were hangs (timeouts).
* The first suite to fail (not an exclusive kill) was a cudd test for 48 mutants, a lockstep
  test against C for 16 and support-difftest for 2. The V-gaps tests were first for 8.

| file | mutants | run | killed | survivors | after new tests |
|---|---|---|---|---|---|
| table.rs | 30 | 18 | 14 | 4 | 15 |
| api.rs | 16 | 3 | 2 | 1 | 3 |
| zdd_setop.rs | 8 | 3 | 2 | 1 | 3 |
| zdd_isop.rs | 6 | 3 | 1 | 2 | 2 |
| zdd_util.rs | 6 | 3 | 1 | 2 | 2 |
| bdd_ite.rs | 6 | 3 | 2 | 1 | 2 |
| symmetry.rs | 6 | 3 | 2 | 1 | 2 |
| 13 other files | 162 | 42 | 42 | 0 | 42 |
| **total** | 250 | 78 | 66 | 12 | 71 |

**Survivors (12):**

| id | file:line | mutation | class | reasoning / killing test |
|---|---|---|---|---|
| N001 | table.rs:1308 | cuddInsertSubtables: `newsize > maxSizeZ` → `>=` | equivalent (perf only) | at equality the scratch stack is reallocated with the same size, and `memused` grows by 0 |
| N005 | table.rs:1780 | cuddFindParent: `cuddE(f).regular() == node` → `.not()` | equivalent | T == node forces E == ¬node, because T == E cannot occur in a reduced BDD; there `.not()` equals `.regular()` |
| N015 | table.rs:1777 | cuddFindParent scan: `.regular() > node` → `.not()` | equivalent | for a complemented E both give the same handle; for a regular E ≠ node, E\|1 > node ⇔ E > node |
| N009 | table.rs:1583 | cuddSlowTableGrowth: minus of `cacheSlack` dropped | **gap, killed** | `oracle_mut2::slow_table_growth_after_the_stash_is_released` (node-arena limit; C reaches this path only when malloc fails) |
| N030 | api.rs:839 | Cudd_ExpectedUsedSlots ZDD loop: `+=` → `*=` | **gap, killed** | `mut2_lockstep::expected_used_slots_with_zdd_variables_matches_c` (compared with C bit for bit) |
| N198 | zdd_setop.rs:220 | Cudd_zddChange bound: `MAXINDEX - 1` → `MAXINDEX` | **gap, killed** | `oracle_mut2::zdd_change_rejects_the_reserved_index`, `mut2_lockstep::zdd_change_index_bound_matches_c` |
| N218 | zdd_isop.rs:69 | Cudd_MakeBddFromZddCover: no retry after reordering | **gap, killed** | `oracle_mut2::isop_ops_retry_after_forced_reordering` |
| N224 | zdd_util.rs:306 | Cudd_zddSupport: no retry after reordering | **gap, killed** | `oracle_mut2::zdd_support_retries_after_forced_reordering` |
| N219 | zdd_isop.rs:148 | cuddZddIsop fatal check: `\|\|` → `&&` | equivalent | only reached for invalid input (L ⊄ U); the mutant hits the same fatal error at the terminal pair (1, 0) |
| N220 | zdd_util.rs:202 | zddPathDescend: `sp -= 1` → `/=` when exhausted | equivalent | sp is read again only if an exhausted generator is advanced, where C reads stack[-1] |
| N242 | bdd_ite.rs:155 | Cudd_bddIteConstant: `\|\|` → `&&` | equivalent (perf only) | the later check returns NON_CONSTANT in every case the first one misses |
| N245 | symmetry.rs:731 | ddSymmSiftingConvAux: `x < next[x]` → `<=` | equivalent | differs only for a singleton group, but the loop runs only after x has merged upward |

Validation with `validate2.py` (`round2/validate.jsonl`): the new tests kill all 5 gap mutants.

**Pattern.** Two of the five gaps are again missing retries after reordering, this time in
ZDD/ISOP entry points that round 1's hand-picked list in `ops_retry_after_forced_reordering`
left out. The fix is to call *every* entry point that has a `reordered` loop with nextDyn = 0.
The other three gaps are an out-of-memory path, an API that no test called with ZDD variables
present, and an index bound.

### R2.4 New tests (all pass; about 0.4 s in debug)

* `cudd/tests/oracle_mut2.rs`:
  * `slow_table_growth_after_the_stash_is_released` (N009);
  * `isop_ops_retry_after_forced_reordering` (N218);
  * `zdd_change_rejects_the_reserved_index` (N198);
  * `zdd_support_retries_after_forced_reordering` (N224).
* `difftest/tests/mut2_lockstep.rs`, lockstep against C:
  * `expected_used_slots_with_zdd_variables_matches_c` (N030);
  * `zdd_change_index_bound_matches_c` (N198).

Side finding: `Cudd_ReadUsedSlots` differs between C and the port once ZDD variables exist. It
depends on address hashing in C, so it is not compared strictly.

### R2.5 cargo-mutants: not run

It was too slow under the time box and load:
* each mutant rebuilds `cudd` and all of its tests, 70–160 s measured here;
* the files have 157–500 mutants each (window.rs 273, mtr/group.rs 173, zdd_lin.rs 157,
  symmetry.rs 500);
* by default it tests only the mutated package, so it would miss the lockstep kills.

Its `--list` output is already the generic-operator source of mutgen/mutgen2. When the machine
is idle, a cross-check could run `cargo mutants -f cudd/src/mtr/group.rs --shard 1/4 --profile
mut -j 3 --test-workspace true`.

### R2.6 Limitations

* Only 78 of the 250 new mutants were run here, and stage 3 ran for only 3 of the 12 survivors.
  The other 172 were run on 2026-12-23 (R2.7).
* Of the original set, 6 of the 18 survivors and 12 of the 237 round-1 kills were re-run.
* The audit and coverage tests are not included (R2.7 includes them).

### R2.7 The other 172 mutants (2026-12-23)

**What ran.** The 172 mutants of the new set that R2.3 left out, against all three stages: 107 test
targets, now with the audit and coverage tests. Code and tests: main at 47042bb. 12 copies ran in
parallel and needed about 40 minutes. Data: `round2/new_results_part2.jsonl`.

**Result.** 165 of the 172 could be placed; 7 could not, because the code around them was rewritten
after 2026-12-14 (N062, N082, N111, N112, N132, N151, N176). **145 of 165 were killed (88%)**.
Of the 20 survivors, 13 are test gaps and 7 make no testable difference. New tests kill all 13.

**The whole new set** (R2.3 and R2.7 together):

| | mutants |
|---|---|
| in the set | 250 |
| placed and run | 243 |
| killed by the tests of the time | 211 (87%) |
| killed with the tests added since | 229 (94%) |
| no testable difference | 14 |

So every mutant that ran and makes a testable difference is killed. No survivor pointed to a new bug
in the port.

**Gaps (13), all killed now:**

| id | place | what went unnoticed | killing test |
|---|---|---|---|
| N034, N044 | `Cudd_zddIthVar` | no retry after reordering (two loops) | `oracle_mut2::zdd_ith_var_retries_after_forced_reordering` |
| N128 | `Cudd_addCompose` | no retry after reordering | `oracle_mut2::add_compose_retries_after_forced_reordering` |
| N210 | `Cudd_zddWeakDivF` | no retry after reordering | `oracle_mut2::zdd_cover_ops_retry_after_forced_reordering` |
| N020 | `cuddInsertSubtables` | wrong restore when a new projection function can't be allocated | `fault_injection`, new operation `NewVarAtLevel` (compared with C) |
| N144 | `ddBddMaximallyExpand` | a reference leaks when an allocation fails | `fault_injection`, new operation `MaximallyExpand` (compared with C) |
| N208, N209 | `cuddZddComplement` | leak when an allocation fails; a missing reference | `fault::tests::internal_zdd_complement` |
| N024 | `cuddUniqueConst` | full constant table: collect garbage or enlarge | `mut2_lockstep::constant_table_growth_matches_c` (compared with C) |
| N052 | `ddSiftingUp` | lower bound too small: extra swaps, same final order | `audit_reorder::sift_swap_budget_sweep_matches_c` (compared with C) |
| N168 | `zddReorderPostprocess` | wrong hash when a ZDD subtable shrinks | `oracle_mut2::zdd_nodes_are_found_after_a_subtable_shrinks` |
| N027 | `cuddFindParent` | parent not found (runs only for a reference count of exactly 2^32 - 1) | `fault::tests::saturated_projection_function_with_a_parent_is_not_destroyed` |
| N041 | `Cudd_StdPostReordHook` | milliseconds converted wrongly to seconds | `oracle_mut2::std_post_reord_hook_prints_seconds` |

* Nothing calls `cuddZddComplement`, in C or in the port: `Cudd_zddComplement` has its own copy of
  the code. A unit test calls it directly.
* The N052 test kills its mutant at 7 of the 8 salts tried, including the default salt.

**No testable difference (7):**

| id | place | mutation | why |
|---|---|---|---|
| N025 | `Cudd_Reserve` | `<=` → `<` | at equality the arrays are reallocated with the same size |
| N037 | `Cudd_bddNewVar` | `>=` → `>` | differs only with about 2^31 variables; not testable |
| N065 | `cuddBddAlignToZdd` | wrong count of isolated variables | the shuffle only tests the size for 0, which can't happen, and the next reordering counts again |
| N099 | `ddGroupSifting` | `<` → `>` in "move x to bottom of group" | `ddGroupSiftingAux` finds the bottom itself |
| N106 | `max_tree_index` (port only) | starts at 1, not -1 | at most one extra entry that nobody reads |
| N159 | `Cudd_bddMakePrime` | no retry after reordering | it reorders only inside `Cudd_bddExistAbstract`, which retries itself |
| N229 | `cuddCacheLookupZdd` | `.regular()` → `.not()` | only the node index of the handle is used |

An AI agent judged these seven, like the earlier equivalents.

**Validation.** `validate2.py` first runs the new tests on the unmutated copy (they pass), then on each
of the 13 mutants (`round2/validate_part2.jsonl`).

### R2.8 Every retry loop (2026-12-23)

**Why.** Rounds 1 and 2 both found retry loops that no test needed, and both advised testing every
entry point that has one. Sampling can't show that this is done, so this run takes the whole class.

**What ran.** `verif/harness/mutgen_retry.py` makes one mutant for each `if self.reordered != 1` in
the C-style layer: the operation then doesn't start again after a reordering. That gives 112 mutants
(R000 to R111), including the approximation code. Stages: `cudd` and `difftest`. Code and tests: main
at 8b3778f. Data: `verif/data/retry/`.

**Result.** 85 of 112 were killed, 27 survived. Of these, 2 make no difference and 25 were test gaps:

* **No difference:** R011 (`Cudd_addWalsh`) and R083 (`Cudd_bddMakePrime`) call only public operations,
  which start again by themselves and leave `reordered` at 0. So their own loop never runs twice.
* **Gaps:** mostly ADD operations (`addCmpl`, `addIthBit`, `addMatrixMultiply`, ...), and also
  `bddRestrict`, the clipping operations, `FindEssential`, `ShortestPath`, `bddClosestCube` (3 loops),
  `bddLiteralSetIntersection`, `BiasedUnderApprox` and `zddPortFromBdd`.

**New test.** `cudd/tests/oracle_retry.rs` kills all 25. It runs 64 operations. For each one,
reordering starts at the k-th new node, for growing k until the operation finishes without
reordering: about 5,400 runs in 35 s. The result is compared with a run without reordering, or with
the specification if it may depend on the order.

**Two C defects, copied by the port.** Earlier tests only started the reordering at the first new
node. Trying later nodes, and reading the code of the survivors, led to:

* **CD-165:** `Cudd_addOuterSum` calls the public `Cudd_addApply` inside its recursion. A reordering in
  there goes unnoticed, and the result can be wrong or the program can crash.
* **CD-166:** `Cudd_bddMakePrime` walks down a cube while the operations it calls may reorder. It then
  fails in more than half of the cases.

For CD-166 the two "no difference" verdicts deserve a remark. N159 in R2.7 is the same mutant as R083,
and the reason given there is right: the inner call starts again by itself. But that is also why the
loop can't repair the walk. An equivalent mutant can point to code that doesn't do its job.
