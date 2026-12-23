# Common brief for trans-v2 porting agents (read fully before starting)

> Branch names: `trans-v2` in this copy of the brief is the branch now called `main` (renamed on 2026-12-14); the 2025
> attempt's old `main` is now `attempt-2025`.
> Agent branches keep the `trans-v2-<name>` names.

You port one work package (WP) of CUDD 3.0 (C) into the faithful, 100% safe-Rust port
`cudd-rs`. The manager (orchestrating agent) assigned your WP. Several packages are ported in
parallel by different agents, each in its own git worktree.

## Where things are
- Your worktree is `/utils/trans_proj/.temp/wt/<wp>` on branch `trans-v2-<wp>`. It was branched from
  `trans-v2-core` (the core library, still being finished by the core agent).
- Contract: `cudd-rs/DESIGN.md` (read it all). Core API and conventions: `cudd-rs/cudd/CORE_API.md`
  (read it all: handles, unique table, ref/deref rules, cache tags, retry loop).
- C source: `src_c/` in your worktree. C reference library (make check passes):
  `/utils/trans_proj/.temp/cinstall` (lib/libcudd.a, include/cudd.h, link with -lm), build tree
  `/utils/trans_proj/.temp/cbuild` (test binaries such as testcudd, testextra, testdddmp, nanotrav).
- API inventory (read-only, on the main checkout):
  `/utils/trans_proj/cudd/cudd-rs/api/api_map.csv` and `api/README.md`. Use it to list *every*
  function, including static helpers, of your C files, and their call dependencies and port order.
- Support libraries (st, mtr, epd, util with `util::cfmt` C printf formatting and `util_qsort`,
  cuddApa) are on branch `trans-v2-support`. Merge it into your branch if you need them
  (`git merge trans-v2-support`). The core agent will reconcile `lib.rs` too.
- Scratch: `/utils/trans_proj/.temp/scratch-<wp>/` only. Never use /tmp.

## How to work
1. Port function by function from the C bodies, keeping the C structure, names, terminal cases,
   cache usage, ref/deref discipline and the `reordered` retry loops (DESIGN §3, §4, §6). Put each C
   file in its own Rust module, e.g. cuddBddAbs.c → `cudd/src/cudd/bdd_abs.rs`. Every function
   gets `#[doc(alias = "C_name")]` and a doc line naming its C origin.
2. Avoid merge conflicts. Add NEW files. In shared files (`cudd/src/cudd/mod.rs`,
   `lib.rs`, `Cargo.toml`, `PROGRESS.md`) only add lines (your `pub mod` line, your PROGRESS row
   and log lines). Do not refactor core files. If the core lacks something you need or has a bug,
   make the minimal fix in a separate small commit whose message starts with `core-fix:`, and
   describe it in PROGRESS.md under "Design issues", so the manager can forward it to the core agent.
3. Periodically run `git merge trans-v2-core` to pick up core progress. Never rebase.
4. Verification gates (DESIGN §5), required for every function you port:
   - truth-table / semantic oracle tests on small sizes, in `cudd/tests/oracle_<wp>.rs`, with
     `assert_invariants` (Cudd_DebugCheck + Cudd_CheckKeys) after each test;
   - differential tests against the C library: use the core's `difftest` crate (merge
     trans-v2-core once it exists; add your operations in a separate file per package, e.g.
     `difftest/src/ops_<wp>.rs`, registered with one line). Compare results by truth table AND by
     DAG size / node count. Same algorithm ⇒ same numbers. Seeds must be overridable through env
     `CUDD_DIFFTEST_SALT` and `CUDD_DIFFTEST_SCALE`;
   - port the relevant parts of C test programs (testcudd.c, testextra.c, testdddmp.c, …) when
     your WP covers them;
   - nothing may hang: small sizes, and the whole test suite in seconds to a couple of minutes.
