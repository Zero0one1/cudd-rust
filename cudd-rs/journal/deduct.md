# Journal: V-deduct (deductive verification feasibility study)

**Now:** DONE (round 3). ITE canonical form and terminal cases proved; then-edge laws proved. REPORT.md has a Round 3 section.

Append-only below. Times are `date -u`. Entries before 01:41 were written at 01:41 from the session log and commit times.

## 2026-12-14 ~01:25 UTC: plan
- Read COMMON.md and verif/REPORT.md (Kani: pure kernels verified bounded; the manager itself is intractable for CBMC, since one symbolic cuddUniqueInter step needs more than 8 GB).
- Tool preference: Verus. Fallback: Kani function contracts.
- Approach: Verus cannot run on the real `cudd` crate, because the code must sit inside `verus!{}` and the crate uses traits, I/O and so on. So: annotated copies in `cudd-rs/verif-deduct/src/`, plus `check_sync.py`, which erases the annotations and token-compares each copy with the port.

## 2026-12-14 01:31 UTC: Verus install
- Downloaded the release zip `verus-0.2026.12.06.d8ac11a-x86-linux.zip` (40 MB) to `.temp/tools/verus-dl/`. It bundles Z3 4.16.0.
- It needs rustc 1.100.1. I installed that into an isolated `RUSTUP_HOME=.temp/tools/rustup` (profile minimal), so the shared toolchains are untouched.
- Side effect: `rustup` self-updated the shared `~/.cargo/bin/rustup` from 1.29.1 to 1.29.3. This is harmless, but noted. Next time set `RUSTUP_UPDATE_ROOT`, or pass `--no-self-update`.
- The install took about 5 minutes in total. The smoke test passed.
- Also downloaded the matching Verus source to `.temp/tools/verus-src/`. I only use it to read the vstd specs and docs.

## 2026-12-14 01:33 UTC: probing what Verus accepts from the real code
- Accepted unchanged: `for i in (0..n).rev()`, `digits.max(0)`, slice `IndexMut`, `wrapping_*`, `as` casts, `isize` while loops, `break`/`return` inside loops.
- Obstacles:
  - `const DD_APA_MASK = DD_APA_BASE - 1` fails the overflow check, because Verus does not evaluate `1 << DD_APA_BITS` in another const. I worked around it by moving BASE into its own module with a bit-vector `broadcast` lemma and adding a module-level `broadcast use`. Putting them in the same module makes Verus report a definition cycle.
  - New mut-ref syntax: postconditions must say `final(x)` or `old(x)`.
  - Rev-iterator invariants go through `it.seq()` and `it.index()`, with `for i in it: ...`.
  - `bit_vector` proofs cannot mention `a[0]`; copy the value into a local first.
  - f64 is uninterpreted in Verus. So `c_double_to_uint` is `external_body` (trusted), and `apa_int_division` gets panic-freedom only.

## 2026-12-14 01:37 UTC: ApaAdd proved; first commit
- `bignum.rs` holds the spec: `val` is the big-endian value, `bpow(k) = 2^(32k)`, plus lemmas for prepend, append, split, bound, skip-zeros and first-diff.

## 2026-12-14 01:40 UTC: all APA targets done
- Proved: subtract (exact borrow semantics), short_division (`val(dividend) = val(q)*d + r`, `r < d`), shift_right (`2*val(b) + lsb(a) = val(a) + (in&1)*B^n`), set_to_literal, and compare (sign of the `val` difference, mixed lengths).
- `apa_int_division`: memory safety only.
- 66 obligations in about 4 s.
- `check_sync.py`: 15 items in sync. Its `--selftest` detects all 905 single-token mutations.

## 2026-12-14 01:45 UTC: handles and hashes proved
- Handles (`handles.rs`, 17 port items): each method has an exact bit-level postcondition. The laws are proved as exec `law_*` functions that call the real methods:
  - `Not` is an involution with no fixed point and keeps the index;
  - `Regular` and `Complement` are idempotent;
  - `x ∈ {Reg(x), !Reg(x)}`;
  - `NotCond(Reg f, IsC f) = f`;
  - the index/complement round trip holds for every index below 2^28;
  - `from_ptr ∘ ptr = id` on valid handles;
  - handle order equals pointer order;
  - the 2^28 cap is tight (index 2^28 aliases index 0).
- Obstacle: Verus visibility. Public specs cannot read the `pub(crate)` field, so I added a closed spec view `bits()`. The exec bodies are untouched, and `debug_assert!` is accepted.
- Hashes (`hashes.rs`): ddHash, ddCHash and ddCHash2 are below 2^(32-s) for every s in 0..=31 (`>> s` with s ≥ 32 would panic, so that range is a real precondition).
  - Rehash split law: `ddHash(s-1) >> 1 == ddHash(s)`.
  - `cuddComputeFloorLog2`: `value >> r == 1`.
  - Combined law: for slots = 2^k (1 ≤ k ≤ 31), the shift `32 - floorlog2(slots)` is in 1..=31 and all three hashes are below slots. Everything is proved by `bit_vector`.
