# HANDOFF: read this first to resume the cudd-rs work (branch `main`)

Last updated: 2026-12-14 06:45 UTC by the manager session. This file is the compact "where are we, how
do I continue" page. History is in `MANAGER.md` (events, lessons, usage), per-agent detail is in
`journal/<agent>.md`, results are in `VERIFICATION.md` and `EXPERIMENT.md`, and module status is in
`PROGRESS.md`.

## 1. Current state

- **Branch `main`** (GitHub `Zero0one1/cudd-rust`, the default branch; it was called `trans-v2` until
  2026-12-14) has everything from the 2026-12-13/14 session: 6 merge stacks, with no agent branch held back.
  The last merge of the session is `1f637f2`. The 2025 attempt is on branch `attempt-2025` (the old `main`).
- **Port**: all CUDD 3.0 packages are ported to safe Rust (`cudd-rs/cudd`, `#![forbid(unsafe_code)]`).
  It has two APIs: a C-style layer (`DdManager`, `Cudd_*` names) and an RAII layer (`cudd::obj`).
  The obj layer returns `Err` (`InvalidArg`, `DifferentManager`, ...) for every method that returns a
  `Result`; operators and plain-value methods panic on misuse (listed in `cudd/src/obj/DESIGN_OBJ.md`).
- **C ABI**: `cudd-rs/capi` is a drop-in `libcudd` (the only crate with `unsafe`), tested with
  run_diff and valgrind (8/8). Programs that include `cuddInt.h` and touch internals (nanotrav,
  testcudd) can't link unchanged.
- **Verification** (details in `VERIFICATION.md`):
  - lockstep difftests vs libcudd;
  - an executable spec (432 names, 127,997 cases);
  - goldens and an app-level difftest (13.7k runs);
  - fuzzers, stress regimes and fault injection;
  - mutation testing (rounds 1 and 2);
  - two independent audit passes over the core and BDD ops, plus single audits of everything else;
  - a metamorphic-law harness (146 laws);
  - Kani bounded proofs and Verus proofs (287 VCs, over token-identical copies checked by
    `verif-deduct/check_sync.py`).
- **Numbers**: 31 port bugs found by verification, all merged. 150 C defects are catalogued
  (`C_DEFECTS.md` + `C_DEFECTS_R2.md`), 138 of them verified with reproducers. Speed is Rust/C 0.92 over
  52 workloads with 40–45% less memory (`bench/RESULTS.md`).
- **Known non-port divergences** (all explained): C's computed table hashes real addresses, so
  anything keyed on cache hits/misses (termination/time-limit polls, the ADD+autodyn reorder count) is
  nondeterministic in C itself. Linear sifting changes what node indices mean (`Cudd_Eval` on the
  original assignment differs, in C too; see the README caveat).

## 2. User decisions of 2026-12-14 (~08:50 UTC) and what was done

1. crates.io name: approved. Package `cudd-rs`, lib name `cudd` (merge 2ede209). Not published.
2. Upstream reports: write each as an md file first, the user reviews. Done: 146 drafts in
   `upstream_reports/` (index and decisions in `upstream_reports/README.md`). **Nothing sent; the user
   decides where and whether.** The catalogue corrections found while writing are in
   `journal/upstream-{a,b,c}.md` and are NOT yet applied to `C_DEFECTS*.md`.
3. Stale remote branches: approved. The 23 merged 2025 `claude/*` branches were deleted;
   `claude/update-translation-plan-01AnEJ7MqgPxFQ2cQBbYqb1R` was kept (not merged into the 2025 `main`, now
   `attempt-2025`: v0.6.0 perf doc).
4. Copyright line "the cudd-rust authors": approved as is.
5. FAILURE_ANALYSIS.md: the user asked whether harness, task design, workflow, task validation and
   other aspects were causes. Revised (merge 2720c14): new §4 "Causes by dimension". Still DRAFT for
   review. Two questions only the user can answer: whether the user chose the options in the 2025
   "Approve" commits, and whether the 2025 cloud sessions had a C compiler.

Also: VERIFICATION.md / EXPERIMENT.md / README "pending" markers resolved (merge 76f04a5).

Later on 2026-12-14: reports made readable (PRIMER.md, "In plain words"), checked against and retargeted to
cuddorg/cudd 4.0.0 d1857bf and cuddorg/dddmp main (see `upstream_reports/README.md` "Decisions for the reviewer").
A landing README for C CUDD users is merged (691720c). Then the user approved, and the manager did: the 2025
files were removed from the root (they remain on `attempt-2025`) and `review.md` moved to `cudd-rs/review.md`;
`main` was renamed to `attempt-2025` and `trans-v2` to `main` (the default branch); the README sentence on upstream
counts was dropped until the reports are sent. The GitHub description and topics were updated. The user accepted all report decisions
(recorded in `upstream_reports/README.md`); CD-013/018/121 are in `upstream_reports/archive/`. **Open:** how to
send the 144 reports (one issue each, grouped, or PRs); nothing has been sent.

## 3. Follow-ups (not started)