5. Known hazards (from the API analysis):
   - `util_qsort` must be used wherever C uses it, never `sort_unstable`, because tie order matters;
   - the `Cudd_Random` sequence must be bit-exact (it is in the manager);
   - `if (f > g) swap` pointer-order normalisation uses handle order;
   - results that depend on cache contents (clipping, time and node limits) can legitimately
     differ from C, so check them semantically;
   - address-dependent output (dumps, PrintDebug) needs filters like C's sed when compared.
6. Report honestly in PROGRESS.md: your WP row (status per DESIGN), a list of functions not yet
   ported, deviations, and a log line with real test numbers. Never mark anything verified
   with failing or skipped checks. Never weaken a comparison to make a test pass. If C and
   Rust differ, find out why (C undefined behaviour has happened before: a C buffer overflow made
   the C binary disagree with its own source).

## Hard rules
- No `unsafe` in the `cudd` crate (`#![forbid(unsafe_code)]`). FFI only in test crates.
- Zero warnings. `cargo test` green for what you touch.
- `cargo doc --workspace --no-deps` with zero warnings. Don't link to private items from public docs.
- Difftest harnesses: never compare address-dependent C counters strictly. Use the shared `check_counters_soft`
  rule (difftest/src/lib.rs; the live measure is CheckZeroRef). Results, DagSize and DebugCheck stay strict.
- Use `CARGO_BUILD_JOBS=4` (RAM is shared by about 10 agents). Prefer `cargo test -p cudd-rs --test <name>`
  over full rebuilds.
- NEVER delete files or stop processes yourself, not even with a script: no `rm`, no `kill`,
  no `git worktree remove`, no `git clean`. If deletion is truly needed, write a Python script to
  `/utils/trans_proj/.temp/review_queue/` per its README and carry on. `cargo clean` is fine.
- Commit small, coherent steps on your branch with messages ending in
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Never push. Never touch other
  branches or worktrees. Never rewrite history.
- Keep an agent journal at `cudd-rs/journal/<your-agent-name>.md` and commit it with your work. Append only, with a
  `date -u` timestamp per entry. Record plan, progress, findings (bugs, C defects, numbers), dead ends and
  lessons as you go, at least every ~30 min or at each milestone. Its first lines say what you
  are doing and where you are up to, so that someone else can resume your work if your session dies.
- DISK IS TIGHT. Keep your footprint small, and clean up as you go, not only at the end:
  - use one target dir per worktree; don't create extra CARGO_TARGET_DIRs unless needed, and if you do, delete them when done;
  - don't keep passing outputs, profraw files, core dumps or generated corpora;
  - `cargo clean` is allowed and is the preferred way to free a target dir. Run it in your worktree when you finish (after your final gates);
  - anything else to delete goes through a review-queue script.
- Background jobs: give every long command a `timeout`. Don't leave wait loops running. A `pgrep -f`/`ps | grep`
  wait loop matches its own command line and never ends, so wait on a PID or a "done" file instead.
- If your session's budget gets tight, finish cleanly: commit, update PROGRESS.md with exactly
  what's done and what isn't, and report.

## Final reply to the manager (concise)
- What's ported (by C file; counts of functions ported vs total from api_map).
- Verification evidence with numbers: oracle tests, difftest seeds and steps, node-count
  agreement with C.
- Deviations, core-fix commits, and blockers (with the functions that block).

- No `kill` even of your OWN child processes (e.g. a `tail -f` in a wait script). Bound commands with `timeout N` instead. Quote heredoc delimiters (<<'EOF') so backticks in text are never executed.
- No `tail -f` watchers (they outlive you when you finish). Poll log files with bounded commands, e.g. `timeout 600 bash -c 'until grep -q DONE f; do sleep 20; done'`.
- Sanitizer binaries: this environment sets `LD_PRELOAD=libstdbuf.so`, which stops ASan binaries from starting; run them with `env -u LD_PRELOAD ./prog`.
