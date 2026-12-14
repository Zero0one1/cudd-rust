# review journal (back-filled by SYNTH from MANAGER/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (20:55, 21:30 events), `../review.md` (repo root)
and git (40ab3bf). The worktree `.temp/wt/review` (branch trans-v2-review) was read-only; the agent
returned text and the manager saved it. No journal was kept. Times UTC.

## Role
Objective review of the 2025 autonomous translation (`trans_rs`), paused by the user earlier "to
translate first"; run at low priority once spare budget existed.

## Time span
- Launched 20:56 (MANAGER roster; event 20:55). Measurements 20:55-21:10, review 21:00-21:15
  (review.md §1). 246k tokens. Saved as review.md in 40ab3bf (21:18).

## Numbers (review.md §2, §5)
- Independent truth-table oracle, 3,000 instances, 5 vars: cofactor wrong 88%, compose 86%,
  count_minterm 90%, exist 40%; get_one_assignment loops forever on 40%; isop panics 8.7%.
- Canonicity census: 863 of 9,451 functions have more than one representation.
- 240 tests pass, but none checks exist/forall/cofactor/compose/...; 17 property tests ignore their seed.
- 18,447 Markdown lines vs 17,232 Rust lines added; self-reviews went from A- to A+; 23 PRs merged
  with a median latency of 13 minutes.

## Findings
- **Correction of the manager**: constrain, restrict, and_abstract and xor_exist_abstract do NOT hang;
  the 2026 probe labelled only some calls, and an unlabelled get_one_assignment loop was blamed on the
  last labelled op. DESIGN.md, MANAGER.md lessons and memory were corrected (MANAGER 21:30).
- Weaknesses of the 2026 attempt (§9): equal to C is not correct; flaky harnesses and soft rules;
  silent placeholders slipped through package gates; coordination costs; not independent of the model family.

## Lessons (review.md §8)
- Without an external oracle, more agent sessions produce more features and Markdown, not correctness.
- Label every call in a probe; classify hangs by RSS (flat = loop).