- Run the 172 unrun round-2 mutants: `verif/data/round2/new_mutants.json` with
  `verif/harness/mutrun2.py`. Test every entry point with a reorder-retry loop for "retry after
  forced reordering" (MUT2 found this gap twice).
- Formal: the uniqueness half of BDD canonicity, and tying DEDUCT round 3 item 3 (then-edge
  regularity) to code via manager-method stubs. Refactoring the st table would make it provable.
- obj API ideas from `USABILITY.md`, not yet done: usize/bool argument types, counting helpers, ADD
  construction helpers, and clearing the error code between calls.
- A quiet-machine re-run of `bench` (the PERF3 numbers were taken under load 40–67).
- The dddmp CNF ids ≥ 2^30 truncation (CD-124(c), port-only, low).
- Apply the upstream agents' catalogue corrections to `C_DEFECTS*.md` (journals upstream-a/b/c), and
  catalogue the new C issues listed at the end of `upstream_reports/README.md`.

## 4. How the work was run (and how to resume it)

- **Roles**: a manager session orchestrates and stays responsive. Worker subagents each get a git
  worktree `/utils/trans_proj/.temp/wt/<name>` on branch `trans-v2-<name>`. One integrator agent
  merges finished branches into `main` (then `trans-v2`) after re-running the gates with fresh salts, in stacked
  trials: one merge commit per branch and one gate per stack.
- **Shared agent brief**: `process/AGENT_BRIEF_COMMON.md` (a copy of `.temp/briefs/COMMON.md`). Every
  brief references it: gates, journals, the DISK rule, conflict avoidance, and the no-rm/kill rule.
- **Integrator procedure and gate list**: `process/INTEGRATOR_NOTES.md`.
- **Pending-fixes list** (avoids duplicate fixes): `process/PENDING_FIXES_2026-12-14.md` is the final
  snapshot. Everything in it is merged now.
- **Gate set** per stack:
  - `cargo build --workspace --all-targets` and `cargo doc --workspace --no-deps`, both with 0 warnings;
  - difftest verify at a fresh decimal `CUDD_DIFFTEST_SALT`, with an identical bench fingerprint;
  - `cargo test --workspace` at a fresh salt, including doctests and the 4 fuzzers;
  - capi `run_diff.sh` and `run_valgrind.sh`;
  - nanotrav golden 13/13 and stage1 486/486;
  - `verif-deduct/check_sync.py --selftest` and `check_arity.py`.
- **Env vars**: `CUDD_DIFFTEST_SALT` (decimal only; malformed values panic), `CUDD_DIFFTEST_SCALE`,
  `SPEC_SEED`, `CUDD_STRESS_SCALE`, `META_SEED`/`META_SCALE` (keep ≤ 2), and `CUDD_FUZZ_REPORT=1`.
- **Usage meter**: `process/usage.sh` reads `/usage` from a helper `claude` CLI in tmux session
  `cudd-usage2`, started from /home/ubuntu. Restart it if the session is gone.
- **Push**: `git -c credential.helper= -c 'credential.helper=!gh auth git-credential' push origin main`.
  The default helper is broken, and fetch needs the same flags.
- **Subagent IDs are session-local.** A new session can't resume old agents; start fresh ones and
  point them at their `journal/<name>.md` and branch.

## 5. User rules (standing)

- Never run shell commands with `rm` or `kill`. If deletion or termination is needed, write a careful
  Python script (explicit paths/PIDs, `--dry-run`, run with `python3 -I`). Subagents never delete or
  kill, not even their own child processes. They queue scripts in `.temp/review_queue/` (see
  `process/REVIEW_QUEUE.md`), and the manager reviews, dry-runs, runs, and moves them to `done/` or
  `rejected/`. `cargo clean` is allowed.
- Scratch goes only under `/utils/trans_proj/.temp/`, never `/tmp`. Disk is tight: one target dir per
  worktree, and `cargo clean` when done.
- Commit occasionally and push `main`; no huge commits. No PRs unless asked. Don't touch other
  tmux sessions. Keep extra RAM use moderate.
- Use a budget target when one is set (last week: 85–95% of the weekly budget; it ended at 64%, limited
  by integrator throughput).
- Discuss important problems with the user immediately.

## 6. Process lessons (top 8; full lists in MANAGER.md)

1. Never accept a package on its own report. A separate agent re-runs gates with fresh seeds.
2. Differential testing against C is the backbone. Most port bugs were caught outside the package's own gates.
3. Output-identical diffs miss memory corruption in FFI glue, so valgrind/ASan is a gate.
4. Keep a pending-fixes list naming exact functions. Duplicate fixes otherwise get re-done and can
   auto-merge side by side (E0428).
5. Decide API contracts (panic vs Err) up front. Agents otherwise pin opposite contracts in tests.
6. Run an adversarial claims review before publishing (it found a third of claims overstated).
7. One integrator caps late-session throughput. Use stacked gates, and add a second integrator if needed.
8. Hang checks must cover orphaned `tail -f` watchers (ppid 1) and harness hook processes. Quote
   heredocs (`<<'EOF'`) in shell logging.
