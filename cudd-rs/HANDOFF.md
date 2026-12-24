# HANDOFF: read this first to resume the cudd-rs work (branch `main`)

Last updated: 2026-12-23. This page tells a new agent session where things stand, what to do next, and the
rules for doing it. History is in `MANAGER.md` (events, lessons, usage), per-agent detail in `journal/<agent>.md`,
results in `VERIFICATION.md` and `EXPERIMENT.md`, module status in `PROGRESS.md`.

**Before anything else:** `git pull` (the owner sometimes edits on GitHub), then read §5, the standing rules.

## 1. What this is (short)

CUDD is the standard C library for binary decision diagrams (BDDs), which are compact, canonical graphs for
Boolean functions; it also has ADDs (numeric leaves), ZDDs (sparse sets) and automatic variable reordering. It is
used by model checkers and logic-synthesis tools. `upstream_reports/PRIMER.md` explains it for readers without a
background in the area.

This repository (GitHub `Zero0one1/cudd-rust`, public) holds a safe-Rust port of CUDD 3.0.0. The C source
`src_c/` is cuddorg/cudd commit 774ee84, which is the 3.0.0 release. The landing page `../README.md` is written for C CUDD
users and states the progress and limits honestly; keep it that way.

## 2. Current state (2026-12-23)

- **Branches:** `main` is the port and the GitHub default (it was called `trans-v2` until 2026-12-14).
  `attempt-2025` is the failed 2025 attempt (the old `main`); its README links `cudd-rs/review.md` and
  `cudd-rs/FAILURE_ANALYSIS.md` on `main`. One more remote branch is kept on purpose:
  `claude/update-translation-plan-01AnEJ7MqgPxFQ2cQBbYqb1R` (an unmerged 2025 perf doc). Agent branches were
  local only (`trans-v2-<name>`) and are all merged into `main`.
- **Port:** every CUDD 3.0 package (cudd, mtr, st, epd, util, dddmp, cplusplus→`cudd::obj`, nanotrav) is ported
  to `cudd-rs/cudd` with `#![forbid(unsafe_code)]`. It has two APIs:
  - a C-style layer (`DdManager`, `Cudd_*` names);
  - an RAII layer (`cudd::obj`); dropping a value replaces `Cudd_RecursiveDeref`.
  `cudd-rs/capi` is a drop-in C-ABI `libcudd`, the only crate with `unsafe`. The package name is `cudd-rs` and
  the lib name is `cudd`. It is not published on crates.io.
- **Verification** (`VERIFICATION.md`, with a methods × components table): lockstep difftests against libcudd,
  an executable spec, goldens, an app-level difftest, fuzzing, stress and fault injection, mutation testing,
  metamorphic laws, two audit passes over the core, Kani and Verus proofs, and sanitizers. 34 port bugs were
  found and fixed. This is extensive testing, not a proof of canonicity.
- **Performance:** Rust/C wall time 0.95 (geomean over 52 workloads) and 11–45% less peak memory (38% on
  average), measured on a quiet machine on 2026-12-23 (`bench/RESULTS.md`).
- **Core specification:** `CORE_SPEC.md` says what the core must guarantee, for human review. `cudd/src/cudd/core_spec.rs`
  checks it after every step of random runs. `CORE_PLAN.md` has the next stages and four questions for the owner. The branch `core-verification` has stage 2 (only the
  module `kernel` can write the tables) and the check inside all tests; its log is `CORE_PROGRESS.md`.
- **C defects:** 168 catalogued in `C_DEFECTS.md` + `C_DEFECTS_R2.md`, 163 verified with standalone
  reproducers in `c_defects/`.
