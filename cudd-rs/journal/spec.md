# spec / spec2 journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (roster rows spec and spec2; events 18:33-20:10),
PROGRESS.md (V-spec row, Integration log for spec, spec2, g1a-r+spec2; Log), spec/REPORT.md and
`git log trans-v2-spec trans-v2-spec2`. Neither agent kept a journal; spec3 has its own
(`journal/spec3.md` on trans-v2-spec3). Times UTC.

## Role
Executable specification of CUDD 3.0 from the documentation (crate `spec`, no CUDD dependency:
truth tables, ADD value vectors, ZDD set families) and the conformance runner `spec-vs-c` with
implementations for C (FFI) and the Rust port.

## Time span, branches, merges
- spec: launched 16:30. **Stalled**: no file writes after 16:58, no processes, 7.3k lines
  uncommitted. Stopped at 18:32 (MANAGER 18:33).
- spec2: a new agent on the same worktree, 18:33-19:50 (MANAGER roster about 1M tokens in total;
  first report 268k tokens, 21 min). It salvaged the uncommitted work (50d031b, ceea906 at
  18:31-18:32), added the Rust `DdImpl`, AMBIGUITIES.md and the side-by-side gate.
- Merges: spec cc30c4d as 073189f (19:00); spec2 acb815e as 8447a9d (19:13); spec2 d0a97e7 with
  g1a-r as 6c896d6 (20:09).

## Numbers
- 233 spec items quoting a C doc (60 relations) covering 228 `Cudd_*` names; AMBIGUITIES.md 122
  entries, 21 open (spec/REPORT.md §1-2).
- Default run: 272 names / 92,015 cases; C fails 35 names, Rust 33. Seed 7 x 300 cases: 680,389
  cases per side (spec/REPORT.md §3.1).
- C and Rust differ on 4 items: cof_minterm, zdd_divide, zdd_divide_f fail only in C (C bugs the
  port fixes); zdd_vars_from_bdd_vars failed only in Rust (port gap, G4b stub; closed by G4b).

## Findings
- **Port bug**: `Cudd_bddIsVar(!x)` returned 1 (C returns 0 via UB, doc says 0). Fixed by corefix2
  (5893b33). The first port bug found by a non-differential method.
- **Port gap**: `zdd_vars_from_bdd_vars` (TODO(G4b) placeholder returning 0), found independently of
  nanotrav golden tests (MANAGER 20:00: "two independent methods found the same gap").
- About 24 C-vs-doc violations (MANAGER 18:55), e.g. Inequality N=0, `*Limit` at UINT_MAX, NPAnd,
  SubsetWithMaskVars index, MatrixMultiply/RoundOff/EqualSupNorm cache keys, zddDagSize terminals,
  ShortPaths hardlimit.
- Method comparison: the spec finds doc violations shared by C and the port, which a faithful-port
  difftest can never see; the difftest finds memory/UB bugs the spec misses.

## Problems
- The stall went unnoticed for about 1.5 h (no checkpoint commits).
- The subagent harness forbids subagents to write report files; the manager wrote spec/REPORT.md
  from the agent's text (cc30c4d, later acb815e/d0a97e7 updates).

## Lessons (MANAGER 18:33, 19:05)
- Watch for agents with no commits or file writes for 30+ minutes; require checkpoint commits.
- Ask subagents for report content in their reply and have the manager write the file.
