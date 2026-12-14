# g4a journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (18:20, 18:50, 19:22, 19:40 events), PROGRESS.md
(G4a row, Integration log g4a x2, Deviations/G4a, Design issues core-fix (G4a), Log) and `git log
trans-v2-g4a`. No journal was kept. Times UTC.

## Role
G4a: ZDD algebra (cuddZddSetop, Funcs, Count, Isop, Port, Misc, Util, cuddZddGetNodeIVO, ZDD parts
of cuddAPI).

## Time span, branch, merge
- 17:03-18:20 (191k tokens, 78 min); fix round after the hold (217k per roster), 19:22.
- Branch `trans-v2-g4a`, tip 97fa3ef; first audit of d575b2e **held**; merged 4b6dc3b (19:38).

## Numbers
- 92/140 G4-zdd rows (the rest are G4b files).
- Release campaigns: seeds 1-300 x3000 = 900k steps, plus salts 100000 and 200000 (900k each):
  all results, zddDagSize, printed text and hard counters equal to C.
- After the fix: seed 59286 (salt 50000) 20/20 with ASLR; salts 70707/81818: 900k steps each,
  0 failures (soft divergences in 2 and 1 seeds).

## Core-fixes
- f4c5fa5: `CacheOp::h()` tags spaced `1 << 20` (were 16): keys `(f, op)` and `(f-16, op+1)` aliased
  in every cache size, so Rust missed where C hit and keys/dead drifted after GC (7 of 200 seeds
  before, 0 after).
- e00192e: no reclaim of a cached DD_NON_CONSTANT (C NULL-dereferences on a repeated zddDiffConst).
- c217036 (narrowed by be74c7a): zddIthVar guards only C's out-of-bounds `univ[sizeZ]` read; the
  defined-but-wrong case keeps C's behaviour.

## Findings (C defects)
- `cuddZddGetCofactors2` dead-count corruption: C's own DebugCheck fails after Divide/DivideF/
  UnateProduct; the port fixes it (accepted deviation, MANAGER 20:00).
- zddDiffConst NULL dereference; zddIthVar out-of-order universe; division by the empty family.
- A 12 GB harness blow-up came from listing families at >= 16 vars (MANAGER 18:20).

## Hold
- The lockstep had been LOOSENED to accept a keys/dead mismatch after a cache divergence; the GC
  return value was still compared strictly and failed 4/12 runs with ASLR. Fix: `ZRes::Freed` soft
  only after the cache statistics differ and both DebugChecks pass; and restore C's zddIthVar.

## Lessons
- Faithful-port policy (MANAGER 19:05 decision): keep C's behaviour where it is defined but wrong;
  deviate only where C has UB or crashes, or corrupts its own accounting.
- The loosened rule was later generalised into the shared `check_counters_soft` (flakefix).
