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
