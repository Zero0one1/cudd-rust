# apimap journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (16:52, 17:05, 16:58 events), PROGRESS.md
(Integration log) and `git log trans-v2-apimap`. The agent kept no journal. Times UTC.

## Role
API inventory of CUDD 3.0: a machine-readable map of every C function (public, internal, static),
its file, line, signature, call dependencies, port order and work package; plus `coverage.py`, which
counts `#[doc(alias)]` matches in the Rust port.

## Time span, branch, merges
- 16:30-16:52 (225k tokens, 23 min). Resumed briefly to fix coverage.py undercounting (MANAGER 17:05).
- Branch `trans-v2-apimap`, 3 commits 16:49-16:58, tip 4080005.
- Merged twice: c6d084b (16:55, the inventory) and bb87ded (17:04, coverage.py fix).

## Numbers
- 1,176 C functions, 603 public (MANAGER 16:52); api_map.csv has 1,907 rows including C++ cuddObj
  rows (PROGRESS Integration log). 5 random rows checked by the integrator against src_c.
- coverage.py fix: P0-support went from 102/139 (undercount) to 130/139.

## Plan changes it caused (MANAGER 16:52)
- cuddLCache moved to P0-core; G4 split into G4a (ZDD algebra) and G4b (ZDD reordering, after G2);
  cuddLevelQ to G5; new work package X-cpp (cuddObj port = the RAII layer).
- Hazards to brief every porter on: `util_qsort` tie order, the `Cudd_Random` sequence,
  pointer-order swaps (`if f > g`), address-dependent printing.

## Problems
- coverage.py missed multi-alias attributes and items whose Rust name equals the C name.
- Later known limits: X-cpp rows whose names contain spaces cannot be matched (41 rows, PROGRESS
  X-cpp update); rows 560-561 name non-existent local-cache list functions (integrator note).

## Lessons
- A generated inventory gave a true denominator (the 2025 attempt guessed "400+ functions").
