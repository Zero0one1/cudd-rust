# Journal: agent README (landing README for trans-v2)

What: rewrite the root README.md (GitHub landing page) for C CUDD users, fix contradictions in
cudd-rs/README.md. Brief: .temp/briefs/README_LANDING.md. Branch trans-v2-readme, worktree .temp/wt/readme.
Status line (updated at the end): see the last entry.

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
