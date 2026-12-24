# Mistakes log

Bugs in the port and mistakes in the process, kept because they may be worth studying. This file starts on 2026-12-23.
Earlier ones are in [VERIFICATION.md §c](VERIFICATION.md#c-port-bugs-found-by-verification) (port bugs P-01 to P-31),
[MANAGER.md](MANAGER.md) ("Lessons") and [FAILURE_ANALYSIS.md](FAILURE_ANALYSIS.md) (the 2025 attempt).

For each one: what was wrong, why it wasn't noticed, how it was found, and what to do differently. Add new entries at
the end of their section.

## Translation (bugs in the port)

### T-1. The object layer referenced a result too late (P-32)
- **What:** an operation ran in one manager borrow, and its result got its reference in a second one, which first
  released queued handles. If a termination callback dropped the last handle to that same node during the operation, the
  node died before it was referenced. The next garbage collection panicked ("dead count != deleted").
- **Where it came from:** the Rust design, not C. The queue of delayed releases exists only in the port, so there
  was no C code to compare with. P-15 was the same kind of bug in the same queue.
- **Why it wasn't noticed:** the comparison with C covers the C-style layer only. The object-layer fuzzer never dropped
  a handle inside a callback.
- **Found by:** reading, when an agent wrote questions for a human reviewer. Reproduced afterwards; the first three
  attempts failed because callbacks run so rarely.
- **Lesson:** code without a C counterpart needs its own list of invariants and its own tests. After fixing a bug like
  P-15, look for others of the same kind.

### T-2. The object layer passed on arguments that C mishandles (P-33)
- **What:** `compose` and two related ADD operations accepted an ADD that isn't 0-1 and panicked with an index error (C
  follows a wild pointer). The subset approximations returned functions that aren't subsets after linear sifting, or
  panicked, because C does the same (CD-164).
- **Where it came from:** the C-style layer copies C's behaviour on purpose. The object layer promises more: a right
  result or an `Err`. For these functions nobody had asked what C does with every argument the types allow.
- **Why it wasn't noticed:** the object-layer fuzzer ran at a fixed set of salts, and these cases are rare.
- **Found by:** the same fuzzer at fresh salts. A probe of 33 C functions after linear sifting then showed that two
  decompositions have the same problem.
- **Lesson:** run fuzzers at fresh salts before every merge. When one function fails for a reason, test all the functions
  that could fail for the same reason, not only the one that was hit.

### T-3. A defect of C was copied on purpose and then forgotten (P-34)
- **What:** `BuildConjuncts` releases two nodes twice when a reordering stops its last step (CD-044). The port copied
  this, so that both sides stay in step in the comparison tests, and a test pinned it. But the copy was also used by the
  safe object layer. There, `gen_conj_decomp` with automatic reordering left a corrupted manager in about a third of the
  calls with a reordering inside.
- **Why it wasn't noticed:** the test was green, because it expected the corruption. The catalogue called the case a
  failure path, which sounds rare. An audit had even corrected that, but only in the catalogue entry.
- **Found by:** re-checking a report about another defect in the same function.
- **Lesson:** "same as C" is right for a comparison test and can be wrong for users. For each defect that is copied on purpose,
  write down what the object layer does about it.

## Verification and claims

### V-1. A C defect was filed as a bug of the port (CD-124 (c))
- **What:** CNF ids of 2^30 and more come out negative. Round 2 "refuted" this as a C defect because C uses a
  pointer-sized field, and several documents repeated it. In fact C casts that field to `int` in two other functions and
  writes the same wrong file.
- **Why it wasn't noticed:** the verdict came from reading the write and read functions only. The
  journal records no run of C for this item.
- **Found by:** writing a side-by-side test before changing the code. The planned "fix" would have made the port differ
  from C.
- **Lesson:** a refutation needs a run, just like a confirmation. Write the failing test first.

### V-2. The benchmark summary claimed too much
- **What:** the README said that memory was "40–45% lower on every workload". The table it cited had a workload at 20%.
  Measured on a quiet machine it is 11–45%, 38% on average. The time ratio was 0.92 under load and is 0.95 now.
