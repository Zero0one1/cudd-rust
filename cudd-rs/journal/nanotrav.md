# nanotrav journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (16:58, 17:40, 18:50, 19:00, 19:50, 21:55
events), PROGRESS.md (G7-apps row, "nanotrav golden tests", Integration log nanotrav, Log) and
`git log trans-v2-nanotrav`. No journal was kept. Times UTC.

## Role
G7: port of the nanotrav application (8 C files) and its golden tests, the end-to-end gate.

## Time span, branch, merge
- Launched 16:58; stage 1 (BLIF parser, options) before the core existed; stage 2 paused at 17:40
  (241k tokens); resumed 18:50, 19:40, 21:45 after each package merge. Roster: 366k tokens.
- Tip 12f3d5f, merged 971d662 (21:35).

## Numbers
- Stage 1: 486/486 runs identical to the C binary (stdout, stderr, exit status).
- Golden: 1/13 at 17:40 (81 "unimplemented" stand-ins), 11/13 at 19:00, 13/13 after G4b
  (12f3d5f). The same runner passes 13/13 on the C binary.
- Beyond the filter: full `-p 1` output identical except times, process statistics and documented
  address-dependent soft counters; all hard counters match on all 13 circuits.

## Findings
- **Port gap**: C17 and s641 failed at the ISOP test because `zddVarsFromBddVars` had a `TODO(G4b)`
  placeholder that returned 0 quietly (first of 4 detections).
- Stand-in shadowing: a `&mut self` trait stand-in is chosen over a `&self` inherent method, so old
  stand-ins compiled and ran after the real functions merged.
- C defects: NULL dereferences in nanotrav itself (missing second network, unchecked results),
  `Ntr_maximum01Flow` out-of-bounds write, `ntrPartCompare` sorts by pointer.
- Merge audit: found that the g7tests merge had dropped 18 G4a lines from PROGRESS.md and restored them.

## Lessons
- Golden outputs of a real application are the end-to-end gate that catches silent placeholders.
- Placeholders must fail loudly; delete stand-ins as soon as the real function lands.