- **Upstream reports:** `upstream_reports/` holds 165 drafts (137 for cuddorg/cudd, 28 for cuddorg/dddmp; 15 high,
  59 medium, 91 low), grouped by cause in `upstream_reports/OVERVIEW.md` (the best place to start), all retargeted to the current upstream:
  - cuddorg/cudd branch `4.0.0` at d1857bf;
  - cuddorg/dddmp `main` at 4c9e9e1 (dddmp is a separate repository since 4.0).

  Each report has "In plain words", reproduction steps and a diff against 4.0.0. Each tested patch passes
  upstream's Catch2 suite (`ctest` 1955/1955) or dddmp's 7 test scripts. The diffs of 2026-12-14 also pass applied
  together; the later ones were not all combined. The index and the
  owner's decisions are in `upstream_reports/README.md`; archived reports (fixed upstream, or not applicable) are
  in `upstream_reports/archive/`.
  **Nothing has been sent upstream.**
- **GitHub settings:** description and topics are set. There is no release and no tag.

## 3. Next steps

The owner wants to **advertise the port internally first, then to cuddorg**. Items marked (owner) need the
owner's decision or action. Everything else an agent can do, but nothing goes outside without the owner's OK
(see §5).

### 3a. Before advertising internally
1. **Human review (owner arranges it).** No human has reviewed the code yet, and this is the biggest credibility gap.
   Suggested scope for a reviewer who knows BDDs: the unique table and node allocation, ITE (`bddIte`), garbage
   collection and reference counting, sifting, plus the claims in `../README.md`. The reading guide is ready:
   `REVIEW_GUIDE.md` (files, line ranges, the C counterparts, and which tests cover each part).
