# panic journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (22:12, 23:00-01:25, 02:00, 02:20 events),
`.temp/briefs/PENDING_FIXES.md`, and the V-panic row/log lines in PROGRESS.md **on the unmerged
branch** `trans-v2-panic` (`git show trans-v2-panic:cudd-rs/PROGRESS.md`). No journal was kept.
Times UTC. Status at back-fill time: done, queued for the integrator, **not merged**.

## Role
V-panic: reachable panics in the public API (both layers), hostile-input fuzzers, comparison with C
error codes; fix class (a) panics, make the obj layer return graceful errors.

## Time span, branch
- Launched 22:12; done by 01:25 (268k tokens). 18 commits 23:07-00:57, tip ef6bbf3.

## Numbers (branch PROGRESS log)
- Inventory of non-test `cudd/src`: 74 unwrap, 50 expect, 17 panic!, 27 assert!, 97 debug_assert!,
  3,126 explicit indexings; by-name call graph: 363/507 C-style and 426/448 obj public functions reach
  a panic site.
- Fuzzers: fuzz_api (400x40 at 3 salts, and 3,000 seeds isolated: 0 aborts, 0 hangs), fuzz_obj (3,000
  seeds), fuzz_files (mutated dddmp/ADD/CNF/addRead/Harwell, 6 salts), fuzz_blif (3x10,000 mutants):
  0 non-UB panics after the fixes. 13 regression tests (`panic_regress.rs`; the row says 14, corrected).
- Classified: 7 class-(a) core-fixes, 1 port bug, about 45 obj argument checks.

## Findings
- **Port bug** (e0db32f): obj `deref_node` released a node before applying the queued refs.
- Core-fixes (PENDING_FIXES.md): negative n in SetVarMap/SwapVariables swaps nothing (like C);
  LongDouble huge exponents; Inequality/Disequality wrap c±1 (port-only overflow; DEFECTS later
  showed this is not a C defect); dddmp loader rejects malformed input; ddResizeTable fails with
  CUDD_MEMORY_OUT; Harwell OOM and INT_MIN sizes; DddmpReadInt error instead of assert abort.
- Several of these were re-fixed independently by AUDIT2/AUDITZ before PENDING_FIXES.md existed
  (MANAGER 02:20).

## Lessons
- An inventory plus call-graph reachability gives a denominator for "panic-free"; fuzzers with
  per-seed isolation separate C-UB inputs (expected panics) from real ones.

## Own entries (PANIC, on trans-v2-panic)

- 2026-12-14 ~03:10: integrator HOLD of ef6bbf3: fuzzers fail at fresh salts. Merged origin/trans-v2
  (77033b0; PROGRESS.md conflicts were append-only, kept both sides). Findings, by class:
  - HANG, fuzz_api salt 82007 seed#41 step 37: an ADD permutation with entry `size + 1_000_000`
    (C-defined: cuddUniqueInter creates the variables) made the next autodyn reordering allocate a
    62 GB interaction matrix. Not a port loop: resource blow-up. Under `ulimit -v` the port aborted;
    C (probe c/interact.c) calls MMoutOfMemory, whose default handler exits(1). core-fix b0e6cb5:
    cuddInitInteract fallible + MMoutOfMemory, and the earlier V-panic allocation fixes now call the
    handler first as C's MMalloc does. Fuzzer: bad entry `size + 1000`; all three fuzzers now run in
    a child under `ulimit -v 4GB` and `ulimit -t 600` (a runaway step fails instead of hanging) with
    Cudd_OutOfMemSilent installed.
  - PANIC zdd_funcs.rs:1091 (odd ZDD size in product/weak_div): C UB (permZ[sizeZ], as AUDITZ
    found). Fuzzer marks it ub; obj product/weak_div/weak_div_f return Err(InvalidArg) (82e7aeb).
  - PANIC group.rs:1098 in reduce_heap: caused by `Cudd_bddSetPairIndex(i, j)` with j out of range
    (C checks index, not pairIndex) followed by lazy sifting, which reads perm[pairIndex]
    (cuddGroup.c:1630): C UB, not a port bug. Fuzzer taints the manager after a bad pair.
  - PANIC linear.rs:61 (found at salt 82005): read_linear after a linear reduce_heap that skipped all
    groups of a tree: C's assert(size == linearSize) fires. Fuzzer marks it ub.
  - ABORT fuzz_files salt 82012: `p cnf 130 99999999999` -> 29 GB clause table in the CNF loader.
    Fallible now (b0e6cb5).
