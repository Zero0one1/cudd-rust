# DOCS3 journal

Task: README + VERIFICATION.md improvements after the branch rename (brief .temp/briefs/DOCS3.md).
Worktree .temp/wt/docs3, branch trans-v2-docs3. Status: finished (commits f73a80f README, 9875860 branch-rename docs, 5d31716 VERIFICATION matrix).

Mon Dec 14 12:21:38 UTC 2026
- plan: README (attempt-2025 link, branch main, drop counts, verify note, LOC table), branch renames in current docs, VERIFICATION matrix.

Mon Dec 14 12:30:09 UTC 2026
- done: README (f73a80f: attempt-2025 link, branch main, verify note, LOC table via new cudd-rs/api/loc.py, upstream counts dropped, repo map); branch-rename docs (9875860). LOC: C 70,450 code lines (library 58,053), Rust 133,681 (library 46,126; capi 3,382; tests+verif 69,674). The '71k' = cloc code lines of all src_c (70,450); 114,583 physical (MANAGER 02:50). Next: methods x components matrix in VERIFICATION.md.

Mon Dec 14 12:32:22 UTC 2026
- done: methods x components matrix in VERIFICATION.md (11 rows x 14 columns, legend ●/◐/○, notes per column; anchors checked against GitHub slug rules). Unsure cells: obj Oracle ◐ (Rust-only obj tests), ZDD/approx Golden ◐, core Meta ◐, support Spec ◐ (mtrGroup only), reordering/support Audit '1+', nanotrav/obj San ○ (make check under ASan). No cargo build needed (no doc code changed). Status: finished.