- **Why it wasn't noticed:** the sentence was written from the large workloads and then copied into several documents.
- **Lesson:** compute summary sentences (minimum, maximum, mean) with the same script that prints the table.

### V-3. The valgrind gate could pass without running valgrind
- **What:** `run_valgrind.sh` treated every exit status except 99 as success. When valgrind couldn't start, all 8
  programs were reported as "ok".
- **Why it wasn't noticed:** valgrind had always worked on the first machine. The earlier 8/8 results are probably real
  (valgrind did find a bug there, P-26), but the script couldn't have shown the difference.
- **Found by:** setting valgrind up on a new machine.
- **Lesson:** test every gate once with a case that must fail.

### V-4. Documents that describe an older state
- **What:** DESIGN.md said that reference counts saturate (they wrap, as in 64-bit C), CORE_API.md called finished
  functions stubs, and two tests stayed ignored "until the fix is merged" long after the merge.
- **Found by:** checking each statement against the code for the review guide.
- **Lesson:** when a fix is merged, search for the ignore messages and comments that wait for it.

### V-5. A lesson was written down twice and not carried out
- **What:** round 1 of the mutation study ended with the advice to run every entry point with a reordering forced
  inside it, and round 2 repeated it. The tests covered only the functions whose mutants had been sampled. A sweep over
  all 112 retry loops then found 25 loops that the tests missed.
- **What it hid:** two defects of C that the port had copied (CD-165, CD-166). The existing tests start a reordering at the
  first new node only. CD-165 needs it at one particular later node: 8 of 931 calls are wrong.
- **Found by:** `oracle_retry.rs`, which starts the reordering at every new node in turn.
- **Lesson:** turn a lesson into a task with an owner, or into a test that covers the whole class at once. For events that
  can happen at any point, try every point.

## Process

### W-1. A renamed package broke the mutation harness
- **What:** the library package was renamed from `cudd` to `cudd-rs`, but `mutrun2.py` kept the old name in one place. All
  165 mutants that could be placed ended as "does not compile".
- **Why it wasn't noticed:** the harness wasn't run after the rename. In the rerun its baseline step passed, because
  that step uses another code path, and the run was started without trying one mutant first.
- **Cost:** little. The mutants failed within seconds, after a baseline of several minutes.
- **Lesson:** try a long job on one or two items first. A result where every item is the same is a warning.

### W-2. Benchmark scripts were kept in scratch and lost
- **What:** the scripts that patch nanotrav for the drop-in benchmark were deleted with the scratch directory, so they
  had to be written again. They are now in `bench/dropin/`.
- **Lesson:** a script that produces a published number belongs in the repository.

### W-3. A build that was cut off was reported as clean
- **What:** after merging the object API, `cargo build | grep -c warning` ran under `timeout`. The time limit stopped the
  build, and the merge was called "no warnings" and pushed. The full build and tests were run minutes later and passed.
- **Why it wasn't noticed at once:** the pipe hides the exit status of the build, and no output looks like no warnings.
- **Lesson:** print the exit status of the command itself, and push only after the gate has finished. V-3 is the same
  mistake: a check that can't tell "fine" from "didn't run".

### W-4. A test that waits for C had no time limit
- **What:** a test runs a C function with known defects in a child process and expects it to fail. At one random seed the
  C code loops forever (CD-085) instead of running out of memory, and the whole test run stood still for 15 minutes.
- **Why it wasn't noticed:** the fixed seeds in use end within a second.
- **Lesson:** give every child process a time limit, above all one that runs code known to be broken.

### W-5. Suggested fixes in the defect catalogue that nobody had tried
- **What:** the catalogue has a "suggested fix" for each C defect. When the reports for CD-152 to CD-160 were written
  and the fixes were run, four of the nine were wrong or incomplete. For CD-160 the suggested change would have replaced a
  cut file name by a buffer overflow. For CD-156 it freed a pointer that is always NULL there. CD-152 and CD-155 needed changes in
  more places.
- **Why it wasn't noticed:** every entry had a tested reproducer, and next to it the untested fix looked just as reliable.
- **Lesson:** say next to each fix whether it was run. An untested fix is a guess, even if it is one line long.