- 2026-12-14 ~03:40: more fresh-salt findings while re-running (all fixed on this branch):
  - fuzz_files salt 90002 took 220-504 s: `.nvars 99999999999` in a dddmp header made the
    permsupport numbering loop (n_vars x nsupp, as in C) run for minutes. core-fix fc1972e: sort the
    support by permid instead (O(nsupp log nsupp), same numbering).
  - fuzz_api salt 90005 (reorder.rs:596) and 82005 (linear.rs:61): reordering/read_linear after a
    time limit or after tree sifting that skipped linear init are C defects / C asserts: the fuzzer
    taints the manager after a finite time limit and marks read_linear with a tree ub (ecf14f5).
  - fuzz_api salt 91007 seed#293: unwrap of a legitimate NULL from bdd_and/bdd_or in the squeeze
    arm (and bdd_compute_cube in `cube()`): fuzzer bug, fixed (3d8b33a).
  - fuzz_api salt 91003 seed#24 step 12: SIGKILL by the 600 s CPU limit. gdb: reduce_heap(Annealing)
    -> cuddTreeSifting -> ddReorderChildren -> cuddAnnealing spinning in `do y = random % nvars
    while (x == y)` with nvars == 1. A leaf group of a tree that only partly exists is clamped to
    one variable by ddFindNodeHiLo; C has no guard (only upper == -1). cuddGa has the same retry
    (`while (cut1 == cut2)`). C-identical infinite loop, not a port bug: the fuzzer does not run
    annealing/genetic reduce_heap with a group tree and does not enable them for autodyn (3d8b33a).
    (My first guess, the kind-0 foreign handle, was wrong: removing it did not stop the loop.)
  - fuzz_api salt 82007 seed#378 step 10 (cudd_int.rs:558 in cudd_add_ite_recur): x[i] of
    Cudd_addXeqy was a pool ADD with leaves other than 0/1. cuddAddIteRecur takes cuddT of such a
    constant (cuddAddIte.c:484): C UB. Fuzzer marks non-0-1 conditions of addXeqy / addWalsh /
    addComputeCube ub (54e4b42).
  - difftest salt 91234: lockstep_g1a aborted in C (mtrGroup.c:648 assertion in
    Mtr_PrintGroupedOrder, SIGABRT): a C-side assert hit by the difftest generator, independent of
    this branch. Salt 91235 and 93100 pass. Reported to the integrator, not changed here.
- 2026-12-14 ~04:40: head 54e4b42. Fresh salts 93001-93010: fuzz_api / fuzz_obj / fuzz_files /
  fuzz_blif all ok (fuzz_api 18-36 s, obj 4-8 s, files 15-28 s, blif <1.1 s, under load ~45).
  92001-92010 (at 3d8b33a) all ok. Integrator salts 82005, 82007, 82010, 82011, 82012 and 91003,
  91007 re-run at the head: all four fuzzers ok (82009 ok at 3d8b33a). Difftest salt 93100: 24 ok.
- 2026-12-14 (objfix, branch `trans-v2-objfix` from obj-contract 9b4e25f): integrator hold on
  fuzz_api salt 89002, cudd_int.rs:558 [add_compose], 8 hits / 7 ub. The report only sampled the
  first (ub) hit; it now samples the first non-UB hit, which was seed#87 step 7. Cause: g of
  Cudd_addCompose was a pool ADD with leaves other than 0/1. C documents "g must be a 0-1 ADD";
  cuddAddComposeRecur calls cuddAddIteRecur(g, f1, f0), which takes cuddT of such a constant
  (cuddAddIte.c:484). Class (a), fuzzer tagging gap, not a port bug (same class as addXeqy in
  54e4b42). Fixed in a14e119. Fuzzers at salts 0, 89002, 94001, 94002: all four ok; workspace
  build 0 warnings, `cargo test --workspace` 123 suites ok.
