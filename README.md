# cudd-rs: CUDD 3.0 in safe Rust, checked step by step against the C library

An earlier attempt from 2025 was abandoned; see the [2025 attempt](../../tree/attempt-2025) (branch `attempt-2025`).

**cudd-rs** is a function-by-function port of [CUDD 3.0](https://github.com/cuddorg/cudd), the Colorado University Decision Diagram package
(BDDs, ADDs, ZDDs, dynamic variable reordering, the C++ wrapper, dddmp storage and nanotrav), to **safe Rust**. It runs
the same algorithms as C, so it builds the same graphs: the same node counts, the same variable orders after reordering
and the same printed output. A separate C-ABI library lets existing `cudd.h` programs link against it.

> [!IMPORTANT]
> **Status: experimental, 0.x, not on crates.io.** The port and its verification were written by AI agents (Claude) in
> December 2026. No human has reviewed the code yet. Read [Status, honestly](#status-honestly) before you depend on it.

> [!NOTE]
> **"Verification" in this project means more than formal proof.** The agents use "verify", "verified" and
> "verification" for all the checking they did: testing (lockstep differential tests against the C library, golden
> outputs, fuzzing, stress, fault injection, mutation and metamorphic testing), line-by-line code audits, and some formal
> proofs (Kani, Verus) of small pure kernels. Which method ran on which part of the library is shown in the
> [methods × components table](cudd-rs/VERIFICATION.md#which-methods-ran-on-which-components).

## Why a C CUDD user might care

- **Memory safety.** The library crate has `#![forbid(unsafe_code)]` and no dependencies, so it has no undefined
  behaviour: an out-of-range index panics instead of corrupting the heap. (Reference counting in the C-style layer is
  still your job, as in C; the object layer does it for you.) The verification work also catalogued
  [167 defects in CUDD 3.0.0 itself](#c-defects-found-along-the-way), heap overflows and use-after-free among them.
- **Same algorithms, same numbers.** The computed-table usage, the terminal cases, the `reordered` retry loops, the
  `Cudd_Random` sequence and the `util_qsort` tie order are all kept. Lockstep differential tests run random operation
  sequences in C and in Rust side by side, and compare results, `Cudd_DagSize`, variable orders and the hard manager
  counters (keys, dead nodes, GCs, peak nodes) after each step. Wherever C's behaviour is defined, the port is meant to
  give C's results; the few exceptions (UB in C, answers that depend on C's cache addresses) are documented.
- **Your C names still work.** Functions carry their C name, as in `#[doc(alias = "Cudd_bddAnd")]`, so you can type it into
  the rustdoc search box. The rule is mechanical: drop `Cudd_` and use snake_case (`Cudd_bddAnd` is `bdd_and`).
- **Two API layers.**
  - `cudd::DdManager` / `DdNode` is the C API, with explicit `ref_` / `recursive_deref` as in C. `None` means C's `NULL`.
  - `cudd::obj` (`Cudd`, `Bdd`, `Add`, `Zdd`) is ported from the C++ wrapper `cuddObj`. It counts references for you,
    has operators (`&`, `|`, `^`, `!`, `<=`) and returns `Result` on failure.
- **A drop-in `libcudd` for C programs.** The `cudd-capi` crate exports all 468 functions of `cudd.h`. CUDD's own
  `testextra`, `testmulti` and `testobj` (C++), plus 7 project-written C programs, give the same output linked against it
  as against C. [Exact limits below](#what-drop-in-means).
- **Speed and memory.** On the project's 52 benchmark workloads the geometric mean of Rust/C wall time is **0.95** (from 0.74 to
  1.11; 7 workloads are more than 5% slower than C), and peak memory is **11–45% lower**, 38% on average. Treat single
  workloads as about ±5–10% ([bench/RESULTS.md](cudd-rs/bench/RESULTS.md)). The object layer costs nothing measurable
  (obj/C-style 0.99).
- **dddmp and nanotrav come along.** dddmp files written by the port are byte-identical to C's (testdddmp: 7/7 scripts, 22
  files). nanotrav matches C's golden output on all 13 configurations.

## Quick start (Rust)

The package is `cudd-rs` and the library name is `cudd`. It is not on crates.io yet, so use a git dependency:

```toml
[dependencies]
cudd-rs = { git = "https://github.com/Zero0one1/cudd-rust", branch = "main" }
```

```rust
use cudd::obj::{Cudd, CuddError};
use cudd::CUDD_REORDER_SIFT;

fn main() -> Result<(), CuddError> {
    let mgr = Cudd::new(); // Cudd_Init with default sizes
    let x = (0..3).map(|i| mgr.bdd_var(i)).collect::<Result<Vec<_>, _>>()?; // Cudd_bddIthVar
    let maj = &x[0] & &x[1] | &x[0] & &x[2] | &x[1] & &x[2]; // Cudd_bddAnd, Cudd_bddOr
    assert_eq!(maj.count_minterm(3)?, 4.0); // Cudd_CountMinterm
    let ex = maj.exist_abstract(&x[0])?; // Cudd_bddExistAbstract
    assert!(ex == &x[1] | &x[2]); // canonical: same function, same node
    mgr.reduce_heap(CUDD_REORDER_SIFT, 0)?; // Cudd_ReduceHeap
    println!("majority: {} nodes", maj.node_count()); // Cudd_DagSize
    Ok(()) // no Cudd_RecursiveDeref or Cudd_Quit: dropping does both
}
```

This is [`cudd-rs/cudd/examples/quick_start.rs`](cudd-rs/cudd/examples/quick_start.rs): `cd cudd-rs && cargo run --example
quick_start`. Twelve more examples (n-queens, circuit equivalence, reachability, ADD matrices, ZDD exact cover, dddmp
round trips, the C-style API, ...) are listed in [cudd-rs/README.md](cudd-rs/README.md#examples). Rust 1.85 or newer.

### From C names to Rust

| C | C-style layer (`cudd::DdManager`) | Object layer (`cudd::obj`) |
|---|---|---|
| `Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0)` | `DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0)` | `Cudd::new()` |
| `Cudd_bddIthVar(dd, i)` | `dd.bdd_ith_var(i)` | `mgr.bdd_var(i)?` |
| `Cudd_bddAnd(dd, f, g)` | `dd.bdd_and(f, g)` | `&f & &g` |
| `Cudd_Ref(f)` / `Cudd_RecursiveDeref(dd, f)` | `dd.ref_(f)` / `dd.recursive_deref(f)` | `f.clone()` / drop |
| `NULL` plus `Cudd_ReadErrorCode(dd)` | `None` plus `dd.read_error_code()` | `Err(CuddError::TooManyNodes)`, ... |
| `Cudd_ReduceHeap(dd, CUDD_REORDER_SIFT, 0)` | `dd.reduce_heap(CUDD_REORDER_SIFT, 0)` | `mgr.reduce_heap(CUDD_REORDER_SIFT, 0)?` |
| `Cudd_DagSize(f)` | `dd.dag_size(f)` | `f.node_count()` |
| `Dddmp_cuddBddStore(...)` | `cudd::dddmp::cudd_bdd_store(...)` | `f.store(path, &StoreOptions::default())?` |
| `BDD::ExistAbstract` (C++) | `dd.bdd_exist_abstract(f, cube)` | `f.exist_abstract(&cube)?` |
| `Cudd_Quit(dd)` | `dd.quit()` or drop | drop the last handle |

### Using the C-ABI library from C

```sh
cd cudd-rs && cargo build --release -p cudd-capi     # target/release/libcudd_capi.a and .so
cc prog.c -I../src_c/cudd target/release/libcudd_capi.a -lm -lpthread -ldl -o prog
```

Compile against CUDD's own `cudd.h` (here from `src_c/cudd/`) and link `libcudd_capi` instead of `libcudd`.

<a id="what-drop-in-means"></a>**What drop-in means, and doesn't:**
- It covers `cudd.h` only (468/468 functions). dddmp, mtr, st and util are not exported to C.
- `DdNode *` values are encoded handles, not real pointers. Programs that include `cuddInt.h` and read node fields
  (`cuddT`, `node->ref`, ...) cannot link unchanged. This is why nanotrav, testcudd and testdddmp were ported to Rust
  instead (see `cudd-rs/nanotrav/` and `cudd-rs/ctests/`). The `Cudd_T` / `Cudd_E` / `Cudd_V` functions work.
- User-defined `DD_AOP` / `DD_MAOP` apply operators, a user-defined `Cudd_PrioritySelect` function and more than 8
  hooks per manager abort with a message. `Cudd_LdblCountMinterm` is x86-64 only.
- This crate is the one place with `unsafe` (FFI). It is tested, not proven: output diffs plus valgrind on 8 programs
  (8/8 clean). Valgrind once found a heap overflow here that identical outputs had hidden; it is fixed.
- Speed: C programs relinked against it run at about C speed (the largest, nanotrav on `rcn25`, at 0.86–0.99× C's
  time with 61% of its peak memory; [bench/RESULTS.md](cudd-rs/bench/RESULTS.md)).

## Status, honestly

**What is ported.** Every CUDD 3.0 package. By the API inventory (`cudd-rs/api/coverage.py`, which counts every C
function including `static` helpers), 1,606 of 1,672 rows carry a Rust item with their C name: 100% of the core,
reordering, ADD, ZDD and dddmp files, 96–98% of the BDD operations and approximation files (the rest are C memory or
`st` callback helpers that owned Rust values replace), 130/139 of the support libraries, and 449/496 of the C++ wrapper
(490 counting constructors and overloads rustdoc cannot alias). Per-package table and deviations:
[cudd-rs/README.md](cudd-rs/README.md#status), [cudd-rs/PROGRESS.md](cudd-rs/PROGRESS.md).

**How big it is.** Code lines (no blank or comment lines), counted with [cloc](https://github.com/AlDanial/cloc) 1.98 on
2026-12-14 by [`cudd-rs/api/loc.py`](cudd-rs/api/loc.py):

| Part | C (CUDD 3.0.0) | Rust (cudd-rs) |
|---|---:|---:|
| Core: manager, unique table, caches, GC, ITE, API | 11,611 | 8,610 |
| BDD operations | 7,485 | 6,735 |
| ADD | 2,993 | 2,948 |
| ZDD (with ZDD reordering) | 7,049 | 5,479 |
| BDD reordering | 7,436 | 5,332 |
| Approximation, subsetting, decomposition, export | 6,498 | 4,921 |
| st, mtr, epd, util, apa | 3,601 | 3,152 |
| C++ wrapper `cuddObj` / object layer `cudd::obj` | 5,256 | 4,142 |
| dddmp | 6,124 | 4,807 |
| **Library** | **58,053** | **46,126** |
| nanotrav | 8,683 | 7,514 |
| C test programs (testcudd, testextra, testobj, testmulti, testdddmp, testmtr, testst) and their ports | 3,714 | 4,197 |
| C-ABI layer `cudd-capi` (the only `unsafe` library code; 2,037 lines generated) | — | 3,382 |
| Examples and benchmarks | — | 2,788 |
| Tests and verification: lockstep harnesses, spec, oracles, fuzzers, Kani and Verus copies, ... | — | 69,674 |
| **All** | **70,450** | **133,681** |

C means the `.c/.h/.cc/.hh` files of `src_c/` (no build system, documentation or test data). The Rust library row
includes its inline unit tests (about 600 lines). Besides the Rust, the tests and verification use about 6,000 lines of C
and C++ (mostly the C defect reproducers), 5,400 of Python and 500 of shell. The Markdown documentation, including the
journals and the upstream report drafts, has about 47,000 physical lines. The figure of about 71k lines of C mentioned
earlier in the project corresponds to the count for all of `src_c/` (70,450 code lines, tests and nanotrav included);
with comments and blank lines it is 114,583.

**How it is verified.** All details and their sources are in [cudd-rs/VERIFICATION.md](cudd-rs/VERIFICATION.md).
- *Lockstep difftests vs libcudd*: every package, at the author's seeds and again at fresh seeds by an independent
  integrator agent before merging (e.g. G1a about 730k steps per integrator salt, G2 103,800 reorderings over all 21
  methods), all identical to C; plus 2,940 runs of the 31 C-comparison test binaries at 75 fresh salts.
- *Executable spec* written from CUDD's documentation and run on both C and Rust: 432 function names, 127,997 cases. C
  and Rust fail the same documented items, except 3 C bugs the port fixes.
- *Golden outputs*: testcudd 319/319 lines (and identical to C for every reordering method), testextra 31/31, testobj
  602/602, testdddmp 7/7, nanotrav 13/13; an application-level difftest of 13,753 random nanotrav and testcudd runs.
- *Fuzzing and stress*: 4 seeded fuzzers (C-style API, obj layer, mutated input files, BLIF), 6 stress regimes (memory
  pressure, reordering inside operations, timeouts, up to 5.4M peak nodes, hooks, threads), fault injection at every
  allocation point of 63 operations (2,385 + 186 cases, C == Rust).
- *Mutation testing*: round 1 killed 237 of 255 placeable mutants (the 18 survivors are equivalent); round 2 ran 243 of 250
  new mutants (7 can no longer be placed): 229 are killed, and the other 14 make no testable difference.
- *Metamorphic laws*: 146 algebraic laws, about 467k checks under forced GC and reordering; no port bug.
- *Code audits*: line-by-line C-vs-Rust reading; two independent passes over the core and the BDD operations, one over
  everything else.
- *Formal*: Kani proves 12 Rust-only harnesses for all inputs and 10 C ≡ Rust harnesses within bounds. Verus proves 287
  verification conditions on token-identical copies of pure kernels (unique-table insertion, cache keys, `util_qsort`,
  ITE/And/Xor terminal cases).
- *Result*: these methods found 34 port bugs, and all are fixed
  ([list](cudd-rs/VERIFICATION.md#c-port-bugs-found-by-verification)).

**Limits and open work.**
- **Written and verified by AI agents, no human code review yet.** ([REVIEW_GUIDE.md](cudd-rs/REVIEW_GUIDE.md) tells a
  reviewer where to start.) One Claude manager session ran about 55 subagents
  (porters, an independent integrator, verifiers and auditors) for about 14 hours, 2026-12-13 16:20 to 2026-12-14 06:33
  UTC, with a later session for documentation and the defect reports ([EXPERIMENT.md](cudd-rs/EXPERIMENT.md),
  [MANAGER.md](cudd-rs/MANAGER.md)). All agents are of one model family. Independence comes from different methods, fresh
  seeds and C as the oracle, not from different reviewers.
- **This is extensive testing, not a proof.** Canonicity, ITE correctness and GC safety are tested at manager level, not
  proven. The uniqueness half of BDD canonicity is not proved.
- **Equal to C is not correct.** Where C is well defined but wrong, the C-style layer keeps C's behaviour and documents
  it; only the spec and the audits look for bugs that C and the port share.
- **Mutation testing does not yet cover dddmp or approximation code.**
- **Known divergences come from C itself.** C's computed table hashes real addresses, so anything keyed on cache hits
  (cache statistics, termination and time-limit polls, the reorder count of ADD compose under automatic reordering) varies
  between C runs under ASLR. These are compared by live state, not counter by counter
  ([VERIFICATION.md §b.1](cudd-rs/VERIFICATION.md#1-lockstep-differential-testing-against-libcudda)).
- **Linear sifting** changes what variable indices mean, in C too. See the
  [caveat](cudd-rs/README.md#caveat-linear-sifting-changes-what-the-variables-mean).
- **Not on crates.io; the API may still change (0.x).** The obj-layer changes planned in
  [USABILITY.md](cudd-rs/USABILITY.md) are done: `usize`/`bool` types, counting and ADD construction helpers, and an error
  code that belongs to the last operation. Open there: `Bdd::minterms(&vars)`, clearer constructor arguments.
- **Smaller items**: a `Cudd` and its DDs are not `Send` (one
  manager per thread, as in C); at most 2^28 nodes per manager.

The follow-up list is in [cudd-rs/HANDOFF.md §3](cudd-rs/HANDOFF.md#3-next-steps).

## Which version of CUDD is this?

cudd-rs is a translation of **CUDD 3.0.0**, the last official release (2015). It is what people use today.

The CUDD maintainers are preparing a version **4.0.0**. It exists as a branch and as release candidates (October 2025), but
it had not been released on 2026-12-24. It is mostly the same code in new packaging: a new directory layout, CMake
instead of `configure`, a new test suite, and dddmp moved to its own repository. The functions and their arguments are
the same. We compared the library sources: 79 of 87 files are equal apart from `#include` lines. The others contain an
export macro and a few small bug fixes. So moving cudd-rs to 4.0.0 would mean taking over a handful of fixes, not a new
translation. Almost all defects that we found in 3.0.0 are still in 4.0.0, and our reports are written for 4.0.0.

## C defects found along the way

A faithful port has to explain every mismatch with C, and the spec, sanitizers, fuzzers and audits looked at C too. The
result is a catalogue of **167 defects in CUDD 3.0.0**, 161 of them verified with a standalone C reproducer: wrong
results from computed-table keys that miss an argument, heap overflows, reference-count corruption, non-optimal "exact"
reordering, and more ([cudd-rs/C_DEFECTS.md](cudd-rs/C_DEFECTS.md), with `C_DEFECTS_R2.md`; reproducers in
`cudd-rs/c_defects/`). If you use CUDD from C, some of these may affect you today. Reports for the maintainers are being
prepared and will go to [cuddorg/cudd](https://github.com/cuddorg/cudd) (and [cuddorg/dddmp](https://github.com/cuddorg/dddmp));
none has been sent yet.

**Start here: [What is wrong in CUDD, and how to fix it](cudd-rs/upstream_reports/OVERVIEW.md).** It groups all reports by
cause (about 20), explains each cause in plain words, and gives one line and a fix per report.

## Building and testing

```sh
cd cudd-rs
cargo build --workspace
cargo test -p cudd-rs          # library, oracles, ported C tests, doc-tests; no C library needed
cargo test --workspace         # also the differential tests against C (needs a C CUDD build)
cargo doc -p cudd-rs --no-deps --open
```

The differential tests link a reference C CUDD (`$CUDD_C_PREFIX/lib/libcudd.a`); how to build it from `src_c/` and how to
re-run with new seeds (`CUDD_DIFFTEST_SALT`, `CUDD_DIFFTEST_SCALE`) is in
[cudd-rs/README.md](cudd-rs/README.md#building-and-testing).

## Repository map

| Path | Contents |
|---|---|
| [`cudd-rs/`](cudd-rs/) | The Rust workspace; technical README in [`cudd-rs/README.md`](cudd-rs/README.md) |
| `cudd-rs/cudd/` | The library (package `cudd-rs`, crate `cudd`): C-style API, `obj` layer, dddmp, st/mtr/epd/util |
| `cudd-rs/capi/` | `cudd-capi`, the C-ABI drop-in library (the only library crate with `unsafe`) |
| `cudd-rs/difftest/`, `support-difftest/`, `spec/`, `spec-vs-c/` | Lockstep tests against C; the executable spec |
| `cudd-rs/nanotrav/`, `ctests/` | nanotrav and CUDD's test programs, compared with C's golden output |
| `cudd-rs/verif*/`, `appdiff/`, `bench/` | Mutation, Kani, Verus, sanitizer, coverage and sweep studies; app-level difftest; benchmarks |
| `cudd-rs/c_defects/`, `C_DEFECTS*.md` | The C defect catalogue and its reproducers |
| [`cudd-rs/upstream_reports/`](cudd-rs/upstream_reports/OVERVIEW.md) | Bug reports for the CUDD maintainers (drafts), with an overview by cause |
| [`cudd-rs/CORE_SPEC.md`](cudd-rs/CORE_SPEC.md), `CORE_PLAN.md` | What the core must guarantee, written for human review, and how the code is checked against it |
| `cudd-rs/*.md`, `journal/`, `process/` | Design, status, verification, the agentic process, per-agent journals |
| [`src_c/`](src_c/) | The CUDD 3.0.0 C sources used as the reference (from cuddorg/cudd 774ee84) |
| [`cudd-rs/review.md`](cudd-rs/review.md) | Review of the abandoned 2025 attempt, whose files are on branch [`attempt-2025`](../../tree/attempt-2025), not here |

## License and contact

BSD-3-Clause, the license of CUDD. [LICENSE](LICENSE) carries both notices: the cudd-rust authors and the Regents of the
University of Colorado. CUDD's original license is also in [`src_c/LICENSE`](src_c/LICENSE).

Found a bug, a divergence from C, or a doc error? Please open a
[GitHub issue](https://github.com/Zero0one1/cudd-rust/issues). A C program or a seed that shows the problem helps most.
