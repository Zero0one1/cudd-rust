# cudd-rust, `trans-v2`: a safe-Rust port of CUDD, tested against the C original (experiment)

> [!NOTE]
> **This is an active experiment (started December 2026), not a released library.** It isn't on crates.io, the API may
> still change, and verification work is ongoing. The `main` branch holds an earlier, **discontinued** 2025 attempt; see
> "Relation to the 2025 attempt" below.

This branch contains **[`cudd-rs/`](cudd-rs/)**, a port of [CUDD 3.0](src_c/) (the Colorado University Decision Diagram
package: BDDs, ADDs and ZDDs) to **safe Rust**. The library uses `#![forbid(unsafe_code)]` and has no dependencies. The
experiment has two goals:

1. **A usable, pure safe-Rust CUDD.** It aims for full feature coverage, an API that maps one-to-one to the C API (plus an
   RAII layer ported from CUDD's C++ wrapper), and speed comparable to C.
2. **Exploring how to verify an AI-written translation.** We compare the Rust port against the original C implementation,
   and both against a specification taken from CUDD's documentation.

## What's here

| Path | Contents |
|---|---|
| [`cudd-rs/`](cudd-rs/) | The Rust workspace. **Start with [`cudd-rs/README.md`](cudd-rs/README.md)** (quick start, API layers, C-name mapping). |
| `cudd-rs/cudd/` | The library crate `cudd`: the C-style API (`cudd::cudd`), the object/RAII layer (`cudd::obj`), dddmp, and support (st, mtr, epd, util) |
| `cudd-rs/difftest/`, `support-difftest/` | Lockstep differential tests against the C library through FFI |
| `cudd-rs/spec/`, `spec-vs-c/` | An executable specification written from CUDD's documentation, checked against both C and Rust ([report](cudd-rs/spec/REPORT.md)) |
| `cudd-rs/capi/` | A C-ABI library over the port (this crate contains the project's `unsafe` FFI code): CUDD's own `testextra`, `testobj` and `testmulti` and 7 project-written C programs run unchanged on it with the same output as on C (`testcudd`, `testdddmp` and `nanotrav` include CUDD's internal headers, so they are ported to Rust instead) |
| `cudd-rs/nanotrav/`, `ctests/` | Ports of CUDD's `nanotrav` and test programs, compared against C's golden output |
| `cudd-rs/verif/`, `verif-san/` | Kani bounded proofs of small pieces ([report](cudd-rs/verif/REPORT.md)); a sanitizer audit of the C code ([report](cudd-rs/verif-san/REPORT.md)) |
| `cudd-rs/bench/` | Benchmarks against C ([results](cudd-rs/bench/RESULTS.md)) |
| [`cudd-rs/DESIGN.md`](cudd-rs/DESIGN.md), [`cudd-rs/PROGRESS.md`](cudd-rs/PROGRESS.md) | Design decisions, per-package status, documented deviations from C, integration log |
| [`review.md`](review.md) | A review of the discontinued 2025 attempt on `main` |
| `src_c/` | The original CUDD 3.0 C sources, used as the reference (© Regents of the University of Colorado) |
| `trans_rs/`, `plan/`, … | Left over from the 2025 attempt (see `main`). Not part of this experiment. |

## Approach

- **Faithful port.** The port follows the C sources function by function. The same operations in the same variable order
  produce the same graphs as C: identical node counts, variable orders after reordering, and printed output (apart from
  address-dependent output such as node names in dumps, and cache statistics).
  - Where C is well defined but buggy, the C-style layer usually **keeps C's behaviour**, and the deviation is documented.
  - Deviations are made only for undefined behaviour, crashes, or corrupted internal accounting. The object layer may fix
    C bugs.
- **Verification from day one.** Every work package was gated on comparison against compiled C:
  - lockstep differential tests on random operation sequences, comparing results and node counts strictly, and internal
    counters strictly until C's address-dependent cache makes them diverge (then the live-node state; see
    [`cudd-rs/VERIFICATION.md`](cudd-rs/VERIFICATION.md));
  - truth-table oracles;
  - golden outputs of CUDD's own test programs, where the package covers them.
  - Gates are re-run with fresh random seeds by a separate integrator agent before anything is merged.

  Later verification studies added an executable specification derived from the documentation, sanitizers on the C
  code, mutation testing, fault injection, stress regimes, line-by-line code audits, and Kani bounded proofs of small
  pieces. This is extensive testing, not a proof of the whole port.
- **Findings so far.**
  - The verification work has found and fixed port bugs: 26 are fixed on this branch, and 5 more are fixed on branches
    that were still waiting to be merged when this was written (VERIFICATION.md (c), state at 05:30 UTC). Several were rediscovered independently by
    different methods. One was a heap overflow in the `unsafe` C-ABI layer that identical outputs had hidden and valgrind
    found.
  - It has also found many defects in the C CUDD sources themselves. The catalogue lists 150, and 138 of them are
    verified by a standalone C reproducer. The 29 entries of the second round are summarised in the C_DEFECTS.md
    addendum; their full entries are in `C_DEFECTS_R2.md` (branch `trans-v2-defects2`, being merged).

  See [`cudd-rs/VERIFICATION.md`](cudd-rs/VERIFICATION.md) (methods, port bugs found, remaining gaps),
  [`cudd-rs/C_DEFECTS.md`](cudd-rs/C_DEFECTS.md) (the C defect catalogue) and `cudd-rs/PROGRESS.md` (per-package
  numbers).
- **Performance.** Across the project's benchmark workloads, wall time is roughly on par with C or slightly faster,
  and peak memory is about 40% lower, thanks to smaller nodes. See [`cudd-rs/bench/RESULTS.md`](cudd-rs/bench/RESULTS.md).

## Building and testing

```sh
cd cudd-rs
cargo build --workspace            # Rust 1.85+
cargo test -p cudd                 # library tests, about 1.5 minutes after compiling
cargo test --workspace             # everything; the differential tests need the C library, see PROGRESS.md
```

The differential tests link the reference C CUDD build (`libcudd.a`). How to build it and re-run the tests with other
seeds is described in `cudd-rs/PROGRESS.md` ("Re-running the differential tests").

## How it was built

The port and its verification were produced by AI coding agents (Claude). A manager agent split the work into
packages, ran porting and verification subagents in parallel on separate branches, and merged their work only after an
independent integrator agent had re-run the gates. A human set the goals and decisions.
- The manager's plan, timeline and lessons are in [`cudd-rs/MANAGER.md`](cudd-rs/MANAGER.md).
- [`cudd-rs/EXPERIMENT.md`](cudd-rs/EXPERIMENT.md) is a short account of the agentic process: structure, timeline, budget,
  what went wrong, and lessons.
- A new-user usability study is in `cudd-rs/USABILITY.md`, on the branch `trans-v2-usable` (not yet merged).
- Per-agent journals are in `cudd-rs/journal/`.

## Relation to the 2025 attempt

The [`main`](https://github.com/Zero0one1/cudd-rust/tree/main) branch holds a first attempt from November 2025. It was an unsupervised agent loop that
translated CUDD over about a week. That attempt is **discontinued**: its core data structure was not canonical, several
operations returned wrong results, and its own tests and self-reviews did not detect this.
- [`review.md`](review.md) analyses what went wrong.
- This branch is a fresh start and does not reuse that code.

## License

BSD-3-Clause; see [LICENSE](LICENSE). CUDD's original license is kept in `src_c/LICENSE`.
