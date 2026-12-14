# Agent RENAME journal

Task: rename package `cudd` (cudd-rs/cudd) to `cudd-rs` for crates.io; the lib (crate) name stays `cudd`.
Status: done, committed on trans-v2-rename (worktree .temp/wt/rename). Nothing pending.

## 2026-12-14 09:03 UTC: rename done
- `cargo search cudd-rs --limit 5` lists only `cudd = "0.1.4"` (an unrelated crate), so `cudd-rs` is free.
- cudd/Cargo.toml: `name = "cudd-rs"` plus `[lib] name = "cudd"`; self dev-dependency and all
  dependents (spec-vs-c, ctests, support-difftest, nanotrav, bench, difftest x2, capi, verif,
  verif-deduct/kani) use `cudd = { package = "cudd-rs", path = ... }`. Cargo.lock files updated.
- Docs/scripts: `-p cudd` -> `-p cudd-rs` in README.md, cudd-rs/README.md (plus a `cudd-rs = "0.1"`
  snippet and a note that the lib name is `cudd`), VERIFICATION.md, process/AGENT_BRIEF_COMMON.md,
  cudd/src/verif_kani.rs (doc comment), verif/run_kani.sh, verif/harness/{mutrun,mutrun2,rerun,survivors,validate}.py.
  The harness scripts key test binaries on directory and target names, which did not change.
- Left as history: PROGRESS.md, journal/, MANAGER.md, CLAIMS_REVIEW.md, bench/RESULTS.md (its
  "Method" sections record the gates the perf commits ran). GETTING_STARTED.md (`cudd = "0.1"`)
  documents the discontinued trans_rs crate, a different package, so it was left alone. HANDOFF.md
  has no `-p cudd` commands.
- Gates: `cargo build --workspace` 0 warnings; `cargo doc --workspace --no-deps` 0 warnings;
  `cargo test -p cudd-rs` 43 test binaries, 343 passed (59 doc-tests), 0 failed, 3 ignored (pre-existing);
  `cargo test -p cudd-capi` 5 passed; `cargo publish --dry-run -p cudd-rs --allow-dirty` packaged
  130 files (488 KiB compressed) and verified. Its 38 "ignoring test ... not included in the
  published package" warnings come from the existing `exclude = ["tests/"]`, not from the rename.
  `cargo metadata` resolves in verif-deduct/kani and verif (both standalone).
