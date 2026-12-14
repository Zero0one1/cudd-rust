# Journal: analysis (FAILURE_ANALYSIS.md draft)

Task: write cudd-rs/FAILURE_ANALYSIS.md (DRAFT for author review): why the Nov 2025 attempt (branch
`main`, trans_rs/) failed, and what the 2026 trans-v2 run did differently and whether it worked.
Docs only, no builds. Worktree /utils/trans_proj/.temp/wt/analysis, branch trans-v2-analysis.
Sources: review.md, plan/, notes.txt, git log main; trans-v2-review2 (newest docs: EXPERIMENT,
VERIFICATION, CLAIMS_REVIEW, journals), trans-v2 MANAGER.md.

## 2026-12-14 04:19 UTC
Started. Read COMMON.md. Plan: (1) read 2025 sources, (2) read 2026 docs, (3) write draft, commit in steps.

## 2026-12-14 04:25 UTC
Read: review.md, notes.txt, plan/01 + 00, git log main (80 commits of the attempt + 3 from 2026), commit bodies
(f311322, 645a559, 1aaafe6, 4f552dd, 7a27ecd, 0f796af), REVIEW_s01 (deleted in dac1b04), trans-v2-review2
CLAIMS_REVIEW/EXPERIMENT/VERIFICATION(c)(e)(g), MANAGER.md (trans-v2 5ca2355), integrator journal.
New findings beyond review.md:
- bdd_cofactor's wrong body (ITE(x,f,0)) dates from 682fd8c (step 1) and git log -L shows no later change.
- src_c was not tracked in the repo until 093272c (11-18, submodule) / 3bbf8c0 (files); cloud sessions of
  11-17/11-18 morning (hooks, DDDMP, benches, Miri/fuzz, DDDMP binary 2fe7355) had no C source in their clone.
  Commit messages of those sessions cite no C file. Inferential: whether they fetched it is not recorded.
- Doc examples use three crate names (cudd::, cudd_rs:: x9, cudd_rust:: x2; added in 733e7b9 / 435a350).
- notes.txt review prompt: reviewer fixes its own findings then deletes them; "skip what has been reviewed".
- 2025 model: REVIEW_s01 says "Claude (Sonnet 4.5)"; 2026 is Opus 5.5 -> model and process are confounded.
- CLAIMS_REVIEW: 70 rows, 23 supported / 24 overclaim / 16 stale / 6 wrong / 1 unsupported; numbers from
  scripts held, quantifiers and adjectives did not.
Next: write FAILURE_ANALYSIS.md.

## 2026-12-14 04:30 UTC
Draft complete: cudd-rs/FAILURE_ANALYSIS.md (~440 lines), sections 1-5 plus scope/summary. Verified citations
against git (plan line numbers, 682fd8c bodies, CLAIMS_REVIEW counts 23/24/16/6/1, holds, P-ids). Softened
claims that over-reached (holds "real problem", spec-only catch rate, budget = ~50 points not 55%).
Not verified (quoted): 2025 oracle rates (review.md probe not re-run); post-02:20 audit bug counts (MANAGER
summaries); whether 2025 web sessions had the C source (inferred from tree). Status: done, awaiting author review.
