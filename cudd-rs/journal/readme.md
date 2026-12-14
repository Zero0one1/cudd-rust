# Journal: agent README (landing README for trans-v2)

What: rewrite the root README.md (GitHub landing page) for C CUDD users, fix contradictions in
cudd-rs/README.md. Brief: .temp/briefs/README_LANDING.md. Branch trans-v2-readme, worktree .temp/wt/readme.
Status: DONE (2026-12-14 11:45 UTC). Root README rewritten (209 lines), example quick_start added, cudd-rs/README fixed.

## 2026-12-14 11:15 UTC: plan and sources
- Read HANDOFF, EXPERIMENT, VERIFICATION (a, b, c, d, e), bench/RESULTS (PERF3), C_DEFECTS changelog,
  upstream_reports/README + UPSTREAM_STATUS, MANAGER end of session, capi lib.rs/coverage.txt.
- coverage.py run now: total 1606/1672 rows (96.1%); per WP as in cudd-rs/README table.
- Disagreements (newer wins):
  - C defects: HANDOFF §1 and VERIFICATION (d) say 150 / 138 verified; C_DEFECTS changelog (CATFIX, later)
    says 160 / 154 verified, 2 source-only, 4 not reproduced; severity 16/47/97. Use 160.
  - upstream_reports/README says 16 high / 46 / 84 over 146 reports (after 24e5719); MANAGER 09:58 said 15/46/85.
    Not used in README.
  - capi: VERIFICATION §4 says 376 generated + 92 hand-written; capi/gen/coverage.txt says 375 + 93.
    README only uses 468/468.
  - EXPERIMENT line 4 "about 40 subagents" vs its "Agents and tokens": about 40 by 02:20 + about 15 after
    (+ ~10 fix-up rounds). README says "about 55". Main session 2026-12-13 16:20 to 12-14 06:33 UTC (~14 h);
    follow-up session from 08:45 (rename, upstream reports, catalogue fixes).
  - Old root README said 26 port bugs fixed + 5 pending; all 31 are merged (HANDOFF, VERIFICATION (c)).
- Plan: quick-start example as cudd/examples/quick_start.rs (same code as in README), build+run it;
  check C-ABI build commands; then cargo clean.

## 2026-12-14 11:45 UTC: done
- Root README.md rewritten (209 lines): pitch, one-sentence link to the 2025 attempt (`../../tree/main`), why C users
  care, quick start (code = cudd/examples/quick_start.rs, checked identical by diff), C-to-Rust table, C-ABI build/link
  and limits, honest status, C defects, build, repo map, license, issues.
- Checks run: `cargo run --example quick_start` (prints "majority: 5 nodes", 0.00 s debug); `cargo build -p cudd-rs
  --examples` 0 warnings; git-dependency snippet checked with a scratch crate against a file:// clone of this repo
  (branch trans-v2; no network); `cargo build --release -p cudd-capi` + `cc hello.c -I../src_c/cudd libcudd_capi.a -lm
  -lpthread -ldl` runs (3 nodes, CheckZeroRef 0). `cargo clean` done; scratch cleanup queued
  (review_queue/readme-scratch-cleanup.py).
- cudd-rs/README.md: quick-start toml now a git dependency (was `cudd-rs = "0.1"` "once published"); quick_start row in
  the examples table.
- C-ABI limits taken from capi/src/manual.rs (`unsupported`: user DD_AOP/DD_MAOP, user PrioritySelect, > 8 hooks,
  bddTransfer to the same manager, foreign MtrNode*; LdblCountMinterm x86-64 only) and lib.rs (fake DdNode pointers).
- Added a 4.0.0 status sentence from upstream_reports/UPSTREAM_STATUS.md (123 of 146 still present, 2 fixed), cited as a
  plain path, no link to the drafts.
- Left out: "smaller nodes" as the reason for lower memory (old README; not found in bench/RESULTS.md); claims that
  stale handles or double derefs panic (not established); per-severity counts (C_DEFECTS 16/47/97 vs
  upstream_reports index 16/46/84 disagree); token/budget figures.
- Note for the manager: cudd/Cargo.toml has `readme = "../README.md"`, so this root README becomes the crates.io page on
  publish; its relative links (../../tree/main, cudd-rs/...) will not resolve there.
