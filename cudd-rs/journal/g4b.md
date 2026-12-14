# g4b journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (18:15, 19:50, 20:40, 21:00, 21:45 events),
PROGRESS.md (G4b row, Integration log g4b, Deviations/G4b, Log) and `git log trans-v2-g4b`.
No journal was kept. Times UTC.

## Role
G4b: ZDD reordering (cuddZddReord, cuddZddGroup, cuddZddLin, cuddZddSymm) and the
existing-ZDD-variables branch of `Cudd_zddVarsFromBddVars` (the zddShuffleHeap path).

## Time span, branch, merge
- 18:15-21:00 (330k tokens, 2.7 h). Branched from g2; merged g4a and trans-v2 during the work.
- Tip 4ee7311, merged daad4fe (21:18) with integrator follow-ups 3d20847 and 39883ef.

## Numbers
- 52/52 rows of the four files; G4-zdd 140/140: **every CUDD package ported** (MANAGER 21:00).
- Lockstep: seeds 1-1000 x400 (99,528 reorder ops, 2.08M ZDD comparisons) and 900001-900400 x1000
  (158,792 reorder ops, 3.90M ZDD comparisons): 0 failures. Integrator: 179k reorder ops, 2.9M ZDD
  comparisons, 0 failures.
- 5 of 5 injected mutants caught (util_qsort, univ update, symmetric sifting bound, linear undo
  threshold, memused wrap); integrator's own mutant caught in 3 of the first 18 seeds.

## Findings (C misbehaviours; the generator avoids them, each confirmed on the C side)
- zddShuffleHeap ignores the group tree; ZDD reordering never calls Mtr_ReorderGroups, so later
  group sifting can loop forever; Mtr_MakeGroup accepts partial overlaps.
- RANDOM_PIVOT lacks `+ lower`; SymmSiftConv reads stale `var[]` entries (hangs).
- zddIthVar under autodyn builds illegal ZDDs; cover ops need paired levels; memused wrap in
  zddReorderPostprocess (kept).

## The placeholder story
- Before G4b, a `TODO(G4b)` path in zddVarsFromBddVars returned 0 quietly, and the core stub
  `cuddZddTreeSifting` returned 1 (a silent no-op). Detected 4 ways before G4b landed: nanotrav
  golden (C17/s641 ISOP test), spec conformance (Rust-only failure), testobj (xcpp2), and the C-ABI
  programs (t_zddreord). MANAGER Lessons: placeholders must fail loudly.

## Lessons
- Long ports benefit from an early branch base (from g2) but need repeated merges to see the real
  neighbours; the zddShuffleHeap path could only be tested once G4a was in.
