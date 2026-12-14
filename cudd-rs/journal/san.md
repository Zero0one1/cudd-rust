# san journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (20:30, 21:25, 21:45, 01:50 events),
verif-san/REPORT.md (written by the manager from the agent's text), PROGRESS.md (Integration log san,
Log) and `git log trans-v2-san`. No journal was kept. Times UTC.

## Role
Build C CUDD with ASan + UBSan and run all C-side harnesses (difftest, spec-vs-c, support-difftest,
upstream tests) against it; classify every report against the C-defect tally. A research data point:
sanitizers vs differential testing.

## Time span, branch, merge
- 20:32-21:25 label (240k tokens); commits 21:14-21:22. 7b33b9e merged a655fdc (21:27).
  A later side-finding commit 2e5b749 (21:22) is not on trans-v2.

## Numbers
- Upstream `make check` 30/30 PASS under the sanitizers; zero memory errors in the C test programs.
- 50 deduplicated sanitizer signatures; 22 distinct C defects.
- Every defect the sanitizers flagged under the harnesses was already known; 9 known defects show
  up only in unguarded probes (`known-defects.c`), because the harnesses skip UB inputs by design.

## Findings
- New: UB shifts behind the known Inequality/Disequality N=0 bug; `st_strhash` INT_MIN -> negative bin
  index -> heap overflow (a 6-char BLIF name crashes nanotrav). Port fix e6a6db0 by the integrator.
- Side finding: `lockstep_g1a_add_non_sim_interacting` fails at salt 1 also without sanitizers
  (cache-dependent C NonSimCompose); handed to the g1a agent (g1a-flake).

## Problems
- A duplicate SAN campaign kept running after the report; the manager stopped it with a reviewed
  script (manager-stop-san-leftovers.py, MANAGER 21:45). It also left a self-matching `pgrep` wait
  loop running for hours (MANAGER 01:50), which led to the COMMON.md timeout rule.

## Lessons (verif-san/REPORT.md)
- Sanitizers and differential testing barely overlap: differential harnesses guard against C UB, so
  they run clean exactly where ASan would flag; sanitizers cannot judge answers. Use both, and run
  probes without the guards.
