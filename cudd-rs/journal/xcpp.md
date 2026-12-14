# xcpp journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (18:12, 18:45, 18:55, 19:40, 20:05 events),
PROGRESS.md (X-cpp rows, Integration log xcpp/xcpp2, Deviations/X-cpp) and git
(`trans-v2-xcpp`, `-xcpp2`). No journal was kept. Times UTC.

## Role
X-cpp: port of cuddObj (C++ wrapper) as the RAII Rust API `cudd::obj`, examples, README "Using cudd-rs".
Resumed as xcpp2 after G4a/G5 merged.

## Time span, branches, merges
- 18:12-18:45 (104k tokens, 33 min). 8988375 merged 8c5aea5 (19:03) on VERIFIER-2's READY verdict.
- xcpp2 19:40-20:05 (efdbabb), merged a3f86cb (20:22).

## Numbers
- 410/496 C++ rows first; 486/496 after xcpp2 (41 unmatchable by coverage.py, 6 not ported on purpose,
  4 pending G4b/addRestrict, later done by the integrator and capi2).
- testobj: 209/602 filtered lines first; all 602 after xcpp2 (176 in a fresh manager until G4b).
  testmulti equals multi.out byte for byte. obj_refcount 12 then 20 tests.

## Findings
- C's test_obj sed filter is invalid, so the C test always passes.
- C's CheckKeys fails after its own out-of-memory test.
- C++ bugs fixed in the port: `Cudd::Xeqy` passes x twice; IteConstant/EvalConst wrap DD_NON_CONSTANT.
- `Cudd_SplitSet` leaks refs (53 of 2000 libcudd calls).
- Verifier issues fixed in xcpp2: callback panic leaking refs, clone while borrowed; Rc cycles documented.

## Lessons
- Re-running the upstream C++ test with a corrected filter found that the upstream harness never compared.
