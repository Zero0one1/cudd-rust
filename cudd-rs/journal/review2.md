# review2 journal (adversarial review of published-doc CLAIMS)

Status line: reviewing claims in README.md, cudd-rs/{README,VERIFICATION,EXPERIMENT,C_DEFECTS}.md,
bench/RESULTS.md, cudd/src/lib.rs. Output: cudd-rs/CLAIMS_REVIEW.md + doc-only commits.

## 2026-12-14 03:59 UTC start
- Branch trans-v2-review2 was at synth 91e253d, which lacks C_DEFECTS.md and has the old root README.
  Merged trans-v2 (6c48614) into my branch (409d7da) to review the current versions of both.
- Plan: read docs, extract claims, check numbers against tests/scripts/reports; one fix commit per doc.

## 2026-12-14 04:06 UTC progress
- Re-ran: api/coverage.py (all package counts SUPPORTED), cargo test -p cudd (229 passed, 0 ignored,
  ~87 s test time + 54 s compile), cargo doc -p cudd (0 warnings), grep unsafe (cudd crate: none;
  capi: 1192 occurrences), test/ignore counts (workspace 381 #[test], 70 #[ignore], 69 in spec-vs-c).
- Fork re-ran 19 C reproducers (18 pass, 1 skipped CD-111) and recomputed bench geomeans.
- Commits: README.md (3a8899c, 09bc086), cudd-rs/README.md (1701ef7, c1b6729), EXPERIMENT.md (9906661),
  lib.rs (9b47577), C_DEFECTS.md (0d32eb6), bench/RESULTS.md (e133461).
- Early findings: difftest counters are soft after cache divergence (READMEs said strict); capi
  "drop-in, CUDD's own C test programs run unchanged" covers testextra/testobj/testmulti only;
  RESULTS headline 0.91/28 stale (0.93/52); "results and counters equal" false for image:40:gc;
  C_DEFECTS 111 vs 112 reproducers; spec3 tests marked unmerged but merged; cuddLCache/cuddRead
  listed under wrong packages. VERIFICATION.md review running in a fork.

## 2026-12-14 04:09 UTC done
- VERIFICATION.md reviewed (fork): soft rule is NOT shared by every difftest (only g1b, g5,
  minus_termination_g3; g3-odd/g1a-ADD-restrict/g4a use keys-dead; core/g1a/g2/g4b/g6 strict);
  Kani C=Rust is 10 bounded harnesses, not 12 "for all inputs"; spec/defects/P-14 merged; spec numbers
  433/127,997 quoted from REPORT total row, but its category rows sum to 432/127,357/Rust 55 (disputed).
- Commits: VERIFICATION.md (f1d0c87), README follow-ups (4cb84bc + g1a precision), CLAIMS_REVIEW.md (6fe5f61).
- 70 claim rows: SUPPORTED 23, OVERCLAIM 24, STALE 16, WRONG 6, UNSUPPORTED 1. All links resolve.
- cargo clean done. Nothing pushed.
