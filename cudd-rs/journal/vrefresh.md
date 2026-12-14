# Journal: VREFRESH (refresh stale "pending/unmerged" markers in VERIFICATION.md, EXPERIMENT.md, README.md)

**Status:** DONE (commits 304baec, 6582e47; not pushed). Branch trans-v2-vrefresh (from trans-v2 2720c14), worktree .temp/wt/vrefresh.
Docs only. Sources: `git log --merges --first-parent trans-v2`, HANDOFF §1, MANAGER events to 06:35,
PROGRESS Integration log (stacks 2-6), verif-sweep/REPORT.md, verif/MUTATION_REPORT.md (Round 2),
bench/RESULTS.md (PERF3), journal/appdiff.md and PROGRESS "V-appdiff".

## Entries (append only)

### 2026-12-14 09:12 UTC - plan
- Merge commits on trans-v2: panic+usable via objfix 8fcd772 (stack 6; checked: 74c0ec6, 7f76f71,
  e0db32f, e3b9c22, b0e6cb5, fc1972e are not in 8fcd772^1); appdiff c83596b (4106efc); mut2 9dafa9d;
  sweep a938d5b (39c1d4e); meta 9377b2d; perf3 cf5f111; defects2 81b1b7c; synth 25dd74e; spec4 31f83d6;
  stress2 92f1049; meta2 ab918c8; defects3 d6ea3e6; docs2 e9ebf06; auditb2 b7172ad; analysis 19c2512.
- Findings while checking: verif-sweep/REPORT.md round 3 says "75 x 5 + 24 x rust_port | 398" but
  the matrix has 23 rust_port runs (375 + 23 = 398); quote 398/397/1 and note the discrepancy.
### 2026-12-14 09:16 UTC - done
- VERIFICATION.md (commit 304baec): intro + inputs table (3 rows rewritten, 3 rows added for stacks
  4-6), §1 soft-counter scope (2 places), §5 spec4, §10 appdiff header + final numbers, §11 AUDITB2
  paragraph added, §15 panic header + merge note, §17 PERF3, §18 intro/META/MUT2/SWEEP round 3/USABLE,
  table (c) P-15/16/17/30/31 + P-32 placeholder dropped + summary, (d) defects2, (e) risks 5/7/9/12,
  (f) test counts + entry-point list, (g) lesson 9 pointer.
- EXPERIMENT.md: 5 timeline rows (stacks 3-6, mut2), final usage 64%, PENDING_FIXES final snapshot.
- README.md: soft rule (no more keys - dead), PERF3 0.92 / 40-45%, last full test run counts.
- Not recorded anywhere: ignored-test count of the stack-6 workspace gate; coverage after COV round 2.
- Source inconsistency noted, not fixed: verif-sweep/REPORT.md round 3 says 24 rust_port runs in text,
  23 in its matrix (total 398 matches 23).
- APPDIFF PROGRESS row categories sum to 13,745 of 13,753; the 8 are presumably the recheck passes.
- No builds run (docs only).
