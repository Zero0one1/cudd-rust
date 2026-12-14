# verif journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (18:12, 19:22, 20:30, 21:45, 22:20 events),
verif/REPORT.md (written by the manager from the agent's text), PROGRESS.md (VERIF-1 row, Integration
log verif, Design issues, Log) and `git log trans-v2-verif`. No journal was kept. Times UTC.

## Role
VERIF-1: Kani bounded proofs (Kani 0.68 / CBMC 6.11): handle algebra, hash bounds, unique-table
canonicity, ITE correctness, refcount safety; stretch goal C-vs-Rust equivalence through `-Z c-ffi`.

## Time span, branch, merge
- 18:12-22:20 (293k tokens, about 4 h); long CBMC runs (e.g. "quiet for 64 min", MANAGER 19:10).
  Checkpoints 87c9dfc, c6b1162, cc28f2d. Tip 9c90bae, merged c6f272e (22:20).

## Numbers
- 12 Rust-only harnesses proven for all inputs (handles, hash bounds, rehash split law, cache-key
  injectivity, distinct tags), 7-24 s each.
- 12 C-vs-Rust harnesses proven: ddHash x2, both cache slots, `Cudd_Prime` for p < 2^8,
  Apa add/subtract/compare/shift/power-of-two (2-digit numbers).
- Intractable: Apa division equivalence (20 min timeout); concrete `Cudd_Init` needs 213 s / 3.7 GB
  with workarounds; one symbolic `cuddUniqueInter` step exceeds 8 GiB, so the canonicity, ITE and
  GC harnesses (written) are recorded as out of reach.

## Findings (2 C defects, pinned in `verif_c_defects.rs`)
- `Cudd_Prime` 32-bit `i*i` wrap: `Cudd_Prime(4294967291) == 1` (found by review while writing the harness).
- `Cudd_ApaIntDivision` divides through double: `0xfffffffe_ffffffff / 0xffffffff` gives q = 0
  (Kani produced the counterexample class).
- No port-specific defect found.

## Kani-only hook
- `DD_MEM_CHUNK = 16` under `cfg(kani)` (1022 otherwise).

## Lessons
- Pure kernels prove in seconds; division does not scale; the full manager is the wall (Vec heap and
  field sensitivity). Prove an abstract model and refine to it; use exhaustive concrete testing for small n.