### W-6. A random test had a mode that never reached its case
- **What:** the first version of the core specification test (`core_spec.rs`) was supposed to cover failing operations
  and operations without reordering. The random choices for these two modes were tied together, so no operation ever
  failed, and two of the promises were never tested. The test passed.
- **Found by:** counting how often each case occurred, and then breaking the core on purpose: three of 34 broken versions
  survived at first.
- **Lesson:** a random test should count its interesting events and fail if there are too few. V-3 is the same kind of
  mistake.

### W-7. Build scripts that worked only on the machine where they were written
- **What:** `build_cudd4.sh` needed an output directory that already existed, and `build_dddmp.sh` did not install the
  cudd headers that the next script needs. Both had been used, and called working, in a directory with leftovers from
  earlier steps.
- **Lesson:** run a script once in an empty directory before it goes into the repository.

### W-8. Nearly reported a known defect as new, and changed an API without searching its users
- **What:** while testing linear sifting, ZDDs turned out to change their sets. It looked like a new finding, but it is
  CD-077, in the catalogue since the start. In the same work two test files outside the package broke, because they
  called the object layer's `eval` after linear sifting; only the full test run showed it.
- **Lesson:** search `C_DEFECTS.md` before calling something new, and search the whole workspace for uses of a method
  before changing when it fails.

### W-9. "Not reproduced" and "names never collide" (CD-150)
- **What:** reading the source showed that `Cudd_DumpDDcal` can give two nodes the same name. A test with 121 cases found
  none, so the defect was filed as "not reproduced", and the entry said that the port can't have it at all. Ten days
  later a comparison test with a new random seed found it in the port. A better C program then shows it in one file of
  six.
- **Why it wasn't noticed:** the first program built the function last, so that its new nodes always lay next to the old
  ones. Nobody asked what the defect needs in order to show. For the port there was no run at all.
- **Lesson:** when the source says "this can happen", construct the case instead of only trying at random. And run the
  comparison tests with new seeds: this one had passed with all the seeds used before.

### W-10. "Protected" was assumed, not tested (CD-103 in the object layer)
- **What:** the rule for this project is that the object layer protects its users from C's defects. For CD-103 (a store
  that fails on a full disk leaves its nodes outside the unique table) the catalogue only said "kept faithful". The object layer
  called the C-style store and had the same defect. After the failure, the same function could exist twice, and `==` was
  wrong. It was there from the beginning until 2026-12-24.
- **Why it wasn't noticed:** a test did make a store fail, but it only looked at the error code, not at the manager.
- **How it was found:** by checking the core specification (rule S3) after every call in all tests, on the branch
  `core-verification`.
- **Lesson:** a test for a failure must also check the state after the failure. And the entry of a defect must say what happens in each
  of the two layers.

### W-11. A check whose return value says nothing (CD-171)
- **What:** a test creates variables and lets it fail at every allocation, then calls `Cudd_DebugCheck` and `Cudd_CheckKeys` and
  compares C with the port. It passed, although both managers were broken: the next garbage collection aborts.
- **Why it wasn't noticed:** `Cudd_CheckKeys` finds wrong *totals*, prints a message, and still returns 0. The test
  looked at the return value only. And comparing with C can't show a defect that both have.
- **Lesson:** checks against C need a second, independent check. Here it was the specification (rule S6).

### W-12. Refusing the answer is not enough (CD-086 in the object layer)
- **What:** since the morning of 2026-12-24 the object layer refuses operations that name variables after linear sifting. If an
  automatic linear sifting started *inside* such an operation, it returned the error afterwards. But C's algorithm had already
  lost nodes in the manager, and a later garbage collection would have panicked.
- **Why it wasn't noticed:** the new test checked the answers, not the manager (the same as W-10).
- **How it was found:** a new random seed made the comparison with C fail in both. The cause was thought to be a wrong cube;
  a trace showed that it was not, but a `cuddDeref` that relies on plain variables.
- **Lesson:** after an error, check that the object is still usable. Better, don't start what may have to be refused: such
  operations now run with the automatic linear sifting switched off.