- `check_sync.py`: 39 items in sync. The self-test detects all 1471 single-token mutations.

## 2026-12-14 01:49 UTC: Cudd_Random / Cudd_Srandom proved
- Reduced `DdManager` with the 4 generator fields. The textually identical bodies type-check against it, so they touch nothing else. grep shows the fields are written only in cuddInitTable and util.rs.
- Proved:
  - random(): no i32 overflow for any cudd_rand2; shuffle index < 64; output in [0, 2147483561]; invariant preserved; exact Lehmer steps (`40014*z mod M1`, and `40692*z mod M2` for z >= 0).
  - srandom(): every i32 seed (including INT_MIN) establishes the invariant.
- Dead end turned finding: the first srandom postcondition ("select >= 1") FAILED. Seed +-2147483563 = MODULUS1 drives the generator to 0, and random() then reseeds with 1. Confirmed in libcudd.a (`.temp/scratch-deduct/c/seedquirk.c`): seeds 1, 2147483563 and -2147483563 give identical streams.
- Needed:
  - an `assume_specification` for `i32::wrapping_neg` (missing from vstd);
  - `lcg1(75) != 0` by compute, for the lazy srandom(1);
  - ghost pinning of the Schrage steps, after an rlimit blow-up.
- Error caught by Verus: my hand value of STAB_DIV (33554418) was wrong; it is 33554431.

## 2026-12-14 01:53 UTC: in-place APA variants and ApaPowerOfTwo proved; Kani for int division
- apa_add_in_place, short_division_in_place and shift_right_in_place are proved (aliasing handled through `old()`).
- apa_power_of_two: `val = 2^power` or 0, via `bpow(k) = pow2(32k)` and vstd shl lemmas. It needs `power >= 0`; a negative power is an out-of-bounds write in C and a panic in Rust.
- ApaIntDivision: paper proof of exactness for divisor <= 2^21. The Kani step harness avoids divider circuits by checking `q*D + r == partial`. The known counterexample harness: SUCCESSFUL in 0.2 s.
- check_sync: 61 items, selftest 2435/2435 mutations detected.

## 2026-12-14 02:03 UTC: unique-table insertion point (cuddUniqueInter loops) proved
- `find_insertion_point` (table.rs) is copied onto a reduced `DdManager { nodes, subtables.nodelist }`. The collision list is a ghost `Seq` taken from `exists` in the precondition (`the_chain = choose ...`), so the exec signature is unchanged.
- Proved:
  - termination: the NULL-T sentinel stops loop 1, and t != NULL stops loop 2;
  - previous/looking are adjacent in the chain (previous is None at the head);
  - every skipped node is lexicographically greater than (t,e);
  - in a sorted chain, looking <= (t,e), so inserting between previous and looking keeps the chain sorted;
  - in a sorted chain where (t,e) is present, looking is that node (canonicity of the lookup);
  - lemma: the chain is unique, since `next` is a function.
- Obstacles:
  - Verus gives `#[derive(PartialOrd)]` no semantics. The copy states DdNode's Eq/Ord as verified manual impls with `PartialEqSpecImpl`/`PartialOrdSpecImpl` (equal to the derive for a one-field u32 struct; trusted only in that sense).
  - `bits()` needed `open(crate)` visibility.
  - One rlimit blow-up, fixed by naming the predicates (`at_k`, `present`).
- Spec correction found by the prover: "looking <= (t,e)" is false for unsorted chains. Loop 2 can stop on a node with a larger T. So that clause now holds only under sortedness.
- check_sync: 63 items, 2593/2593 mutations detected.

- Correction: the heading above should read 01:58 UTC (`date -u`), not 02:03.

## 2026-12-14 02:51 UTC: Kani results, wrap-up
- `int_division_step_exact_divisor_le_2_21`: **TIMEOUT** at 30 min. CBMC 6.11 is stuck in propositional reduction of the f64 divider (about 90 MB RSS; memory is not the problem). This is the same wall as VERIF-1's division equivalences.
- `int_division_one_digit_matches_step`: no verdict. The background-job limit stopped it after about 26 min.
- `int_division_known_counterexample`: SUCCESSFUL in 0.2 s.
- Fallback evidence, plain tests in `verif-deduct/kani` (`cargo test --release`, 0.1 s):
  - 5,986,741 steps exact for D <= 2^21, covering all D near the bound and D < 4096, every rem in {0, 1, D/2, D-2, D-1}, extreme digits, and 5M random steps;
  - the first failure on adversarial inputs is exactly D = 2^21+1;
  - reproducer `0x00200000_ffffffff / 0x200001` gives q=0, r=0 (exact: q=0xffffffff, r=0x200000).
  So the bound is tight: exact iff divisor <= 2^21, on paper and in tests, not by machine proof.
