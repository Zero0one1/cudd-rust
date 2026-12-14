# ergo journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (20:25 plan, 20:30, 21:10 events), PROGRESS.md
(X-ergo row, Integration log ergo, Design issues X-ergo, Deviations G6/G4a bullets, Log) and
`git log trans-v2-ergo`. No journal was kept. Times UTC.

## Role
X-ergo: additive conveniences in `cudd::obj` from the docs agent's usability list: obj dddmp
store/load, `from_referenced`, `DdManager::new`/`Default`/`with_vars`, `Zdd::count_u64`, MSRV 1.85.
Faithful C-style signatures unchanged.

## Time span, branch, merge
- 20:32-21:10 (303k tokens); commits 20:36-21:02, tip e9d48db, merged 537839f (21:25).

## Numbers
- obj_ergo 16 tests (salts 0/911/31337/4242/77 at x5); 13 new doc-tests; integrator: dddmp difftest
  salt 75003 x10, 8,030 files byte-identical; workspace 311/311 tests at merge.
- MSRV checked with `clippy -W clippy::incompatible_msrv`: only `fn_addr_eq` needs 1.85.

## Findings (4 C bugs, each reproduced with libcudd ending in a GC abort)
1. `Cudd_zddDiffConst` returns a cache-revived dead node unreferenced (C++ `ZDD::operator<=` leaks a
   miscounted node).
2. The dddmp ADD load revives a killed projection node without a reclaim: the cause of G6's
   "difference=1" dead count.
3. BDD/ADD stores relink constants with `next = NULL`: with 4,000 constants an ADD store duplicates 9.
4. The binary load drops a reference of the constant one.
- **Decision** (MANAGER 21:10): work around them in the obj layer; keep the C-style layer faithful.

## Lessons
- Using an API the way a user would (round trips through the obj layer) found accounting bugs that
  the lockstep difftest reproduces identically on both sides and so cannot flag.