2. Done on 2026-12-23: benchmarks on a quiet machine (`bench/RESULTS.md`).
3. **First real users (owner finds them).** One or two people with a real CUDD workload try either the C-ABI
   library (`capi/`; programs that use `cuddInt.h` internals can't link it unchanged) or the Rust API.
   Collect what breaks.
4. Done on 2026-12-23: the obj-layer usability items of `USABILITY.md` (`journal/objapi.md`).
   **(owner)** After linear sifting, the obj layer now returns `Err(InvalidArg)` for the subset approximations and
   the `Gen` decompositions, where C returns wrong functions (CD-164). **Done on 2026-12-24 (owner's decision):** all
   operations that name variables are refused once a projection function has changed (CD-086,
   `cudd/tests/linear_refused.rs`). This includes some without a variable *argument* whose answer was wrong
   (`transfer`, `largest_cube`, dddmp storing, ...), and methods with a plain result panic. **(owner) Still open:** linear
   sifting of ZDDs changes the families of sets (CD-077), and the object layer allows it. Suggestion: refuse
   `zdd_reduce_heap` and `autodyn_enable_zdd` with the two linear methods.
5. The pitch (`PITCH.md`) is an internal draft of the owner. It is in `.gitignore` and stays outside git.
6. Optional, after items 1–3: publish `cudd-rs` 0.1 on crates.io (owner).
7. Decide and state the target: the port follows **3.0.0** semantics, while upstream is moving to 4.0.0.
   Either port the 3.0→4.0 changes (start from the upstream check in `journal/upcheck.md`) or say clearly that
   the port targets 3.0.0.

### 3b. Toward cuddorg
Lead with the bug reports and fixes, not with the port: maintainers are more likely to value fixed bugs than an
AI-written Rust port. Mention the port as the tool that found the bugs, and disclose the AI involvement.
1. **(owner) Choices open in `upstream_reports/DDDMP-BUILD.md`.** Suggested answers:
   - item 2: option A (it also needs a cuddorg/cudd change);
   - the cudd pin: d1857bf, and suggest that upstream adds a tag;
   - item 3: (b), restore the version string.
2. Done on 2026-12-24: the reports for CD-150, CD-152 to CD-171 and CUDD4-LIBM, and the overview `upstream_reports/OVERVIEW.md`.
   To change the overview, edit it directly and run `python3 -I upstream_reports/tools/check_overview.py upstream_reports`.
   **(owner)** The choices are listed under "New on 2026-12-24" in `upstream_reports/README.md`.
3. **(owner) Review the reports.** Suggested first batch: about 5 high-severity reports with short reproducers
   and tested patches, chosen from the 15 high ones listed in `upstream_reports/README.md`.
4. **(owner) Send the first batch** as one issue or a few. CD-107 goes as a comment on cuddorg/dddmp issue #1
   (the draft comment is at the top of `CD-107.md`). See how the maintainers respond and what format they want.
5. If they engage, send the rest as grouped issues plus one PR per area. Respect the patch pairs and hand merges
   listed in "Applying several patches" in `upstream_reports/README.md`.
6. Later: offer the lockstep difftest harness as a regression tool, and ask for a link to the port.

Before any batch is sent, re-check it against the then-current upstream (new commits may fix or move code).
Re-apply the diffs (`git apply --check`) and re-run `ctest`.

### 3c. Technical follow-ups
- Done on 2026-12-23: the 172 unrun round-2 mutants, and every reorder-retry loop (`verif/MUTATION_REPORT.md`
  R2.7 and R2.8). Mutation testing still doesn't cover dddmp, the approximation code (except its retry loops)
  or the obj layer.
- Formal: prove the uniqueness half of BDD canonicity, and tie DEDUCT round 3 item 3 (then-edge regularity) to
  the code via manager-method stubs. Refactoring the st table would make it provable.
- `FAILURE_ANALYSIS.md` is still a DRAFT. Two questions only the owner can answer: whether the owner chose the
  options in the 2025 "Approve" commits, and whether the 2025 cloud sessions had a C compiler.

## 4. How to work (environment and procedure)

### 4a. Setting up on a new machine
Checked on 2026-12-23 with a fresh clone from GitHub (results at the end of this subsection).
1. **Prerequisites:**
   - Rust ≥ 1.85, a C compiler and make;
   - python3;
   - valgrind (capi gate; without root, unpack the distribution's packages into `.temp/` and set `VALGRIND_LIB`);
   - cmake (upstream 4.0.0 testing);
   - `gh` (pushing).
2. **Clone:** `git clone https://github.com/Zero0one1/cudd-rust.git`. The repository root has `cudd-rs/` and
   `src_c/`.
3. **Build the reference C library and its test programs.** Use the commands in `cudd-rs/README.md`
   "Building and testing", including the `ACLOCAL=true ...` variables: without them `make` fails on a fresh
   clone. Then `export CUDD_C_PREFIX=<root>/cinstall CUDD_C_BUILD=<root>/src_c`.
4. **Rust:** `cd cudd-rs && cargo build --workspace --all-targets && cargo test --workspace`.
5. **Scratch dir:** make your own, for example `<root>/../.temp/`, and add it to the agents' briefs. Many
   helper scripts default to paths on the original machine (`/utils/trans_proj/...`):
   - `capi/ctests/`, `c_defects/`, `verif/`, `verif-cov/`, `verif-san/`, `verif-deduct/`, `appdiff/`, `api/`;
   - most of them take `CUDD_C_PREFIX`, `CUDD_C_BUILD`, `OUT` or `VERUS_TOOLS`;
   - check the top of each script before running it, and override or edit the paths.

   The C reproducers in `c_defects/repro/` that run `nanotrav`, `testcudd` or `testdddmp` hard-code those
   paths too.
6. **Optional, for the formal work:**
   - Kani 0.68: `cargo install --locked kani-verifier --version 0.68.0 && cargo kani setup`.
   - Verus 0.2026.12.06.d8ac11a, the prebuilt x86-linux release. It needs rustc 1.100.1, installed into a
     separate `RUSTUP_HOME` (pass `--no-self-update`).
     - `verif-deduct/run_verus.sh` expects `$VERUS_TOOLS/rustup` and `$VERUS_TOOLS/verus-dl/verus-x86-linux/verus`.
     - The setup is described in `verif-deduct/REPORT.md`.
   - The sanitizer build of the C library: `verif-san/build-c-san.sh` (edit its paths).

**Result of the check:** in a fresh clone the C build needed the `ACLOCAL=true ...` variables, and `make check`
passed 30/30. `cargo build --workspace --all-targets` passed, and `cargo test --workspace` with the two exports
passed 623 tests in 135 binaries, with 0 failed and 66 ignored (the same as the last full run on the original
machine). Not re-checked there: the capi scripts, the sanitizer build, Kani and Verus.

### 4b. Procedure (as used on the original machine)

- **Layout:** the repository checkout was a directory `cudd/` inside a parent project directory, with scratch in
  the sibling `.temp/` (`../.temp` from the repository root). The code defaults to that machine's paths, so set
  `CUDD_C_PREFIX`/`CUDD_C_BUILD` (§4a). On 2026-12-23 the scratch area was emptied, including the C reference
  builds and the Verus toolchain; rebuild them as in §4a. The deletion review queue (§5) lives in
  `.temp/review_queue/`, with a README that is a copy of `process/REVIEW_QUEUE.md`.
- **Upstream 4.0.0 testing:** clone cuddorg/cudd (read-only), check out `4.0.0` at d1857bf, then run
  `upstream_reports/tools/build_cudd4.sh SRC OUT` and `ctest --test-dir OUT/b4 -j4`. For dddmp, clone
  cuddorg/dddmp and use `build_dddmp.sh`, then `dddmp_suite.sh` (with `NORMVER=1` until DDDMP-BUILD item 3 is
  fixed). The procedure used for the retarget is in `process/RETARGET_BRIEF.md`. After editing reports,
  `python3 upstream_reports/tools/index_table.py upstream_reports` regenerates the index table and counts for
  `upstream_reports/README.md`.
- **Gotcha:** this environment sets `LD_PRELOAD=libstdbuf.so`, which stops ASan binaries from starting. Run them
  with `env -u LD_PRELOAD`.
- **Gates** before merging anything into `main`:
  - `cargo build --workspace --all-targets` and `cargo doc --workspace --no-deps`, both with 0 warnings;
  - difftest verify at a fresh decimal `CUDD_DIFFTEST_SALT`;
  - `cargo test --workspace` at a fresh salt;
  - capi `run_diff.sh` and `run_valgrind.sh`;
  - nanotrav golden 13/13;
  - `verif-deduct/check_sync.py --selftest` and `check_arity.py`.

  The full procedure is in `process/INTEGRATOR_NOTES.md`.
- **Env vars:** `CUDD_DIFFTEST_SALT` (decimal only), `CUDD_DIFFTEST_SCALE`, `SPEC_SEED`, `CUDD_STRESS_SCALE`,
  `META_SEED`/`META_SCALE` (keep ≤ 2), `CUDD_FUZZ_REPORT=1`.
- **Multi-agent setup**, if one is used again:
  - a manager session delegates and stays responsive;
  - each worker gets a git worktree `.temp/wt/<name>` on branch `trans-v2-<name>` (or `main-<name>`) and writes
    `journal/<name>.md`;
  - one integrator re-runs the gates before merging;
  - shared brief: `process/AGENT_BRIEF_COMMON.md`;
  - avoid duplicate fixes with a pending-fixes list (`process/PENDING_FIXES_2026-12-14.md`);
  - check for hung processes regularly.

  Subagent IDs don't survive a session, so start fresh agents and point them at their journal.
- **Push:** on the original machine the system git config named an editor-container credential helper that
  no longer existed, so pushes used `git -c credential.helper= -c 'credential.helper=!gh auth git-credential'
  push -q origin main` (fetch needs the same flags). On a normal machine use plain `git push` with your own
  credentials.
- **Usage meter (optional):** `process/usage.sh` reads `/usage` from a helper CLI session. Restart that session
  if it is gone.

## 5. Standing rules from the owner

- **No `rm` or `kill` shell commands.** To delete files or stop processes, write a careful Python script with
  explicit paths or PIDs and a `--dry-run` mode, then run it with `python3 -I`. Subagents never delete or kill,
  not even their own processes. They queue scripts in `.temp/review_queue/` (`process/REVIEW_QUEUE.md`); the
  manager reviews them, dry-runs, runs, and moves them to `done/`. `cargo clean` and stopping your own
  background tasks are allowed.
- **Scratch only in `.temp/`, never `/tmp`.** Disk is limited: one target dir per worktree, and `cargo clean`
  when done. Remove unused files, and check the disk use from time to time.
- **Log mistakes** in the translation or in the process in `MISTAKES.md`: they may be worth studying.
- **Never contact external services, trackers or maintainers without the owner's explicit OK.** That includes
  issues, PRs, comments, forks and stars. Read-only GETs and clones of cuddorg repositories are allowed for
  checking.
- **The repository is public.** Never commit personal data such as emails or local user names, and send none
  externally.
- Commit in moderate-size steps (not too big) and push `main` at natural checkpoints. No PRs unless asked. Pull
  before starting new work.
- Don't touch other tmux sessions or other sessions' processes. Keep RAM use moderate.
- Quote heredoc delimiters (`<<'EOF'`). Use `timeout` on long commands.
- Raise important problems with the owner immediately. Report results faithfully, including failures.

## 6. Process lessons (top 8; full list in MANAGER.md)

1. Never accept a package on its own report. A separate agent re-runs the gates with fresh seeds.
2. Differential testing against C is the backbone. Most port bugs were caught outside the package's own gates.
3. Output-identical diffs miss memory corruption in FFI glue, so valgrind and ASan are gates.
4. Keep a pending-fixes list naming exact functions. Otherwise duplicate fixes get made again and can
   auto-merge side by side (E0428).
5. Decide API contracts (panic vs `Err`) up front. Otherwise agents pin opposite contracts in tests.
6. Run an adversarial claims review before publishing (it found a third of the claims overstated).
7. A single integrator caps throughput late in a session. Use stacked gates, or add a second integrator.
8. Hang checks must also cover orphaned `tail -f` watchers (ppid 1) and harness hook processes. Write
   timestamps from the real clock, not ahead of it.

## 7. Working notes from the previous agent's memory

These notes were kept in the previous agent's private memory. They are copied here, without personal data, so
another agent can continue.

- **How the owner likes to work:**
  - The owner has little time to watch. Act as a manager: delegate multi-step work to subagents and stay
    responsive.
  - Answer every question the owner asks; skipping one was called out once.
  - Raise problems right away, and give a recommendation, not just a list of options.
- **Writing style for the owner and for upstream:** easy to understand for an undergraduate without a background
  in the area. Explain the context, as `upstream_reports/PRIMER.md` and the "In plain words" sections do.
  Everything is written as md files first and reviewed by the owner before anything is sent.
- **"Verify":** in these documents the agents use "verify" for testing, audits and proofs together. The landing
  README says so where the word first appears and links the methods × components table in `VERIFICATION.md`.
  Keep that note if you reword it.
- **Budget:** when the owner sets a token budget, aim to use 85–95% of it before it resets. Pause agents if the
  projection overruns, and avoid useless work. The previous agent had no direct meter and read `/usage` from a
  helper CLI session (`process/usage.sh`); that setup was machine-specific.
- **Manager loop:**
  - Keep a timer (cron tick) as well as agent notifications, and check that the timer is still alive.
  - On each tick: look at the review queue; look for hung or dead agents and their leftover processes (a scan
    of `/proc` for processes whose cwd is in the project); and log events in `MANAGER.md` with times taken
    from the real clock.
  - Agents once left self-matching `pgrep` wait loops running for hours. Final reports that existed only in a
    transcript were lost, which is why every agent keeps `journal/<name>.md`.
- **Shell safety:** an unquoted heredoc containing a backticked `kill` once executed it (harmless, no
  arguments); quote heredoc delimiters. Subagents must not kill even their own child processes; use `timeout`
  instead.
- **The 2025 attempt** (branch `attempt-2025`, reviewed in `review.md`) is kept as an object of study, not to be
  finished.
  - Ground truth found with a truth-table oracle:
    - broken canonicity: two terminals plus complement bits, so false is either `0` or `!1`, and
      `bdd_is_unsat` is wrong;
    - wrong results from cofactor (it computes x∧f), exist, compose, count_minterm and others;
    - `bdd_get_one_assignment` loops forever on about 40% of inputs.
  - An early claim that constrain, restrict, and_abstract and xor_exist_abstract hang was wrong. The probe
    blamed `get_one_assignment`'s infinite loop on the last labelled call.
  - The analysis of why the attempt failed is in `FAILURE_ANALYSIS.md`.
