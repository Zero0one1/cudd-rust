# integrator journal (back-filled by SYNTH from MANAGER/PROGRESS/git)

Back-filled by SYNTH on 2026-12-14 from MANAGER.md (roster; events 17:05-02:00), PROGRESS.md
(the whole "Integration log", which the integrator wrote) and the first-parent history of trans-v2.
The integrator kept no journal of its own; its Integration-log entries play that role. Times UTC.

## Role
Independent verifier and merger (a single agent, reused, launched 16:51). For each branch:
re-run the author's gates on the branch and on the trial-merged tree with **fresh salts**, review
the code against C where needed, probe C itself (gdb, valgrind, objdump), then merge into trans-v2,
write the Integration-log entry and push. It never accepted a package on its author's report.

## Merges (first-parent merges of trans-v2, git times)
c6d084b apimap 16:55 · 02a90a8 support 17:03 · bb87ded apimap fix 17:04 · 2464c89 core 17:35 ·
1be78cb g1a 17:42 · 244e134 g3 17:48 · a7262ac g1b 18:06 · 649b9ab g1a ADD 18:11 · 9702ea9 g2 18:19 ·
d7cda5a corefix1 18:35 · 803e836 g5 18:43 · 67fdc4f corefix2 18:50 · 5ba95d8 g6 18:54 ·
073189f spec 19:00 · 8c5aea5 xcpp 19:03 · 8447a9d spec2 19:13 · 4b6dc3b g4a 19:38 · 5f8783b perf 20:03 ·
8051edd g1a-r + 6c896d6 spec2 20:09 · 3dedfcb g7tests 20:17 · a3f86cb xcpp2 20:22 · ef8c6b9 docs 20:34 ·
71bbf13 capi 20:41 · daad4fe g4b 21:18 · 537839f ergo 21:25 · a655fdc san 21:27 · 035b368 capi2 21:32 ·
971d662 nanotrav 21:35 · 07cd014 mut 21:35 · 91c8bd3 g1a-flake 21:42 · 428e9f4 flakefix 22:15 ·
c6f272e verif 22:20 · d90c060 g1b-flake 22:29 · a7fd7a3 g3fix 22:35 · 7f44416 perf2 23:01 ·
08e76c6 gaps 01:42 (14 Dec). That is 37 merges up to 01:42; tests grew from 29 (support) to 345.

## Holds (each found something the author's gates missed)
- support 7e93ef0: C `Mtr_ReadGroups` UB found with fresh salt 1 (case 1046).
- g6 0cae451: two harness defects at fresh salts (CNF root check ignoring a documented C bug; an
  unguarded C abort in DisplayBinary).
- g4a d575b2e: a flaky GC return-value comparison after cache divergence (seed 59286 fails 4/12
  with ASLR, 0/12 with `setarch -R`); also asked to restore C's defined-but-wrong zddIthVar case.
- flakefix 4cf7c2c: `keys - dead` is not a live measure (GC timing); use `Cudd_CheckZeroRef`.
- g3fix 5e4a7df: the fix changed behaviour where C is defined; 93c7030: its new test compared
  address-dependent counters strictly (salt 79003 case 1509).

## Own fixes and checks
- Adversarial canonicity test on core (625,205 handle-equality checks), a seeded unique-table mutation.
- Probes of C: objdump of the Mtr_ReadGroups check, valgrind for the essent/CofMinterm UB, gdb for
  cuddExact, the g4b generator restrictions rebuilt and re-run (probe_mtr, probe_ithvar, probe_cover,
  probe_lin).
- Leak injections to validate soft rules: flakefix (missing deref in cuddCProjectionRecur, caught
  3/5), g1b-flake (constant pinning cannot hide a leak), gaps (cuddBddAndRecur leak caught only by
  fault_injection: a real gap closed).
- Integration fixes: a9d18f8 (testdddmp path length), 4d16555 (obj Add::restrict), 3d20847 + 39883ef
  (testobj in sequence, rustdoc 0 warnings), 00ebe23 (g4b shrink test seeds), e6a6db0 (st_strhash
  core-fix from SAN), cd6ac49 (gaps x g3fix semantic conflict), rustdoc link fixes 1347952, 8d2c75b, 176beb2.
- PROGRESS audit: all 64 merges checked for dropped lines (`.temp/integrator/audit/loss2.py`); only
  the 18 G4a design-issue lines were lost (in g7tests' 959e818, merged as 3dedfcb), restored by nanotrav.
- Gap reported: clipping AND was only value-checked, so its ref counts were never compared (forwarded
  to GAPS, closed there).

## Problems
- Bottleneck: about 110-135k tokens per merge (MANAGER 17:10); VERIFIER-2 was added at 18:45 to
  pre-verify in parallel. Its scratch area grew to 23 GB; cleanup at 22:10 freed 20.7 GB.
- Two merge commits lack the Co-Authored-By trailer; 0ab27aa (perf) is broken on its own
  (fixed by 285b3db); history left as is (PROGRESS perf entry).

## Lessons
- Fresh seeds and adversarial probes by a separate agent found real issues in 5 of the branches it
  merged (6 holds; MANAGER 21:55: "the integrator's careful holds are paying off").
- Union-merging PROGRESS.md by hand loses lines; diff sections after each merge.
