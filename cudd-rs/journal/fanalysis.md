# Journal: FANALYSIS (FAILURE_ANALYSIS.md revision)

Task: revise `cudd-rs/FAILURE_ANALYSIS.md` to add "Causes by dimension" (agent harness, task design,
workflow design, task validation / definition of done, other), refresh stale numbers against HANDOFF.md
and the source docs, and update Summary, Ranking (2.12), Lessons (§5). Brief:
`.temp/briefs/FANALYSIS.md`. Branch `trans-v2-fanalysis`. Documents only.

Status: done (revision committed on trans-v2-fanalysis; see the last entry).

## 2026-12-14 09:00 UTC
- Read brief, COMMON.md, the draft (439 lines). Plan: gather 2025 evidence from origin/main (notes.txt,
  PR merges, branch names, C source dates, self-approval), 2026 evidence from MANAGER.md, HANDOFF.md,
  process/, EXPERIMENT.md, journals; check numbers for §4; then write the new section and commit.

## 2026-12-14 09:05 UTC: evidence gathered (checked against git and docs)
- 2025 harness: 12 commits on 11-12 authored by the user's identity (local sessions); 40 commits on main
  plus 6 on the unmerged branch authored "Claude <noreply@anthropic.com>" on `claude/<slug>-<24-char id>`
  branches, all merged through GitHub PRs (committer GitHub). 23 PRs; merge latency recomputed from git:
  median 13 min, 11 of 23 within 8 min, 5 waited >= 1 h (matches review.md §3.1).
- src_c: absent from the tree until 093272c (gitlink, 11-18 06:06), still a gitlink at 2372e7d, files
  only at 3bbf8c0 (10:53). After that, 0 of 30 later agent commits (main + unmerged branch) add lines
  citing C files, except the v0.3.0 plan 64bb459 (5 lines). 66d1e93 still estimated "400+" C functions.
- notes.txt history: the "fix, then remove fixed issues, skip reviewed" review prompt dates from
  0e5e929 (11-17 12:02 UTC). 11-12 reviews used "write a new md file, don't fix". Draft §2.1 overstated
  its reach. Under the new prompt one review session ran (PR #5, branch review-translation-issues-017q),
  and it only rewrote the benchmarks (73125df); CURRENT_REVIEW_RESULT.md never existed. 0 of the last
  18 PR branches are reviews.
- notes.txt 11-12 session notes recorded "KNOWN ISSUE (Critical): separate nodes for 0 and 1
  terminals ... should use ... ZERO as complement". 477e872 (first web session) "fixed" it inside
  DDDMP with a private "T 0 0 0" encoding; the user's 17fdc9d deleted the notes.
- 9278779 plan says "Awaiting Approval ... Get user approval"; PR #17 merged 18:21 UTC; new session's
  4f552dd "Approve" at 18:25. Whether the user chose the option in the prompt is unrecorded.
- No CI, no CLAUDE.md, no .github in the 2025 tree.
- 2026: about 70 merge commits into trans-v2; holds from MANAGER: support, g6, g4a, flakefix, g3fix x2,
  panic, stress, objcontract = 9 holds on 8 branches (plus usable and panic dropped from stacks).
- Numbers for §4: 31 port-bug rows P-01..P-31, all merged (e0db32f, 4106efc, 74c0ec6 are ancestors of
  HEAD). VERIFICATION.md §(c) summary still says 5 pending (stale; not mine to edit). C defects 150
  (138 verified); summary-table tally: 79 "kept faithful" + a few variants, 27 defined-for-UB, 26 fixed.
  CLAIMS_REVIEW 70 rows: 23/24/16/6/1 (checked).
- Plan: add new §4 "Causes by dimension", renumber risks to §5 and lessons to §6; correct §2.1; refresh
  §3.1 holds row, §3.2 counts, §3.3 f, risks; revise Summary, 2.12, lessons.

## 2026-12-14 09:09 UTC: revision written
- Added §4 "Causes by dimension" (4.1 harness, 4.2 task design, 4.3 workflow, 4.4 task validation,
  4.5 other, 4.6 summary table); old §4 risks is now §5, lessons §6 (+5 lessons, 12-16).
- Corrections to the first draft: §2.1 (fix-and-delete review prompt only from 11-17 12:02; governed at
  most one session, which left no review record); §2.7 ("Issues don't include warnings" postdates the
  f5ed821 rename, so it did not license it); §1.1/§2.7 approvals (human choice possibly relayed, unrecorded).
- Refreshed: scope (session end, all merged), holds (9 on 8 branches, ~70 merges), port bugs (31 rows,
  all merged), second-round results, C defects (150, ~80 kept faithfully), budget (64%), ~55 agents.
- Status: done apart from the final read-through and commit.
