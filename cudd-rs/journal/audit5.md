# AUDIT5 journal (append-only)

Role: line-by-line C vs Rust audit of G5 (cuddApprox, SubsetHB, SubsetSP, Decomp, Split,
Export, Priority, Apa printing/counting, ZddUtil export) and G6 (dddmp/), hunting rare-path
divergences. Worktree .temp/wt/audit5, branch trans-v2-audit5. Scratch .temp/scratch-audit5/.
Status line (keep current): STARTED, G5 audit in progress.

## 2026-12-14 02:18 UTC
Plan: G5 first (priority order of brief), then G6. For each suspected divergence a minimal
lockstep test in difftest/tests/audit5_*.rs; fixes as `core-fix:` commits. PROGRESS.md and
C_DEFECTS.md read only at the end.