- Process lessons:
  - Two of my wait loops ran to the harness's 30-min background cap: one `pgrep -f` matched its own command line, and one waited for a log line that a killed run never writes. Neither was killed by me. Next time, wait on a file sentinel written by the job itself.
  - The full Verus run took 5 s alone and 50 s under CBMC plus other agents' load.
- Final:
  - 183 VCs, 0 errors.
  - check_sync: 63 items, 2593/2593 mutations.
  - PROGRESS row and log added.
  - Library unchanged (`git diff 883d10c -- cudd-rs/cudd` is empty).
  - REPORT.md is returned to the manager as text, because subagent report files are blocked.

## 2026-12-14 03:07 UTC: round 2 progress
- Round 2 is on top of 128613b (the manager's REPORT commit).
- 48ac716: `util_qsort`/`qst` verbatim copy (src/qsort.rs).
  - Proved: no panic, loop termination, permutation (multiset), and sorted output for deterministic asymmetric comparators.
  - Recursion termination is asserted, not checked by Verus. A Verus limitation: a `mut` param reassigned in a loop breaks the decreases check; repro in scratch probe8.rs.
  - Tie order equal to C: not proved yet.
- b6b0eaf: cache keys (src/cache_keys.rs).
  - Copies of the 21 tags, the CacheOp enum and `h`; the 3-op key `let` lines are snippet-checked.
  - Proved: 3-op key injective; 3-op keys disjoint from 2-op/1-op keys in `f`; 2-op key injective; tags well-shaped and distinct; slot < 2^(32-shift); resize keeps slots = 2^(32-shift).
  - 237 VCs in total, 0 errors. check_sync: 90 items, 3829 mutations.
- The two leftover round-1 wait loops ended once a marker line was appended to kani_onedigit.log. Nothing was killed.

## 2026-12-14 03:22 UTC: round 2, targets 3 and 4 plus qsort tie order
- ef85265, Cudd_Prime (src/prime.rs, verbatim copy).
  - Proved for p <= P_MAX = 4294836197 (the largest prime < 65535^2): no wrap, and the result is the first candidate C accepts that is >= p.
  - In prime terms: for p >= 2 it is the smallest odd prime >= p; for p <= 1 it is 1.
  - P_MAX's primality is shown by_compute in 64 chunks.
  - Above P_MAX, an exhaustive test of the library over [65535^2, 2^32) shows: correct up to 4294967279. The largest u32 prime 4294967291 is rejected (i reaches p), so every p > 4294967279 returns 1.
- ef85265 and 2865e4f, st table (kani/src/st_map.rs), checked against the library code itself (path dependency, no copy).
  - Exhaustive: all 4-step sequences (5.12M).
  - Random: 400-step sequences over 64 keys, with resizes up to 127 bins.
  - Kani harnesses written; the resize harness is running.
  - Verus can't take a verbatim copy: Cell, Rc<dyn Fn>, f64 grow factor.
- fbae29c, util_qsort tie order: the C ucbqsort.c driver matches the library on 49524 inputs (all arrays of length <= 9 over 3 keys, plus 20000 random ones).
  - 26841 of the 29524 exhaustive inputs differ from a stable sort, so the test discriminates.
- Verus: 261 VCs, 0 errors. check_sync: 91 items, 3931 mutations detected.

## 2026-12-14 03:48 UTC: round 2 done
- Kani st harnesses:
  - `st_resize_then_delete` timed out at 30 min, still in symex;
  - `st_refines_map_small` (2 keys, 3 steps) ran out of memory in CBMC's SAT encoding at about 4 min under the 6 GB cap.
- The exhaustive replay test was raised to 5 steps instead (204.8M sequences, 76 s release). Commit 4964305.
- check_arity.py (472bade): each of the 78 CacheOps is used with one arity. 24 of them pass through variables and were reviewed by hand.
- PROGRESS row and log added (a3a6066).
- cargo clean: worktree 0 files; kani 0 files; scratch kani-target 92.5 MiB.
- Library unchanged since 883d10c.

## 2026-12-14 04:30 UTC: round 3 (BDD core logic)
- 41634bd: bddVarToCanonical and bddVarToCanonicalSimple. Semantics are preserved, and f and g come out regular.
- 9477031: terminal prefixes of ite/and/xor are semantically correct. check_sync gained the kinds `prefix` and closure-annotation erasure.
- b7075a8: then-edge regular at the cuddUniqueInter calls (ITE under A2; AND/XOR push).
- 93c26c3: `--num-threads 4`. The full crate made by(compute) panic with EAGAIN under ulimit -v.
- 1454eb6: REPORT Round 3 section.
- 287 VCs, 0 errors; check_sync 101 items, 5357 mutations; 4 manual semantic mutations caught.
