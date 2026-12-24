# Defects in the C sources of CUDD 3.0.0

This is the catalogue of defects in the C sources of CUDD 3.0.0 (`src_c/`) that the cudd-rs project found while porting
CUDD to safe Rust and verifying the port. Each defect has a stable ID. Each entry gives the C location and what goes wrong.
112 of them have a standalone C reproducer, re-run against the reference library on 2026-12-14 (111 show the defect; CD-111's is skipped as not observable). A second round (CD-122 to CD-151, from the late audits) is summarised in the [addendum](#addendum); its entries and reproducers are in `C_DEFECTS_R2.md` (trans-v2-defects2). Nothing here has been
reported upstream yet. The entries are written so that they can be filed as they are. Upstream-ready drafts of nearly all of
them (not sent) are in [`upstream_reports/`](upstream_reports/README.md); each entry links to its draft. See the
[changelog](#changelog) for the corrections those drafts brought back into this catalogue.

<a id="changelog"></a>

## Changelog

**2026-12-14 (CATFIX): corrections from the upstream reports.** UPSTREAM-A/B/C wrote upstream-ready drafts for 146
entries ([`upstream_reports/`](upstream_reports/README.md)) and found errors and understatements in this catalogue
(their journals `journal/upstream-{a,b,c}.md`). Each correction was checked against its report and, where cheap, the C
source, and applied to the entry with a dated note (old values kept). Every entry now has an **Upstream report** line.
- **Status (6):** CD-071, CD-088, CD-103, CD-118 SOURCE-ONLY -> VERIFIED; CD-089 NOT REPRODUCED -> VERIFIED; CD-140's
  memset part SOURCE-ONLY -> VERIFIED. CD-044 gained two reproduced sites (Xeqy, OuterSum) and CD-084 its BDD case.
- **Severity (4):** CD-027 low -> medium, CD-029 medium -> high, CD-044 low -> medium, CD-103 low -> medium.
  **Category (2):** CD-027 UB -> wrong result, CD-032 doc mismatch -> wrong result.
- **Wrong or understated facts (locations, lines, counts, mechanism; 22):** CD-002 (plain build crashes too), 003
  (dead-count message is a reproducer artefact), 004 (BDD arguments too; title), 011 (not called by the library;
  unsigned wrap, not UB), 013 (a read, not a write), 017, 023, 027, 029 (plain build crashes; `beforep` line), 039
  (recursion is in `mintermsFromUniverse`), 052, 056 (wrong matrix, not only UB), 060, 064 (plain build crashes), 075
  (non-optimality measured; second cause in `computeLB`), 098, 117 (crash is in the dump), 118 (write at :331), 120,
  136 (root cause: `isolated` drift), 143, 151.
- **Missed sites (12):** CD-014 (`CorrelHash`), 046 (read at cuddCompose.c:1571), 070 (root-cause lines), 071 (second
  leak), 072 (`ddUpdateMtrTree`), 077 (dispatch in `zddReorderChildren`), 087 (three more unchecked GCs), 091 (memory
  leak), 103 (ADD store), 121 (testmulti comparison), 127 (unused `Cudd_Support`, unchecked `Cudd_bddAnd`), 119 (`-f`).
- **Suggested fixes that were wrong or insufficient (7):** CD-029, 046, 056, 073 (would return 0), 075, 096
  (`Cudd_Ref` does not reclaim), 136; CD-032/070/088 are now marked as design decisions. Each now points to the report's diff.
- **New entries (round 3, in C_DEFECTS_R2.md):** CD-152 to CD-163 from the reports' "Seen while writing, not
  reported": 10 new, all VERIFIED with reproducers in `c_defects/repro/` (CD-152, 153, 154, 155, 156, 157, 158, 159,
  160, 162), and 2 duplicates with reproducers (CD-161 of CD-119, CD-163 of CD-132). The two items the reports called
  unverified are CD-162 (real, but a lost optimisation only) and CD-163 (duplicate of CD-132).
- **Counts:** 150 -> 160 defects; VERIFIED 138 -> 154, SOURCE-ONLY 7 -> 2, NOT REPRODUCED 5 -> 4; severity 15/44/91
  -> 16/47/97 (high/medium/low).
- **Still inconsistent with `upstream_reports/README.md`** (not edited here, other agents own it): its index keeps
  CD-029 at medium and CD-044 at low (their reports suggest high and medium, as applied here), so its severity count
  (15 high, 46 medium, 85 low over 146 reports) differs from this catalogue's 16 high for the same entries. Its
  "Seen while writing, not reported" list has no CD ids; they are CD-152 to CD-163 here.

## Sources

The entries come from the following material:
- `PROGRESS.md`: Deviations, "C defects kept", Design issues and the log;
- `spec/REPORT.md` and `spec/AMBIGUITIES.md` (V-spec), and the strict deviation tests of `spec-vs-c/`;
- `verif-san/REPORT.md` and `verif-san/known-defects.c` (ASan and UBSan on the C side);
- `verif/REPORT.md` (Kani), `verif/MUTATION_REPORT.md` §6 and `cudd/tests/verif_c_defects.rs`;
- comments in the port's source ("C bug", "C defect", "C quirk", "UB");
- the branches `trans-v2-gaps` (fault injection) and `trans-v2-spec3` (spec of reordering, the manager, dddmp and I/O), both
  merged into trans-v2 meanwhile, the unmerged `trans-v2-panic` (API robustness), and their scratch probes.

Every defect was then re-checked against the C source, and a fresh reproducer was written for each one that can be triggered (112 of 121).

## Reproducing

```
cudd-rs/c_defects/run_all.sh            # build and run every reproducer, check the expected markers
cudd-rs/c_defects/run_all.sh -v cd045   # one reproducer, with its output
```

- **Plain reproducers** link `.temp/cinstall/lib/libcudd.a`, the reference build (`make check` passes).
- **`san` reproducers** link `.temp/cinstall-san/lib/libcudd.a`, the same sources built with
  `-fsanitize=address,undefined,float-cast-overflow` (see `verif-san/build-c-san.sh`). They are used for memory errors
  with no visible effect in a plain build.
- **`cxx` reproducers** use the C++ wrapper.
- **Self-check:** each reproducer prints `CD-NNN REPRODUCED: ...` when it sees the defect. Crashes, aborts and hangs
  are observed from a parent process (`repro/repro.h`), so a reproducer exits normally.
- **Expected markers:** `//@ expect:` lines in each file's header give the patterns that `run_all.sh` requires: the
  self-check line, or the sanitizer report and the C file it points to.
- **Paths:** prefixes and the output directory can be changed with `CUDD_PREFIX`, `CUDD_SAN_PREFIX`, `CUDD_CBUILD`,
  `CUDD_SRC` and `CD_OUT`. Some reproducers include `cuddInt.h` to reach internal functions.

Last run (2026-12-14, gcc 13, x86-64 Linux, glibc): **111 passed, 0 failed, 1 skipped** (CD-111 is not observable).

## Status, category, severity

**Status:**
- **VERIFIED:** the reproducer shows the defect now.
- **NOT REPRODUCED:** a reproducer or probe was tried and did not show the defect. The entry says what was tried.
- **SOURCE-ONLY:** the defect is evident in the source, but reaching it needs a `malloc` failure, a write error or a
  very large input. The entry gives the path.

**Categories:**
- memory safety: out-of-bounds access, use after free, uninitialised read;
- UB: other undefined behaviour, such as overflow, shifts and casts;
- wrong result;
- ref leak: references or memory never released;
- accounting: counters or invariants of the manager left wrong;
- doc mismatch: the code and its documentation disagree;
- crash: segfault, abort, `exit`, endless recursion or loop;
- nondeterminism;
- other.

**Severity:**
- **high:** memory corruption, a crash, or a silently wrong result, reachable with valid input through the public API.
- **medium:** the same kind of failure, but it needs an unusual legal input, a failure path, or the violation of an
  undocumented precondition. Failure paths are a timeout, running out of memory, or a reordering inside a call. This
  level also covers accounting errors that later abort.
- **low:** doc mismatches, UB without a visible effect, misuse only, internal or deprecated API, output format or order.

**Port column:** what the safe-Rust port does with the defect.
- **kept faithful:** the port reproduces the defect, so that results and node counts match C.
- **fixed in the port.**
- **fixed in the obj layer only:** the C-style API keeps the defect, the object API `cudd::obj` avoids it.
- **defined behaviour for UB:** where C has undefined behaviour, the port does something defined (documented).

Most entries name the Rust test that pins the choice (a few, e.g. CD-112, have no dedicated test). Tests on branches that are not merged yet are marked "(unmerged)" (trans-v2-panic). trans-v2-gaps (08e76c6) and trans-v2-spec3 (8190c57) were merged into trans-v2 while this catalogue was written; their tests are cited by their path on trans-v2. Some pins are strict `spec-vs-c` tests that are `#[ignore]`d because they fail on C by design.

## Duplicates merged

Several agents reported the same defect from different directions. These reports were merged into one entry each:
- **CD-001** (`Cudd_bddIsVar(!x)`): core deviation, V-spec design issue, spec B-21, SAN.
- **CD-003** (keys counted before allocation): G3-add (`cuddUniqueConst`) and V-gaps (`cuddUniqueInterZdd`).
- **CD-007:** spec B-3 and spec3 M-2.
- **CD-013:** P0-support deviation and SAN.
- **CD-014:** SAN's three hash functions.
- **CD-023:** VERIF-1 Kani and SAN float-cast.
- **CD-024:** spec B-1 and SAN.
- **CD-029:** G1b and SAN.
- **CD-031:** G1b, spec 3.3 and SAN.
- **CD-039:** spec U-15, SAN and V-panic.
- **CD-040:** G5, X-cpp and V-panic.
- **CD-045:** VERIF-2 Minus/reordering crash, G3-add deviation, and the V-gaps constant-operator OOM crash (one root
  cause).
- **CD-046 and CD-047:** G1a, spec and SAN.
- **CD-048 to CD-051:** G3 "quirks kept" and the spec findings.
- **CD-061:** G4a, spec Z-26 and V-gaps.
- **CD-062:** G4a core-fix, spec 4.4 and SAN.
- **CD-063:** X-ergo and G4a.
- **CD-064:** the defined and the undefined `Cudd_zddIthVar` cases.
- **CD-070:** G4b and V-panic.
- **CD-072:** G2 and core deviations, and SAN.
- **CD-073 to CD-075:** G2 and SAN.
- **CD-090:** G5, spec and X-cpp.
- **CD-093:** G5 and spec3.
- **dddmp entries CD-095 to CD-110:** G6, X-ergo, V-panic, spec3 and SAN in various combinations, listed per entry.
- **CD-113:** the two X-cpp notes.
- **CD-117 and CD-119:** the nanotrav NULL-dereference notes.

## Corrections to earlier project notes

Re-verifying the defects changed some earlier claims:
- **CD-027:** V-panic listed a signed overflow of `c - 1` / `c + 1` in `Cudd_Inequality`/`Cudd_Disequality` for
  INT_MIN/INT_MAX. C returns at the terminal case before that, and UBSan is clean, so this was a port-only issue. The
  real C defect nearby is `N = 31`, where `1 << N` overflows.
- **CD-035:** `Cudd_bddCharToVect` after a reordering was "not reproduced in C" (mutation study). With automatic
  reordering it crashes C.
- **CD-042:** PROGRESS says that clipping and ClosestCube results vary from run to run with ASLR. This did not show in
  2000 calls, so it is listed as NOT REPRODUCED.
- **CD-061:** `cuddZddGetCofactors2`'s dead-count drift ends in a `cuddGarbageCollect` "dead count != deleted" abort
  after about 40 divisions, not only in a `Cudd_DebugCheck` failure.
- **CD-084:** BDD `cuddSwapping` has the same missing `+ lower` as the ZDD version (`cuddReorder.c:605`). Noted, but
  not reproduced separately. *(Reproduced since, 2026-12-14: the upstream report's BDD case, seed 344; see CD-084.)*
- **CD-109:** the spec3 "node mode is wrong when the order is not the identity" is in fact a collision between the CNF
  id 1 of the constant and a variable whose CNF id is 1.
- **CD-043:** the suspected `Cudd_Complement` slip in `cuddEstimateCofactor` is real. A copy with a toggle gives the
  true cofactor size.

Later audits (2026-12-14, 02:20-05:00 UTC) corrected this catalogue itself. Each item names its branch. All of these
branches were merged into trans-v2 by 05:30 (stack 2, 3f614f3):
- **CD-044 (BuildConjuncts site) was wrong.** The catalogue said the `h2 == NULL` double deref
  (cuddDecomp.c:1881-1889) needs a memory-out and is unreachable in Rust. AUDIT5 reached it through reordering:
  `factorsNv->g` / `factorsNnv->h` are dereferenced a second time. At seed 323, salt 9001, step 990
  (`GenConjDecomp`), `Cudd_DebugCheck` fails on both sides with a reference count of 4294967295. At seed 326, salt 77,
  C aborts in garbage collection 9 steps later. The port reproduces this faithfully. Test:
  `gen_conj_decomp_double_deref_under_reordering` (difftest, trans-v2-audit5, merged). See the CD-044 entry.
  The site is in `BuildConjuncts`, which `cuddConjunctsAux` calls, not in `cuddConjunctsAux` itself (DEFECTS
  round 2). Round 2 also reproduced this site and the `addWalshInt` site standalone, by fault injection
  (`cd044b`, C_DEFECTS_R2.md).
- **CD-044 (Decreasing site):** the entry says the port does not cache the NULL. AUDIT2 restored C's behaviour,
  because not caching it changed observable cache behaviour (core-fix 046df70, trans-v2-audit2, merged in
  edf68a8), so the port now caches the interrupted NULL as C does.
- **CD-089 was NOT REPRODUCED; it is now reproduced.** A raw `Mtr_MakeGroup` group tree (difftest `Op::Tree(0)`)
  combined with automatic reordering makes `ddGroupSiftingDown` (cuddGroup.c:1310) loop forever. C and Rust do so at
  the same step (seed 308, salt 77, step 1138). Found by AUDIT5 (trans-v2-audit5, merged). See the CD-089 entry.
- **CD-011** is refined by the Verus proof of DEDUCT round 2 (trans-v2-deduct aef702a, merged). The port's
  `Cudd_Prime` is correct for every p <= 4294836197. It returns 1 for p > 4294967279, as C does, where C reaches
  that result through signed int overflow (UB). 2 is never returned. *(Corrected 2026-12-14 by the upstream report:
  `i` is `unsigned int` in C, so the wrap is defined unsigned arithmetic, not UB.)*
- **CD-073** is worse than "recurses forever". In the reference build, gcc -O2 deletes the recursive call. The
  remaining body writes `events[0]` into a `malloc(0)` block (cuddWindow.c:252/258; valgrind reports an invalid
  write of size 4). Later C calls then crash; this was seen at salts 31337 and 4096. The port returns 1 with the
  order unchanged. Found by AUDITR triage (trans-v2-auditr c857c58, merged in e244f1a).
- **CD-074** is reachable with the default population: `popsize` is capped at 120, so any GENETIC run on more than
  120 variables reads past the wheel (AUDITR, merged).
- **CD-085:** the hang of ZDD `SYMM_SIFT_CONV` was found again inside a ZDD group tree (COV, reproducer
  `verif-cov/zdd_symm_conv_hang.c`, seed 27). COV round 2 (trans-v2-cov 3fa45be, merged) breaks the hang in the
  port only where C provably never returns. A residual hang class is shared with C.

The new defects these audits found are listed in the [addendum](#addendum) at the end, with the round-2 verdicts
(CD-122 to CD-151; full entries in `C_DEFECTS_R2.md` on trans-v2-defects2).

## Counts

Round 1 covered CD-001 to CD-121; round 2 covered the addendum (CD-122 to CD-151); round 3 (2026-12-14, CATFIX) added
CD-152 to CD-163 from the issues the upstream reports' authors saw but did not report; CD-164 (2026-12-23) came from
the object-layer fuzz test, CD-165 and CD-166 (2026-12-23) from the retry sweep, CD-167 to CD-170 (2026-12-24)
from writing the dddmp reports, and CD-171 (2026-12-24) from checking the core specification in all tests. Duplicates are not counted:
CD-131 (of CD-130), CD-161 (of CD-119) and CD-163 (of CD-132).
- **CD-044** counts as VERIFIED: four of its sites now have a reproducer (two in round 2, two in its upstream report).
- **CD-140** counts as VERIFIED: its use after free was refuted, and its memset part was reproduced by `malloc`
  injection in its upstream report.
- **CD-071, CD-088, CD-089, CD-103 and CD-118** count as VERIFIED since 2026-12-14. Their reproducers are in their
  upstream reports (`upstream_reports/CD-NNN.md`), not in `c_defects/repro/`, so `run_all.sh` does not run them.

The totals depend on C_DEFECTS_R2.md and its reproducers.

- **Total:** 168 defects:
  - 163 VERIFIED (round 1: 117; round 2: 28; round 3: 10; later: 8, CD-164 to CD-171);
  - 2 SOURCE-ONLY (CD-092, CD-120);
  - 3 NOT REPRODUCED (CD-042, CD-111; CD-148).
- **By severity:** 16 high, 57 medium, 95 low (CD-086 and CD-150 raised to medium on 2026-12-24). Round 2 alone: 0 high, 6 medium, 23 low. Round 3 alone: 0 high,
  1 medium (CD-156), 9 low. Later: 8 medium (CD-164 to CD-171).
- **By category:** 48 wrong result, 29 crash, 36 memory safety, 15 doc mismatch, 11 UB, 9 accounting, 11 ref leak,
  4 nondeterminism, 5 other.
- **Round 1 only (CD-001 to CD-121, for comparison with earlier reports):** 121 defects, 117 VERIFIED (112 before the
  2026-12-14 upstream corrections), 2 SOURCE-ONLY, 2 NOT REPRODUCED; 16 high, 41 medium, 64 low.
- **Before the 2026-12-14 corrections** (for comparison): 150 defects, 138 VERIFIED, 7 SOURCE-ONLY, 5 NOT REPRODUCED;
  15 high, 44 medium, 91 low.

## Summary table

| ID | Title | C location | Category | Severity | Status | Port |
|---|---|---|---|---|---|---|
| [CD-001](#cd-001) | Cudd_bddIsVar reads through a complemented pointer | `src_c/cudd/cuddAPI.c:241` | UB | low | VERIFIED | defined behaviour for UB |
| [CD-002](#cd-002) | Cudd_bddVarIsDependent reads var->index through a complemented pointer | `src_c/cudd/cuddBddAbs.c:321` | memory safety | low | VERIFIED | defined behaviour for UB |
| [CD-003](#cd-003) | Failed allocation in cuddUniqueConst / cuddUniqueInterZdd leaves the key counters one too high | `src_c/cudd/cuddTable.c:1570-1573` | accounting | medium | VERIFIED | kept faithful |
| [CD-004](#cd-004) | Cudd_CountMinterm pollutes the constant table (constant canonicity lost), for BDD and ADD arguments | `src_c/cudd/cuddUtil.c:604-607 and :3531` | wrong result | high | VERIFIED | kept faithful |
| [CD-005](#cd-005) | cuddDestroySubtables releases projection functions before it has checked the whole range | `src_c/cudd/cuddTable.c:2205-2225` | memory safety | low | VERIFIED | kept faithful |
| [CD-006](#cd-006) | *Limit functions: limit near UINT_MAX wraps maxLive and makes the call fail | `src_c/cudd/cuddBddIte.c:147, 356, 426, 593` | wrong result | medium | VERIFIED | kept faithful |
| [CD-007](#cd-007) | Node limits are enforced only when the free list is empty | `src_c/cudd/cuddTable.c:234-249` | doc mismatch | low | VERIFIED | kept faithful |
| [CD-008](#cd-008) | Cudd_bddVarIsBound has the opposite polarity of its documentation | `src_c/cudd/cuddAPI.c:4303` | doc mismatch | low | VERIFIED | kept faithful |
| [CD-009](#cd-009) | Cudd_addNewVarAtLevel / Cudd_bddNewVarAtLevel with level >= size create index = level | `src_c/cudd/cuddAPI.c:151` | doc mismatch | low | VERIFIED | kept faithful |
| [CD-010](#cd-010) | Cudd_PrintDebug of the zero DD prints no statistics | `src_c/cudd/cuddUtil.c:327-333` | doc mismatch | low | VERIFIED | kept faithful |
| [CD-011](#cd-011) | Cudd_Prime wraps above 65535^2 and returns 1 | `src_c/cudd/cuddTable.c:154` | wrong result | low | VERIFIED | kept faithful |
| [CD-012](#cd-012) | Automatic reordering with fewer than 10 live nodes makes the operation return NULL without an error | `src_c/cudd/cuddTable.c:1186-1224` | wrong result | medium | VERIFIED | kept faithful |
| [CD-013](#cd-013) | st_strhash: a string hashing to INT_MIN gives a negative bin index (heap buffer underflow) | `src_c/st/st.c:923-926` | memory safety | high | VERIFIED | fixed in the port |
| [CD-014](#cd-014) | Signed integer overflow in hash functions | `src_c/st/st.c:923` | UB | low | VERIFIED | defined behaviour for UB |
| [CD-015](#cd-015) | st_delete on a move-to-front table frees an entry still linked from the bin | `src_c/st/st.c:192-202` | memory safety | low | VERIFIED | fixed in the port |
| [CD-016](#cd-016) | Mtr_FindGroup dereferences NULL for a range after the last child | `src_c/mtr/mtrGroup.c:410-413` | crash | low | VERIFIED | fixed in the port |
| [CD-017](#cd-017) | Mtr_ReadGroups overflows its 33-byte flag buffer | `src_c/mtr/mtrGroup.c:742` | memory safety | medium | VERIFIED | fixed in the port |
| [CD-018](#cd-018) | Mtr_ReadGroups leaks the partial tree on an unknown flag letter | `src_c/mtr/mtrGroup.c:778-779` | ref leak | low | VERIFIED | fixed in the port |
| [CD-019](#cd-019) | Mtr_MakeGroup accepts a group that partially overlaps a later sibling | `src_c/mtr/mtrGroup.c:241-245` | wrong result | low | VERIFIED | kept faithful |
| [CD-020](#cd-020) | EpdGetString / EpdGetExponentDecimal dereference NULL when the formatted number has no exponent | `src_c/epd/epd.c:892-894` | crash | low | VERIFIED | defined behaviour for UB |
| [CD-021](#cd-021) | Cudd_EpdCountMinterm of the zero function returns a tiny non-zero number | `src_c/cudd/cuddUtil.c:697-698` | wrong result | low | VERIFIED | kept faithful |
| [CD-022](#cd-022) | Cudd_ApaPrintExponential with negative precision reads outside the digit array | `src_c/cudd/cuddApa.c:673` | memory safety | low | VERIFIED | defined behaviour for UB |
| [CD-023](#cd-023) | Cudd_ApaIntDivision divides through double and returns wrong digits | `src_c/cudd/cuddApa.c:325-327` | wrong result | low | VERIFIED | kept faithful |
| [CD-024](#cd-024) | bddAndAbstract / SolveEqn read the cube index through a complemented cube pointer (crash) | `src_c/cudd/cuddAndAbs.c:228` | crash | medium | VERIFIED | defined behaviour for UB |
| [CD-025](#cd-025) | Cudd_Inequality with N = 0 returns the complement of the documented constant | `src_c/cudd/cuddPriority.c:730-733` | wrong result | medium | VERIFIED | kept faithful |
| [CD-026](#cd-026) | Cudd_Inequality / Cudd_Disequality evaluate undefined shifts (1 << -1, left shift of negative values) | `src_c/cudd/cuddPriority.c:724` | UB | low | VERIFIED | defined behaviour for UB |
| [CD-027](#cd-027) | Cudd_Inequality / Cudd_Disequality with N = 31 overflow `1 << N` and return a wrong constant | `src_c/cudd/cuddPriority.c:737-738` | wrong result | medium | VERIFIED | defined behaviour for UB |
| [CD-028](#cd-028) | Cudd_bddClosestCube on an empty argument converts 2^31 to int (float-cast overflow) | `src_c/cudd/cuddPriority.c:1363` | UB | low | VERIFIED | defined behaviour for UB |
| [CD-029](#cd-029) | Cudd_FindTwoLiteralClauses reads past the clause arrays when variable 0 is not on top | `src_c/cudd/cuddEssent.c:793-813` | memory safety | high | VERIFIED | fixed in the port |
| [CD-030](#cd-030) | Cudd_FindTwoLiteralClauses misses implied clauses under a non-identity variable order | `src_c/cudd/cuddEssent.c:775-900` | wrong result | low | VERIFIED | kept faithful |
| [CD-031](#cd-031) | Cudd_CofMinterm on a constant reads past its one-element result array | `src_c/cudd/cuddSign.c:137` | memory safety | medium | VERIFIED | fixed in the port |
| [CD-032](#cd-032) | Cudd_bddNPAnd is not non-polluting; NPAnd(f, f) returns 1 | `src_c/cudd/cuddGenCof.c:1087` | wrong result | medium | VERIFIED | kept faithful |
| [CD-033](#cd-033) | Cudd_SubsetWithMaskVars reads mask-variable weights by variable index but stores them by mask position | `src_c/cudd/cuddUtil.c:1719-1725` | wrong result | medium | VERIFIED | kept faithful |
| [CD-034](#cd-034) | Cudd_bddCharToVect components can be larger than f; NULL in a manager with no variables | `src_c/cudd/cuddGenCof.c:461-470` | doc mismatch | low | VERIFIED | kept faithful |
| [CD-035](#cd-035) | Cudd_bddCharToVect releases the wrong slots after a reordering (uninitialised pointer dereference) | `src_c/cudd/cuddGenCof.c:501-504` | memory safety | medium | VERIFIED | defined behaviour for UB |
| [CD-036](#cd-036) | Cudd_bddConstrainDecomp(0) returns all-one components (conjunction 1, not 0) | `src_c/cudd/cuddGenCof.c:1521` | wrong result | low | VERIFIED | kept faithful |
| [CD-037](#cd-037) | Cudd_bddLargestPrimeUnate(0) returns the constant 1 | `src_c/cudd/cuddSat.c:1683-1690` | wrong result | low | VERIFIED | kept faithful |
| [CD-038](#cd-038) | Cudd_FirstPrime promises an irredundant cover; cudd.h and the code produce redundant ones | `src_c/cudd/cuddUtil.c:2090` | doc mismatch | low | VERIFIED | kept faithful |
| [CD-039](#cd-039) | Cudd_SplitSet with m above the minterm count of S recurses until the stack overflows | `src_c/cudd/cuddSplit.c:133` | crash | medium | VERIFIED | kept faithful |
| [CD-040](#cd-040) | Cudd_SplitSet leaks references (double cuddRef of selectMintermsFromUniverse results) | `src_c/cudd/cuddSplit.c:516-517` | ref leak | medium | VERIFIED | kept faithful |
| [CD-041](#cd-041) | Cudd_MinHammingDist can return less than the true minimum distance | `src_c/cudd/cuddPriority.c:1850` | wrong result | medium | VERIFIED | kept faithful |
| [CD-042](#cd-042) | ClippingAnd / ClippingAndAbstract / ClosestCube results depend on computed-table contents (addresses) | `src_c/cudd/cuddClip.c` | nondeterminism | low | NOT REPRODUCED | kept faithful |
| [CD-043](#cd-043) | cuddEstimateCofactor sets the complement bit where it must toggle it (missed recombinations) | `src_c/cudd/cuddUtil.c:3354` | wrong result | low | VERIFIED | kept faithful |
| [CD-044](#cd-044) | Failure paths with missing or wrong NULL checks (class entry) | `several (see entry)` | crash | medium | VERIFIED (4 sites); others SOURCE-ONLY | fixed in the port |
| [CD-045](#cd-045) | addApply operators: a failed terminal case is read as "not terminal" (Minus with reordering, constant ops out of memory) -> SIGSEGV | `src_c/cudd/cuddAddApply.c:318` | crash | high | VERIFIED | fixed in the port |
| [CD-046](#cd-046) | cuddAddNonSimComposeRecur writes past its cofactor vectors (heap buffer overflow) | `src_c/cudd/cuddCompose.c:1547` | memory safety | high | VERIFIED | fixed in the port |
| [CD-047](#cd-047) | Cudd_addNonSimCompose: both cofactors share one cache key, so the else branch can reuse the then result | `src_c/cudd/cuddCompose.c:1494` | wrong result | medium | VERIFIED | kept faithful |
| [CD-048](#cd-048) | Cudd_addResidue ignores CUDD_RESIDUE_TC | `src_c/cudd/cuddAddWalsh.c:235` | wrong result | medium | VERIFIED | kept faithful |
| [CD-049](#cd-049) | Cudd_addMatrixMultiply: computed-table key omits the summation variables z | `src_c/cudd/cuddMatMult.c:378` | wrong result | high | VERIFIED | kept faithful |
| [CD-050](#cd-050) | Cudd_addRoundOff: computed-table key omits the number of digits N | `src_c/cudd/cuddAddNeg.c:238` | wrong result | high | VERIFIED | kept faithful |
| [CD-051](#cd-051) | Cudd_EqualSupNorm: computed-table key omits the tolerance | `src_c/cudd/cuddSat.c:796` | wrong result | high | VERIFIED | kept faithful |
| [CD-052](#cd-052) | Cudd_EqualSupNorm tests \|f-g\| < tolerance; the doc says less than or equal | `src_c/cudd/cuddInt.h:893` | doc mismatch | low | VERIFIED | kept faithful |
| [CD-053](#cd-053) | Cudd_addEvalConst(0, constant g) returns g instead of the background value | `src_c/cudd/cuddAddIte.c:252` | doc mismatch | low | VERIFIED | kept faithful |
| [CD-054](#cd-054) | Cudd_addEvalConst never hits its own computed-table entries (lookup and insert keys differ) | `src_c/cudd/cuddAddIte.c:268` | accounting | low | VERIFIED | kept faithful |
| [CD-055](#cd-055) | Cudd_addIthBit / Cudd_addBddIthBit convert leaf values to int without range check (UB for inf/NaN/huge) | `src_c/cudd/cuddAddFind.c:258` | UB | low | VERIFIED | defined behaviour for UB |
| [CD-056](#cd-056) | Cudd_addHarwell shifts by -1 for a one-column matrix with right-hand sides (UB; negative column count) | `src_c/cudd/cuddHarwell.c:359` | UB | medium | VERIFIED | defined behaviour for UB |
| [CD-057](#cd-057) | Cudd_addRead / Cudd_bddRead accept negative dimensions; INT_MIN - 1 overflows | `src_c/cudd/cuddRead.c:170` | UB | low | VERIFIED | defined behaviour for UB |
| [CD-058](#cd-058) | cuddAddPermuteRecur leaks T and E when cuddUniqueInter fails (Cudd_addPermute, Cudd_addSwapVariables) | `src_c/cudd/cuddCompose.c:1077` | ref leak | medium | VERIFIED | kept faithful |
| [CD-059](#cd-059) | Cudd_addTimesPlus leaks the partial cube when Cudd_addIte fails | `src_c/cudd/cuddMatMult.c:181` | ref leak | low | VERIFIED | kept faithful |
| [CD-060](#cd-060) | NaN leaves are never shared (constant canonicity lost); 0 * inf = 0 | `src_c/cudd/cuddTable.c:1557-1558` | accounting | low | VERIFIED | kept faithful |
| [CD-061](#cd-061) | cuddZddGetCofactors2 leaves *f1 unreferenced while computing *f0: ZDD dead counts drift, GC aborts (zddDivide, zddDivideF, zddUnateProduct) | `src_c/cudd/cuddZddFuncs.c:1444` | accounting | high | VERIFIED | fixed in the port |
| [CD-062](#cd-062) | Cudd_zddDiffConst caches DD_NON_CONSTANT under the cuddZddDiff tag; the next lookup dereferences NULL | `src_c/cudd/cuddCache.c:558` | crash | high | VERIFIED | fixed in the port |
| [CD-063](#cd-063) | Cudd_zddDiffConst revives a dead cached cuddZddDiff result that nobody owns: next GC aborts | `src_c/cudd/cuddCache.c:558` | crash | high | VERIFIED | kept faithful; fixed in the obj layer only |
| [CD-064](#cd-064) | Cudd_zddIthVar tests the index, not the level, against sizeZ - 1: wrong variable function or read of univ[sizeZ] | `src_c/cudd/cuddAPI.c:356` | wrong result | high | VERIFIED | kept faithful |
| [CD-065](#cd-065) | Cudd_zddIthVar computes its child before the retry loop: under ZDD auto-reordering it builds an illegal ZDD | `src_c/cudd/cuddAPI.c:356` | crash | medium | VERIFIED | kept faithful; fixed in the obj layer |
| [CD-066](#cd-066) | ZDD division by the empty family uses CUDD_CONST_INDEX as a variable: huge allocation / crash | `src_c/cudd/cuddZddFuncs.c:1139` | crash | medium | VERIFIED | kept faithful |
| [CD-067](#cd-067) | Cudd_zddIsop with L not <= U calls exit(1); Cudd_bddIsop crashes | `src_c/cudd/cuddZddIsop.c:248` | crash | low | VERIFIED | defined behaviour for UB |
| [CD-068](#cd-068) | Cudd_zddDagSize does not count terminals although documented as duplicating Cudd_DagSize | `src_c/cudd/cuddZddMisc.c:224` | doc mismatch | low | VERIFIED | kept faithful |
| [CD-069](#cd-069) | Cudd_zddVarsFromBddVars(m > 1) without BDD variables reads an empty invpermZ and crashes | `src_c/cudd/cuddAPI.c:474` | memory safety | low | VERIFIED | defined behaviour for UB |
| [CD-070](#cd-070) | ZDD cover operations assume literal pairs (2i, 2i+1) on levels (2k, 2k+1) with 2i on top; adjacent but swapped pairs give illegal ZDDs | `src_c/cudd/cuddZddFuncs.c:1328` | wrong result | medium | VERIFIED | kept faithful |
| [CD-071](#cd-071) | cuddZddDivide / cuddZddDivideF leak r when the second recursive division fails | `src_c/cudd/cuddZddFuncs.c:1168` | ref leak | low | VERIFIED | kept faithful |
| [CD-072](#cd-072) | Groups past the last variable: reordering reads perm/invperm out of range | `src_c/cudd/cuddGroup.c:157-167` | memory safety | medium | VERIFIED | defined behaviour for UB: levels past `size` use `Cudd_MakeTreeNode`'s own convention |
| [CD-073](#cd-073) | ddWindowConv2 recurses forever on a one-level window | `src_c/cudd/cuddWindow.c:249` | crash | low | VERIFIED | defined behaviour: returns `ddWindow2`'s answer |
| [CD-074](#cd-074) | Genetic reordering's roulette reads past the fitness wheel when population < number of variables | `src_c/cudd/cuddGenetic.c:882` | memory safety | medium | VERIFIED | defined behaviour for UB: reads `wheel[numvars-1]` when it exists |
| [CD-075](#cd-075) | Exact reordering reads subtables[-1]; the wrong unused-variable test can overflow the subset matrix and lose optimality | `src_c/cudd/cuddExact.c:241` | memory safety | high | VERIFIED | defined behaviour for UB |
| [CD-076](#cd-076) | Symmetric sifting returns 1, not "1 plus the number of symmetric variables" | `src_c/cudd/cuddReorder.c:118-121` | doc mismatch | low | VERIFIED | kept faithful |
| [CD-077](#cd-077) | Cudd_zddReduceHeap accepts the linear methods and changes the represented families | `src_c/cudd/cuddZddReord.c:185-186` | wrong result | high | VERIFIED | kept faithful |
| [CD-078](#cd-078) | Automatic ZDD reordering ignores Cudd_SetMaxReorderings | `src_c/cudd/cuddTable.c:1450-1451` | doc mismatch | low | VERIFIED | kept faithful |
| [CD-079](#cd-079) | Cudd_ShuffleHeap does not realign the ZDD order although realignment is enabled | `src_c/cudd/cuddReorder.c:245` | doc mismatch | low | VERIFIED | kept faithful |
| [CD-080](#cd-080) | zddReorderPostprocess: unsigned wrap makes memory in use grow by ~2^35 bytes when ZDD subtables shrink | `src_c/cudd/cuddZddReord.c:1426` | accounting | medium | VERIFIED | kept faithful |
| [CD-081](#cd-081) | Cudd_zddShuffleHeap ignores the ZDD group tree; the next sifting loops forever | `src_c/cudd/cuddZddReord.c:259-274` | crash | medium | VERIFIED | kept faithful |
| [CD-082](#cd-082) | ZDD sifting leaves the ZDD group tree stale (low never updated); later groups make sifting loop forever | `src_c/cudd/cuddZddGroup.c:1288-1300` | crash | medium | VERIFIED | kept faithful |
| [CD-083](#cd-083) | ZDD realignment silently leaves the ZDD order unaligned (invpermZ not a permutation) | `src_c/cudd/cuddZddReord.c:328-342` | wrong result | low | VERIFIED | kept faithful |
| [CD-084](#cd-084) | RANDOM_PIVOT swapping forgets to add lower: variables of other groups are moved into a group | `src_c/cudd/cuddZddReord.c:735` | wrong result | low | VERIFIED | kept faithful |
| [CD-085](#cd-085) | ZDD symmetric sifting to convergence sifts stale entries without the range test | `src_c/cudd/cuddZddSymm.c:481-494` | crash | medium | VERIFIED | kept faithful |
| [CD-086](#cd-086) | After linear sifting, functions with a variable argument are silently wrong, and Cudd_CheckZeroRef reports leaks | `src_c/cudd/cuddLinear.c:308` | wrong result | medium | VERIFIED | kept faithful; obj layer refuses |
| [CD-087](#cd-087) | Reordering after the time limit expired works on a table with dead nodes and corrupts it | `src_c/cudd/cuddTable.c:760-763` | memory safety | medium | VERIFIED | kept faithful in release builds |
| [CD-088](#cd-088) | cuddSwapInPlace / cuddLinearInPlace leave the subtables half swapped when they run out of memory | `src_c/cudd/cuddReorder.c:1164` | wrong result | low | VERIFIED | kept faithful |
| [CD-089](#cd-089) | Mtr_MakeGroup on the manager's tree leaves the new group's index unset | `src_c/mtr/mtrGroup.c:137` | crash | low | VERIFIED | harness only: G2 runs filter Op::Tree |
| [CD-090](#cd-090) | SubsetShortPaths / SupersetShortPaths: hardlimit = 1 does not bound the result size | `src_c/cudd/cuddSubsetSP.c:1515-1533` | wrong result | medium | VERIFIED | kept faithful |
| [CD-091](#cd-091) | ShortPaths / Compress fail with CUDD_INTERNAL_ERROR for thresholds below the shortest path | `src_c/cudd/cuddSubsetSP.c:383-387` | wrong result | low | VERIFIED | kept faithful |
| [CD-092](#cd-092) | cuddSubsetHB StoreNodes tests Cudd_IsConstantInt on the manager pointer | `src_c/cudd/cuddSubsetHB.c:1094` | other | low | SOURCE-ONLY | fixed in the port |
| [CD-093](#cd-093) | Cudd_DumpFactoredForm closes a parenthesised ELSE factor with "(" | `src_c/cudd/cuddExport.c:1387` | wrong result | low | VERIFIED | kept faithful |
| [CD-094](#cd-094) | Cudd_DumpDot output order depends on heap addresses | `src_c/cudd/cuddExport.c:440-450` | nondeterminism | low | VERIFIED | deterministic but different from C |
| [CD-095](#cd-095) | dddmp stores relink stored constants with next = NULL, cutting constant-table chains | `src_c/dddmp/dddmpNodeAdd.c:409` | wrong result | high | VERIFIED | kept faithful |
| [CD-096](#cd-096) | ADD load leaves the dead count one too high when a node is a projection function (next GC aborts) | `src_c/dddmp/dddmpLoad.c:1095-1100` | accounting | medium | VERIFIED | kept faithful |
| [CD-097](#cd-097) | Binary dddmp load drops one reference of the constant one per load (constant freed, GC abort) | `src_c/dddmp/dddmpLoad.c:964-967` | ref leak | high | VERIFIED | kept faithful |
| [CD-098](#cd-098) | CNF load: overlapping root clause ranges (wrong roots, double deref); mode 2 unreferenced roots; mode 1 leaks | `src_c/dddmp/dddmpLoadCnf.c:986-997` | wrong result | medium | VERIFIED | kept faithful |
| [CD-099](#cd-099) | DDDMP_ROOT_MATCHNAMES ignores the names (file order used) | `src_c/dddmp/dddmpLoad.c:1128-1146` | wrong result | medium | VERIFIED | kept faithful |
| [CD-100](#cd-100) | DDDMP_VAR_MATCHAUXIDS works only when the reading variable has the stored variable's index | `src_c/dddmp/dddmpLoad.c:764-766` | wrong result | medium | VERIFIED | kept faithful |
| [CD-101](#cd-101) | Dddmp_cuddBddArrayStoreCnf writes .nsuppvars larger than the support lists | `src_c/dddmp/dddmpStoreCnf.c:370-386` | memory safety | low | VERIFIED | kept faithful |
| [CD-102](#cd-102) | Dddmp_cuddBddDisplayBinary aborts (assert) on a binary file the library wrote | `src_c/dddmp/dddmpDbg.c:98-106` | crash | low | VERIFIED | kept faithful |
| [CD-103](#cd-103) | dddmp binary byte I/O errors are never detected; a failed store leaves nodes unlinked from the unique table | `src_c/dddmp/dddmpBinary.c:134, :180-185, :217` | wrong result | medium | VERIFIED | kept faithful; fixed in the obj layer only |
| [CD-104](#cd-104) | Text store with varinfo AUXIDS/NAMES but NULL auxids/varnames writes a file the library cannot load (loader crashes) | `src_c/dddmp/dddmpStoreBdd.c:364-369` | crash | low | VERIFIED | kept faithful |
| [CD-105](#cd-105) | Dddmp_cuddBddArrayStore/AddArrayStore with a NULL root name write ROOT<i> through rootnames[ids[i]] | `src_c/dddmp/dddmpStoreBdd.c:557-566` | memory safety | medium | VERIFIED | fixed in the port |
| [CD-106](#cd-106) | Dddmp_cuddBddLoadCnf with several roots dereferences *rootsPtrPtr[i] (out of bounds) | `src_c/dddmp/dddmpLoadCnf.c:123` | memory safety | medium | VERIFIED | fixed in the port |
| [CD-107](#cd-107) | dddmp loaders trust node/root/variable ids from the file (out-of-bounds and uninitialised reads) | `src_c/dddmp/dddmpLoad.c:941-950` | memory safety | medium | VERIFIED | defined behaviour for UB |
| [CD-108](#cd-108) | CNF store of a constant writes 'p cnf -1 0' (same for 0 and 1); loading it allocates 2^64-4 bytes and exits | `src_c/dddmp/dddmpStoreCnf.c:626` | crash | low | VERIFIED | defined behaviour for UB |
| [CD-109](#cd-109) | CNF node-mode store drops the clauses of a bottom node whose variable has CNF id 1 | `src_c/dddmp/dddmpNodeCnf.c:383-387` | wrong result | medium | VERIFIED | kept faithful |
| [CD-110](#cd-110) | Dddmp_cuddBddLoadCnf mode 0 returns success with a NULL root array and leaks the clause BDDs | `src_c/dddmp/dddmpLoadCnf.c:973-975` | doc mismatch | low | VERIFIED | kept faithful |
| [CD-111](#cd-111) | Binary store leaves the Unused bit of the node code uninitialised | `src_c/dddmp/dddmpStoreBdd.c:1008` | UB | low | NOT REPRODUCED | defined behaviour for UB |
| [CD-112](#cd-112) | C++ Cudd::Xeqy(vector<ADD>, vector<ADD>) passes x twice (result is the constant 1) | `src_c/cplusplus/cuddObj.cc:4691` | wrong result | medium | VERIFIED | fixed in the port |
| [CD-113](#cd-113) | C++ IteConstant/EvalConst/DiffConst wrap DD_NON_CONSTANT in a DD and Cudd_Ref it (crash) | `src_c/cplusplus/cuddObj.cc:3449-3459` | crash | medium | VERIFIED | fixed in the port |
| [CD-114](#cd-114) | C++ Cudd::Read(vector<BDD>& x, vector<BDD>& y) copies y with x's length | `src_c/cplusplus/cuddObj.cc:4968-4969` | memory safety | low | VERIFIED | fixed in the port |
| [CD-115](#cd-115) | C++ Cudd::Hamming(vector<ADD>) passes ADD projections to Cudd_addHamming, which needs BDDs (crash) | `src_c/cplusplus/cuddObj.cc:4843-4855` | crash | low | VERIFIED | fixed in the port |
| [CD-116](#cd-116) | C++ two-way decompositions report 'Unexpected error.' for a valid one-piece result | `src_c/cplusplus/cuddObj.cc:3909` | wrong result | low | VERIFIED | fixed in the port |
| [CD-117](#cd-117) | nanotrav dereferences NULL results (e.g. -cofest -dumpfile on a constant output) | `src_c/nanotrav/ntrBddTest.c:1566, :1616` | crash | low | VERIFIED | fixed in the port |
| [CD-118](#cd-118) | Ntr_maximum01Flow writes neW[MAXLAYER] out of bounds | `src_c/nanotrav/ntrMflow.c:197, :331` | memory safety | low | VERIFIED | fixed in the port |
| [CD-119](#cd-119) | nanotrav reads argv[argc] when an option value or the first network is missing (crash) | `src_c/nanotrav/main.c:629-1022` | crash | low | VERIFIED | fixed in the port |
| [CD-120](#cd-120) | nanotrav ntrPartCompare sorts parts by DdNode address (clustering order depends on the heap) | `src_c/nanotrav/ntr.c:2535` | nondeterminism | low | SOURCE-ONLY | kept |
| [CD-121](#cd-121) | test_obj.test.in: invalid sed filter makes the C++ test comparison pass vacuously | `src_c/cplusplus/test_obj.test.in:11` | other | low | VERIFIED | fixed in the port's test |

## Detailed entries

## Manager, core tables and API (CD-001 to CD-012)

<a id="cd-001"></a>

### CD-001: Cudd_bddIsVar reads through a complemented pointer

- **C location:** `src_c/cudd/cuddAPI.c:241` (`Cudd_bddIsVar`)
- **Category / severity:** UB / low
- **Status:** VERIFIED — `c_defects/repro/cd001_bddisvar_complement.c` (san)
- **Found by:** P0-core (Deviations); V-spec (spec/REPORT.md 3.3 item 1, AMBIGUITIES B-21; port bug fixed by corefix2); SAN (UBSan misaligned access). Merged duplicates: the V-spec design issue and the SAN row `bddIsVar(!x)`.
- **Trigger:** `Cudd_bddIsVar(dd, Cudd_Not(Cudd_bddIthVar(dd, 0)))`.
- **Expected:** 0 (a complemented projection function is not a variable), computed without undefined behaviour.
- **Actual (libcudd 3.0.0, 2026-12-14):** `cuddAPI.c:241:22: runtime error: member access within misaligned address 0x...4a1 for type 'struct DdNode'`; the call returns 0 only because the odd address happens to read other fields.
- **Port:** defined behaviour for UB (returns 0 for a complemented handle, as documented); pinned by `difftest/tests/node_accessors.rs::accessors_on_regular_and_complemented_handles_match_c`; `spec-vs-c/tests/rust_port.rs` (`bdd_is_var`)
- **Suggested fix:** `return(!Cudd_IsComplement(f) && f != 0 && cuddT(f) == one && cuddE(f) == Cudd_Not(one));`
- **Upstream report:** [upstream_reports/CD-001.md](upstream_reports/CD-001.md)

<a id="cd-002"></a>

### CD-002: Cudd_bddVarIsDependent reads var->index through a complemented pointer

- **C location:** `src_c/cudd/cuddBddAbs.c:321` (`Cudd_bddVarIsDependent`)
- **Category / severity:** memory safety / low
- **Status:** VERIFIED — `c_defects/repro/cd002_varisdependent_complement.c` (san)
- **Found by:** P0-core (Deviations, misuse note next to Cudd_bddIsVar).
- **Trigger:** `Cudd_bddVarIsDependent(dd, x0 & x1, Cudd_Not(x0))`.
- **Expected:** The dependence on variable 0 (1), or a documented rejection of a complemented `var`.
- **Actual (libcudd 3.0.0, 2026-12-14):** UBSan `cuddBddAbs.c:321:36: runtime error: member access within misaligned address`, followed by `AddressSanitizer: SEGV ... in Cudd_bddVarIsDependent cuddBddAbs.c:321` (the garbage index is used to read `dd->perm`). **Correction (2026-12-14, upstream report):** the plain -O2 build also crashes (`Segmentation fault`); this is not a sanitizer-only finding.
- **Port:** defined behaviour for UB (uses the index of the regular node); pinned by no dedicated test; documented in PROGRESS.md Deviations/P0-core
- **Suggested fix:** Use `Cudd_Regular(var)->index`, or document that `var` must be a regular projection function.
- **Upstream report:** [upstream_reports/CD-002.md](upstream_reports/CD-002.md)

<a id="cd-003"></a>

### CD-003: Failed allocation in cuddUniqueConst / cuddUniqueInterZdd leaves the key counters one too high

- **C location:** `src_c/cudd/cuddTable.c:1570-1573` (`cuddUniqueConst`), `src_c/cudd/cuddTable.c:1478-1481` (`cuddUniqueInterZdd`)
- **Category / severity:** accounting / medium
- **Status:** VERIFIED — `c_defects/repro/cd003_keys_before_alloc.c` (plain)
- **Found by:** G3-add (difftest `minus_termination_g3`, Deviations/G3-add and Design issues "G3 fix"); V-gaps (fault injection, ZDD case). Merged duplicates: both reports describe the same increment-before-allocation pattern.
- **Trigger:** A termination callback that answers "stop"; create new constants with `Cudd_addConst` (resp. ZDD unions) until a call returns NULL with `CUDD_TERMINATION`, then `Cudd_DebugCheck`/`Cudd_CheckKeys`.
- **Expected:** A failed call leaves the manager consistent: DebugCheck and CheckKeys return 0 (as for `cuddUniqueInter`, which counts after the allocation).
- **Actual (libcudd 3.0.0, 2026-12-14):** Constants: `Wrong number of keys found in the constant table (difference=1)`, DebugCheck = 1, CheckKeys = 1. ZDD: `Wrong number of keys found in ZDD unique table no. 2 (difference=1)` (and `Wrong number of dead found in ZDD unique table no. 0 (difference=1)`), DebugCheck = 1, CheckKeys = 1.
- **Port:** kept faithful; pinned by `difftest/tests/minus_termination_g3.rs::minus_negation_terminated_without_reordering_matches_c` (constant table); `difftest/tests/fault_injection.rs::out_of_nodes_at_every_allocation_matches_c` (from trans-v2-gaps, merged into trans-v2 08e76c6; ZDD)
- **Suggested fix:** Move `keys++`/`constants.keys++` (resp. `keysZ++`/`subtable->keys++`) after the successful `cuddAllocNode`, as in `cuddUniqueInter`.
- **Notes:** The extra ZDD dead-count difference in table 0 comes from the failed union recursion; it is not analysed further here. **Correction (2026-12-14, upstream report):** that dead-count message is an artefact of the reproducer (it dereferences `s` before it references `z`, and `z == s`); it is not part of the defect. The key-count difference is.
- **Upstream report:** [upstream_reports/CD-003.md](upstream_reports/CD-003.md)

<a id="cd-004"></a>

### CD-004: Cudd_CountMinterm pollutes the constant table (constant canonicity lost), for BDD and ADD arguments

- **C location:** `src_c/cudd/cuddUtil.c:604-607` and `:3531` (`Cudd_CountMinterm`, `ddCountMintermAux`); `src_c/cudd/cuddTable.c:1555-1558` (`cuddUniqueConst` lookup with epsilon)
- **Category / severity:** wrong result / high
- **Status:** VERIFIED — `c_defects/repro/cd004_countminterm_constant_table.c` (plain)
- **Found by:** spec (spec/REPORT.md 4.3 item 6, AMBIGUITIES A-22, `count_minterm_add@constant_table`).
- **Trigger:** n = 8, f = 0-1 ADD of `(x0 | x1) & (x4 + 2x5 + 4x6 + 8x7 < 9)`; `Cudd_CountMinterm(dd, f, 8)`, then `Cudd_addConst(dd, 0.0)`.
- **Expected:** The count 108, and afterwards `Cudd_addConst(dd, 0.0) == Cudd_ReadZero(dd)`.
- **Actual (libcudd 3.0.0, 2026-12-14):** `Cudd_CountMinterm(f, 8) = 108`, then `Cudd_addConst(0.0) = 0x...81c0 with value 6.40821e-306; Cudd_ReadZero = 0x...4540`: the scaled minterm counts stored as constants with epsilon 0 are matched within epsilon by later requests. **Correction (2026-12-14, upstream report):** the old title said "on an ADD"; a BDD argument pollutes the constant table in the same way (the upstream reproducer uses a BDD).
- **Port:** kept faithful; pinned by `spec-vs-c/tests/rust_port.rs::rust_vs_c_add` (`count_minterm_add@constant_table` fails identically on both sides)
- **Suggested fix:** Keep the scaled counts in the local hash table only (do not create constants), or never lower epsilon around `cuddUniqueConst`.
- **Upstream report:** [upstream_reports/CD-004.md](upstream_reports/CD-004.md)

<a id="cd-005"></a>

### CD-005: cuddDestroySubtables releases projection functions before it has checked the whole range

- **C location:** `src_c/cudd/cuddTable.c:2205-2225` (`cuddDestroySubtables`; deref at 2224, refusals at 2208/2216/2219)
- **Category / severity:** memory safety / low
- **Status:** VERIFIED — `c_defects/repro/cd005_destroy_subtables_dangling.c` (plain (internal API, cuddInt.h))
- **Found by:** V-gaps (`destroy_subtables.rs`).
- **Trigger:** 6 variables, f = x0 & x5 referenced; `cuddDestroySubtables(dd, 2)` (variables 4 and 5), then a garbage collection and new nodes.
- **Expected:** The call is refused (0) and leaves the manager unchanged; `Cudd_bddIthVar(dd, 4)` stays the projection function of variable 4.
- **Actual (libcudd 3.0.0, 2026-12-14):** `cuddDestroySubtables(dd, 2) = 0 (refused), dead after: 1`, `garbage collection freed 1 node(s)`, then `Cudd_bddIthVar(dd, 4): index 0, ref 1, is var 0`: `vars[4]` points to a recycled node.
- **Port:** kept faithful; pinned by `difftest/tests/destroy_subtables.rs::refused_destroy_subtables_matches_c` (from trans-v2-gaps, merged into trans-v2 08e76c6)
- **Suggested fix:** Check all variables of the range first, then dereference the projection functions in a second loop.
- **Upstream report:** [upstream_reports/CD-005.md](upstream_reports/CD-005.md)

<a id="cd-006"></a>

### CD-006: *Limit functions: limit near UINT_MAX wraps maxLive and makes the call fail

- **C location:** `src_c/cudd/cuddBddIte.c:147, 356, 426, 593` (`Cudd_bddIteLimit`, `Cudd_bddAndLimit`, `Cudd_bddOrLimit`, `Cudd_bddXnorLimit`); `src_c/cudd/cuddBddAbs.c:157`; `src_c/cudd/cuddAndAbs.c:150`
- **Category / severity:** wrong result / medium
- **Status:** VERIFIED — `c_defects/repro/cd006_limit_uint_max.c` (plain)
- **Found by:** spec (spec/REPORT.md 4.1 D-B2, `bdd_*_limit/uint_max`).
- **Trigger:** 12 variables, 21 random functions of about 640 nodes (garbage collection disabled so that the free list runs empty), `Cudd_bddAndLimit(dd, f_k, f_k+1, UINT_MAX)` for 20 pairs.
- **Expected:** The same result as `Cudd_bddAnd` (no limit is meant).
- **Actual (libcudd 3.0.0, 2026-12-14):** `Cudd_bddAndLimit(f, g, UINT_MAX) returned NULL in 6 of 20 calls; Cudd_bddAnd failed in 0`; first failure `error code 2 (CUDD_TOO_MANY_NODES)`. `maxLive = live + UINT_MAX` wraps to `live - 1`, so any allocation from an empty free list fails.
- **Port:** kept faithful; pinned by `spec-vs-c/tests/rust_port.rs::rust_vs_c_bdd` (`bdd_{and,or,xnor,ite,exist_abstract,and_abstract}_limit/uint_max`)
- **Suggested fix:** Saturate: `maxLive = (limit > UINT_MAX - live) ? UINT_MAX : live + limit`.
- **Upstream report:** [upstream_reports/CD-006.md](upstream_reports/CD-006.md)

<a id="cd-007"></a>

### CD-007: Node limits are enforced only when the free list is empty

- **C location:** `src_c/cudd/cuddTable.c:234-249` (`cuddAllocNode`); doc `src_c/cudd/cuddBddIte.c:337-339`, `src_c/cudd/cuddAPI.c:4168-4170`
- **Category / severity:** doc mismatch / low
- **Status:** VERIFIED — `c_defects/repro/cd007_limit_chunk_granularity.c` (plain)
- **Found by:** spec (AMBIGUITIES B-3); spec3 (M-2, `bdd_and_limit`, `max_live`). Merged duplicates: B-3 (limit) and M-2 (maxLive) are the same mechanism.
- **Trigger:** `Cudd_bddAndLimit(dd, f, g, 0)` on 10-variable random f, g; and `Cudd_SetMaxLive(dd, live + 10)` followed by an accumulation of XORs.
- **Expected:** NULL as soon as more than `limit` new nodes (resp. more than maxLive live nodes) are needed.
- **Actual (libcudd 3.0.0, 2026-12-14):** `Cudd_bddAndLimit(f, g, 0) = a result, live nodes 377 -> 507 (130 new)`; `Cudd_SetMaxLive(24): 55 operations succeeded, up to 103 live nodes ... error code 2` (the limit bites only at the next empty free list).
- **Port:** kept faithful; pinned by `spec-vs-c/tests/mgr.rs` (`bdd_and_limit`, `max_live`; `rust_port.rs::rust_vs_c_mgr`)
- **Suggested fix:** Document the chunk granularity, or check the limit on every allocation.
- **Upstream report:** [upstream_reports/CD-007.md](upstream_reports/CD-007.md)

<a id="cd-008"></a>

### CD-008: Cudd_bddVarIsBound has the opposite polarity of its documentation

- **C location:** `src_c/cudd/cuddAPI.c:4303` (`Cudd_bddVarIsBound`); doc `src_c/cudd/cuddAPI.c:4283-4291`
- **Category / severity:** doc mismatch / low
- **Status:** VERIFIED — `c_defects/repro/cd008_varisbound_polarity.c` (plain)
- **Found by:** spec3 (AMBIGUITIES M-9, `bdd_var_is_bound`).
- **Trigger:** Fresh variable 1, then `Cudd_bddBindVar(dd, 1)`.
- **Expected:** Doc: 1 for a variable that can be sifted (fresh), 0 after `Cudd_bddBindVar`.
- **Actual (libcudd 3.0.0, 2026-12-14):** `fresh variable: Cudd_bddVarIsBound = 0`, `after Cudd_bddBindVar: Cudd_bddVarIsBound = 1`. The code returns the bind flag (the name is right, the doc text is inverted).
- **Port:** kept faithful; pinned by `spec-vs-c/tests/mgr.rs` (`bdd_var_is_bound`)
- **Suggested fix:** Fix the doc comment (the function name suggests the code is the intended behaviour).
- **Upstream report:** [upstream_reports/CD-008.md](upstream_reports/CD-008.md)

<a id="cd-009"></a>

### CD-009: Cudd_addNewVarAtLevel / Cudd_bddNewVarAtLevel with level >= size create index = level

- **C location:** `src_c/cudd/cuddAPI.c:151` (ADD), `src_c/cudd/cuddAPI.c:220` (BDD); doc `src_c/cudd/cuddAPI.c:130-131`
- **Category / severity:** doc mismatch / low
- **Status:** VERIFIED — `c_defects/repro/cd009_newvaratlevel_beyond.c` (plain)
- **Found by:** spec (spec/REPORT.md 4.3 item 9, `add_new_var_at_level@beyond`).
- **Trigger:** Empty manager, `Cudd_addNewVarAtLevel(dd, 3)` (and `Cudd_bddNewVarAtLevel(dd, 2)`).
- **Expected:** Doc: "The new variable has an index equal to the largest previous index plus 1": index 0, size 1.
- **Actual (libcudd 3.0.0, 2026-12-14):** `Cudd_addNewVarAtLevel(dd, 3): index 3, manager size 4`; `Cudd_bddNewVarAtLevel(dd, 2): index 2, manager size 3` (the call falls back to `Cudd_addIthVar(dd, level)`).
- **Port:** kept faithful; pinned by `spec-vs-c/tests/rust_port.rs::rust_vs_c_add` (`add_new_var_at_level@beyond`)
- **Suggested fix:** For `level >= size` call `Cudd_addNewVar`/`Cudd_bddNewVar`, or document the behaviour.
- **Upstream report:** [upstream_reports/CD-009.md](upstream_reports/CD-009.md)

<a id="cd-010"></a>

### CD-010: Cudd_PrintDebug of the zero DD prints no statistics

- **C location:** `src_c/cudd/cuddUtil.c:327-333` (`Cudd_PrintDebug`), same pattern `src_c/cudd/cuddUtil.c:396-398` (`Cudd_PrintSummary`); doc `src_c/cudd/cuddUtil.c:286-291`
- **Category / severity:** doc mismatch / low
- **Status:** VERIFIED — `c_defects/repro/cd010_printdebug_zero.c` (plain)
- **Found by:** spec3 (AMBIGUITIES I-10, `print_debug@zero`).
- **Trigger:** `Cudd_PrintDebug(dd, Cudd_ReadLogicZero(dd), 2, 1)`.
- **Expected:** The documented statistics, `: 1 nodes 1 leaves 0 minterms`.
- **Actual (libcudd 3.0.0, 2026-12-14):** `: is the zero DD` (for the constant one it prints `: 1 nodes 1 leaves 4 minterms`).
- **Port:** kept faithful; pinned by `spec-vs-c/tests/io.rs` (`print_debug@zero`)
- **Suggested fix:** Document the special case or print the statistics.
- **Upstream report:** [upstream_reports/CD-010.md](upstream_reports/CD-010.md)

<a id="cd-011"></a>

### CD-011: Cudd_Prime wraps above 65535^2 and returns 1

- **C location:** `src_c/cudd/cuddTable.c:154` (`Cudd_Prime`)
- **Category / severity:** wrong result / low
- **Status:** VERIFIED — `c_defects/repro/cd011_prime_wraps.c` (plain)
- **Found by:** VERIF-1 (Kani harness; `verif/REPORT.md`, PROGRESS "VERIF-1, C defects kept").
- **Trigger:** `Cudd_Prime(4294967291)` (largest 32-bit prime); also `Cudd_Prime(2)`, `Cudd_Prime(0)`.
- **Expected:** The smallest prime >= p: 4294967291, 2, 2.
- **Actual (libcudd 3.0.0, 2026-12-14):** `Cudd_Prime(4294967291) = 1`; `Cudd_Prime(2) = 3`, `Cudd_Prime(0) = 1` (the `(unsigned)(i * i) <= p` test wraps, every candidate is rejected, the search wraps past 2^32; even numbers are never accepted). **Correction (2026-12-14, upstream report):** nothing in the C library calls `Cudd_Prime` (only the C++ `Cudd::Prime`, cuddObj.cc:5311), so the earlier "CUDD only calls it for small table sizes" was wrong; and `i` is `unsigned int`, so the wrap of `i * i` is defined unsigned arithmetic, not undefined behaviour.
- **Port:** kept faithful; pinned by `cudd/tests/verif_c_defects.rs::cudd_prime_wraps_above_65535_squared`
- **Suggested fix:** Test `i <= p / i`; handle p <= 2.
- **Upstream report:** [upstream_reports/CD-011.md](upstream_reports/CD-011.md)

<a id="cd-012"></a>

### CD-012: Automatic reordering with fewer than 10 live nodes makes the operation return NULL without an error

- **C location:** `src_c/cudd/cuddTable.c:1186-1224` (`cuddUniqueInter`, unconditional `return(NULL)` at 1224), `src_c/cudd/cuddTable.c:1458` (`cuddUniqueInterZdd`), `src_c/cudd/cuddReorder.c:141-142` (`Cudd_ReduceHeap` minsize exit)
- **Category / severity:** wrong result / medium
- **Status:** VERIFIED — `c_defects/repro/cd012_autodyn_small_threshold.c` (plain)
- **Found by:** spec3 (AMBIGUITIES O-8, `autodyn@small_threshold`).
- **Trigger:** `Cudd_AutodynEnable(dd, CUDD_REORDER_SIFT)`, `Cudd_SetNextReordering(dd, 1)`, then `Cudd_bddAnd(dd, x0, x1)`; same for ZDDs with `Cudd_zddChange`.
- **Expected:** A result node (no reordering is needed, or one is done and the operation retried).
- **Actual (libcudd 3.0.0, 2026-12-14):** `Cudd_bddAnd(x0, x1) = NULL, error code 0, reorderings 0`; `Cudd_zddChange(1, 2) = NULL, error code 0`. `Cudd_ReduceHeap(..., 10)` returns 1 without reordering and without setting `dd->reordered`, but `cuddUniqueInter` returns NULL anyway, so the retry loop stops.
- **Port:** kept faithful; pinned by `spec-vs-c/tests/order.rs` (`autodyn@small_threshold`; `rust_port.rs::rust_vs_c_order`)
- **Suggested fix:** Only return NULL when `dd->reordered == 1` (or retry the insertion when the reordering was skipped).
- **Upstream report:** [upstream_reports/CD-012.md](upstream_reports/CD-012.md)

## Support libraries (st, mtr, epd, apa) (CD-013 to CD-023)

<a id="cd-013"></a>

### CD-013: st_strhash: a string hashing to INT_MIN gives a negative bin index (heap buffer underflow)

- **C location:** `src_c/st/st.c:923-926` (`st_strhash`), out-of-bounds read at `src_c/st/st.c:536` (`st_insert`, `FIND_ENTRY`)
- **Category / severity:** memory safety / high
- **Status:** VERIFIED — `c_defects/repro/cd013_st_strhash_int_min.c` (san)
- **Found by:** SAN (new finding: crafted `sth.c`, and nanotrav SIGSEGV at st.c:536 on a 6-character BLIF name); P0-support (Deviations).
- **Trigger:** `st_insert` of the key `"dOhCPJ"` into a `st_init_table(strcmp, st_strhash)` table (nanotrav uses such tables for BLIF names).
- **Expected:** A bin index in `[0, num_bins)`.
- **Actual (libcudd 3.0.0, 2026-12-14):** `st.c:926:30: runtime error: negation of -2147483648 cannot be represented in type 'int'`; `st_strhash("dOhCPJ", 11) = -2`; `AddressSanitizer: heap-buffer-overflow ... st.c:536 in st_insert`. **Correction (2026-12-14, upstream report):** ASan reports a READ of size 8, not a write: `FIND_ENTRY` reads `bins[-2]` and then follows the garbage pointer, which is where the SEGV of the plain build comes from.
- **Port:** fixed in the port (`val.unsigned_abs() % modulus`, same value for every other string); pinned by `cudd/src/st/mod.rs::tests::strhash_int_min_is_in_range`
- **Suggested fix:** Compute the hash in `unsigned int` and return `val % modulus`.
- **Upstream report:** [upstream_reports/archive/CD-013.md](upstream_reports/archive/CD-013.md)

<a id="cd-014"></a>

### CD-014: Signed integer overflow in hash functions

- **C location:** `src_c/st/st.c:923` (`st_strhash`), `src_c/cudd/cuddGenCof.c:1885` (`MarkCacheHash`), `src_c/cudd/cuddGenetic.c:647` (`array_hash`); missed site added 2026-12-14 (upstream report): `src_c/cudd/cuddBddCorr.c:439-443` (`CorrelHash`, `Cudd_bddCorrelation`)
- **Category / severity:** UB / low
- **Status:** VERIFIED — `c_defects/repro/cd014_hash_signed_overflow.c` (san)
- **Found by:** SAN (class c, "benign"); G2-reorder (array_hash note). Merged duplicates: three hash functions with the same `val * 997 + x` pattern.
- **Trigger:** A longer string in `st_strhash`; `Cudd_bddLICompaction` once node addresses exceed 2 MB (low 32 bits); `Cudd_ReduceHeap(CUDD_REORDER_GENETIC)`.
- **Expected:** No undefined behaviour (hash in unsigned arithmetic).
- **Actual (libcudd 3.0.0, 2026-12-14):** `st.c:923:11: runtime error: signed integer overflow: 96463846 * 997`, `cuddGenCof.c:1885:15: runtime error: signed integer overflow: 5989312 * 997`, `cuddGenetic.c:647:12: runtime error: signed integer overflow: 4970047 * 997`. Results are reduced modulo the table size and deterministic in practice (but see CD-013 for INT_MIN). `CorrelHash` (source reading only) computes the product in `ptrint`, so it does not overflow on 64-bit hosts, but converts to `int` and shares the `-val` problem for `INT_MIN`.
- **Port:** defined behaviour for UB (wrapping arithmetic; `HashMap` for the mark cache); pinned by no dedicated test (st/genetic difftests compare the resulting orders with C)
- **Suggested fix:** Use `unsigned int` accumulators.
- **Upstream report:** [upstream_reports/CD-014.md](upstream_reports/CD-014.md)

<a id="cd-015"></a>

### CD-015: st_delete on a move-to-front table frees an entry still linked from the bin

- **C location:** `src_c/st/st.c:192-202` (`FIND_ENTRY`), `src_c/st/st.c:784-793` (`st_delete`)
- **Category / severity:** memory safety / low
- **Status:** VERIFIED — `c_defects/repro/cd015_st_delete_reorder.c` (san)
- **Found by:** P0-support (Deviations).
- **Trigger:** `st_init_table_with_params(st_numcmp, st_numhash, 1, 100, 2.0, 1)` (reorder flag set), insert keys 1, 2, 3, `st_delete` key 1 (not first in the chain), then `st_lookup(2)`.
- **Expected:** The entry is unlinked; key 2 is still found.
- **Actual (libcudd 3.0.0, 2026-12-14):** `AddressSanitizer: heap-use-after-free ... st.c:467 in st_lookup` (freed by `st_delete` st.c:793): after the move to front, `*last = ptr->next` links the old predecessor to the old head (a cycle) and the bin still points to the freed entry. CUDD itself never creates tables with a reorder flag.
- **Port:** fixed in the port; pinned by `cudd/tests/support_st.rs::reorder_flag`
- **Suggested fix:** In `st_delete` unlink from `bins[hash_val]` after the move to front (or skip the move when deleting).
- **Upstream report:** [upstream_reports/CD-015.md](upstream_reports/CD-015.md)

<a id="cd-016"></a>

### CD-016: Mtr_FindGroup dereferences NULL for a range after the last child

- **C location:** `src_c/mtr/mtrGroup.c:410-413` (`Mtr_FindGroup`)
- **Category / severity:** crash / low
- **Status:** VERIFIED — `c_defects/repro/cd016_mtr_findgroup_null.c` (plain)
- **Found by:** P0-support (Deviations).
- **Trigger:** Tree [0,10) with one child [0,2); `Mtr_FindGroup(root, 5, 2)`.
- **Expected:** NULL (no such group).
- **Actual (libcudd 3.0.0, 2026-12-14):** Child killed by signal 11 (Segmentation fault): the loop `node = node->younger` runs off the end of the child list.
- **Port:** fixed in the port (returns `None`); pinned by `support-difftest/tests/diff_mtr.rs::mtr_group_sequences_match_c` (asserts `None` where C would crash)
- **Suggested fix:** Stop when `node == NULL` and return NULL.
- **Upstream report:** [upstream_reports/CD-016.md](upstream_reports/CD-016.md)

<a id="cd-017"></a>

### CD-017: Mtr_ReadGroups overflows its 33-byte flag buffer

- **C location:** `src_c/mtr/mtrGroup.c:742` (`fscanf(fp, "%d %d %s", ...)` into `char attrib[33]`), check at `src_c/mtr/mtrGroup.c:751`
- **Category / severity:** memory safety / medium
- **Status:** VERIFIED — `c_defects/repro/cd017_mtr_readgroups_overflow.c` (san)
- **Found by:** P0-support (Deviations; difftest found the -O2 build accepting 33-36 character tokens); SAN (known-defects `mtr_long`).
- **Trigger:** A group file line `0 2 DDDD...D` with a 40-character flag token.
- **Expected:** NULL (tokens longer than 32 characters are rejected by the following check).
- **Actual (libcudd 3.0.0, 2026-12-14):** `AddressSanitizer: stack-buffer-overflow ... WRITE of size 41 ... 'attrib' (line 734) <== Memory access at offset 113 overflows this variable` (in `scanf`, called from `Mtr_ReadGroups`). In the plain -O2 build gcc drops the later `strlen(attrib) > 32` test, so some 33-36 character tokens are accepted. **Correction (2026-12-14, upstream report):** the plain -O2 build also accepts the 40-character token of the reproducer, not only 33-36 character ones.
- **Port:** fixed in the port (rejects every token longer than 32); pinned by `cudd/tests/support_mtr.rs::grouped_order_and_reorder` (32 accepted, 33 rejected)
- **Suggested fix:** Use a field width: `fscanf(fp, "%d %d %32s", ...)`.
- **Upstream report:** [upstream_reports/CD-017.md](upstream_reports/CD-017.md)

<a id="cd-018"></a>

### CD-018: Mtr_ReadGroups leaks the partial tree on an unknown flag letter

- **C location:** `src_c/mtr/mtrGroup.c:778-779` (`Mtr_ReadGroups`, `default: return NULL;`)
- **Category / severity:** ref leak / low
- **Status:** VERIFIED — `c_defects/repro/cd018_mtr_readgroups_leak.c` (san (LeakSanitizer))
- **Found by:** P0-support (Deviations).
- **Trigger:** `Mtr_ReadGroups` on `0 2 D\n2 2 X\n`.
- **Expected:** NULL with the partial tree freed (every other error path calls `Mtr_FreeTree(root)`).
- **Actual (libcudd 3.0.0, 2026-12-14):** `LeakSanitizer: detected memory leaks`, 96 bytes in 2 allocations from `Mtr_InitTree` and `Mtr_MakeGroup`.
- **Port:** fixed in the port (Rust frees the tree); pinned by `cudd/tests/support_mtr.rs::grouped_order_and_reorder` (`"0 4 X"` gives `None`)
- **Suggested fix:** `Mtr_FreeTree(root); return(NULL);`
- **Upstream report:** [upstream_reports/archive/CD-018.md](upstream_reports/archive/CD-018.md)

<a id="cd-019"></a>

### CD-019: Mtr_MakeGroup accepts a group that partially overlaps a later sibling

- **C location:** `src_c/mtr/mtrGroup.c:241-245` (`Mtr_MakeGroup`)
- **Category / severity:** wrong result / low
- **Status:** VERIFIED — `c_defects/repro/cd019_mtr_makegroup_overlap.c` (plain)
- **Found by:** G4b (probe `.temp/scratch-g4b/probe_mtr.c`, PROGRESS Deviations/G4b).
- **Trigger:** Tree [0,8); groups [0,3), [3,6), then [0,5).
- **Expected:** NULL for [0,5) (it cuts the group [3,6)), as the function does for the other cut cases.
- **Actual (libcudd 3.0.0, 2026-12-14):** `[0,5): accepted`, tree `(0(0(0,2)4)(3,5)7)`: [0,5) and [3,6) overlap. The loop only advances `last` over children that end inside the new group and never checks whether the next child starts inside it. Group sifting on such trees can loop forever (G4b).
- **Port:** kept faithful; pinned by `support-difftest/tests/diff_mtr.rs::mtr_group_sequences_match_c` (make_group sequences compared with C); difftests never create partially overlapping groups
- **Suggested fix:** After the loop, return NULL if `last->younger != NULL && last->younger->low < low + size`.
- **Upstream report:** [upstream_reports/CD-019.md](upstream_reports/CD-019.md)

<a id="cd-020"></a>

### CD-020: EpdGetString / EpdGetExponentDecimal dereference NULL when the formatted number has no exponent

- **C location:** `src_c/epd/epd.c:892-894` (`EpdGetExponentDecimal`), `src_c/epd/epd.c:121-125` (`EpdGetString`), `src_c/epd/epd.c:1021-1033` (`IsNanDouble`)
- **Category / severity:** crash / low
- **Status:** VERIFIED — `c_defects/repro/cd020_epd_no_exponent.c` (plain)
- **Found by:** P0-support (Deviations).
- **Trigger:** `EpdGetExponentDecimal(NAN)` (positive quiet NaN); `EpdGetString` of the EpDouble 1.0 * 2^-1074.
- **Expected:** A defined result (e.g. 0, and `"4.940656e-324"`).
- **Actual (libcudd 3.0.0, 2026-12-14):** Both children killed by signal 11: `%E` of NaN is `NAN` (no `E`), and for 2^-1074 the decimal mantissa becomes inf/NaN (`pow(2, n)` underflows in `EpdPow2Decimal`), so `strstr` returns NULL and `sscanf(NULL)`/`sprintf(NULL + 1)` crash. `IsNanDouble` only recognises one NaN bit pattern.
- **Port:** defined behaviour for UB (returns the `%e` text / 0); pinned by no dedicated test (`support-difftest/tests/diff_epd.rs` skips foreign NaNs, `foreign_nan`)
- **Suggested fix:** Check `pos != NULL`; use `isnan`/`isinf` instead of bit patterns.
- **Upstream report:** [upstream_reports/CD-020.md](upstream_reports/CD-020.md)

<a id="cd-021"></a>

### CD-021: Cudd_EpdCountMinterm of the zero function returns a tiny non-zero number

- **C location:** `src_c/cudd/cuddUtil.c:697-698` (`Cudd_EpdCountMinterm`), `src_c/epd/epd.c:802-817` (`EpdNormalize`)
- **Category / severity:** wrong result / low
- **Status:** VERIFIED — `c_defects/repro/cd021_epd_countminterm_zero.c` (plain)
- **Found by:** spec (spec/REPORT.md 4.2, `epd_count_minterm`); P0-support (epd quirk noted in the port).
- **Trigger:** `Cudd_EpdCountMinterm(dd, Cudd_ReadLogicZero(dd), 3, &e)`.
- **Expected:** 0 (`EpdIsZero(&e)`).
- **Actual (libcudd 3.0.0, 2026-12-14):** `mantissa 1, binary exponent -1020, EpdIsZero = 0`: `max - max` is normalised to 1.0 * 2^(e-1023) because `EpdNormalize` has no zero case.
- **Port:** kept faithful; pinned by `cudd/src/epd/mod.rs::tests::convert_and_print` (zero normalises to 1.0 * 2^-1023); `spec-vs-c/tests/rust_port.rs::rust_vs_c_bdd_util` (`epd_count_minterm`)
- **Suggested fix:** Return early for a zero value in `EpdNormalize` (keep exponent 0).
- **Related:** CD-152 (C_DEFECTS_R2.md, 2026-12-14) is the non-zero subnormal case of the same `EpdNormalize` root cause.
- **Upstream report:** [upstream_reports/CD-021.md](upstream_reports/CD-021.md)

<a id="cd-022"></a>

### CD-022: Cudd_ApaPrintExponential with negative precision reads outside the digit array

- **C location:** `src_c/cudd/cuddApa.c:673` (`last = ddMin(first + precision, decimalDigits)`), `src_c/cudd/cuddApa.c:691-693`
- **Category / severity:** memory safety / low
- **Status:** VERIFIED — `c_defects/repro/cd022_apa_printexp_negative_precision.c` (san)
- **Found by:** P0-support (Deviations); SAN (known-defects `apa_negprec`).
- **Trigger:** `Cudd_ApaPrintExponential(stdout, 2, 12345, -40)`.
- **Expected:** A defined output, or a rejected precision.
- **Actual (libcudd 3.0.0, 2026-12-14):** `AddressSanitizer: heap-buffer-overflow ... READ of size 1 ... cuddApa.c:691 in Cudd_ApaPrintExponential` (`decimal[last]` with `last = first + precision < 0`; ASan attributes the address to the neighbouring heap block); the call then prints `e+04` and returns 1.
- **Port:** defined behaviour for UB (digits outside the array read as 0, prints only the exponent); pinned by `cudd/src/cudd/apa.rs::tests::exponential_with_out_of_range_precision_does_not_panic`
- **Suggested fix:** Reject `precision < 1` or clamp `last` to `[first, decimalDigits]`.
- **Upstream report:** [upstream_reports/CD-022.md](upstream_reports/CD-022.md)

<a id="cd-023"></a>

### CD-023: Cudd_ApaIntDivision divides through double and returns wrong digits

- **C location:** `src_c/cudd/cuddApa.c:325-327` (`Cudd_ApaIntDivision`); callers `Cudd_ApaCompareRatios` (`:470-472`) and `Cudd_ApaPrintDensity` (`:922`)
- **Category / severity:** wrong result / low
- **Status:** VERIFIED — `c_defects/repro/cd023_apa_int_division.c` (plain)
- **Found by:** VERIF-1 (Kani harness `apa_int_division_exact`); SAN (UBSan float-cast overflow at cuddApa.c:327). Merged duplicates: the SAN float-cast report is the same rounding problem.
- **Trigger:** `0xfffffffe_ffffffff / 0xffffffff` and `0xfffffffe_12345679 / 0xffffffff` (2 digits).
- **Expected:** q = 0x00000000_ffffffff with r = 0xfffffffe, resp. r = 0x12345678.
- **Actual (libcudd 3.0.0, 2026-12-14):** `q = 00000000_00000000, r = 00000000` (the quotient digit rounds up to 2^32 and wraps); `q = 00000000_ffffffff, r = 12345800`. The function is deprecated. **Correction (2026-12-14, upstream report):** it is used by `Cudd_ApaPrintDensity` as well as `Cudd_ApaCompareRatios`, and UBSan also reports the float-to-unsigned conversion at `cuddApa.c:326` (`4.29497e+09 is outside the range of representable values of type 'unsigned int'`).
- **Port:** kept faithful; pinned by `cudd/tests/verif_c_defects.rs::apa_int_division_inexact_like_c`
- **Suggested fix:** Use 64-bit integer arithmetic (as `Cudd_ApaShortDivision` does).
- **Upstream report:** [upstream_reports/CD-023.md](upstream_reports/CD-023.md)

## BDD operations (CD-024 to CD-044)

<a id="cd-024"></a>

### CD-024: bddAndAbstract / SolveEqn read the cube index through a complemented cube pointer (crash)

- **C location:** `src_c/cudd/cuddAndAbs.c:228` (`cuddBddAndAbstractRecur`), `src_c/cudd/cuddBddAbs.c:390` (`cuddBddExistAbstractRecur`, reached from AndAbstract's `g == 1` terminal case without the public positive-cube check), `src_c/cudd/cuddSolve.c:213` (`cuddSolveEqnRecur`)
- **Category / severity:** crash / medium
- **Status:** VERIFIED — `c_defects/repro/cd024_andabstract_negcube.c` (plain)
- **Found by:** V-spec (spec/REPORT.md 4.1, AMBIGUITIES B-1), SAN (verif-san/REPORT.md "AndAbstract neg cube", cuddBddAbs.c:390), V-panic (obj argument check); merged: these three
- **Trigger:** `Cudd_bddAndAbstract(dd, x1 ^ x2, 1, Cudd_Not(x1))`
- **Expected:** NULL (as `Cudd_bddExistAbstract` does: "Can only abstract positive cubes") or a documented result; the doc does not require a positive cube
- **Actual (libcudd 3.0.0, 2026-12-14):** `Cudd_bddExistAbstract(f, !x1) -> NULL` with the error message, then the child running `Cudd_bddAndAbstract(f, 1, !x1)` is "killed by signal 11 (Segmentation fault)"
- **Port:** defined behaviour for UB: the C-style port reads the regular node of the cube (handles cannot be misaligned), no crash; the obj layer rejects complemented cubes with `Err(InvalidArg)` on `trans-v2-panic` (unmerged). Pinned by `spec-vs-c/tests/bdd.rs::crash_and_abstract_negative_literal_cube` (C side, ignored) and `trans-v2-panic:cudd-rs/cudd/tests/panic_regress.rs::more_invalid_arguments_are_errors` (unmerged)
- **Suggested fix:** check the cube with `Cudd_CheckCube`-style test (or `Cudd_IsComplement(cube)`) in `Cudd_bddAndAbstract[Limit]` and `Cudd_SolveEqn`, as the sibling abstractions do
- **Upstream report:** [upstream_reports/CD-024.md](upstream_reports/CD-024.md)

<a id="cd-025"></a>

### CD-025: Cudd_Inequality with N = 0 returns the complement of the documented constant

- **C location:** `src_c/cudd/cuddPriority.c:730-733` (`Cudd_Inequality`, N == 0 terminal case); doc at 682-684
- **Category / severity:** wrong result / medium
- **Status:** VERIFIED — `c_defects/repro/cd025_inequality_n0.c` (plain)
- **Found by:** V-spec (spec/REPORT.md D-B1, AMBIGUITIES B-19)
- **Trigger:** `Cudd_Inequality(dd, 0, 1, NULL, NULL)` and `Cudd_Inequality(dd, 0, -2, NULL, NULL)`
- **Expected:** the constant `0 >= c`: 0 for c = 1, 1 for c = -2 ("x - y >= c" with no bits means 0 >= c). `Cudd_Disequality` handles N = 0 correctly
- **Actual (libcudd 3.0.0, 2026-12-14):** `Inequality(N=0, c=1) = 1 (expected 0)`, `Inequality(N=0, c=-2) = 0 (expected 1)`
- **Port:** kept faithful; pinned by `spec-vs-c/tests/rust_port.rs::rust_vs_c_bdd` (shared failing name `inequality/N=0`) and `spec-vs-c/tests/bdd.rs::deviation_inequality_n0` (strict, ignored)
- **Suggested fix:** return `c <= 0 ? one : zero` for N == 0
- **Upstream report:** [upstream_reports/CD-025.md](upstream_reports/CD-025.md)

<a id="cd-026"></a>

### CD-026: Cudd_Inequality / Cudd_Disequality evaluate undefined shifts (1 << -1, left shift of negative values)

- **C location:** `src_c/cudd/cuddPriority.c:724`, `:912` (`invalidIndex = 1 << (N-1)`); `:764`, `:779`, `:794` (Inequality) and `:951`, `:966`, `:981` (Disequality) (`j << 1` with negative j)
- **Category / severity:** UB / low
- **Status:** VERIFIED — `c_defects/repro/cd026_priority_shift_ub.c` (san)
- **Found by:** SAN (verif-san/REPORT.md, new finding behind D-B1)
- **Trigger:** `Cudd_Inequality(dd, 0, 5, ..)`, `Cudd_Disequality(dd, 0, 5, ..)`, `Cudd_Inequality(dd, 2, -1, x, y)`
- **Expected:** no undefined behaviour (use unsigned arithmetic or multiplication)
- **Actual (libcudd 3.0.0, 2026-12-14):** UBSan: `cuddPriority.c:724:26: runtime error: shift exponent -1 is negative`, `cuddPriority.c:912:26: ... shift exponent -1 is negative`, `cuddPriority.c:764:21: runtime error: left shift of negative value -1` (also 779, 794). Results are those of x86 wrapping (no visible effect besides CD-025)
- **Port:** defined behaviour for UB: `wrapping_shl` in `cudd/src/cudd/priority.rs` reproduces the x86 values; checked by `spec-vs-c/tests/rust_port.rs::rust_vs_c_bdd` (same results as C on every inequality/disequality case)
- **Suggested fix:** compute with `unsigned` or `j * 2`; guard N == 0 before `1 << (N-1)`
- **Upstream report:** [upstream_reports/CD-026.md](upstream_reports/CD-026.md)

<a id="cd-027"></a>

### CD-027: Cudd_Inequality / Cudd_Disequality with N = 31 overflow `1 << N` and return a wrong constant

- **C location:** `src_c/cudd/cuddPriority.c:737-738` (`Cudd_Inequality` range test); same expression at `:925` (`Cudd_Disequality`) and in the loop bounds `:761`, `:948`
- **Category / severity:** wrong result / medium (raised from UB / low (2026-12-14, upstream report): with gcc -O2 every N = 31 result is a wrong constant, a silently wrong result for an unusual but legal N)
- **Status:** VERIFIED — `c_defects/repro/cd027_inequality_n31.c` (plain); UBSan reports `cuddPriority.c:737:12: runtime error: left shift of 1 by 31 places cannot be represented in type 'int'`
- **Found by:** V-panic (core-fix e3b9c22, probe scratch-panic/c/ineq.c, extreme constants); re-scoped here
- **Trigger:** `Cudd_Inequality(dd, 31, INT_MIN, x, y)` with 31-bit x and y
- **Expected:** the constant 1 (every difference of two 31-bit numbers is >= INT_MIN), as for N = 30
- **Actual (libcudd 3.0.0, 2026-12-14):** `Inequality(N=30, c=INT_MIN) = 1 (expected 1)`, `Inequality(N=31, c=INT_MIN) = 0 (expected 1)`. **Understated before (2026-12-14, upstream report):** at -O2, `Cudd_Inequality(dd, 31, c, x, y)` returns the constant 0 and `Cudd_Disequality(dd, 31, c, x, y)` the constant 1 for every c tested (INT_MIN, -5, 0, 7, ...); `c - 1`, `c + 1`, `c + 2` and `mask << 1` (which reaches 2^31) also overflow for N = 31 at extreme c. N = 30 works.
- **Port:** defined behaviour for UB: the port uses `wrapping_shl`/`wrapping_neg` (x86 values), so it returns the same 0 as C; the c - 1 / c + 1 arithmetic is wrapping since core-fix e3b9c22 on `trans-v2-panic`, pinned by `trans-v2-panic:cudd-rs/cudd/tests/panic_regress.rs::extreme_constants_in_priority_functions_like_c` (unmerged). No test pins N = 31
- **Suggested fix:** reject N > 30 or compute the bounds in 64-bit arithmetic; the upstream report has a tested diff (48000 random evaluations each for N = 2, 30, 31, UBSan-clean together with CD-026's diff)
- **Notes:** The V-panic note also lists `c - 1` / `c + 1` overflow for INT_MIN / INT_MAX. In C the terminal range test returns before that arithmetic for N <= 30 (UBSan reports nothing for `scratch-panic/c/ineq.c`), so that part was a port-only issue; the defect in C is the N = 31 shift.
- **Upstream report:** [upstream_reports/CD-027.md](upstream_reports/CD-027.md)

<a id="cd-028"></a>

### CD-028: Cudd_bddClosestCube on an empty argument converts 2^31 to int (float-cast overflow)

- **C location:** `src_c/cudd/cuddPriority.c:1363` (`*distance = (int) rdist;`), bound `CUDD_CONST_INDEX + 1.0` set at `:1323`
- **Category / severity:** UB / low
- **Status:** VERIFIED — `c_defects/repro/cd028_closestcube_floatcast.c` (san)
- **Found by:** G1b (PROGRESS Deviations), V-spec (AMBIGUITIES B-17), SAN
- **Trigger:** `Cudd_bddClosestCube(dd, 0, x0, &d)`
- **Expected:** a defined "no pair" answer (NULL, or a documented distance)
- **Actual (libcudd 3.0.0, 2026-12-14):** UBSan: `cuddPriority.c:1363:5: runtime error: 2.14748e+09 is outside the range of representable values of type 'int'`; C returns a node with `distance -2147483648`
- **Port:** defined behaviour for UB: `c_double_to_int` emulates x86 `cvttsd2si` (INT_MIN), same value as C; compared by `difftest/tests/lockstep_g1b.rs` and `spec-vs-c/tests/rust_port.rs::rust_vs_c_bdd`
- **Suggested fix:** return early (NULL / distance -1) when f or g is 0
- **Upstream report:** [upstream_reports/CD-028.md](upstream_reports/CD-028.md)

<a id="cd-029"></a>

### CD-029: Cudd_FindTwoLiteralClauses reads past the clause arrays when variable 0 is not on top

- **C location:** `src_c/cudd/cuddEssent.c:793-813` (merge loop of `computeClauses`, 775-900; ASan points at `:794`), `:1203-1215` (`beforep` orders the sentinel before a clause whose first literal is ~x0; the old `:1368` was wrong); arrays allocated at `:964`
- **Category / severity:** memory safety / high (raised from medium (2026-12-14, upstream report): a three-variable function under a non-identity order, as any reordering produces, crashes the plain library)
- **Status:** VERIFIED — `c_defects/repro/cd029_essent_sentinel_overrun.c` (san)
- **Found by:** G1b (difftest SIGSEGV), SAN (probe only)
- **Trigger:** 400 random f over 5 variables with the order 3 1 4 0 2 (`Cudd_ShuffleHeap`), `Cudd_FindTwoLiteralClauses(dd, f)`
- **Expected:** no out-of-bounds access for any variable order
- **Actual (libcudd 3.0.0, 2026-12-14):** ASan: `heap-buffer-overflow ... in computeClauses .../cuddEssent.c:793` (array allocated in `computeClauses` cuddEssent.c:964); the difftest also saw SIGSEGV. **Correction (2026-12-14, upstream report):** the plain -O2 build crashes too (SIGSEGV, exit status 139) for f = (x0 ^ x1) & !x2 under the order x1 x0 x2; the upstream ASan run reports line 794
- **Port:** fixed in the port: `computeClauses` never selects an exhausted list (`cudd/src/cudd/essent.rs`); every other choice is `beforep`'s. Pinned by `cudd/tests/oracle_g1b.rs::essential_and_two_literal_clauses_permuted_order` (the difftest skips such f on the C side)
- **Suggested fix:** treat the sentinel as larger than every literal in `beforep`. The upstream report's tested diff instead makes the merge loop test for an exhausted list explicitly and never compares a sentinel with a clause (all 65536 functions of 4 variables under all 24 orders ASan/UBSan-clean; unchanged output for the identity order); CD-030's diff contains it
- **Upstream report:** [upstream_reports/CD-029.md](upstream_reports/CD-029.md)

<a id="cd-030"></a>

### CD-030: Cudd_FindTwoLiteralClauses misses implied clauses under a non-identity variable order

- **C location:** `src_c/cudd/cuddEssent.c:775-900` (`computeClauses` merges lists sorted by variable index), `:1355-1375` (`beforep`)
- **Category / severity:** wrong result / low
- **Status:** VERIFIED — `c_defects/repro/cd030_tlc_order_incomplete.c` (plain)
- **Found by:** G1b (PROGRESS "C behaviour that is reproduced"), V-spec (AMBIGUITIES B-13, identity order only)
- **Trigger:** f with truth table 0xf513 over x0..x3, once in the identity order and once in the order x0 x3 x1 x2
- **Expected:** the same set of two-literal clauses in both orders (the clauses are a property of f), here (~x1 | x3)
- **Actual (libcudd 3.0.0, 2026-12-14):** `identity order: (~x1 | x3)`, `order x0 x3 x1 x2: (none)`
- **Port:** kept faithful; pinned by `cudd/tests/oracle_g1b.rs::essential_and_two_literal_clauses_permuted_order` (soundness only under permuted orders) and the lockstep comparison in `difftest/tests/lockstep_g1b.rs`
- **Suggested fix:** merge the lists by level (`perm[index]`) rather than by index
- **Upstream report:** [upstream_reports/CD-030.md](upstream_reports/CD-030.md)

<a id="cd-031"></a>

### CD-031: Cudd_CofMinterm on a constant reads past its one-element result array

- **C location:** `src_c/cudd/cuddSign.c:137`, `:140` (`Cudd_CofMinterm` reads `values[size-1]` / `dd->perm[CUDD_CONST_INDEX]`); the array is allocated with one entry in `ddCofMintermAux` at `:223`
- **Category / severity:** memory safety / medium
- **Status:** VERIFIED — `c_defects/repro/cd031_cofminterm_constant.c` (san)
- **Found by:** G1b (PROGRESS Deviations), V-spec (spec/REPORT.md 3.3 item 2, `cof_minterm`), SAN; merged: these three
- **Trigger:** `Cudd_CofMinterm(dd, Cudd_ReadOne(dd))` with 3 variables
- **Expected:** an array of `size + 1` entries, all 1.0 (every cofactor of 1 has all of its minterms)
- **Actual (libcudd 3.0.0, 2026-12-14):** ASan: `heap-buffer-overflow ... READ of size 8 ... in Cudd_CofMinterm .../cuddSign.c:137` (and :140), "8 bytes after 8-byte region" allocated at cuddSign.c:223. Unsanitised, C returns garbage values (spec: 244 or 245 of 369 cases pass, varying between runs)
- **Port:** fixed in the port: the result has `size + 1` entries filled with the constant's value (`cudd/src/cudd/sign.rs`). Pinned by `spec-vs-c/tests/rust_port.rs::rust_vs_c_bdd_util` (`cof_minterm` is the documented C-only failure) and `cudd/tests/oracle_g1b.rs::cof_minterm_and_correlation`
- **Suggested fix:** allocate `size + 1` entries and fill them for constants
- **Upstream report:** [upstream_reports/CD-031.md](upstream_reports/CD-031.md)

<a id="cd-032"></a>

### CD-032: Cudd_bddNPAnd is not non-polluting; NPAnd(f, f) returns 1

- **C location:** `src_c/cudd/cuddGenCof.c:1087` (`if (f == g) return(one)`), `:1161-1170` (`cuddBddNPAndRecur` switches to `cuddBddAndRecur` once the top variables meet); doc at `:241-246`
- **Category / severity:** wrong result / medium (category changed from doc mismatch (2026-12-14, upstream report): `NPAnd(f, f) = 1` and `NPAnd(0, 0) = 1` are wrong results, not only a documentation mismatch; the pollution part stays a doc-vs-code decision)
- **Status:** VERIFIED — `c_defects/repro/cd032_npand_pollutes.c` (plain)
- **Found by:** V-spec (spec/REPORT.md 4.2, AMBIGUITIES U-25); the G1a oracle had encoded the C behaviour
- **Trigger:** `Cudd_bddNPAnd(dd, x0, x2)` and `Cudd_bddNPAnd(dd, x0, x0)`
- **Expected:** "the variables that appear in the result also appear in f": a function of x0 only; f NPAnd f = f AND f = x0
- **Actual (libcudd 3.0.0, 2026-12-14):** `NPAnd(x0, x2) == x0 & x2; support of result != {x0}`, `NPAnd(x0, x0) = 1 (expected x0 = x0 AND x0)`
- **Port:** kept faithful; pinned by `spec-vs-c/tests/rust_port.rs::rust_vs_c_bdd_util` (shared failing name `bdd_np_and`), `spec-vs-c/tests/bdd_util.rs::deviation_bdd_np_and` (strict, ignored) and the lockstep `G1aOp::NPAnd` in `difftest/tests/lockstep_g1a.rs`
- **Suggested fix:** the terminal case for `f == g` must return f; for the pollution, fix the doc (the operation quantifies only variables of g above the top of f), or recurse with NPAnd instead of AND (design decision: the upstream report gives both options, its diff implements the doc fix)
- **Upstream report:** [upstream_reports/CD-032.md](upstream_reports/CD-032.md)

<a id="cd-033"></a>

### CD-033: Cudd_SubsetWithMaskVars reads mask-variable weights by variable index but stores them by mask position

- **C location:** `src_c/cudd/cuddUtil.c:1719-1725` (`weight[i] = ...` for the i-th mask variable), `:1798` (`weight[indices[i]] >= 0.0`), `:3991` (`ddPickRepresentativeCube`: `weight[N->index] >= 0.0`); doc at `:1669-1678`
- **Category / severity:** wrong result / medium
- **Status:** VERIFIED — `c_defects/repro/cd033_subset_mask_weight_index.c` (plain)
- **Found by:** V-spec (spec/REPORT.md 4.2, AMBIGUITIES U-14)
- **Trigger:** f = x1 ? (x0 & x2) : x0 with x1 on top (`Cudd_ShuffleHeap` 1 0 2), vars x0..x2, mask = {x1}
- **Expected:** weight(x1) = 2 - 4 = -2 < 0, so the documented procedure takes the ELSE branch: x1 = 0 in the result
- **Actual (libcudd 3.0.0, 2026-12-14):** `weight(x1) = -2 -> doc: choose ELSE (x1 = 0)`, `result: x1 = 1, result <= f: 1, minterms 1` (weight[1] is still 0 and `>= 0.0` picks THEN; the weight of x1 sits in weight[0])
- **Port:** kept faithful; pinned by `spec-vs-c/tests/rust_port.rs::rust_vs_c_bdd_util` (shared failing name `subset_with_mask_vars`) and `spec-vs-c/tests/bdd_util.rs::deviation_subset_with_mask_vars`
- **Suggested fix:** store `weight[maskVars[i]->index]`; use `> 0.0` as documented
- **Upstream report:** [upstream_reports/CD-033.md](upstream_reports/CD-033.md)

<a id="cd-034"></a>

### CD-034: Cudd_bddCharToVect components can be larger than f; NULL in a manager with no variables

- **C location:** `src_c/cudd/cuddGenCof.c:461-470` (doc: "Each BDD in the vector is not larger than the BDD of the given characteristic function"), `Cudd_bddCharToVect` at `:480`
- **Category / severity:** doc mismatch / low
- **Status:** VERIFIED — `c_defects/repro/cd034_chartovect_size.c` (plain)
- **Found by:** V-spec (spec/REPORT.md 4.2, AMBIGUITIES U-27)
- **Trigger:** `Cudd_bddCharToVect(dd, 1)` and `Cudd_bddCharToVect(dd, f)` with f = 0x959A over 4 variables; `Cudd_bddCharToVect` in a manager with 0 variables
- **Expected:** every component no larger than |f|; an empty vector for 0 variables
- **Actual (libcudd 3.0.0, 2026-12-14):** `f = 1: |f| = 1, components: 2 2 2 2`, `f = 0x959A: |f| = 6, components: 2 2 5 7`, `0 variables, f = 1: NULL`
- **Port:** kept faithful; pinned by `spec-vs-c/tests/rust_port.rs::rust_vs_c_bdd_util` (shared failing name `bdd_char_to_vect`) and `spec-vs-c/tests/bdd_util.rs::deviation_bdd_char_to_vect`
- **Suggested fix:** weaken the doc (the bound does not hold for projection functions)
- **Upstream report:** [upstream_reports/CD-034.md](upstream_reports/CD-034.md)

<a id="cd-035"></a>

### CD-035: Cudd_bddCharToVect releases the wrong slots after a reordering (uninitialised pointer dereference)

- **C location:** `src_c/cudd/cuddGenCof.c:501-504` (clean-up loop `Cudd_IterDerefBdd(dd, vect[dd->invperm[j]])` uses the new `invperm`); `vect` from `ALLOC` at `:490`
- **Category / severity:** memory safety / medium
- **Status:** VERIFIED — `c_defects/repro/cd035_chartovect_reorder_cleanup.c` (plain); ASan build: `SEGV on unknown address ... in Cudd_IterDerefBdd cuddRef.c:202` called from `Cudd_bddCharToVect cuddGenCof.c:503`
- **Found by:** VERIF-2 mutation study (verif/MUTATION_REPORT.md section 6, item 2: "not reproduced in C"); reproduced in C here for the first time
- **Trigger:** f = random sum of 40 cubes over 10 variables, `Cudd_AutodynEnable(SIFT)`, next reordering threshold just above the live nodes, `Cudd_bddCharToVect(dd, f)`
- **Expected:** the retry loop recomputes the vector and returns it
- **Actual (libcudd 3.0.0, 2026-12-14):** child running the first trial: "killed by signal 11 (Segmentation fault)"
- **Port:** defined behaviour for UB: the port pre-fills the vector with placeholder handles, so the clean-up releases placeholders and leaks the filled slots (4 references in 12 calls) but stays memory-safe; result correct after the retry. Pinned by `cudd/tests/oracle_mutation_gaps.rs::char_to_vect_retry_after_forced_reordering`
- **Suggested fix:** remember the filled slots (e.g. index list) or clean up with the invperm saved before the call
- **Upstream report:** [upstream_reports/CD-035.md](upstream_reports/CD-035.md)

<a id="cd-036"></a>

### CD-036: Cudd_bddConstrainDecomp(0) returns all-one components (conjunction 1, not 0)

- **C location:** `src_c/cudd/cuddGenCof.c:1521` (`cuddBddConstrainDecomp`: `if (Cudd_IsConstantInt(f)) return(1);`); components initialised to 1 at `:372`; doc at `:317` ("conjunctive decomposition")
- **Category / severity:** wrong result / low
- **Status:** VERIFIED — `c_defects/repro/cd036_constraindecomp_zero.c` (plain)
- **Found by:** V-spec (spec/REPORT.md 4.2, AMBIGUITIES U-26)
- **Trigger:** `Cudd_bddConstrainDecomp(dd, 0)` with 3 variables
- **Expected:** components whose conjunction is 0
- **Actual (libcudd 3.0.0, 2026-12-14):** `ConstrainDecomp(0): conjunction of the components = 1 (expected 0)`
- **Port:** kept faithful; pinned by `spec-vs-c/tests/rust_port.rs::rust_vs_c_bdd_util` (shared failing name `bdd_constrain_decomp`), `spec-vs-c/tests/bdd_util.rs::deviation_bdd_constrain_decomp` and the vector lockstep `G1aOp::ConstrainDecomp` in `difftest/tests/lockstep_g1a.rs`
- **Suggested fix:** for f = 0 set one component to 0
- **Upstream report:** [upstream_reports/CD-036.md](upstream_reports/CD-036.md)

<a id="cd-037"></a>

### CD-037: Cudd_bddLargestPrimeUnate(0) returns the constant 1

- **C location:** `src_c/cudd/cuddSat.c:1683-1690` (`ddGetLargestCubeUnate` starts from `res = DD_ONE` and never enters its loop for a constant); entry `Cudd_bddLargestPrimeUnate` at `:910`, call at `:936`
- **Category / severity:** wrong result / low
- **Status:** VERIFIED — `c_defects/repro/cd037_largestprimeunate_zero.c` (plain)
- **Found by:** V-spec (spec/REPORT.md 4.2, AMBIGUITIES U-22)
- **Trigger:** `Cudd_bddLargestPrimeUnate(dd, 0, x0 & x1)`
- **Expected:** no implicant exists: NULL or 0 (1 does not imply 0)
- **Actual (libcudd 3.0.0, 2026-12-14):** `LargestPrimeUnate(0) = 1 (expected 0 / no implicant)`
- **Port:** kept faithful; pinned by `spec-vs-c/tests/rust_port.rs::rust_vs_c_bdd_util` (shared failing name `bdd_largest_prime_unate`) and `spec-vs-c/tests/bdd_util.rs::deviation_bdd_largest_prime_unate`
- **Suggested fix:** return 0 (or NULL) for f = 0
- **Upstream report:** [upstream_reports/CD-037.md](upstream_reports/CD-037.md)

<a id="cd-038"></a>

### CD-038: Cudd_FirstPrime promises an irredundant cover; cudd.h and the code produce redundant ones

- **C location:** `src_c/cudd/cuddUtil.c:2090` (doc of `Cudd_FirstPrime`, at `:2107`: "a prime and irredundant cover") vs `src_c/cudd/cudd.h:404` (`Cudd_ForeachPrime`: "prime, but not necessarily irredundant")
- **Category / severity:** doc mismatch / low
- **Status:** VERIFIED — `c_defects/repro/cd038_foreachprime_redundant.c` (plain)
- **Found by:** V-spec (spec/REPORT.md 4.2, AMBIGUITIES U-16; C redundant in 7 of 280 cases)
- **Trigger:** f over x0..x3 with truth table 0x0e67, `Cudd_ForeachPrime(dd, f, f, gen, cube)`
- **Expected:** an irredundant cover (per cuddUtil.c)
- **Actual (libcudd 3.0.0, 2026-12-14):** `primes (x0..x3): 100- 010- -101 10-0 01-0 -000`, `prime 010- is covered by the other primes`
- **Port:** kept faithful; pinned by `spec-vs-c/tests/rust_port.rs::rust_vs_c_bdd_util` (shared failing name `foreach_prime_irredundant`) and `spec-vs-c/tests/bdd_util.rs::deviation_foreach_prime_irredundant`
- **Suggested fix:** fix the doc in cuddUtil.c (cudd.h is right)
- **Upstream report:** [upstream_reports/CD-038.md](upstream_reports/CD-038.md)

<a id="cd-039"></a>

### CD-039: Cudd_SplitSet with m above the minterm count of S recurses until the stack overflows

- **C location:** `src_c/cudd/cuddSplit.c:133` (only `m > 2^n` is rejected), `:176-184` (no `m > num` check before `cuddSplitSetRecur`), `cuddSplitSetRecur` at `:224` (`:333-336` / `:356-359` recurse on the missing difference); the endless recursion itself is in `mintermsFromUniverse` (`:549-564`, about 131000 frames with `numVars` going negative; corrected 2026-12-14 from the upstream report)
- **Category / severity:** crash / medium
- **Status:** VERIFIED — `c_defects/repro/cd039_splitset_infeasible_m.c` (plain)
- **Found by:** V-spec (AMBIGUITIES U-15, child-process test), SAN (stack overflow), V-panic (obj check); merged: these three
- **Trigger:** `Cudd_SplitSet(dd, x1, {x0, x1}, 2, 3.0)` (S has 2 minterms)
- **Expected:** NULL (m cannot be satisfied)
- **Actual (libcudd 3.0.0, 2026-12-14):** child "killed by signal 11 (Segmentation fault)" (stack overflow)
- **Port:** kept faithful in the C-style port (unbounded recursion); the obj layer returns `Err(InvalidArg)` on `trans-v2-panic` (unmerged). Pinned by `spec-vs-c/tests/bdd_util.rs::deviation_split_set_infeasible` (child process) and `trans-v2-panic:cudd-rs/cudd/tests/panic_regress.rs::more_invalid_arguments_are_errors` (unmerged)
- **Suggested fix:** return NULL when `m > num` after `bddAnnotateMintermCount`
- **Upstream report:** [upstream_reports/CD-039.md](upstream_reports/CD-039.md)

<a id="cd-040"></a>

### CD-040: Cudd_SplitSet leaks references (double cuddRef of selectMintermsFromUniverse results)

- **C location:** `src_c/cudd/cuddSplit.c:516-517` (`selectMintermsFromUniverse` returns its result referenced), `:159-161` (caller references it again; one `cuddDeref` at `:197`); same pattern for the recursive callers at `:248`, `:269`, `:382`, `:400`
- **Category / severity:** ref leak / medium
- **Status:** VERIFIED — `c_defects/repro/cd040_splitset_ref_leak.c` (plain)
- **Found by:** G5-approx (PROGRESS "C quirks kept"), X-cpp (53 of 2000 random calls with m = 1 leak), V-panic; merged: these three
- **Trigger:** `Cudd_SplitSet(dd, 1, {x0, x1, x2}, 3, 1.0)`, then `Cudd_RecursiveDeref` of the result
- **Expected:** `Cudd_CheckZeroRef` back to its value before the call (0)
- **Actual (libcudd 3.0.0, 2026-12-14):** `Cudd_CheckZeroRef before 0, after releasing the result 4 (expected 0)`
- **Port:** kept faithful (node counters equal C's); pinned by `difftest/tests/lockstep_g5.rs` (`SplitSet` op, hard counters vs C) and `cudd/tests/obj_refcount.rs::split_set_contract` (contract only)
- **Suggested fix:** drop the extra `cuddRef` in the callers (or return the result unreferenced)
- **Upstream report:** [upstream_reports/CD-040.md](upstream_reports/CD-040.md)

<a id="cd-041"></a>

### CD-041: Cudd_MinHammingDist can return less than the true minimum distance

- **C location:** `src_c/cudd/cuddPriority.c:1850`, `:1882` (`cuddMinHammingDistRecur`, at `:1826`: memo table looked up / filled by node only, table created at `:1281`); `Cudd_MinHammingDist` at `:1271`, doc at `:1256-1262`
- **Category / severity:** wrong result / medium
- **Status:** VERIFIED — `c_defects/repro/cd041_minhammingdist_memo.c` (plain)
- **Found by:** G1b (PROGRESS "C behaviour that is reproduced"), V-verif (salt 1 seed 100734 root cause)
- **Trigger:** f = minterms {27, 28} over x0..x4, reference minterm 2, upperBound 3 (fresh manager)
- **Expected:** the true minimum (3, which is not below the bound, so 3 = upperBound)
- **Actual (libcudd 3.0.0, 2026-12-14):** `true minimum distance 3, upperBound 3: Cudd_MinHammingDist = 2 (expected 3)`
- **Port:** kept faithful; pinned by `cudd/tests/oracle_g1b.rs::min_hamming_dist` (C quirk reproduced, exact when `upperBound > 2 * nvars`) and the lockstep comparison in `difftest/tests/lockstep_g1b.rs`
- **Suggested fix:** key the memo on (node, residual bound) or store only exact (untruncated) distances
- **Upstream report:** [upstream_reports/CD-041.md](upstream_reports/CD-041.md)

<a id="cd-042"></a>

### CD-042: ClippingAnd / ClippingAndAbstract / ClosestCube results depend on computed-table contents (addresses)

- **C location:** `src_c/cudd/cuddClip.c` (`cuddBddClippingAndRecur`, `cuddBddClipAndAbsRecur`: results at any depth cached under the operand key), `src_c/cudd/cuddPriority.c` (`cuddBddClosestCube`: results under any bound cached)
- **Category / severity:** nondeterminism / low
- **Status:** NOT REPRODUCED — no reproducer kept (probe `.temp/scratch-defects/forkB/clip.c`)
- **Found by:** G1b (PROGRESS "C behaviour that is reproduced": "C's results even vary from run to run (ASLR)"), V-spec (approx informative rows)
- **Trigger:** 2000 `Cudd_bddClippingAnd` / `Cudd_bddClippingAndAbstract` calls (depth 2..6, 14 variables, 256 cache slots), run 10 times with ASLR on and 8 times with different heap offsets before `Cudd_Init`
- **Expected:** the result depends only on the arguments (or the doc says it may vary)
- **Actual (libcudd 3.0.0, 2026-12-14):** the digest of all results was identical in every run (`aa1e200a7bda9e6d`); no run-to-run variation observed in this setting. The dependence on cache contents is real (the cache key omits the depth / bound) and shows as C-vs-port differences in the difftest
- **Port:** kept faithful; the difftest checks these functions semantically on both sides (`difftest/tests/lockstep_g1b.rs`, `clipping_semantic` / `closest_cube_semantic`)
- **Notes:** Status reflects only the run-to-run claim; the history dependence itself is by design of the cache key and not a crash or wrong answer.
- **Upstream report:** none written: NOT REPRODUCED (UPSTREAM-A wrote reports only for VERIFIED and SOURCE-ONLY entries)

<a id="cd-043"></a>

### CD-043: cuddEstimateCofactor sets the complement bit where it must toggle it (missed recombinations)

- **C location:** `src_c/cudd/cuddUtil.c:3354` (`ptrE = Cudd_Complement(ptrE);` in `cuddEstimateCofactor` at `:3285`); entry `Cudd_EstimateCofactor` at `:471`
- **Category / severity:** wrong result / low
- **Status:** VERIFIED — `c_defects/repro/cd043_estimatecofactor_complement.c` (plain; contains a verbatim copy of the C function and a one-token fixed copy)
- **Found by:** P0-core (PROGRESS: "keeps C's Cudd_Complement ... where a toggle might be intended; difftest found the difference"); confirmed here
- **Trigger:** random 6-variable functions (sums/xors of cubes); `Cudd_EstimateCofactor(dd, f, i, phase)` vs the same code with `Cudd_Not(ptrE)`
- **Expected:** when the THEN result is complemented, the pair (T, E) is normalised to (!T, !E); the lookup then finds the recombined node
- **Actual (libcudd 3.0.0, 2026-12-14):** `case 9, x3 phase 0: Cudd_EstimateCofactor = 11 (copied C code 11), with Cudd_Not = 10, true cofactor size 10` (also 10 vs 8 and 12 vs 10 in two more cases)
- **Port:** kept faithful; the value is compared with C by the core lockstep `difftest/tests/lockstep.rs` (`Op::EstimateCofactor`)
- **Suggested fix:** use `Cudd_Not(ptrE)`
- **Notes:** Only an estimate gets worse (never a crash); but the code is plainly a typo for the normalisation used everywhere else in CUDD.
- **Upstream report:** [upstream_reports/CD-043.md](upstream_reports/CD-043.md)

<a id="cd-044"></a>

### CD-044: Failure paths with missing or wrong NULL checks (class entry)

- **C location:** see the list of sites below
- **Category / severity:** crash / medium (raised from low (2026-12-14, upstream report): the crashes need a failure (node or memory limit, timeout, termination callback, reordering), which is this catalogue's definition of medium)
- **Status:** VERIFIED for four sites. Round 2: `addWalshInt` and `BuildConjuncts` (fault-injection reproducer `cd044b` in C_DEFECTS_R2.md). 2026-12-14 (upstream report): `Cudd_addXeqy` (3 crashes in 11 injected failures) and `cuddAddOuterSumRecur` (5 crashes in 29), with the standalone fault-injection program of [upstream_reports/CD-044.md](upstream_reports/CD-044.md) (not copied to `c_defects/repro/`). The other sites (Squeeze, Decreasing, dddmp loader) are SOURCE-ONLY: each needs an allocation failure, timeout or termination request at a specific point (a Squeeze + autodyn probe with 206 reorderings did not reach the c-remap failure)
- **Found by:** G1a (Squeeze), G3-add (Walsh, OuterSum), G1b (Xeqy, Decreasing), G5-approx (BuildConjuncts, via ConjunctsAux), G6-dddmp (array load); merged into one entry
- **Trigger:** allocation failure / reordering / timeout inside the listed calls
- **Expected:** the failure is propagated (NULL) with references released
- **Actual (libcudd 3.0.0, 2026-12-14):** Walsh, Xeqy, OuterSum and GenConjDecomp crash under fault injection (see Status); the other sites are source reading. The upstream report also found that the Decreasing site is benign (the computed-table lookup ignores NULL data, so the cached NULL only evicts an entry), that 114 injected failures in `Cudd_bddSqueeze` did not reach the c-remap branches, and that the dddmp `failure` label leaks the nodes already loaded (not fixed by its diff). Sites:
  - `src_c/cudd/cuddGenCof.c:2043-2044` and `:2065-2066` (`cuddBddSqueeze`, both c-remap branches): `t = cuddBddSqueeze(..); cuddRef(t);` without a NULL check (a reordering inside the recursion returns NULL);
  - `src_c/cudd/cuddAddWalsh.c:357-358` (`addWalshInt`): `t = Cudd_addIte(..); if (u == NULL)` tests the wrong variable;
  - `src_c/cudd/cuddPriority.c:413-414` (`Cudd_addXeqy`): `u = Cudd_addIte(dd, x[i], v, w); if (w == NULL)` tests the wrong variable, then `cuddRef(u)`;
  - `src_c/cudd/cuddMatMult.c:635-636`, `:646-647` (`cuddAddOuterSumRecur`): `cuddRef` of the results of `cuddUniqueConst` / `Cudd_addApply` without NULL checks;
  - `src_c/cudd/cuddDecomp.c:1882-1892` (`BuildConjuncts`, called by `cuddConjunctsAux`, `h2 == NULL`): the clean-up dereferences nodes that are also released by the caller's path (double deref). **Correction:** this is not memory-out only. AUDIT5 reached it through reordering (cuddDecomp.c:1881-1889, `factorsNv->g` / `factorsNnv->h` dereferenced twice). At seed 323, salt 9001, step 990, `Cudd_DebugCheck` fails on both sides (ref 4294967295). At seed 326, salt 77, C aborts in GC 9 steps later. Test: `gen_conj_decomp_double_deref_under_reordering` (trans-v2-audit5, merged). **Not rare (2026-12-24):** with ordinary automatic sifting and no failure, 203 of 541 calls with a reordering inside corrupt the manager or crash (program in the upstream report). `ZeroCase` also leaks `g1` when `h2` fails (fixed by the diff of CD-164);
  - `src_c/cudd/cuddSat.c:446-452` (`Cudd_Decreasing`, also `Cudd_Increasing`): a NULL from the recursion (termination / timeout via `checkWhetherToGiveUp`) is inserted into the computed table;
  - `src_c/dddmp/dddmpLoad.c:1091-1108` (`DddmpCuddDdArrayLoad`): NULL from `Cudd_bddIthVar` / `Cudd_bddIte` / `Cudd_addIte` goes to `cuddRef(pnodes[i])`
- **Port:** fixed in the port where it changes nothing else: Squeeze and OuterSum return NULL, Walsh/Xeqy test the right variable, Decreasing does not cache NULL, the dddmp loader takes the failure path; the `BuildConjuncts` double deref was kept faithful until 2026-12-24 and is fixed now (P-34; pinned by `cudd/tests/panic_regress.rs::gen_decomp_with_automatic_reordering_keeps_the_counts`). Most paths are unreachable in Rust (allocation aborts); fault-injection coverage in `difftest/tests/fault_injection.rs` (from trans-v2-gaps, merged into trans-v2 08e76c6)
- **Suggested fix:** add the missing / corrected NULL checks (tested diff in the upstream report: 0 crashes and 0 DebugCheck errors under the same fault injection, apart from CD-003's key count after Walsh)
- **Upstream report:** [upstream_reports/CD-044.md](upstream_reports/CD-044.md)

## ADD operations (CD-045 to CD-060)

<a id="cd-045"></a>

### CD-045: addApply operators: a failed terminal case is read as "not terminal" (Minus with reordering, constant ops out of memory) -> SIGSEGV

- **C location:** `src_c/cudd/cuddAddApply.c:318` (`Cudd_addMinus`: `if (F == DD_ZERO(dd)) return(cuddAddNegateRecur(dd,G));`), `:146/:187/:288/:322` (Plus/Times/Divide/Minus return `cuddUniqueConst(...)`), `:770` (`cuddAddApplyRecur`: `res = (*op)(dd,&f,&g); if (res != NULL) return(res);`), `:847` (same in `cuddAddMonadicApplyRecur`, `Cudd_addLog`)
- **Category / severity:** crash / high
- **Status:** VERIFIED — `c_defects/repro/cd045_addapply_terminal_null.c` (plain)
- **Found by:** VERIF-2 mutation study (`verif/minus_reorder.c`, MUTATION_REPORT §6.1); V-gaps fault injection (`verif/apply_const_oom.c` (from trans-v2-gaps, merged into trans-v2 08e76c6)); G3 deviations. Merged duplicates: the Minus/reordering crash (VERIF-2, G3-add) and the constant-op out-of-memory crash (V-gaps) have the same root cause.
- **Trigger:** (1) `Cudd_addApply(dd, Cudd_addMinus, 2*A, B)` on random 8-variable 0-1 ADDs with sifting enabled and `Cudd_SetNextReordering(dd, 0)`: the reordering fires inside `cuddAddNegateRecur`. (2) `Cudd_addApply(dd, Cudd_addPlus, x0+2, 2*x1)` after emptying the free list (`dd->nextFree = NULL`) and `Cudd_SetMaxLive(dd, 0)`: `cuddUniqueConst` fails in the terminal case.
- **Expected:** (1) the retry loop of `Cudd_addApply` recomputes and returns 2A - B; (2) NULL with `CUDD_TOO_MANY_NODES`.
- **Actual (libcudd 3.0.0, 2026-12-14):** `Minus child killed by signal 11 (Segmentation fault)`; `Plus child killed by signal 11 (Segmentation fault)`.
- **Port:** fixed in the port (operators return `AopTerm::{Terminal, NotTerminal, Failed}` internally; a failure after a reordering, or a failed `cuddUniqueConst`, ends the recursion with NULL so the retry loop recomputes; a timeout without reordering on a non-constant G stays "not terminal" exactly as in C); pinned by `cudd/tests/oracle_g3_reorder.rs::add_apply_operators_retry_after_forced_reordering`, `difftest/tests/minus_termination_g3.rs` (C in child processes)
- **Suggested fix:** Give operator callbacks a separate failure indication (e.g. return `DD_NON_CONSTANT`-like sentinel or check `dd->reordered`/error code after a NULL terminal result).
- **Upstream report:** [upstream_reports/CD-045.md](upstream_reports/CD-045.md)

<a id="cd-046"></a>

### CD-046: cuddAddNonSimComposeRecur writes past its cofactor vectors (heap buffer overflow)

- **C location:** `src_c/cudd/cuddCompose.c:1519/1525` (`vect1 = ALLOC(DdNode *,lastsub)`), `:1547` (`vect1[index] = vect0[index] = NULL;`) in `cuddAddNonSimComposeRecur`; missed site added 2026-12-14 (upstream report, source reading): in deeper calls `vector` is such a short vector, and `cuddAddIteRecur(dd,vector[index],T,E)` at `:1571` can read past it as well
- **Category / severity:** memory safety / high
- **Status:** VERIFIED — `c_defects/repro/cd046_nonsimcompose_overflow.c` (san)
- **Found by:** G1a difftest (crashed the difftest); SAN `known-defects.c nonsim`; spec §6.1. Merged: G1a deviation and SAN finding.
- **Trigger:** Order 2,0,1 (`Cudd_ShuffleHeap`), f = x0 + x2, vector = {x1, x1, x2} (x0 := x1, so `lastsub` = 1); the top variable has index 2 >= lastsub.
- **Expected:** Composition result x1 + x2, no out-of-bounds access.
- **Actual (libcudd 3.0.0, 2026-12-14):** `ERROR: AddressSanitizer: heap-buffer-overflow ... WRITE of size 8 ... in cuddAddNonSimComposeRecur cuddCompose.c:1547` (8 bytes after an 8-byte region allocated at cuddCompose.c:1525).
- **Port:** fixed in the port (arrays sized to cover the top index; unsubstituted variables use their projection function); pinned by `cudd/tests/oracle_g1a_add.rs::add_non_sim_compose_oracle`, `difftest/tests/lockstep_g1a.rs::lockstep_g1a_add_non_sim_interacting` (C side filtered by `non_sim_filter`)
- **Suggested fix:** Allocate the vectors with `dd->size` entries, or skip the store when `index >= lastsub` (the latter does not cover the read at `:1571`; the upstream report's tested diff sizes the vectors for all variables).
- **Upstream report:** [upstream_reports/CD-046.md](upstream_reports/CD-046.md)

<a id="cd-047"></a>

### CD-047: Cudd_addNonSimCompose: both cofactors share one cache key, so the else branch can reuse the then result

- **C location:** `src_c/cudd/cuddCompose.c:1494-1506` (key1 = key0 = key with the variable abstracted), `:1464` (`cuddCacheLookup(dd,DD_ADD_NON_SIM_COMPOSE_TAG,f,key,cube)`)
- **Category / severity:** wrong result / medium
- **Status:** VERIFIED — `c_defects/repro/cd047_nonsimcompose_cache_key.c` (plain)
- **Found by:** G1a (PROGRESS deviations), spec `add_non_sim_compose` (A section, §4.3.1), SAN `known-defects.c nonsim_key`. Merged: G1a and spec findings.
- **Trigger:** Identity order, f = x1, vector = {x2, x0, x2} (x0 := x2, x1 := x0).
- **Expected:** Doc (cuddCompose.c:636-641): non-simultaneous composition, deepest variable first: x1 -> x0 -> x2, result x2.
- **Actual (libcudd 3.0.0, 2026-12-14):** `NonSimCompose(f = x1; x0 := x2, x1 := x0) = 1 (expected x2)`.
- **Port:** kept faithful (results then depend on cache contents, so C and Rust may differ when slot collisions differ); pinned by `cudd/tests/oracle_g1a_add.rs::add_non_sim_compose_c_cache_defect`; spec gate `spec-vs-c/tests/rust_port.rs::rust_vs_c_add` (`add_non_sim_compose` fails on both sides)
- **Suggested fix:** Keep distinct keys for the two branches (do not abstract the variable when a substituted function depends on it), or include the branch in the cache key.
- **Upstream report:** [upstream_reports/CD-047.md](upstream_reports/CD-047.md)

<a id="cd-048"></a>

### CD-048: Cudd_addResidue ignores CUDD_RESIDUE_TC

- **C location:** `src_c/cudd/cuddAddWalsh.c:235-239` (`Cudd_addResidue`: the two's-complement adjustment of the MSB weight runs after the last layer has used it); doc `:126-132`
- **Category / severity:** wrong result / medium
- **Status:** VERIFIED — `c_defects/repro/cd048_residue_tc.c` (plain)
- **Found by:** G3 ("C quirks kept"), spec `add_residue@tc` (A-13, §4.3.2).
- **Trigger:** `Cudd_addResidue(dd, 1, 4, CUDD_RESIDUE_TC, 0)`, evaluated at x0 = 1.
- **Expected:** The 1-bit two's-complement number 1 is -1; -1 mod 4 = 3.
- **Actual (libcudd 3.0.0, 2026-12-14):** `Residue(n=1, m=4, TC): x0=0 -> 0 (expected 0), x0=1 -> 1 (expected 3)`.
- **Port:** kept faithful; pinned by `spec-vs-c/tests/rust_port.rs::rust_vs_c_add`; strict C test `spec-vs-c/tests/add.rs::dev_add_residue_tc` (ignored)
- **Suggested fix:** Apply the MSB adjustment before building the layer of bit n-1 (i.e. when k == n - 2 updates the residue for the next bit).
- **Upstream report:** [upstream_reports/CD-048.md](upstream_reports/CD-048.md)

<a id="cd-049"></a>

### CD-049: Cudd_addMatrixMultiply: computed-table key omits the summation variables z

- **C location:** `src_c/cudd/cuddMatMult.c:378-380` (`addMMRecur`: `cuddCacheLookup2(dd, addMMRecur, A, B)`) and the matching insert
- **Category / severity:** wrong result / high
- **Status:** VERIFIED — `c_defects/repro/cd049_matmult_cache_key.c` (plain)
- **Found by:** G3 ("addMMRecur keys the cache on (A, B) only"), spec `add_matrix_multiply@reuse` (A-14, §4.3.3). Merged: G3 quirk and spec finding.
- **Trigger:** A = x0 XNOR x1, B = 1: `Cudd_addMatrixMultiply(A, B, {x0,x1})`, then `Cudd_addMatrixMultiply(A, B, {x1})` in the same manager.
- **Expected:** 2, then 1 (a fresh manager gives 1).
- **Actual (libcudd 3.0.0, 2026-12-14):** `MM(A,1,{x0,x1}) = const 2`; `then MM(A,1,{x1}) = const 2 (expected constant 1)`; `in a fresh manager = const 1`.
- **Port:** kept faithful (difftest uses one z set per run); pinned by `spec-vs-c/tests/rust_port.rs::rust_vs_c_add`; strict C test in `spec-vs-c/tests/add.rs` (`add_matrix_multiply@reuse`)
- **Suggested fix:** Include the z cube in the key (3-operand cache entry), or flush/tag per call.
- **Upstream report:** [upstream_reports/CD-049.md](upstream_reports/CD-049.md)

<a id="cd-050"></a>

### CD-050: Cudd_addRoundOff: computed-table key omits the number of digits N

- **C location:** `src_c/cudd/cuddAddNeg.c:238-239` (`cuddAddRoundOffRecur`: `cuddCacheLookup1(dd, Cudd_addRoundOff, f)`)
- **Category / severity:** wrong result / high
- **Status:** VERIFIED — `c_defects/repro/cd050_roundoff_cache_key.c` (plain)
- **Found by:** G3 ("ignores N in its cache key"), spec `add_round_off@second_n` (A-11, §4.3.4).
- **Trigger:** f = x0 ? 2.0 : 0.123: `Cudd_addRoundOff(f, 0)` then `Cudd_addRoundOff(f, 2)`.
- **Expected:** Second call: x0 ? 2 : 0.13.
- **Actual (libcudd 3.0.0, 2026-12-14):** `RoundOff(f, 0) at x0=0: 1`; `RoundOff(f, 2) at x0=0: 1 (expected 0.13)`.
- **Port:** kept faithful; pinned by `spec-vs-c/tests/rust_port.rs::rust_vs_c_add`; strict C test `add_round_off@second_n` in `spec-vs-c/tests/add.rs`
- **Suggested fix:** Key the cache on (f, constant node of trunc) with a 2-operand entry.
- **Upstream report:** [upstream_reports/CD-050.md](upstream_reports/CD-050.md)

<a id="cd-051"></a>

### CD-051: Cudd_EqualSupNorm: computed-table key omits the tolerance

- **C location:** `src_c/cudd/cuddSat.c:796-801` (`cuddCacheLookup2(dd,(DD_CTFP)Cudd_EqualSupNorm,f,g)`; only successes are cached)
- **Category / severity:** wrong result / high
- **Status:** VERIFIED — `c_defects/repro/cd051_supnorm_cache_key.c` (plain)
- **Found by:** spec `equal_sup_norm@reuse` (A-23, §4.3.5).
- **Trigger:** f = x0 ? 1.25 : 1.0, g = 1: tolerance 0.5, then tolerance 0.1.
- **Expected:** 1, then 0 (a fresh manager gives 0).
- **Actual (libcudd 3.0.0, 2026-12-14):** `EqualSupNorm(f, 1, 0.5) = 1`; `then EqualSupNorm(f, 1, 0.1) = 1 (expected 0; fresh manager gives 0)`.
- **Port:** kept faithful; pinned by `spec-vs-c/tests/rust_port.rs::rust_vs_c_add`; strict C test `equal_sup_norm@reuse` in `spec-vs-c/tests/add.rs`
- **Suggested fix:** Do not cache, or include the tolerance in the key (e.g. a constant node holding it as third operand).
- **Upstream report:** [upstream_reports/CD-051.md](upstream_reports/CD-051.md)

<a id="cd-052"></a>

### CD-052: Cudd_EqualSupNorm tests |f-g| < tolerance; the doc says less than or equal

- **C location:** `src_c/cudd/cuddInt.h:893` (`#define ddEqualVal(x,y,e) (ddAbs((x)-(y))<(e))`), used at `src_c/cudd/cuddSat.c:780`; doc `cuddSat.c:753-760` (line numbers corrected 2026-12-14, upstream report; previously `752-754`)
- **Category / severity:** doc mismatch / low
- **Status:** VERIFIED — `c_defects/repro/cd052_supnorm_strict.c` (plain)
- **Found by:** spec `equal_sup_norm@boundary` (A-23, §4.3.7).
- **Trigger:** f = 1, g = 1.5, tolerance 0.5.
- **Expected:** 1 (sup norm 0.5 <= 0.5).
- **Actual (libcudd 3.0.0, 2026-12-14):** `EqualSupNorm(1, 1.5, 0.5) = 0 (expected 1: sup norm 0.5 <= 0.5)`.
- **Port:** kept faithful; pinned by `spec-vs-c/tests/rust_port.rs::rust_vs_c_add`; strict C test `equal_sup_norm@boundary`
- **Suggested fix:** Fix the doc ("less than"), since `ddEqualVal` is used with strict semantics elsewhere.
- **Upstream report:** [upstream_reports/CD-052.md](upstream_reports/CD-052.md)

<a id="cd-053"></a>

### CD-053: Cudd_addEvalConst(0, constant g) returns g instead of the background value

- **C location:** `src_c/cudd/cuddAddIte.c:252-257` (`if (f == DD_ONE(dd) || cuddIsConstant(g)) return(g);` precedes `if (f == DD_ZERO(dd)) return(dd->background);`); doc `:223-225`
- **Category / severity:** doc mismatch / low
- **Status:** VERIFIED — `c_defects/repro/cd053_evalconst_zero.c` (plain)
- **Found by:** spec `add_eval_const@f_zero` (A-10, §4.3.8).
- **Trigger:** `Cudd_addEvalConst(dd, Cudd_ReadZero(dd), addConst(5))`.
- **Expected:** Doc: "If f is identically 0, the check is assumed to be successful, and the background value is returned" -> 0.
- **Actual (libcudd 3.0.0, 2026-12-14):** `addEvalConst(0, 5) = 5 (expected the background 0)`.
- **Port:** kept faithful; pinned by `spec-vs-c/tests/rust_port.rs::rust_vs_c_add`; strict C test `add_eval_const@f_zero`
- **Suggested fix:** Test `f == DD_ZERO(dd)` first, or document that a constant g is returned.
- **Upstream report:** [upstream_reports/CD-053.md](upstream_reports/CD-053.md)

<a id="cd-054"></a>

### CD-054: Cudd_addEvalConst never hits its own computed-table entries (lookup and insert keys differ)

- **C location:** `src_c/cudd/cuddAddIte.c:268` (`cuddConstantLookup(dd,DD_ADD_EVAL_CONST_TAG,f,g,g)`) vs `:289/:295/:299` (`cuddCacheInsert2(dd, Cudd_addEvalConst, f, g, ...)`)
- **Category / severity:** accounting / low
- **Status:** VERIFIED — `c_defects/repro/cd054_evalconst_never_hits.c` (plain)
- **Found by:** G3 ("C quirks kept on purpose").
- **Trigger:** Repeat an identical `Cudd_addEvalConst(f, g)` on non-constant operands and read `Cudd_ReadCacheLookUps`/`Cudd_ReadCacheHits` around the second call.
- **Expected:** The second call hits the entry inserted by the first.
- **Actual (libcudd 3.0.0, 2026-12-14):** `second identical call: 1 cache look-ups, 0 hits (expected at least 1 hit)`.
- **Port:** kept faithful (cache statistics are compared as soft counters by the G3 lockstep difftest); pinned by `difftest/tests/lockstep_g3.rs` (no dedicated test)
- **Suggested fix:** Insert with `cuddCacheInsert(dd, DD_ADD_EVAL_CONST_TAG, f, g, g, r)`.
- **Upstream report:** [upstream_reports/CD-054.md](upstream_reports/CD-054.md)

<a id="cd-055"></a>

### CD-055: Cudd_addIthBit / Cudd_addBddIthBit convert leaf values to int without range check (UB for inf/NaN/huge)

- **C location:** `src_c/cudd/cuddAddFind.c:258` (`addDoIthBit`: `value = (unsigned) (int) cuddV(f);`), `src_c/cudd/cuddBridge.c:771` (`addBddDoIthBit`: `value = (int) cuddV(f);`)
- **Category / severity:** UB / low
- **Status:** VERIFIED — `c_defects/repro/cd055_ithbit_float_cast.c` (san)
- **Found by:** G3 difftest (±inf leaves), SAN (float-cast-overflow). Merged: both.
- **Trigger:** ADD x0 ? +inf : 0, bit 3.
- **Expected:** Defined behaviour (e.g. documented saturation or an error).
- **Actual (libcudd 3.0.0, 2026-12-14):** `cuddAddFind.c:258:27: runtime error: inf is outside the range of representable values of type 'int'`; same at `cuddBridge.c:771:16`. x86-64 yields INT_MIN.
- **Port:** defined behaviour for UB (emulates x86-64 `cvttsd2si`: INT_MIN for NaN/out-of-range, `c_double_to_int` in `cudd/src/cudd/util_add.rs`); pinned by `difftest/tests/lockstep_g3.rs` (G3 lockstep with ±inf leaves, `difftest/src/ops_g3.rs`)
- **Suggested fix:** Range-check the value before the cast.
- **Upstream report:** [upstream_reports/CD-055.md](upstream_reports/CD-055.md)

<a id="cd-056"></a>

### CD-056: Cudd_addHarwell shifts by -1 for a one-column matrix with right-hand sides (UB; negative column count)

- **C location:** `src_c/cudd/cuddHarwell.c:359` (`*n = (1 << (lny - 1)) + nrhs;`), `:496` (`v = j + (1<< (lny-1));`)
- **Category / severity:** UB / medium (the upstream report classes it as UB and wrong result)
- **Status:** VERIFIED — `c_defects/repro/cd056_harwell_shift.c` (san)
- **Found by:** G3 readers difftest, SAN. Merged: both.
- **Trigger:** A valid Harwell-Boeing file with a 2x1 matrix and one right-hand side (lny = 0).
- **Expected:** n = 2 (one column plus one right-hand side), no UB.
- **Actual (libcudd 3.0.0, 2026-12-14):** `cuddHarwell.c:359:10: runtime error: shift exponent -1 is negative` (and `:496:12`); x86 masks the shift count to 31: `Cudd_addHarwell -> 1, m = 2, n = -2147483647`. **Understated before (2026-12-14, upstream report):** with no column variable there is only one column position, so the right-hand side is added onto column 0 of the matrix (E(0) = 4.5 in the report's example) instead of being stored in its own column: a wrong matrix, not only UB.
- **Port:** defined behaviour for UB (x86 shift-count masking via `wrapping_shl`, same values as the C binary); pinned by `difftest/tests/readers_g3.rs`; `cudd/tests/oracle_g3.rs::harwell_reader`
- **Suggested fix:** ~~Treat lny == 0 separately (`*n = 1 + nrhs`, v = j + 1).~~ Insufficient (upstream report): with zero column variables the right-hand side still lands on column 0. Use at least one column variable when there are right-hand sides (then `n = 2^0 + nrhs` and the right-hand side goes to column 1); tested diff in the upstream report.
- **Upstream report:** [upstream_reports/CD-056.md](upstream_reports/CD-056.md)

<a id="cd-057"></a>

### CD-057: Cudd_addRead / Cudd_bddRead accept negative dimensions; INT_MIN - 1 overflows

- **C location:** `src_c/cudd/cuddRead.c:170` and `:193` (`u--`/`v--` in `Cudd_addRead`), `:410/:425` (`Cudd_bddRead`)
- **Category / severity:** UB / low
- **Status:** VERIFIED — `c_defects/repro/cd057_addread_int_min.c` (san)
- **Found by:** V-panic (`scratch-panic/c/rdmin.c`, core-fix 64864f8 on trans-v2-panic).
- **Trigger:** `Cudd_addRead` of the header line `-2147483648 3`.
- **Expected:** Failure (0) for a negative dimension.
- **Actual (libcudd 3.0.0, 2026-12-14):** `cuddRead.c:170:6: runtime error: signed integer overflow: -2147483648 - 1 cannot be represented in type 'int'`; `add_read: r=1 nx=31 ny=2 m=-2147483648 n=3 size=31` (31 variables created).
- **Port:** defined behaviour for UB (wrapping arithmetic, same result as the C binary); pinned by `trans-v2-panic:cudd-rs/cudd/tests/panic_regress.rs::add_read_with_int_min_dimensions_like_c` (unmerged)
- **Suggested fix:** Reject m < 1 or n < 1 after reading the header.
- **Upstream report:** [upstream_reports/CD-057.md](upstream_reports/CD-057.md)

<a id="cd-058"></a>

### CD-058: cuddAddPermuteRecur leaks T and E when cuddUniqueInter fails (Cudd_addPermute, Cudd_addSwapVariables)

- **C location:** `src_c/cudd/cuddCompose.c:1076-1077` (`var = cuddUniqueInter(...); if (var == NULL) return(NULL);`)
- **Category / severity:** ref leak / medium
- **Status:** VERIFIED — `c_defects/repro/cd058_add_permute_leak.c` (plain)
- **Found by:** VERIF-2 mutation study (MUTATION_REPORT §6.3), V-gaps fault injection (`C_LEAKS` "AddPermute"). Merged: both.
- **Trigger:** 12 `Cudd_addPermute` calls (swap of two variables) on random 8-variable ADDs built without ADD projection functions, sifting enabled and `Cudd_SetNextReordering(dd, 0)` before each call; release everything.
- **Expected:** `Cudd_CheckZeroRef` = 0 (it is 0 in the same run without reordering).
- **Actual (libcudd 3.0.0, 2026-12-14):** `no reordering: ... Cudd_CheckZeroRef = 0`; `reordering forced inside the call: 12 Cudd_addPermute calls, 12 reorderings inside them, Cudd_CheckZeroRef = 5 (expected 0)`.
- **Port:** kept faithful (the port leaked 28 references in 12 calls in the mutation-study test; results after the retry are correct); pinned by `cudd/tests/oracle_mutation_gaps.rs::add_permute_retry_after_forced_reordering` (results only); `difftest/tests/fault_injection.rs` (from trans-v2-gaps, merged into trans-v2 08e76c6) (C_LEAKS, equal C/Rust counts)
- **Suggested fix:** Release T and E before returning NULL.
- **Upstream report:** [upstream_reports/CD-058.md](upstream_reports/CD-058.md)

<a id="cd-059"></a>

### CD-059: Cudd_addTimesPlus leaks the partial cube when Cudd_addIte fails

- **C location:** `src_c/cudd/cuddMatMult.c:180-184` (`if (w == NULL) { Cudd_RecursiveDeref(dd,tmp); return(NULL); }` without releasing `cube`)
- **Category / severity:** ref leak / low
- **Status:** VERIFIED — `c_defects/repro/cd059_timesplus_leak.c` (plain)
- **Found by:** V-gaps fault injection (`C_LEAKS` "TimesPlus").
- **Trigger:** A = B = 1, z = {x0, x1}; free list emptied and `Cudd_SetMaxLive(dd, 0)` so that `Cudd_addIte(x0, x1, 0)` fails.
- **Expected:** After restoring the limit and releasing all DDs, `Cudd_CheckZeroRef` = 0 (control without failure: 0).
- **Actual (libcudd 3.0.0, 2026-12-14):** `control (no allocation failure): CheckZeroRef after releasing all = 0`; `Cudd_addTimesPlus -> NULL (error code 2); ... after releasing all: 3 (expected 0)`.
- **Port:** kept faithful; pinned by `difftest/tests/fault_injection.rs` (from trans-v2-gaps, merged into trans-v2 08e76c6) (C_LEAKS, equal counts in C and Rust)
- **Suggested fix:** `Cudd_RecursiveDeref(dd,cube)` on that path.
- **Upstream report:** [upstream_reports/CD-059.md](upstream_reports/CD-059.md)

<a id="cd-060"></a>

### CD-060: NaN leaves are never shared (constant canonicity lost); 0 * inf = 0

- **C location:** `src_c/cudd/cuddTable.c:1557-1558` (corrected 2026-12-14, upstream report; previously `1554-1556`) (`cuddUniqueConst`: `looking->type.value == value || ddEqualVal(...)`, both false for NaN); `src_c/cudd/cuddAddApply.c:182` (`Cudd_addTimes`: F == 0 or G == 0 gives 0)
- **Category / severity:** accounting / low
- **Status:** VERIFIED — `c_defects/repro/cd060_nan_constants.c` (plain)
- **Found by:** V-gaps (`add_inf_leaves.rs`), G3 ("addLog on a non-positive leaf creates NaN constants, which never match"). Merged: both.
- **Trigger:** `Cudd_addApply(Cudd_addPlus, +inf, -inf)`, then `Cudd_addConst` of the resulting value; `Cudd_addApply(Cudd_addTimes, 0, +inf)`.
- **Expected:** One NaN constant (or a documented policy for NaN); IEEE 0 * inf = NaN.
- **Actual (libcudd 3.0.0, 2026-12-14):** `+inf + -inf = -nan; Cudd_addConst(that value) is a different node; keys grew by 2`; `0 * +inf = 0 (IEEE: nan)`.
- **Port:** kept faithful; pinned by `difftest/tests/add_inf_leaves.rs::add_times_with_infinite_leaves_matches_c` (from trans-v2-gaps, merged into trans-v2 08e76c6)
- **Suggested fix:** Compare constants bitwise for NaN (or canonicalise NaN) in `cuddUniqueConst`; document the 0 * inf convention.
- **Upstream report:** [upstream_reports/CD-060.md](upstream_reports/CD-060.md)

## ZDD operations (CD-061 to CD-071)

<a id="cd-061"></a>

### CD-061: cuddZddGetCofactors2 leaves *f1 unreferenced while computing *f0: ZDD dead counts drift, GC aborts (zddDivide, zddDivideF, zddUnateProduct)

- **C location:** `src_c/cudd/cuddZddFuncs.c:1444-1451` (`cuddZddGetCofactors2`: `*f1 = cuddZddSubset1(..)` is not referenced before `*f0 = cuddZddSubset0(..)`; the failure path derefs the unreferenced `*f1`)
- **Category / severity:** accounting / high
- **Status:** VERIFIED — `c_defects/repro/cd061_zdd_cofactors2_dead.c` (plain)
- **Found by:** G4a difftest (`scratch-g4a/c/dividef.c`, `c_dead_count_bug`), spec `zdd_divide`/`zdd_divide_f` (Z-26, §3.3.3, §4.4.3), V-gaps (failure path). Merged: all three.
- **Trigger:** (1) nz = 3, F = {{0},{0,1},{2},{1,2}}, G = {{1}}, `Cudd_zddDivide(F, G)`, then `Cudd_DebugCheck`. (2) 40 `Cudd_zddDivide` calls on random 8-variable families in one manager.
- **Expected:** Correct quotient {{0},{2}}, `Cudd_DebugCheck` = 0, no abort.
- **Actual (libcudd 3.0.0, 2026-12-14):** `quotient has 2 sets (expected 2)`; `Error: wrong number of dead nodes in ZDD`; `Cudd_DebugCheck = 1`; part 2: `cuddGarbageCollect: problem in table 0 / dead count != deleted`, child killed by signal 6 (Aborted).
- **Port:** fixed in the port (`cuddZddGetCofactors2` holds a reference on `*f1` while computing `*f0`; `cudd/src/cudd/zdd_funcs.rs:1008`); pinned by `cudd/tests/oracle_g4a.rs::divide_cofactors2_dead_counts`; spec gate `spec-vs-c/tests/rust_port.rs::rust_vs_c_zdd` (C-only failure); `spec-vs-c/tests/zdd.rs::zdd_divide_strict`
- **Suggested fix:** `Cudd_Ref(*f1)` before computing `*f0`, `Cudd_Deref(*f1)` after (and `Cudd_RecursiveDerefZdd` on failure).
- **Upstream report:** [upstream_reports/CD-061.md](upstream_reports/CD-061.md)

<a id="cd-062"></a>

### CD-062: Cudd_zddDiffConst caches DD_NON_CONSTANT under the cuddZddDiff tag; the next lookup dereferences NULL

- **C location:** `src_c/cudd/cuddZddSetop.c:259` (`cuddCacheInsert2(table, cuddZddDiff, P, Q, res)` with `res == DD_NON_CONSTANT`), `src_c/cudd/cuddCache.c:556-560` (`cuddCacheLookup2Zdd`: `data = Cudd_Regular(en->data); if (data->ref == 0) cuddReclaimZdd(...)` on `Cudd_Regular((DdNode *) 1) == NULL`)
- **Category / severity:** crash / high
- **Status:** VERIFIED — `c_defects/repro/cd062_zdd_diffconst_cache.c` (plain)
- **Found by:** G4a (`scratch-g4a/c/diffconst.c`), spec Z-8 / `zdd_diff_const_repeat` (§4.4.1), SAN (cuddCache.c:558 NULL deref). Merged: all three.
- **Trigger:** nz = 4, P = {{0}} ∪ {{1}}, Q = {{1}}: `Cudd_zddDiffConst(P, Q)` twice (or `Cudd_zddDiffConst` then `Cudd_zddDiff`).
- **Expected:** Both calls return the same value (`DD_NON_CONSTANT`).
- **Actual (libcudd 3.0.0, 2026-12-14):** `first zddDiffConst returned 0x1`; second call: child killed by signal 11 (Segmentation fault).
- **Port:** fixed in the port (core-fix: `cudd_cache_lookup2_zdd` does not reclaim `DD_NON_CONSTANT`); pinned by `cudd/tests/oracle_g4a.rs::diff_const_repeated_non_constant_lookup`; `spec-vs-c/tests/rust_port.rs::rust_zdd_crashing_checks`
- **Suggested fix:** Use a separate cache tag for `Cudd_zddDiffConst`, or skip the reclaim for `DD_NON_CONSTANT`.
- **Upstream report:** [upstream_reports/CD-062.md](upstream_reports/CD-062.md)

<a id="cd-063"></a>

### CD-063: Cudd_zddDiffConst revives a dead cached cuddZddDiff result that nobody owns: next GC aborts

- **C location:** `src_c/cudd/cuddZddSetop.c:235` (lookup shared with `cuddZddDiff`), `src_c/cudd/cuddCache.c:558-560` (`cuddReclaimZdd` of a dead cached result, returned to a caller that never references it)
- **Category / severity:** crash / high
- **Status:** VERIFIED — `c_defects/repro/cd063_zdd_diffconst_revive.c` (plain)
- **Found by:** X-ergo (obj `Zdd::leq`, C++ `ZDD::operator<=`).
- **Trigger:** a = {{0,2},{1}}, b = {{1}}: d = `Cudd_zddDiff(a, b)` (= {{0,2}}), release every other holder and `Cudd_RecursiveDerefZdd(d)`; `Cudd_zddDiffConst(a, b)`; garbage collection.
- **Expected:** Clean GC (the control run without `Cudd_zddDiffConst` exits normally).
- **Actual (libcudd 3.0.0, 2026-12-14):** `control without zddDiffConst: child exited with status 0`; with it: `Error: wrong number of dead nodes in ZDD`, `cuddGarbageCollect: problem in table 0 / dead count != deleted`, child killed by signal 6 (Aborted).
- **Port:** kept faithful in the C-style API; fixed in the obj layer only (`Zdd::leq` references and releases the result); pinned by `cudd/tests/obj_ergo.rs::zdd_leq_after_diff_survives_garbage_collection`
- **Suggested fix:** Give `Cudd_zddDiffConst` its own cache tag (it never needs node results), or return results only via a referencing wrapper.
- **Upstream report:** [upstream_reports/CD-063.md](upstream_reports/CD-063.md)

<a id="cd-064"></a>

### CD-064: Cudd_zddIthVar tests the index, not the level, against sizeZ - 1: wrong variable function or read of univ[sizeZ]

- **C location:** `src_c/cudd/cuddAPI.c:356` (`lower = (i < dd->sizeZ - 1) ? dd->univ[dd->permZ[i]+1] : DD_ONE(dd);`)
- **Category / severity:** wrong result / high
- **Status:** VERIFIED — `c_defects/repro/cd064_zdd_ithvar_order.c` (san)
- **Found by:** G4a (PROGRESS deviations, core-fix c217036), SAN `known-defects.c zdd_ithvar` (cuddAPI.c:356 / cuddTable.c:1488). Merged: the defined wrong-result case and the out-of-bounds case (same line).
- **Trigger:** nz = 4, ZDD order 3,1,2,0 (`Cudd_zddShuffleHeap`): (a) `Cudd_zddIthVar(3)` (index sizeZ-1 on the top level); (b) `Cudd_zddIthVar(0)` (index 0 on the last level).
- **Expected:** (a) the 8 subsets of {0,1,2,3} containing 3; (b) the 8 subsets containing 0, no out-of-bounds read. Any non-identity ZDD order (e.g. after ZDD reordering) is legal.
- **Actual (libcudd 3.0.0, 2026-12-14):** (a) `zddIthVar(3) with 3 on top: 1 sets (expected 8)`; (b) `AddressSanitizer: heap-buffer-overflow ... READ of size 8 ... in Cudd_zddIthVar cuddAPI.c:356` (0 bytes after the 32-byte `univ` array from cuddZddInitUniv). **Correction (2026-12-14, upstream report):** case (b) also crashes the plain build (`Segmentation fault`, exit status 139), so it is not sanitizer-only.
- **Port:** (a) kept faithful (C is defined there); (b) defined behaviour for UB (the port uses DD_ONE; difftest skips that case); pinned by `cudd/tests/oracle_g4a.rs::isop_and_cover_functions` (expects C's family for the defined case); `difftest/src/ops_g4a.rs` (skips the UB case: "zddIthVar C UB case skipped")
- **Suggested fix:** Test the level: `lower = (dd->permZ[i] < dd->sizeZ - 1) ? dd->univ[dd->permZ[i]+1] : DD_ONE(dd);`.
- **Upstream report:** [upstream_reports/CD-064.md](upstream_reports/CD-064.md)

<a id="cd-065"></a>

### CD-065: Cudd_zddIthVar computes its child before the retry loop: under ZDD auto-reordering it builds an illegal ZDD

- **C location:** `src_c/cudd/cuddAPI.c:356-360` (`lower` computed once, outside `do { ... } while (dd->reordered == 1)`), `:370-386` (filler loop bounds from the old `permZ[i]`)
- **Category / severity:** crash / medium
- **Status:** VERIFIED — `c_defects/repro/cd065_zdd_ithvar_autodyn.c` (plain)
- **Found by:** G4b (`scratch-g4b/probe_ithvar.c`).
- **Trigger:** nz = 12, identity order, a 40-set family; `Cudd_AutodynEnableZdd(SIFT)`, `Cudd_SetNextReordering(0)`, then `Cudd_zddIthVar(i)` (60 trials, each in a child process).
- **Expected:** The i-th variable function (2048 sets), `Cudd_DebugCheck` = 0.
- **Actual (libcudd 3.0.0, 2026-12-14):** `60 of 60 trials reordered inside zddIthVar; 54 gave an inconsistent manager or wrong family, 6 crashed`; DebugCheck reports `ZDD node has illegal children` (38 times; 0 times in a control that reorders explicitly before the call). Wrong counts after the reorder can also come from CD-064.
- **Port:** C-style layer kept faithful; object layer (`Cudd::zdd_var`) fixed on 2026-12-23: no automatic reordering during the call (the difftest never calls zddIthVar under ZDD auto-reordering); pinned by none (excluded by the G4b difftest generator, PROGRESS "G4b (ZDD reordering)")
- **Suggested fix:** Recompute `lower` (and the filler range) inside the retry loop, or disable auto-reordering for the call.
- **Upstream report:** [upstream_reports/CD-065.md](upstream_reports/CD-065.md)

<a id="cd-066"></a>

### CD-066: ZDD division by the empty family uses CUDD_CONST_INDEX as a variable: huge allocation / crash

- **C location:** `src_c/cudd/cuddZddFuncs.c:1139` (`cuddZddDivide`: `v = (int) g->index;` with g the constant 0), `:747` (`cuddZddWeakDiv`), same in `cuddZddDivideF` / `cuddZddWeakDivF`
- **Category / severity:** crash / medium
- **Status:** VERIFIED — `c_defects/repro/cd066_zdd_divide_by_empty.c` (plain)
- **Found by:** G4a (`scratch-g4a/c/oneshot162.c`), V-panic (obj InvalidArg).
- **Trigger:** f = {{0}}, g = empty family: `Cudd_zddDivide`, `Cudd_zddDivideF`, `Cudd_zddWeakDiv`, `Cudd_zddWeakDivF` (children with a 2 GB address-space limit).
- **Expected:** A defined result (or NULL with an error code).
- **Actual (libcudd 3.0.0, 2026-12-14):** Divide / DivideF: `CUDD: out of memory allocating 18446743953450467832 bytes`, exit status 1; WeakDiv / WeakDivF: killed by signal 11 (Segmentation fault).
- **Port:** kept faithful in the C-style API (difftest skips g = 0); the obj layer returns `Err(InvalidArg)` on trans-v2-panic; pinned by `trans-v2-panic:cudd-rs/cudd/tests/panic_regress.rs::clipping_depth_and_empty_divisor_are_errors` (unmerged)
- **Suggested fix:** Add the terminal case `if (g == zero)` (return the empty family or fail with CUDD_INVALID_ARG).
- **Upstream report:** [upstream_reports/CD-066.md](upstream_reports/CD-066.md)

<a id="cd-067"></a>

### CD-067: Cudd_zddIsop with L not <= U calls exit(1); Cudd_bddIsop crashes

- **C location:** `src_c/cudd/cuddZddIsop.c:246-248` (`cuddZddIsop`: `printf("*** ERROR : illegal condition for ISOP (U < L).\n"); exit(1);`); `cuddBddIsop` terminal cases `:569-572` only test L == 0 and U == 1
- **Category / severity:** crash / low
- **Status:** VERIFIED — `c_defects/repro/cd067_zdd_isop_exit.c` (plain)
- **Found by:** G4a (PROGRESS deviations), spec Z-17 (§4.4.5).
- **Trigger:** 2 BDD variables, `Cudd_zddVarsFromBddVars(dd, 2)`, L = 1, U = x0: `Cudd_zddIsop(L, U, &zi)` and `Cudd_bddIsop(L, U)`.
- **Expected:** NULL (the documented failure return) instead of terminating or crashing the application.
- **Actual (libcudd 3.0.0, 2026-12-14):** `*** ERROR : illegal condition for ISOP (U < L).`, `Cudd_zddIsop ... child exited with status 1`; `Cudd_bddIsop ... child killed by signal 11 (Segmentation fault)`.
- **Port:** defined behaviour for UB: `cuddZddIsop` prints the same message and panics instead of `exit(1)` (`cudd/src/cudd/zdd_isop.rs:149-150`); `Cudd_bddIsop` not checked; pinned by none specific (the message is in `cudd/src/cudd/zdd_isop.rs`)
- **Suggested fix:** Return NULL with `CUDD_INVALID_ARG` (and add the same check to `cuddBddIsop`).
- **Upstream report:** [upstream_reports/CD-067.md](upstream_reports/CD-067.md)

<a id="cd-068"></a>

### CD-068: Cudd_zddDagSize does not count terminals although documented as duplicating Cudd_DagSize

- **C location:** `src_c/cudd/cuddZddMisc.c:224-225` (`cuddZddDagInt`: constants count 0); doc `:93-94` ("@deprecated This function duplicates Cudd_DagSize")
- **Category / severity:** doc mismatch / low
- **Status:** VERIFIED — `c_defects/repro/cd068_zdd_dagsize_terminals.c` (plain)
- **Found by:** spec `zdd_dag_size` (§4.4.4).
- **Trigger:** {{}} (the constant one) and {{0}}.
- **Expected:** Same as `Cudd_DagSize`: 1 and 3.
- **Actual (libcudd 3.0.0, 2026-12-14):** `{{}}:  Cudd_zddDagSize 0, Cudd_DagSize 1`; `{{0}}: Cudd_zddDagSize 1, Cudd_DagSize 3`.
- **Port:** kept faithful; pinned by `spec-vs-c/tests/rust_port.rs::rust_vs_c_zdd`; strict C test `spec-vs-c/tests/zdd.rs::zdd_dag_size_strict`
- **Suggested fix:** Fix the doc ("counts internal nodes only").
- **Upstream report:** [upstream_reports/CD-068.md](upstream_reports/CD-068.md)

<a id="cd-069"></a>

### CD-069: Cudd_zddVarsFromBddVars(m > 1) without BDD variables reads an empty invpermZ and crashes

- **C location:** `src_c/cudd/cuddAPI.c:474` (`dd->treeZ->index = dd->invpermZ[0];` with sizeZ = 0), `:4751` (`addMultiplicityGroups`: `dd->permZ[auxnode->index]` with that garbage index)
- **Category / severity:** memory safety / low
- **Status:** VERIFIED — `c_defects/repro/cd069_zdd_vars_from_bdd_empty.c` (san)
- **Found by:** spec Z-6 / `zdd_vars_from_bdd_vars` (§4.4.2), SAN. Merged: both.
- **Trigger:** `Cudd_Init(0, 0, ...)`, `Cudd_zddVarsFromBddVars(dd, 2)`.
- **Expected:** 1 (nothing to create) or 0 with `CUDD_INVALID_ARG`.
- **Actual (libcudd 3.0.0, 2026-12-14):** `AddressSanitizer: SEGV on unknown address ... in addMultiplicityGroups cuddAPI.c:4751` (called from `Cudd_zddVarsFromBddVars` cuddAPI.c:495).
- **Port:** defined behaviour for UB (returns 0 with `CUDD_INVALID_ARG`); pinned by `spec-vs-c/tests/rust_port.rs::rust_zdd_crashing_checks` (Rust in-process, passes); C: `spec-vs-c/tests/zdd.rs::zdd_vars_from_bdd_vars_no_bdd_vars_strict`
- **Suggested fix:** Skip the group tree when `dd->sizeZ == 0`.
- **Upstream report:** [upstream_reports/CD-069.md](upstream_reports/CD-069.md)

<a id="cd-070"></a>

### CD-070: ZDD cover operations assume literal pairs (2i, 2i+1) on levels (2k, 2k+1) with 2i on top; adjacent but swapped pairs give illegal ZDDs

- **C location:** `src_c/cudd/cuddZddFuncs.c:1325-1329` (`cuddZddGetCofactors3`: `hv = level >> 1; ht = top >> 1;`), `:910-911` (`cuddZddWeakDivF`: `vf = top_f >> 1; vg = top_g >> 1;`), `cuddZddProduct` (`:344`); doc `:91-93` requires only adjacency. Root cause per the upstream report (2026-12-14): the pv-over-nv node construction in `cuddZddProduct` (`:481`, `:553`) and `cuddZddWeakDivF` (`:954`, `:964`)
- **Category / severity:** wrong result / medium
- **Status:** VERIFIED — `c_defects/repro/cd070_zdd_cover_order.c` (plain)
- **Found by:** G4b (`scratch-g4b/probe_cover.c`), V-panic (`scratch-panic/c/zprod2.c`: products after a ZDD shuffle; obj Err after ZDD reordering). Merged: both.
- **Trigger:** 4 BDD variables, `Cudd_zddVarsFromBddVars(dd, 2)`, ZDD order 1,0,3,2,5,4,7,6 (each pair adjacent, negative literal on top); `Cudd_zddProduct` of two random 3-cube covers (100 trials).
- **Expected:** Same product as under the identity order and `Cudd_DebugCheck` = 0 (the doc only asks for adjacent pairs).
- **Actual (libcudd 3.0.0, 2026-12-14):** `DebugCheck failures 0 with the identity order, 56 with swapped pairs (expected 0)`; `Error: ZDD node has illegal children`. Whole aligned pairs permuted (4,5,0,1,6,7,2,3) give no failure (0 of 300, scratch run).
- **Port:** kept faithful (C-style API; the difftest runs cover operations only when the precondition holds); the obj layer returns `Err` for product/weak_div after a ZDD reordering on trans-v2-panic; pinned by `cudd/tests/oracle_g4a.rs::isop_and_cover_functions` (orders that satisfy the precondition); `trans-v2-panic:cudd-rs/cudd/src/obj/DESIGN_OBJ.md` panic contract (unmerged)
- **Suggested fix:** Derive pair numbers from indices (`index >> 1`) and literal polarity from `index & 1`, or document the exact precondition and enforce it in ZDD group sifting. Design decision: the upstream report lists the options and has no tested diff.
- **Upstream report:** [upstream_reports/CD-070.md](upstream_reports/CD-070.md)

<a id="cd-071"></a>

### CD-071: cuddZddDivide / cuddZddDivideF leak r when the second recursive division fails

- **C location:** `src_c/cudd/cuddZddFuncs.c:1168-1174` (`cuddZddDivide`: `if (q == NULL)` path releases f1, f0, g1, g0 but not r), `:1265-1271` (same in `cuddZddDivideF`); second leak found 2026-12-14 (upstream report): `tmp` is not released when the following `cuddZddIntersect` fails (`:1176-1184`, `:1273-1281`)
- **Category / severity:** ref leak / low
- **Status:** VERIFIED (2026-12-14; was SOURCE-ONLY) — standalone reproducer in [upstream_reports/CD-071.md](upstream_reports/CD-071.md) (not copied to `c_defects/repro/`), run on 3.0.0 with CD-061's patch applied (without it CD-061's abort comes first)
- **Found by:** V-gaps fault injection (`C_LEAKS` "ZDivide": equal `Cudd_CheckZeroRef` counts in C and Rust).
- **Trigger:** An allocation failure (or reordering) inside the second `cuddZddDivide(dd, f0, g0)` call.
- **Expected:** All intermediate references released on failure.
- **Actual (libcudd 3.0.0, 2026-12-14):** Not isolated in a standalone C program: every C run of repeated `Cudd_zddDivide` is dominated by CD-061 (dead-count drift, GC abort) and failed ZDD allocations by CD-003 (keys counted before allocation), so a reference count after a failure cannot be attributed to this path alone. The leak is evident in the source (r referenced at :1163, not released at :1168-1174). **Reproduced since (2026-12-14, upstream report):** with CD-061 fixed, 200 `Cudd_zddDivide` calls under automatic ZDD reordering (111 reorderings) leave `Cudd_CheckZeroRef = 60` after every result is released; with the report's patch, 0.
- **Port:** kept faithful; pinned by `difftest/tests/fault_injection.rs` (from trans-v2-gaps, merged into trans-v2 08e76c6) (`C_LEAKS` "ZDivide")
- **Suggested fix:** `Cudd_RecursiveDerefZdd(dd, r)` on the `q == NULL` paths.
- **Upstream report:** [upstream_reports/CD-071.md](upstream_reports/CD-071.md)

## Variable reordering and group trees (CD-072 to CD-089)

<a id="cd-072"></a>

### CD-072: Groups past the last variable: reordering reads perm/invperm out of range

- **C location:** `src_c/cudd/cuddGroup.c:157-167` (Cudd_MakeTreeNode; ddCheckPermuation cuddReorder.c:2045-2047; cuddInsertSubtables cuddTable.c:2149; ddFindNodeHiLo cuddGroup.c:547). The faulting reads in the reproduced `Cudd_ShuffleHeap` path are in `ddCheckPermuation` (`src_c/cudd/cuddReorder.c:2046-2047`) and `ddUpdateMtrTree` (`:1992-1993`, missed before; upstream report 2026-12-14); `Cudd_MakeTreeNode` itself allows such groups by design
- **Category / severity:** memory safety / medium
- **Status:** VERIFIED — `c_defects/repro/cd072_group_past_size.c` (san)
- **Found by:** G2-reorder (PROGRESS Deviations/G2: groups past the existing variables; cuddInsertSubtables), P0-core (Cudd_SetTree root past size, Mtr_PrintGroupedOrder), SAN (known-defects tree_past_size, cuddReorder.c:2047); merged: these three reports
- **Trigger:** `Cudd_MakeTreeNode(dd, 1, 4, MTR_DEFAULT)` in a manager with 3 variables (allowed: groups may be made before their variables), then `Cudd_ShuffleHeap(dd, {2,1,0})`.
- **Expected:** Either the call rejects the group, or reordering treats the missing levels consistently; no out-of-range access.
- **Actual (libcudd 3.0.0, 2026-12-14):** `AddressSanitizer: SEGV ... in ddCheckPermuation cuddReorder.c:2047` (reads `table->invperm[i]` for i >= size, then `perm[<garbage>]`). In the plain build the uninitialised read makes a valid shuffle be refused (wrong result; valgrind: use of uninitialised value; upstream report). Related triggers: `cuddInsertSubtables` does `tree->size += n` even when the root already extends past `size`, and `Mtr_PrintGroupedOrder` / `ddFindNodeHiLo` read uninitialised `invperm` entries (G2 saw C print garbage and segfault).
- **Port:** defined behaviour for UB: levels past `size` use `Cudd_MakeTreeNode`'s own convention (position == index), `ddFindNodeHiLo` skips subgroups with `low >= size` (cudd/src/cudd/group.rs `dd_find_node_hi_lo`, reorder.rs `dd_check_permuation`); no dedicated regression test, the difftest generator keeps groups within `size` (difftest/src/ops_g2.rs:260)
- **Suggested fix:** Clamp group ranges to `size` in ddCheckPermuation/ddFindNodeHiLo, or extend perm/invperm when a tree reaches past `size`.
- **Upstream report:** [upstream_reports/CD-072.md](upstream_reports/CD-072.md)

<a id="cd-073"></a>

### CD-073: ddWindowConv2 recurses forever on a one-level window

- **C location:** `src_c/cudd/cuddWindow.c:249` (ddWindowConv2)
- **Category / severity:** crash / low
- **Status:** VERIFIED — `c_defects/repro/cd073_window_conv2_recursion.c` (plain)
- **Found by:** G2-reorder (PROGRESS Deviations/G2), SAN (known-defects window2conv, stack overflow)
- **Trigger:** `CUDD_REORDER_WINDOW2_CONV` on a group that covers a single existing level: `Cudd_MakeTreeNode(dd, 0, 2, MTR_DEFAULT)` with 1 variable, then `Cudd_ReduceHeap(dd, CUDD_REORDER_WINDOW2_CONV, 0)`.
- **Expected:** Nothing to permute: return 1 (or ddWindow2's 0) at once.
- **Actual (libcudd 3.0.0, 2026-12-14):** `if (high-low < 1) return(ddWindowConv2(table,low,high));` calls itself with the same arguments; the child process is `killed by signal 11 (Segmentation fault)` (stack overflow).
- **Port:** defined behaviour: returns `ddWindow2`'s answer (0) (cudd/src/cudd/window.rs:143-156); no dedicated test, difftest windows are non-degenerate
- **Suggested fix:** ~~`return(ddWindow2(table,low,high));` as in ddWindowConv3/4's fallback.~~ Wrong (upstream report, 2026-12-14): `ddWindow2` also returns 0 (failure) on one level (`:194`), so the reordering would fail. Return 1 (nothing to permute) in both `ddWindowConv2` and `ddWindow2`; tested diff in the upstream report.
- **Upstream report:** [upstream_reports/CD-073.md](upstream_reports/CD-073.md)

<a id="cd-074"></a>

### CD-074: Genetic reordering's roulette reads past the fitness wheel when population < number of variables

- **C location:** `src_c/cudd/cuddGenetic.c:882` (roulette)
- **Category / severity:** memory safety / medium
- **Status:** VERIFIED — `c_defects/repro/cd074_genetic_roulette.c` (san)
- **Found by:** G2-reorder (PROGRESS Deviations/G2: difftest saw a different order), SAN (known-defects genetic)
- **Trigger:** `Cudd_SetPopulationSize(dd, 3)` (CUDD raises it to 4) in a manager with 8 used variables, then `Cudd_ReduceHeap(dd, CUDD_REORDER_GENETIC, 0)`.
- **Expected:** The spin is drawn from `wheel[popsize-1]` (sum of all fitness values), as the comment above the line says.
- **Actual (libcudd 3.0.0, 2026-12-14):** `AddressSanitizer: heap-buffer-overflow ... in roulette cuddGenetic.c:882` (`wheel[info->numvars-1]` with `wheel` of `popsize` entries); in a plain build the read value changes the selected parents, so the resulting order differs from the source's intent.
- **Port:** defined behaviour for UB: reads `wheel[numvars-1]` when it exists (C's quirk kept for population >= numvars) and `wheel[popsize-1]` otherwise (cudd/src/cudd/genetic.rs:481-501); difftest/tests/reorder_g2.rs::genetic keeps population >= nvars
- **Suggested fix:** Use `wheel[info->popsize-1]`.
- **Upstream report:** [upstream_reports/CD-074.md](upstream_reports/CD-074.md)

<a id="cd-075"></a>

### CD-075: Exact reordering reads subtables[-1]; the wrong unused-variable test can overflow the subset matrix and lose optimality

- **C location:** `src_c/cudd/cuddExact.c:241-242` (cuddExact), matrix size `:166-176`; second cause of non-optimal orders found 2026-12-14 (upstream report): `computeLB` (`:764-778`) is called before the order is imposed (`ddShuffle`) and reads the level sizes of the previous subset's order
- **Category / severity:** memory safety / high
- **Status:** VERIFIED — `c_defects/repro/cd075_exact_subtables_minus1.c` (san)
- **Found by:** G2-reorder (PROGRESS Deviations/G2, valgrind: invalid read in every exact run; segfault in updateEntry; seed 3 of exact_with_unused_variables), SAN (cuddExact.c:241)
- **Trigger:** Any `Cudd_ReduceHeap(dd, CUDD_REORDER_EXACT, 0)` whose range starts at level 0 (here 4 variables, f = x0x2 + x1x3).
- **Expected:** The skip test looks at level `j+lower`; no out-of-bounds access; the result is a minimum-size order.
- **Actual (libcudd 3.0.0, 2026-12-14):** `AddressSanitizer: heap-buffer-overflow ... in cuddExact cuddExact.c:241` (`table->subtables[j+lower-1]` with j = lower = 0). Because the test looks at the wrong level, unused variables inside the range can produce more subsets than `getMaxBinomial(size - unused)` and `updateEntry` writes past the matrix (segfault observed by G2), and needed subsets can be dropped: exact reordering returned 23 nodes where sifting found 22 (oracle_g2 seed 3). The non-optimal case was not re-run in C here. **Reproduced since (2026-12-14, upstream report):** against a brute-force optimum in the plain build, exact reordering is non-optimal in 8 of 1000 random functions for n = 5, 8 of 500 for n = 6 and 3 of 200 for n = 7.
- **Port:** defined behaviour for UB (level -1 treated as used; the subset matrix grows instead of overflowing; cudd/src/cudd/exact.rs:71, 237); the non-optimal results are reproduced faithfully: cudd/tests/oracle_g2.rs::exact_with_unused_variables (40 golden results from C)
- **Suggested fix:** ~~Test level `j+lower` (the variable being considered), and size the matrix from the actual number of subsets.~~ Insufficient (upstream report): the corrected test still gave 5 non-optimal results in 200 (n = 5), and dropping the skip left 1 in 1000 from `computeLB`. The report's tested diff drops the unused-variable skip, sizes the subset matrices for all variables of the range, and imposes each order before computing its lower bound (0 non-optimal in 1900 cases, ASan clean).
- **Upstream report:** [upstream_reports/CD-075.md](upstream_reports/CD-075.md)

<a id="cd-076"></a>

### CD-076: Symmetric sifting returns 1, not "1 plus the number of symmetric variables"

- **C location:** `src_c/cudd/cuddReorder.c:118-121` (Cudd_ReduceHeap doc; result from cuddTreeSifting at cuddReorder.c:221-224; same for Cudd_zddReduceHeap (cuddZddReord.c:118-120))
- **Category / severity:** doc mismatch / low
- **Status:** VERIFIED — `c_defects/repro/cd076_symm_sift_return.c` (plain)
- **Found by:** spec3 (O-3, reduce_heap@symm_return, zdd_reduce_heap@symm_return), G4b (PROGRESS: cuddZddTreeSifting returns 1, C confirmed); merged: BDD and ZDD variants
- **Trigger:** Parity of 4 variables (totally symmetric), `Cudd_ReduceHeap(dd, CUDD_REORDER_SYMM_SIFT, 0)` and `..._SYMM_SIFT_CONV`.
- **Expected:** 5 (1 + 4 symmetric variables), as documented.
- **Actual (libcudd 3.0.0, 2026-12-14):** `SYMM_SIFT -> 1, SYMM_SIFT_CONV -> 1` while `Cudd_SymmProfile` prints `Total Symmetric = 4`. Symmetric sifting runs through cuddTreeSifting, whose return value is 0/1.
- **Port:** kept faithful; pinned by `spec-vs-c/tests/order.rs::deviation_reduce_heap_symm_return` and `::deviation_zdd_reduce_heap_symm_return`
- **Suggested fix:** Fix the doc, or propagate the count from cuddSymmSifting through ddTreeSiftingAux.
- **Upstream report:** [upstream_reports/CD-076.md](upstream_reports/CD-076.md)

<a id="cd-077"></a>

### CD-077: Cudd_zddReduceHeap accepts the linear methods and changes the represented families

- **C location:** `src_c/cudd/cuddZddReord.c:185-186` (Cudd_zddReduceHeap dispatch to cuddZddLinearSifting (cuddZddLin.c)); the dispatch itself is in `zddReorderChildren`, `src_c/cudd/cuddZddGroup.c:445-457` (the line `cuddZddReord.c:185-186` only prints the method name; added 2026-12-14 from the upstream report)
- **Category / severity:** wrong result / high
- **Status:** VERIFIED — `c_defects/repro/cd077_zdd_linear_changes_families.c` (plain)
- **Found by:** G4b (PROGRESS: ZDD LINEAR changes the families in 200/200 probe seeds), spec3 (O-9, zdd_reduce_heap@linear[_converge], zdd_group_tree@linear[_converge]); merged
- **Trigger:** ZDD {{0,1}} with 2 ZDD variables; `Cudd_zddReduceHeap(dd, CUDD_REORDER_LINEAR, 0)` (and LINEAR_CONVERGE).
- **Expected:** Reordering preserves every ZDD (or the call refuses methods that are not ZDD methods; the manual lists only sift, symm-sift, random, pivot).
- **Actual (libcudd 3.0.0, 2026-12-14):** `method 18 before: 11 1` / `returned 1, after: 10 1`: the family {{0,1}} becomes {{0}}; same for method 19. The call reports success.
- **Port:** kept faithful (the port applies the same transformation); pinned by `spec-vs-c/tests/order.rs::deviation_zdd_reduce_heap_linear` and difftest G4b comparisons with C
- **Suggested fix:** Reject CUDD_REORDER_LINEAR* in Cudd_zddReduceHeap (return 0), or remove cuddZddLinearSifting.
- **Upstream report:** [upstream_reports/CD-077.md](upstream_reports/CD-077.md)

<a id="cd-078"></a>

### CD-078: Automatic ZDD reordering ignores Cudd_SetMaxReorderings

- **C location:** `src_c/cudd/cuddTable.c:1450-1451` (cuddUniqueInterZdd (BDD trigger at cuddTable.c:1189-1199 checks and decrements maxReorderings))
- **Category / severity:** doc mismatch / low
- **Status:** VERIFIED — `c_defects/repro/cd078_zdd_autodyn_max_reorderings.c` (plain)
- **Found by:** spec3 (O-10, max_reorderings_zdd)
- **Trigger:** `Cudd_SetMaxReorderings(dd, 0)`, `Cudd_AutodynEnableZdd(dd, CUDD_REORDER_SIFT)`, `Cudd_SetNextReordering(dd, 20)`, then build a ZDD of 200 sets over 8 variables.
- **Expected:** No automatic reordering (doc: "maximum number of times reordering may be invoked in this manager").
- **Actual (libcudd 3.0.0, 2026-12-14):** `maxReorderings 0, ZDD autodyn: 3 reorderings performed (expected 0)`.
- **Port:** kept faithful; pinned by `spec-vs-c/tests/order.rs::deviation_max_reorderings_zdd`
- **Suggested fix:** Test and decrement `maxReorderings` in cuddUniqueInterZdd as in cuddUniqueInter.
- **Upstream report:** [upstream_reports/CD-078.md](upstream_reports/CD-078.md)

<a id="cd-079"></a>

### CD-079: Cudd_ShuffleHeap does not realign the ZDD order although realignment is enabled

- **C location:** `src_c/cudd/cuddReorder.c:245` (realignment only in Cudd_ReduceHeap; Cudd_ShuffleHeap (cuddReorder.c:290-335) never realigns; doc cuddAPI.c:1158-1165)
- **Category / severity:** doc mismatch / low
- **Status:** VERIFIED — `c_defects/repro/cd079_shuffle_no_realign.c` (plain)
- **Found by:** spec3 (O-11, zdd_realign@shuffle_heap; open ambiguity)
- **Trigger:** 3 BDD variables, `Cudd_zddVarsFromBddVars(dd, 1)`, `Cudd_zddRealignEnable(dd)`, `Cudd_ShuffleHeap(dd, {2,0,1})`.
- **Expected:** Per `Cudd_zddRealignEnable` ("realignment ... after the BDDs and ADDs have been reordered"): ZDD order 2 0 1.
- **Actual (libcudd 3.0.0, 2026-12-14):** `ZDD order before: 0 1 2, after: 0 1 2`. The second sentence of the doc names only Cudd_ReduceHeap, so this may be intended; the doc is ambiguous.
- **Port:** kept faithful; pinned by `spec-vs-c/tests/order.rs::deviation_zdd_realign_shuffle_heap`
- **Suggested fix:** Document that only Cudd_ReduceHeap realigns, or realign in Cudd_ShuffleHeap too.
- **Upstream report:** [upstream_reports/CD-079.md](upstream_reports/CD-079.md)

<a id="cd-080"></a>

### CD-080: zddReorderPostprocess: unsigned wrap makes memory in use grow by ~2^35 bytes when ZDD subtables shrink

- **C location:** `src_c/cudd/cuddZddReord.c:1426` (zddReorderPostprocess)
- **Category / severity:** accounting / medium
- **Status:** VERIFIED — `c_defects/repro/cd080_zdd_memused_wrap.c` (plain)
- **Found by:** G4b (PROGRESS Deviations/G4b)
- **Trigger:** Grow the ZDD subtables (600 random unions over 12 ZDD variables in a manager with 16 initial slots), release everything, garbage collect, `Cudd_zddReduceHeap(dd, CUDD_REORDER_SIFT, 0)`.
- **Expected:** `Cudd_ReadMemoryInUse` decreases by `(oldslots - slots) * sizeof(DdNode *)`.
- **Actual (libcudd 3.0.0, 2026-12-14):** `unique slots 368 -> 240; memory in use 10522584 -> 206168951768 (delta +206158429184 bytes)`: `(slots - oldslots)` is `unsigned int` and wraps before the multiplication by `sizeof`. (`table->slots`, also unsigned int, wraps back correctly.) Memory-based policies (`Cudd_SetMaxMemory`, cache resizing decisions that read `memused`) then act on a value off by tens of GiB.
- **Port:** kept faithful (cudd/src/cudd/zdd_reord.rs:872-878); pinned by difftest/tests/reorder_g4b.rs::zdd_reorder_shrinks_subtables (memory in use compared with C)
- **Suggested fix:** `table->memused -= (oldslots - slots) * sizeof(DdNode *);` (BDD ddReorderPostprocess has the same shape; check it too).
- **Upstream report:** [upstream_reports/CD-080.md](upstream_reports/CD-080.md)

<a id="cd-081"></a>

### CD-081: Cudd_zddShuffleHeap ignores the ZDD group tree; the next sifting loops forever

- **C location:** `src_c/cudd/cuddZddReord.c:259-274` (Cudd_zddShuffleHeap (BDD version checks the tree at cuddReorder.c:321))
- **Category / severity:** crash / medium
- **Status:** VERIFIED — `c_defects/repro/cd081_zdd_shuffle_splits_group.c` (plain)
- **Found by:** G4b (PROGRESS Deviations/G4b, probes in .temp/scratch-g4b)
- **Trigger:** 6 ZDD variables, `Cudd_MakeZddTreeNode(dd, 4, 2, MTR_FIXED)`, `Cudd_MakeZddTreeNode(dd, 5, 1, MTR_DEFAULT)`, `Cudd_zddShuffleHeap(dd, {0,2,1,5,3,4})` (splits the group), a 30-set family, then `Cudd_zddReduceHeap(dd, CUDD_REORDER_SIFT, 0)`.
- **Expected:** The shuffle is refused (as Cudd_ShuffleHeap does with ddCheckPermuation) or the tree is updated; sifting terminates.
- **Actual (libcudd 3.0.0, 2026-12-14):** `Cudd_zddShuffleHeap -> 1`; the sifting `did not finish within the alarm (hang)`. Without the shuffle the same sifting returns 1 at once.
- **Port:** kept faithful (the difftest only shuffles ZDDs without a tree; difftest/src/ops_g4b.rs, PROGRESS Deviations/G4b)
- **Suggested fix:** Check the permutation against the ZDD tree (as ddCheckPermuation) and update the tree after shuffling.
- **Upstream report:** [upstream_reports/CD-081.md](upstream_reports/CD-081.md)

<a id="cd-082"></a>

### CD-082: ZDD sifting leaves the ZDD group tree stale (low never updated); later groups make sifting loop forever

- **C location:** `src_c/cudd/cuddZddGroup.c:1288-1300` (zddMergeGroups updates only the index fields; zddFixTree only from cuddZddAlignToBdd (cuddZddReord.c:345); compare Mtr_ReorderGroups in cuddGroup.c:273)
- **Category / severity:** crash / medium
- **Status:** VERIFIED — `c_defects/repro/cd082_zdd_tree_stale_after_sifting.c` (plain)
- **Found by:** G4b (PROGRESS Deviations/G4b: stale low, unsorted siblings, Mtr_MakeGroup overlapping groups)
- **Trigger:** 6 ZDD variables, groups {0,1},{2,3},{4,5}; random family (glibc srand(118)); `Cudd_zddReduceHeap(SIFT)` moves group {4,5} above {2,3}; then `Cudd_MakeZddTreeNode(dd, 4, 2, MTR_DEFAULT)` and another `Cudd_zddReduceHeap(SIFT)`.
- **Expected:** After a reordering each tree node's `low` is the level of its first variable (BDD reordering keeps this with Mtr_ReorderGroups); later sifting terminates.
- **Actual (libcudd 3.0.0, 2026-12-14):** `group index 2: tree low 2, actual level 4 <- stale`, `group index 4: tree low 4, actual level 2 <- stale`; the new group is matched against the stale `low` (Mtr_MakeGroup returns the {2,3} node and Cudd_MakeZddTreeNode relabels it index 4), and the second sifting `did not finish within the alarm (hang)`. A 400-seed search: stale tree in 274 runs, hang in 5.
- **Port:** kept faithful; the difftest makes new groups only on a consistent tree (difftest/src/ops_g4b.rs, PROGRESS Deviations/G4b)
- **Suggested fix:** Call zddFixTree + Mtr_ReorderGroups(table->treeZ, table->permZ) after ZDD tree sifting, as the BDD code does.
- **Upstream report:** [upstream_reports/CD-082.md](upstream_reports/CD-082.md)

<a id="cd-083"></a>

### CD-083: ZDD realignment silently leaves the ZDD order unaligned (invpermZ not a permutation)

- **C location:** `src_c/cudd/cuddZddReord.c:328-342` (cuddZddAlignToBdd (zddFixTree at :345 only recomputes low))
- **Category / severity:** wrong result / low
- **Status:** VERIFIED — `c_defects/repro/cd083_zdd_align_not_permutation.c` (plain)
- **Found by:** G4b (PROGRESS Deviations/G4b)
- **Trigger:** 2 BDD and 4 ZDD variables (M = 2), `Cudd_zddShuffleHeap(dd, {0,2,1,3})` (ZDD variables 0 and 2 share the first block), `Cudd_zddRealignEnable`, `Cudd_ReduceHeap(dd, CUDD_REORDER_SIFT, 0)`.
- **Expected:** ZDD variables {2i, 2i+1} follow BDD variable i: ZDD order 0 1 2 3 for BDD order 0 1 (or the call fails).
- **Actual (libcudd 3.0.0, 2026-12-14):** `Cudd_ReduceHeap(SIFT) with realignment -> 1; BDD order 0 1; ZDD order 0 2 1 3`: the computed `invpermZ` is {0,2,0,2}; zddShuffle gets a non-permutation and the order stays unaligned; success is reported. With groups that are not exactly one block, zddFixTree also splits them.
- **Port:** kept faithful; BDD reordering with ZDD realignment runs in the difftest only when no two variables share a block (difftest/src/ops_g4b.rs, PROGRESS Deviations/G4b)
- **Suggested fix:** Build invpermZ from the blocks of ZDD variables i*M..i*M+M-1 themselves, or check that it is a permutation and fail.
- **Upstream report:** [upstream_reports/CD-083.md](upstream_reports/CD-083.md)

<a id="cd-084"></a>

### CD-084: RANDOM_PIVOT swapping forgets to add lower: variables of other groups are moved into a group

- **C location:** `src_c/cudd/cuddZddReord.c:735` (cuddZddSwapping; same expression in cuddSwapping, src_c/cudd/cuddReorder.c:605)
- **Category / severity:** wrong result / low
- **Status:** VERIFIED — `c_defects/repro/cd084_zdd_random_pivot_lower.c` (plain)
- **Found by:** G4b (PROGRESS Deviations/G4b); BDD twin noticed while writing this catalogue (not separately reproduced)
- **Trigger:** 8 ZDD variables, groups {0..3},{4..7}; random family (glibc srand(14)); `Cudd_zddReduceHeap(dd, CUDD_REORDER_RANDOM_PIVOT, 0)`.
- **Expected:** `x` is drawn from {lower .. pivot-2}; groups stay contiguous (SIFT on the same input keeps them: `2 3 0 1 5 4 7 6`).
- **Actual (libcudd 3.0.0, 2026-12-14):** `method 3 -> 1, ZDD order: 2 7 3 1 6 0 4 5  groups {0..3},{4..7} contiguous: no`. In a 300-seed search: 2 broken orders (SIFT: 0). **BDD case reproduced since (2026-12-14, upstream report; seed 344):** `BDD RANDOM_PIVOT -> 1, BDD order: 1 4 2 3 6 7 5 0` with groups {0..3},{4..7} (SIFT keeps them: `1 0 2 3 7 4 6 5`); reproducer in [upstream_reports/CD-084.md](upstream_reports/CD-084.md). G4b saw the broken `next` rings make Cudd_zddSymmProfile / group sifting loop forever.
- **Port:** kept faithful (cudd/src/cudd/zdd_reord.rs:495, reorder.rs:532); the difftest never runs RANDOM_PIVOT with a ZDD tree
- **Suggested fix:** `x = lower + (int) Cudd_Random(table) % modulo;` in both files.
- **Upstream report:** [upstream_reports/CD-084.md](upstream_reports/CD-084.md)

<a id="cd-085"></a>

### CD-085: ZDD symmetric sifting to convergence sifts stale entries without the range test

- **C location:** `src_c/cudd/cuddZddSymm.c:481-494` (cuddZddSymmSiftingConv (second loop; first pass has the test at :434))
- **Category / severity:** crash / medium
- **Status:** VERIFIED — `c_defects/repro/cd085_zdd_symm_conv_stale_vars.c` (plain)
- **Found by:** G4b (PROGRESS Deviations/G4b)
- **Trigger:** 8 ZDD variables, groups {0..3},{4..7}; random family (glibc srand(0) resp. srand(38)); `Cudd_zddReduceHeap(dd, CUDD_REORDER_SYMM_SIFT_CONV, 0)`.
- **Expected:** Only variables of the current group (one representative per symmetry class) are sifted; groups stay contiguous; the call terminates (as with SYMM_SIFT).
- **Actual (libcudd 3.0.0, 2026-12-14):** seed 0: `ZDD order: 3 1 7 0 2 4 5 6  groups contiguous: no` (SYMM_SIFT: `3 0 1 2 4 7 5 6`, kept); seed 38: SYMM_SIFT_CONV `did not finish within the alarm (hang)`. The pass refills `var[]` with `classes` entries but iterates `min(siftMaxVar, nvars)` of them, including stale entries for variables of other groups. 300-seed search: groups broken in 100 runs, hang in 14; SYMM_SIFT 0 and 0.
- **Port:** kept faithful (cudd/src/cudd/zdd_symm.rs:258); the difftest never runs SYMM_SIFT_CONV with a ZDD tree
- **Suggested fix:** Iterate over `classes` entries and skip `x < lower || x > upper` as in the first pass.
- **Upstream report:** [upstream_reports/CD-085.md](upstream_reports/CD-085.md)

<a id="cd-086"></a>

### CD-086: After linear sifting, functions with a variable argument are silently wrong, and Cudd_CheckZeroRef reports leaks

- **C location:** `src_c/cudd/cuddRef.c:447-463` (Cudd_CheckZeroRef (projection functions rewritten by cuddLinearInPlace, cuddLinear.c))
- **Category / severity:** wrong result / medium (was accounting / low until 2026-12-24)
- **Status:** VERIFIED — `c_defects/repro/cd086_linear_checkzeroref.c` (plain)
- **Found by:** V-panic (trans-v2-panic PROGRESS: linear reordering leaves Cudd_CheckZeroRef != 0, C too; scratch-panic/c/lin.c)
- **Trigger:** 6 variables, h = (x0^x3)(x1^x4) + x2x5, `Cudd_ReduceHeap(dd, CUDD_REORDER_LINEAR, 0)`, release every user reference, `Cudd_CheckZeroRef(dd)`.
- **Expected:** 0 ("normally called before Cudd_Quit to make sure that there are no memory leaks").
- **Actual (libcudd 3.0.0, 2026-12-14):** `projection DAG sizes: 2 2 2 3 3 2` and `Cudd_CheckZeroRef = 4 (expected 0)`: after the linear transform some projection functions are XORs whose internal nodes are referenced by `vars[]`, and only `vars[i]` itself is exempted. No node is actually lost, but the leak check is unusable after linear sifting.
- **Wrong results (added 2026-12-24):** with the same h, `Cudd_bddExistAbstract` over x0 and over x1 returns a wrong function without an error (over x3 and x4: NULL). With 450 random functions of 6 variables and `CUDD_REORDER_LINEAR_CONVERGE`, of 2,700 calls each: `ExistAbstract` 822 wrong, `UnivAbstract` 698, `AndAbstract` 705, `Compose` 1,224, `Cofactor` 312, `BooleanDiff` 984; none after ordinary sifting. Cause: a node with index i tests a combination of variables, so the recursion looks for its variable in the wrong places. Programs in the upstream report.
- **Lost nodes and abort (added 2026-12-24):** functions that build `ITE(vars[i], res1, res2)` and then `cuddDeref` both parts (`cuddBddAbs.c:453-460`, `cuddLiteral.c:242`, ...) lose them if `vars[i]` is an XOR. `Cudd_DebugCheck` reports a wrong number of dead nodes, and the next garbage collection aborts: 657 of 1000 random managers after `Cudd_bddExistAbstract`, none after ordinary sifting (`c_defects/repro/cd086d_linear_lost_nodes.c`). Found by a new seed of `stress_autodyn` (`Cudd_addRestrict`).
- **Port:** C-style layer kept faithful; since 2026-12-24 the object layer refuses operations that name variables once a projection function has changed, and doesn't let an automatic linear sifting start inside them (`cudd/tests/linear_refused.rs`); documented in trans-v2-panic PROGRESS (V-panic, C defects kept; unmerged)
- **Suggested fix:** Exempt the nodes reachable from `vars[]` (or the linear-transform matrix) in Cudd_CheckZeroRef.
- **Upstream report:** [upstream_reports/CD-086.md](upstream_reports/CD-086.md)

<a id="cd-087"></a>

### CD-087: Reordering after the time limit expired works on a table with dead nodes and corrupts it

- **C location:** `src_c/cudd/cuddTable.c:760-763` (cuddGarbageCollect returns 0 when the time limit expired; ddReorderPreprocess (cuddReorder.c:1783) ignores it, as do `cuddBddAlignToZdd` (cuddReorder.c:1227), `cuddZddAlignToBdd` (cuddZddReord.c:340) and `zddReorderPreprocess` (cuddZddReord.c:1343), the four unchecked GCs the upstream patch covers; cuddSwapInPlace requires dead == 0 (DD_DEBUG asserts, cuddReorder.c:743-744))
- **Category / severity:** memory safety / medium
- **Status:** VERIFIED — `c_defects/repro/cd087_reorder_after_timeout_dead_nodes.c` (plain)
- **Found by:** V-panic (trans-v2-panic DESIGN_OBJ.md panic contract: reordering after the time limit sees dead nodes; port debug build stops at the DD_DEBUG assertion)
- **Trigger:** 8 variables, ~550 dead nodes, `Cudd_SetTimeLimit(dd, 1)` + `Cudd_ResetStartTime`, burn CPU past the limit, `Cudd_ShuffleHeap(dd, {7,...,0})`, `Cudd_DebugCheck(dd)`.
- **Expected:** The shuffle either fails cleanly (time out) leaving the manager consistent, or garbage-collects and works.
- **Actual (libcudd 3.0.0, 2026-12-14):** Control (no limit): `Cudd_ShuffleHeap -> 1, error code 0, dead 0 keys 51`, DebugCheck 0. Expired: `Cudd_ShuffleHeap -> 1, error code 4, dead 550 keys 1767`, then DebugCheck prints `live node has dead children`, `node has identical children`, `wrong number of dead nodes`, refs of 4294967295, and the child is killed by SIGSEGV. The call reports success. (Cudd_ReduceHeap with sifting stops early on the time limit and is not affected in this test.)
- **Port:** kept faithful in release builds; debug builds stop at the `debug_assert!` of cuddSwapInPlace (documented in trans-v2-panic:cudd-rs/cudd/src/obj/DESIGN_OBJ.md, unmerged); no dedicated test
- **Suggested fix:** In ddReorderPreprocess / Cudd_ShuffleHeap, fail (return 0) when cuddGarbageCollect fails, or collect regardless of the time limit before reordering. The upstream report's tested diff checks all four GC calls (behaviour change: under autodyn the triggering operation then returns NULL).
- **Upstream report:** [upstream_reports/CD-087.md](upstream_reports/CD-087.md)

<a id="cd-088"></a>

### CD-088: cuddSwapInPlace / cuddLinearInPlace leave the subtables half swapped when they run out of memory

- **C location:** `src_c/cudd/cuddReorder.c:1164` (cuddSwapOutOfMem label of cuddSwapInPlace; gotos at :958, :1012); cuddLinearOutOfMem in cuddLinear.c (gotos at :465, :519, label :647)
- **Category / severity:** wrong result / low
- **Status:** VERIFIED (2026-12-14; was SOURCE-ONLY) — standalone reproducer in [upstream_reports/CD-088.md](upstream_reports/CD-088.md) (plain build, `-Wl,--wrap=malloc` fails a node-chunk allocation during sifting; not copied to `c_defects/repro/`)
- **Found by:** V-gaps (trans-v2-gaps PROGRESS "V-gaps: C defects kept": reordering out of memory, 15 methods, every failure inside cuddSwapInPlace)
- **Trigger:** An allocation failure in cuddDynamicAllocNode during a swap.
- **Expected:** Roll back, or leave a consistent table, when the swap fails.
- **Actual (libcudd 3.0.0, 2026-12-14):** Not reproduced in C by this catalogue: C's cuddDynamicAllocNode fails only when malloc fails, which this catalogue did not inject. **Reproduced since (2026-12-14, upstream report):** with an injected `malloc` failure the reordering fails and leaves the unique table inconsistent: `after: DebugCheck 1`, `after: CheckKeys 2`. From the source, the out-of-memory exit frees the move list and returns 0 with part of the nodes moved; only the return value and error code are meaningful afterwards.
- **Port:** kept faithful; Rust-only check `difftest/tests/fault_injection.rs` (from trans-v2-gaps, merged into trans-v2 08e76c6) (reordering out of memory)
- **Suggested fix:** Document that the manager is unusable after a failed swap, or make the swap transactional (design decision; the upstream report gives the options, no tested diff).
- **Upstream report:** [upstream_reports/CD-088.md](upstream_reports/CD-088.md)

<a id="cd-089"></a>

### CD-089: Mtr_MakeGroup on the manager's tree leaves the new group's index unset

- **C location:** `src_c/mtr/mtrGroup.c:137` (Mtr_MakeGroup (index not set; Cudd_MakeTreeNode sets it, cuddGroup.c:170-175)); the endless loop is `ddGroupSiftingDown`, `src_c/cudd/cuddGroup.c:1309-1310`
- **Category / severity:** crash / low
- **Status:** VERIFIED (2026-12-14; was NOT REPRODUCED) — standalone reproducer in [upstream_reports/CD-089.md](upstream_reports/CD-089.md) (plain; not copied to `c_defects/repro/`): after `Cudd_ShuffleHeap`, two raw `Mtr_MakeGroup` groups (levels 4..6 and 0..3) make `Cudd_ReduceHeap(SIFT)` hang (stopped by `timeout`, exit 124); the `Cudd_MakeTreeNode` control returns 1. The hang needs a second group whose computed range overlaps the first, which the round-1 probe below did not build. Earlier: NOT REPRODUCED by the standalone probe below; **reproduced** by AUDIT5 in lockstep: a raw `Mtr_MakeGroup` tree plus automatic reordering loops forever in `ddGroupSiftingDown` (cuddGroup.c:1310), in C and Rust at the same step (seed 308, salt 77, step 1138; trans-v2-audit5, merged)
- **Found by:** G2-reorder (harness note: core gen_op Op::Tree(0); C asserted in Mtr_PrintGroupedOrder, and with seed 30000090 Cudd_ReduceHeap never returned)
- **Trigger:** `Mtr_MakeGroup(Cudd_ReadTree(dd), low, size, MTR_DEFAULT)` directly (instead of Cudd_MakeTreeNode), then reorder.
- **Expected:** Either Mtr_MakeGroup on a CUDD tree is documented as unsupported, or the index is initialised.
- **Actual (libcudd 3.0.0, 2026-12-14):** Not reproduced: 200 random seeds (8 variables, one Mtr_MakeGroup group, three GROUP_SIFT reorderings) gave no hang, crash or DebugCheck failure. Raw Mtr_MakeGroup on a CUDD tree is arguably misuse (the documented API is Cudd_MakeTreeNode); recorded for completeness.
- **Port:** harness only: G2 runs filter Op::Tree(0) and Op::Tree(2) on both sides (PROGRESS Deviations/G2)
- **Suggested fix:** Document that groups on a CUDD tree must be made with Cudd_MakeTreeNode (documentation diff in the upstream report; alternatives there: give `Mtr_MakeGroup` the current index, or check `perm[index] == low` during reordering).
- **Upstream report:** [upstream_reports/CD-089.md](upstream_reports/CD-089.md)

## Approximation and export (CD-090 to CD-094)

<a id="cd-090"></a>

### CD-090: SubsetShortPaths / SupersetShortPaths: hardlimit = 1 does not bound the result size

- **C location:** `src_c/cudd/cuddSubsetSP.c:1515-1533` (BuildSubsetBdd (doc cuddSubsetSP.c:169-171, 221-223))
- **Category / severity:** wrong result / medium
- **Status:** VERIFIED — `c_defects/repro/cd090_shortpaths_hardlimit.c` (plain)
- **Found by:** spec (REPORT §4.5.1, P-8, subset_short_paths/superset_short_paths), G5-approx (PROGRESS: threshold == numVars case), X-cpp; merged
- **Trigger:** `Cudd_SubsetShortPaths(dd, x0&x1, 2, 1, 1)`; `Cudd_SupersetShortPaths(dd, x0|x1, 2, 1, 1)`; n = 5, f = `10000001010010000001100000000101`, `Cudd_SubsetShortPaths(dd, f, 7, 6, 1)`.
- **Expected:** "If it is set to 1, the procedure ensures that result is never larger than the specified limit": at most 1 (resp. 6) internal nodes; 0 / 1 are valid answers.
- **Actual (libcudd 3.0.0, 2026-12-14):** `2 internal nodes, r == f: 1 (limit 1)`, `2 internal nodes, r == g: 1 (limit 1)`, `9 internal nodes (f has 12; limit 6)`. The limit only stops adding nodes on paths of maximal length.
- **Port:** kept faithful; pinned by cudd-rs/spec-vs-c/tests/approx.rs::strict_subset_short_paths (ignored strict test) and spec-vs-c/tests/rust_port.rs (C and Rust fail the same cases)
- **Suggested fix:** Stop building (or fall back to the constant) once the node count reaches the threshold, for every node, not only maximal-length paths.
- **Upstream report:** [upstream_reports/CD-090.md](upstream_reports/CD-090.md)

<a id="cd-091"></a>

### CD-091: ShortPaths / Compress fail with CUDD_INTERNAL_ERROR for thresholds below the shortest path

- **C location:** `src_c/cudd/cuddSubsetSP.c:383-387` (cuddSubsetShortPaths)
- **Category / severity:** wrong result / low
- **Status:** VERIFIED — `c_defects/repro/cd091_shortpaths_threshold_zero.c` (plain)
- **Found by:** spec (REPORT §4.5.2: threshold = 0), G5-approx and X-cpp (PROGRESS: "All computations are bogus" when the threshold is below the shortest path); merged
- **Trigger:** `Cudd_SubsetShortPaths(dd, x0&x1, 2, 0, 0)`, `Cudd_SubsetCompress(dd, x0&x1, 2, 0)`, `Cudd_SupersetShortPaths(dd, !(x0&x1), 2, 0, 0)`.
- **Expected:** A valid subset (superset) within the threshold, e.g. the constant 0 (1); no internal error.
- **Actual (libcudd 3.0.0, 2026-12-14):** `All computations are bogus, since root has path length greater than max path length within threshold 1, 2` on stderr; each call returns `(nil)` with `error 7` (CUDD_INTERNAL_ERROR). **Missed before (2026-12-14, upstream report):** the early return also leaks the path table and several work arrays (LeakSanitizer: 200928 bytes); the report's diff fixes both.
- **Port:** kept faithful; pinned by cudd-rs/spec-vs-c/tests/rust_port.rs (subset_compress / superset_compress, same failures on both sides)
- **Suggested fix:** Return the constant (0 for subsets, 1 for supersets) when the threshold is below the shortest path.
- **Upstream report:** [upstream_reports/CD-091.md](upstream_reports/CD-091.md)

<a id="cd-092"></a>

### CD-092: cuddSubsetHB StoreNodes tests Cudd_IsConstantInt on the manager pointer

- **C location:** `src_c/cudd/cuddSubsetHB.c:1094` (StoreNodes)
- **Category / severity:** other / low
- **Status:** SOURCE-ONLY
- **Found by:** G5-approx (PROGRESS Deviations/G5)
- **Trigger:** Source reading: `if (Cudd_IsConstantInt(dd))` where `dd` is the `DdManager *`.
- **Expected:** The test was meant for the node (`Cudd_IsConstantInt(node)`).
- **Actual (libcudd 3.0.0, 2026-12-14):** Always false (the manager pointer is not a node; reading `dd->index` through the macro is type confusion but the field read is harmless in practice); the following constant handling happens elsewhere, so results are unaffected. Nothing observable to reproduce.
- **Port:** fixed in the port (the dead test is omitted; cudd/src/cudd/subset_hb.rs:400)
- **Suggested fix:** Test the node, or delete the dead branch.
- **Upstream report:** [upstream_reports/CD-092.md](upstream_reports/CD-092.md)

<a id="cd-093"></a>

### CD-093: Cudd_DumpFactoredForm closes a parenthesised ELSE factor with "("

- **C location:** `src_c/cudd/cuddExport.c:1387` (ddDoDumpFactoredForm (string version cuddExport.c:1478 is right))
- **Category / severity:** wrong result / low
- **Status:** VERIFIED — `c_defects/repro/cd093_dump_factored_form_paren.c` (plain)
- **Found by:** G5-approx (PROGRESS: C quirks kept), spec3 (dump_factored_form); merged
- **Trigger:** f = x0 XNOR (x1 x2), `Cudd_DumpFactoredForm(dd, 1, &f, NULL, NULL, fp)`.
- **Expected:** `f0 = x0 * (x1 * x2) + !x0 * !(x1 * x2)` (balanced, like Cudd_FactoredFormString).
- **Actual (libcudd 3.0.0, 2026-12-14):** `f0 = x0 * (x1 * x2) + !x0 * !(x1 * x2(` (balance +2) while Cudd_FactoredFormString gives `x0 & (x1 & x2) | !x0 & !(x1 & x2)`.
- **Port:** kept faithful (cudd/src/cudd/export.rs:859, 916 "Sic"); pinned by the G5 difftest dump comparisons and `spec-vs-c/tests/io.rs::deviation_dump_factored_form`
- **Suggested fix:** Print ")" at cuddExport.c:1387.
- **Upstream report:** [upstream_reports/CD-093.md](upstream_reports/CD-093.md)

<a id="cd-094"></a>

### CD-094: Cudd_DumpDot output order depends on heap addresses

- **C location:** `src_c/cudd/cuddExport.c:440-450` (Cudd_DumpDot level listing by unique-table bucket scan (also st_init_gen over pointer-keyed tables, cuddExport.c:373, 632, 749))
- **Category / severity:** nondeterminism / low
- **Status:** VERIFIED — `c_defects/repro/cd094_dumpdot_address_order.c` (plain)
- **Found by:** G5-approx (PROGRESS: 63 of 123 dot dumps differed in raw line order from the port), P0-core design issue (st iteration order), X-capi
- **Trigger:** The same 8-variable BDD built in 8 processes that differ only by one earlier `malloc` of 4 KiB steps; `Cudd_DumpDot` each.
- **Expected:** The same DD gives the same file (modulo node names).
- **Actual (libcudd 3.0.0, 2026-12-14):** `7 of 7 dumps of the same BDD differ from the first after renaming node names by first appearance`: within level 5 the order of three nodes changes although all addresses are shifted by the same amount (bucket = hash of child pointers). Under ASLR, dumps differ from run to run.
- **Port:** deterministic but different from C (arena-index order); the difftest compares Dot dumps after canonical renaming and sorting within each block (PROGRESS Deviations/G5, capi/ctests/normalize.py)
- **Suggested fix:** Sort the nodes of each level by a canonical key (e.g. DFS number from the roots) before printing.
- **Upstream report:** [upstream_reports/CD-094.md](upstream_reports/CD-094.md)

## dddmp (CD-095 to CD-111)

<a id="cd-095"></a>

### CD-095: dddmp stores relink stored constants with next = NULL, cutting constant-table chains

- **C location:** `src_c/dddmp/dddmpNodeAdd.c:409` (RestoreInUniqueRecurAdd); `src_c/dddmp/dddmpNodeBdd.c:410` (RestoreInUniqueRecurBdd)
- **Category / severity:** wrong result / high
- **Status:** VERIFIED — `c_defects/repro/cd095_dddmp_store_cuts_constant_chains.c` (plain)
- **Found by:** G6-dddmp (PROGRESS G6 'Faithfully replicated C bugs'); X-ergo (Design issues (3)); merged duplicates: the G6 and X-ergo notes
- **Trigger:** 4000 live ADD constants (long collision chains in the constant table), then `Dddmp_cuddAddStore` (text) of an ADD whose leaves are some of them.
- **Expected:** A store does not change the manager: `Cudd_addConst(v)` returns the existing constant, `Cudd_DebugCheck`/`Cudd_CheckKeys` return 0.
- **Actual (libcudd 3.0.0, 2026-12-14):** `Wrong number of keys found in the constant table (difference=9)`; `after store: 9 of 4000 constants duplicated by Cudd_addConst; DebugCheck 1 CheckKeys 1`.
- **Port:** kept faithful (fixed in the obj layer only); the C-style `cudd::dddmp` store keeps the bug (difftest compares it with C); `cudd::obj` stores save and restore the constants' `next` fields. Pinned by `cudd/tests/obj_ergo.rs::store_keeps_the_constant_table_intact` (asserts the C-style store duplicates constants and the obj store does not).
- **Suggested fix:** restore a constant's `next` to its saved value (or never unlink constants) instead of setting it to NULL.
- **Upstream report:** [upstream_reports/CD-095.md](upstream_reports/CD-095.md)

<a id="cd-096"></a>

### CD-096: ADD load leaves the dead count one too high when a node is a projection function (next GC aborts)

- **C location:** `src_c/dddmp/dddmpLoad.c:1095-1100` (case DDDMP_ADD: Cudd_Ref(var), Cudd_addIte, Cudd_RecursiveDeref(var)); :1108 (cuddRef)
- **Category / severity:** accounting / medium
- **Status:** VERIFIED — `c_defects/repro/cd096_dddmp_add_load_dead_count.c` (plain)
- **Found by:** G6-dddmp (exp/1.add 'difference=1'); X-ergo (Design issues (2), root cause); V-panic (forced ids); merged duplicates: G6, X-ergo, V-panic notes
- **Trigger:** a 3-node text ADD file whose root is the projection function of variable 1 (`3 1 0 2 1`), loaded with `Dddmp_cuddAddLoad` into a fresh manager.
- **Expected:** `Cudd_DebugCheck` returns 0; releasing the root and collecting garbage works.
- **Actual (libcudd 3.0.0, 2026-12-14):** `Error: wrong number of dead nodes`, `Cudd_DebugCheck after the load = 1`; after releasing the root, a reordering's GC prints `cuddGarbageCollect: problem in table 1 / dead count != deleted` and aborts (child killed by SIGABRT).
- **Port:** kept faithful (fixed in the obj layer only); kept in `cudd::dddmp` (difftest and `dddmp_testdddmp.rs::test5_add_load_store` compare the C failure); `cudd::obj` ADD loads hold the projection nodes during the load. Pinned by `cudd/tests/obj_ergo.rs::add_load_of_a_projection_node_keeps_dead_counts`.
- **Suggested fix:** ~~replace `cuddRef(pnodes[i])` by `Cudd_Ref` (which reclaims a dead node), or~~ reference the result before releasing `tmp`. Correction (2026-12-14, upstream report): `Cudd_Ref`, like `cuddRef`, only increments the count and does not reclaim a dead node, so the first option does not work; the report's tested diff references `pnodes[i]` before `Cudd_RecursiveDeref(tmp)`.
- **Upstream report:** [upstream_reports/CD-096.md](upstream_reports/CD-096.md)

<a id="cd-097"></a>

### CD-097: Binary dddmp load drops one reference of the constant one per load (constant freed, GC abort)

- **C location:** `src_c/dddmp/dddmpLoad.c:964-967` (DDDMP_TERMINAL: no Cudd_Ref; the text path refs at :933); :1169-1172 (deref of every node)
- **Category / severity:** ref leak / high
- **Status:** VERIFIED — `c_defects/repro/cd097_dddmp_binary_load_derefs_one.c` (plain)
- **Found by:** G6-dddmp ('A binary load never references the constant one'); difftest harness compensation; merged duplicates: G6, X-ergo obj note
- **Trigger:** store x0 & x1 in binary mode, then load it repeatedly (`Dddmp_cuddBddLoad`, DDDMP_MODE_BINARY) and release the result.
- **Expected:** the reference count of the constant one is unchanged by a load.
- **Actual (libcudd 3.0.0, 2026-12-14):** `ref(one)` goes 6 -> 5 -> 4 -> 3 over three loads; 200 loads with GC in a fresh manager end in `cuddGarbageCollect: problem in table 0 / dead count != deleted` and abort.
- **Port:** kept faithful (fixed in the obj layer only); kept in `cudd::dddmp` (the difftest adds a `Cudd_Ref` on both sides, `oracle_g6.rs::compensate_binary_load`); `cudd::obj` counts the terminal entries and gives the references back. Pinned by `cudd/tests/obj_ergo.rs::binary_load_keeps_the_constant_one_referenced`.
- **Suggested fix:** `Cudd_Ref(pnodes[i])` in the binary DDDMP_TERMINAL case, as the text path does.
- **Upstream report:** [upstream_reports/CD-097.md](upstream_reports/CD-097.md)

<a id="cd-098"></a>

### CD-098: CNF load: overlapping root clause ranges (wrong roots, double deref); mode 2 unreferenced roots; mode 1 leaks

- **C location:** `src_c/dddmp/dddmpLoadCnf.c:981-997` (toLine = rootids[i+1]); :1037-1039 (mode 2 result not referenced); :1008-1011 (mode 1 returns before releasing the three cubes `cubeAllVar`, `cubeBddVar`, `cubeCnfVar`)
- **Category / severity:** wrong result / medium
- **Status:** VERIFIED — `c_defects/repro/cd098_dddmp_cnf_load_root_ranges.c` (plain)
- **Found by:** G6-dddmp ('CNF load: root clause ranges overlap', testdddmp test6/test7); G6 harness note (x7, x6 load as x6&x7, x6); V-panic ('DebugCheck fails after CNF loads'); merged duplicates: these three
- **Trigger:** `Dddmp_cuddBddArrayStoreCnf` of the roots (x1, x0) (node mode), then `Dddmp_cuddBddArrayLoadCnf` in modes 1 and 2.
- **Expected:** roots x1 and x0; `Cudd_DebugCheck` 0.
- **Actual (libcudd 3.0.0, 2026-12-14):** both modes: `root0 == x1: 0 (x0&x1: 1), root1 == x0: 1`; mode 2: `Error: wrong number of dead nodes`, `DebugCheck 1`. Refined 2026-12-14 (upstream report): after releasing the roots, mode 1 leaves `Cudd_CheckZeroRef = 2` (the cube leak); in mode 2 the released unreferenced root underflows a reference count (4294967295) and `Cudd_DebugCheck` then crashes (that crash is CD-155). The mode-2 DebugCheck failure depends on the order of operations: part of what `cd098` shows comes from its own unreferenced `Cudd_bddAnd(x0, x1)` probe, and the upstream standalone reproducer is clean (CheckZeroRef 0, DebugCheck 0 in modes 1 and 2) with the report's patch.
- **Port:** kept faithful; kept (C and Rust compared in `difftest/tests/dddmp_g6.rs` and `cudd/tests/dddmp_testdddmp.rs::test6_cnf_node_by_node`/`test7_cnf_all_methods`, `cudd/tests/oracle_g6.rs::cnf_round_trip`).
- **Suggested fix:** `toLine = rootids[i+1] - 1`; `Cudd_Ref` the quantified roots; release the cubes in mode 1.
- **Upstream report:** [upstream_reports/CD-098.md](upstream_reports/CD-098.md)

<a id="cd-099"></a>

### CD-099: DDDMP_ROOT_MATCHNAMES ignores the names (file order used)

- **C location:** `src_c/dddmp/dddmpLoad.c:1128-1146` (DddmpCuddDdArrayLoad: j is looked up, Hdr->rootids[i] used)
- **Category / severity:** wrong result / medium
- **Status:** VERIFIED — `c_defects/repro/cd099_dddmp_root_match_names.c` (plain)
- **Found by:** G6-dddmp ('Root matching by names looks the name up but then uses rootids[i]')
- **Trigger:** store roots named a = x0, b = x1; `Dddmp_cuddBddArrayLoad` with DDDMP_ROOT_MATCHNAMES and names {"b", "a"}.
- **Expected:** loaded[0] = x1 ("b"), loaded[1] = x0 ("a").
- **Actual (libcudd 3.0.0, 2026-12-14):** `loaded 2 roots: [0] is x0, [1] is x1`.
- **Port:** kept faithful; kept; pinned by `cudd/tests/oracle_g6.rs::root_matching_by_names`.
- **Suggested fix:** use `Hdr->rootids[j]`.
- **Upstream report:** [upstream_reports/CD-099.md](upstream_reports/CD-099.md)

<a id="cd-100"></a>

### CD-100: DDDMP_VAR_MATCHAUXIDS works only when the reading variable has the stored variable's index

- **C location:** `src_c/dddmp/dddmpLoad.c:764-766` (invauxids[varmatchauxids[Hdr->ids[i]]] = Hdr->ids[i])
- **Category / severity:** wrong result / medium
- **Status:** VERIFIED — `c_defects/repro/cd100_dddmp_match_auxids.c` (plain)
- **Found by:** G6-dddmp ('Variable matching by auxids ... correct only when the file support contains every target variable'); spec3 D-3 (`dddmp_load@matchauxids_text/binary`); X-ergo obj test; merged duplicates: G6, spec3
- **Trigger:** store x0 with auxids {10, 11}; load into a manager whose variable 1 has aux id 10 (`varmatchauxids = {11, 10}`).
- **Expected:** the loaded BDD is x1 (doc: dddmpLoad.c:162-165).
- **Actual (libcudd 3.0.0, 2026-12-14):** `DdLoad Error: auxid 10 not found in DD manager. ID matching forced (0).`, `loaded x0`.
- **Port:** kept faithful (obj layer documents it); kept; pinned by `cudd/tests/oracle_g6.rs::variable_matching_modes`, `cudd/tests/obj_ergo.rs::var_match_modes_agree_with_the_c_style_loader`, and `spec-vs-c/tests/dddmp.rs::deviation_dddmp_load_matchauxids_text`.
- **Suggested fix:** build the inverse table over all reading-manager variables: `for (i = 0; i < nddvars; i++) invauxids[varmatchauxids[i]] = i`.
- **Upstream report:** [upstream_reports/CD-100.md](upstream_reports/CD-100.md)

<a id="cd-101"></a>

### CD-101: Dddmp_cuddBddArrayStoreCnf writes .nsuppvars larger than the support lists

- **C location:** `src_c/dddmp/dddmpStoreCnf.c:370-386` (nVarInSupport++ per root and variable); :512 (.nsuppvars); :535-541 (.ids)
- **Category / severity:** memory safety / low
- **Status:** VERIFIED — `c_defects/repro/cd101_dddmp_cnf_nsuppvars.c` (plain)
- **Found by:** G6-dddmp ('can write .nsuppvars larger than the number of .ids (C then reads uninitialised memory when reloading)'); difftest classifies ~400 CNF files per salt as not readable by C
- **Trigger:** `Dddmp_cuddBddArrayStoreCnf` of the roots x0 and x0 & x1 (shared variable).
- **Expected:** `.nsuppvars 2` and two ids.
- **Actual (libcudd 3.0.0, 2026-12-14):** `c .nsuppvars 3`, `c .ids  0 1`. A loader then reads 3 entries from 2-entry lists (uninitialised memory; not observable with ASan).
- **Port:** kept faithful; kept: the port writes the same header; `difftest/src/ops_g6.rs` skips reloading such files on the C side (`can_c_read_cnf`), `difftest/tests/dddmp_g6.rs::dddmp_seeds`.
- **Suggested fix:** count a variable only when `bddIdsInSupport[index]` is still -1.
- **Upstream report:** [upstream_reports/CD-101.md](upstream_reports/CD-101.md)

<a id="cd-102"></a>

### CD-102: Dddmp_cuddBddDisplayBinary aborts (assert) on a binary file the library wrote

- **C location:** `src_c/dddmp/dddmpDbg.c:98-106` (header copied up to .rootids only), :121-140 (ints read for TERMINAL codes); `src_c/dddmp/dddmpBinary.c:226` (assert(i<4))
- **Category / severity:** crash / low
- **Status:** VERIFIED — `c_defects/repro/cd102_dddmp_display_binary_assert.c` (plain)
- **Found by:** G6-dddmp (deviation note, salt 2718 seed 2803); V-panic core-fix 8b0256a (DddmpReadInt returns a read error); merged duplicates: G6, V-panic
- **Trigger:** a random 20-variable BDD (95 nodes, generator seed 6) stored with `Dddmp_cuddBddStore` in binary mode; the file loads back correctly; then `Dddmp_cuddBddDisplayBinary` on it.
- **Expected:** a text dump (or 0 for a bad file), never an abort.
- **Actual (libcudd 3.0.0, 2026-12-14):** `dddmpBinary.c:226: DddmpReadInt: Assertion `i<4' failed.` (child killed by SIGABRT).
- **Port:** kept faithful (port panics; V-panic turns it into a read error, unmerged); trans-v2 keeps the assertion as a panic; the difftest calls Rust first under `catch_unwind` and skips C (`display_binary_c_aborts` in `difftest/src/ops_g6.rs`); `trans-v2-panic` (unmerged) returns a read error (core-fix 8b0256a, `tests/fuzz_files.rs`).
- **Suggested fix:** skip the remaining text header lines (up to `.nodes`) before decoding, read ints only for ABSOLUTE/RELATIVE_ID codes, and return 0 instead of asserting.
- **Upstream report:** [upstream_reports/CD-102.md](upstream_reports/CD-102.md)

<a id="cd-103"></a>

### CD-103: dddmp binary byte I/O errors are never detected; a failed store leaves nodes unlinked from the unique table

- **C location:** `src_c/dddmp/dddmpBinary.c:134`, :180-185, :217 (results of WriteByteBinary/ReadByteBinary, which return 0/1, compared with EOF); `src_c/dddmp/dddmpStoreBdd.c:1024-1030`, :1086-1112 (retValue == EOF); :639 vs :647 (DddmpUnnumberBddNodes skipped on the failure path); missed site added 2026-12-14 (upstream report, source reading): the ADD store has the same failure path (`src_c/dddmp/dddmpStoreAdd.c:372` and `:640`, `DddmpCuddAddArrayStore`)
- **Category / severity:** wrong result / medium (raised from low (2026-12-14, upstream report): a store that fails on a full disk silently breaks canonicity in the manager)
- **Status:** VERIFIED (2026-12-14; was SOURCE-ONLY) — standalone reproducer in [upstream_reports/CD-103.md](upstream_reports/CD-103.md) (plain + valgrind; not copied to `c_defects/repro/`)
- **Found by:** G6-dddmp ('WriteByteBinary/ReadByteBinary errors are never detected', 'a failure after numbering leaves nodes unlinked')
- **Trigger:** a write error during a binary store (full device) or a truncated binary file.
- **Expected:** the store/load returns failure and the manager is unchanged.
- **Actual (libcudd 3.0.0, 2026-12-14):** not reproduced by this catalogue: the trailing `.end` write is checked with `fprintf(...) == EOF`, so a persistent write error is still reported at the end; a transient one would be needed. The unlink-on-failure path needs a failure after numbering (e.g. allocation failure). **Reproduced since (2026-12-14, upstream report):** a binary store to an unbuffered `/dev/full` fails in the header after numbering (`store to /dev/full returned 0`), and then `(x0 | !x1) & x1 is the node of x0 & x1: no`, `Error: wrong number of total nodes`, `Cudd_DebugCheck returned 1` (a duplicate node); loading a truncated binary file decodes an uninitialised byte (valgrind: `Conditional jump or move depends on uninitialised value(s)` at `dddmpLoad.c:963`); with a soft `RLIMIT_FSIZE` a store failing in the node section made the next stores crash.
- **Port:** object layer: fixed on 2026-12-24 (`KeepGoing` in `cudd/src/obj/dddmp_io.rs`: the store always runs to its end, then the write error is returned as `DddmpError::Io`; test `cudd/tests/panic_regress.rs::failed_store_leaves_the_manager_intact`). C-style layer: kept faithful (the port's byte I/O compares with the same values; Rust writers report errors through `io::Result`, which the C-style layer maps to the same return codes).
- **Suggested fix:** compare with 0 (the functions' failure value), and unnumber/relink the nodes on the failure path. The upstream report's tested diff also has to mark the nodes before `DddmpUnnumberBddNodes`, because the restore only relinks visited nodes; it covers the BDD store only (the ADD store needs the same change).
- **Upstream report:** [upstream_reports/CD-103.md](upstream_reports/CD-103.md)

<a id="cd-104"></a>

### CD-104: Text store with varinfo AUXIDS/NAMES but NULL auxids/varnames writes a file the library cannot load (loader crashes)

- **C location:** `src_c/dddmp/dddmpStoreBdd.c:364-369` (outids = auxids / outvarnames = varnames, no NULL check); :400 (.varinfo written as requested)
- **Category / severity:** crash / low
- **Status:** VERIFIED — `c_defects/repro/cd104_dddmp_varinfo_unreadable.c` (plain)
- **Found by:** G6-dddmp ('Text stores with .varinfo auxids/names but no auxids/names given write node lines without them, which C cannot read back')
- **Trigger:** `Dddmp_cuddBddStore(dd, "f", x0 & x1, NULL, NULL, DDDMP_MODE_TEXT, DDDMP_VARAUXIDS, ...)`, then `Dddmp_cuddBddLoad` of the file.
- **Expected:** either the store fails (missing auxids) or the file loads back to f.
- **Actual (libcudd 3.0.0, 2026-12-14):** store returns 1; header `.varinfo 2`, node lines `2 1 1 -1` without the aux-id column; loading it back: child killed by SIGSEGV.
- **Port:** kept faithful (port's loader fails cleanly); the store is kept byte-identical; the port's loader rejects the inconsistent file instead of crashing. Pinned by `cudd/tests/oracle_g6.rs::inconsistent_varinfo_text_files_fail`.
- **Suggested fix:** fall back to DDDMP_VARIDS (and write that varinfo) when the requested array is NULL.
- **Upstream report:** [upstream_reports/CD-104.md](upstream_reports/CD-104.md)

<a id="cd-105"></a>

### CD-105: Dddmp_cuddBddArrayStore/AddArrayStore with a NULL root name write ROOT<i> through rootnames[ids[i]]

- **C location:** `src_c/dddmp/dddmpStoreBdd.c:557-566` (sprintf(rootnames[ids[i]], "ROOT%d", i)); `src_c/dddmp/dddmpStoreAdd.c:550-559`
- **Category / severity:** memory safety / medium
- **Status:** VERIFIED — `c_defects/repro/cd105_dddmp_null_rootname.c` (san)
- **Found by:** G6-dddmp (Deviations: 'for a NULL root name C allocates rootnames[i] but writes ROOT<i> into rootnames[ids[i]]')
- **Trigger:** one root f = x1, `rootnames = {NULL}` (heap array of one entry); `ids[0] = -1` because x0 is not in the support.
- **Expected:** the root is named ROOT0; no access outside rootnames[0].
- **Actual (libcudd 3.0.0, 2026-12-14):** ASan: `heap-buffer-overflow ... READ of size 8 ... DddmpCuddBddArrayStore dddmpStoreBdd.c:564` (8 bytes before the array), then `SEGV ... WRITE memory access` in the sprintf; `rootnames[0]` is printed uninitialised.
- **Port:** fixed in the port; fixed: the port writes `ROOT<i>` into `rootnames[i]` (cudd/src/dddmp store; no dedicated regression test, covered by `difftest/tests/dddmp_g6.rs::dddmp_seeds` with NULL root names).
- **Suggested fix:** `sprintf(rootnames[i], "ROOT%d", i)`.
- **Upstream report:** [upstream_reports/CD-105.md](upstream_reports/CD-105.md)

<a id="cd-106"></a>

### CD-106: Dddmp_cuddBddLoadCnf with several roots dereferences *rootsPtrPtr[i] (out of bounds)

- **C location:** `src_c/dddmp/dddmpLoadCnf.c:123` (Cudd_RecursiveDeref(ddMgr, *rootsPtrPtr[i]))
- **Category / severity:** memory safety / medium
- **Status:** VERIFIED — `c_defects/repro/cd106_dddmp_loadcnf_roots_index.c` (san)
- **Found by:** G6-dddmp (Deviations); SAN (known-defects `dddmp_loadcnf`, verif-san/REPORT.md); merged duplicates: G6, SAN
- **Trigger:** a CNF file with two roots (x1, x2 & x3) loaded with the single-root `Dddmp_cuddBddLoadCnf`.
- **Expected:** roots 1.. are released, root 0 returned.
- **Actual (libcudd 3.0.0, 2026-12-14):** ASan: `stack-buffer-overflow ... Dddmp_cuddBddLoadCnf dddmpLoadCnf.c:123`; UBSan: `load of null pointer of type 'struct DdNode *'`.
- **Port:** fixed in the port; fixed: the port uses `(*rootsPtrPtr)[i]` (cudd/src/dddmp/load_cnf.rs); exercised by `difftest/tests/dddmp_g6.rs::dddmp_seeds` (CNF loads).
- **Suggested fix:** `Cudd_RecursiveDeref(ddMgr, (*rootsPtrPtr)[i])`.
- **Upstream report:** [upstream_reports/CD-106.md](upstream_reports/CD-106.md)

<a id="cd-107"></a>

### CD-107: dddmp loaders trust node/root/variable ids from the file (out-of-bounds and uninitialised reads)

- **C location:** `src_c/dddmp/dddmpLoad.c:941-950` (T = pnodes[idT], E = pnodes[idE], text mode; binary :1000-1066); :1088 (convertids[var]); :1146-1153 (rootids); header arrays read without length checks
- **Category / severity:** memory safety / medium
- **Status:** VERIFIED — `c_defects/repro/cd107_dddmp_load_trusts_file.c` (san)
- **Found by:** G6-dddmp (out-of-range variable position, NULL header); V-panic core-fix aac39d8 (ids not read before, missing/short .ids/.permids/.auxids/.suppvarnames/.rootids, negative ids, ADD leaves under BDD nodes); merged duplicates: G6, V-panic
- **Trigger:** a 2-node text BDD file whose node 2 has then-child id 7.
- **Expected:** the load fails with an error message.
- **Actual (libcudd 3.0.0, 2026-12-14):** ASan: `heap-buffer-overflow ... DddmpCuddDdArrayLoad dddmpLoad.c:942`.
- **Port:** defined behaviour for UB (load fails); trans-v2: out-of-range variable positions fail the load, other cases follow C (may panic on an index); `trans-v2-panic` (unmerged) makes every listed case a load failure (core-fix aac39d8; `tests/fuzz_files.rs`, `tests/panic_regress.rs`).
- **Suggested fix:** range-check every id against the nodes read so far, `nsuppvars`, `nnodes` and the header list lengths.
- **Upstream report:** [upstream_reports/CD-107.md](upstream_reports/CD-107.md)

<a id="cd-108"></a>

### CD-108: CNF store of a constant writes 'p cnf -1 0' (same for 0 and 1); loading it allocates 2^64-4 bytes and exits

- **C location:** `src_c/dddmp/dddmpStoreCnf.c:626` (varMax = -1), :788 (constant roots skipped), :667-673 (.rootids -1); `src_c/dddmp/dddmpLoadCnf.c:802` (ALLOC(int, 2*nVarsCnf+1))
- **Category / severity:** crash / low
- **Status:** VERIFIED — `c_defects/repro/cd108_dddmp_cnf_constant.c` (plain)
- **Found by:** G6-dddmp (constant root id -1, rel[-2], 2*(-1)+1 allocation); spec3 D-6 (`dddmp_store_cnf@constant`) and `deviation_dddmp_load_cnf_constant`; merged duplicates: G6, spec3
- **Trigger:** `Dddmp_cuddBddStoreCnf` of the constants 1 and 0, then `Dddmp_cuddBddLoadCnf` (mode 1) of the file for 1.
- **Expected:** a valid DIMACS file for each constant (1: no clause; 0: an empty clause), loading back to the constant.
- **Actual (libcudd 3.0.0, 2026-12-14):** both files: `p cnf -1 0`, warning `Init Line for CNF file = (-1)`; loading: `CUDD: out of memory allocating 18446744073709551612 bytes`, exit status 1.
- **Port:** defined behaviour for UB (port clamps, kept header); the store is kept; the port clamps the allocation to 0 and panics on the `rel[-2]` index (G6 deviations). C and Rust compared by `spec-vs-c/tests/dddmp.rs::rust_vs_c_dddmp_crashing_checks`.
- **Suggested fix:** write `p cnf 0 0` / `p cnf 0 1` + `0` for constants and handle root id -1 in the loader.
- **Upstream report:** [upstream_reports/CD-108.md](upstream_reports/CD-108.md)

<a id="cd-109"></a>

### CD-109: CNF node-mode store drops the clauses of a bottom node whose variable has CNF id 1

- **C location:** `src_c/dddmp/dddmpNodeCnf.c:383-387` (constants read as id 1), :421-423 (node with constant children numbered cnfIds[index]); `src_c/dddmp/dddmpStoreCnf.c:983` (idTAbs == 1 && idEAbs == 1 treated as terminal)
- **Category / severity:** wrong result / medium
- **Status:** VERIFIED — `c_defects/repro/cd109_dddmp_cnf_node_id1.c` (plain)
- **Found by:** spec3 D-6 (`dddmp_store_cnf@node`: 'node mode is wrong when the order is not the identity'; scratch-spec3/c/cnfnor.c); root cause (id 1 collision) isolated here
- **Trigger:** f = !x0 & !x1 with the order (x1, x0) and cnfIds {1, 2} (the default cnfIds = bddIds + 1 gives id 1 to x0); store in DDDMP_CNF_MODE_NODE, load back in mode 2.
- **Expected:** the loaded BDD is f.
- **Actual (libcudd 3.0.0, 2026-12-14):** order (x0,x1): 4 clauses, round trip ok; order (x1,x0): `1 clauses stored, loaded root != f (it is the constant 1)`; order (x1,x0) with cnfIds {2,3}: ok.
- **Port:** kept faithful; kept (the port writes the same clauses; C and Rust compared by `spec-vs-c/tests/rust_port.rs::rust_vs_c_dddmp`, strict `tests/dddmp.rs::deviation_dddmp_store_cnf_node`).
- **Suggested fix:** mark terminals with an id that no variable can have (e.g. 0 or a flag) instead of 1.
- **Upstream report:** [upstream_reports/CD-109.md](upstream_reports/CD-109.md)

<a id="cd-110"></a>

### CD-110: Dddmp_cuddBddLoadCnf mode 0 returns success with a NULL root array and leaks the clause BDDs

- **C location:** `src_c/dddmp/dddmpLoadCnf.c:973-975` (if (mode == 0) return (DDDMP_SUCCESS))
- **Category / severity:** doc mismatch / low
- **Status:** VERIFIED — `c_defects/repro/cd110_dddmp_loadcnf_mode0.c` (plain)
- **Found by:** spec3 D-7 (`dddmp_load_cnf@mode0`); G6 ('mode 0/1 leak'); merged duplicates: spec3, G6
- **Trigger:** store x0 | x1 (maxterm mode), load with mode 0.
- **Expected:** doc (dddmpLoadCnf.c:83): 'Return the Clauses without Conjunction', i.e. one BDD per clause.
- **Actual (libcudd 3.0.0, 2026-12-14):** `load mode 0 -> 1 (DDDMP_SUCCESS = 1), nRoots 1, roots NULL; CheckZeroRef 4`.
- **Port:** kept faithful; kept; pinned by `spec-vs-c/tests/dddmp.rs::deviation_dddmp_load_cnf_mode0`.
- **Suggested fix:** return `rel` as the root array (with `nRoots = nClausesCnf`) in mode 0.
- **Upstream report:** [upstream_reports/CD-110.md](upstream_reports/CD-110.md)

<a id="cd-111"></a>

### CD-111: Binary store leaves the Unused bit of the node code uninitialised

- **C location:** `src_c/dddmp/dddmpStoreBdd.c:1008` (struct binary_dd_code code;), :1019 (only the terminal case sets Unused); `src_c/dddmp/dddmpBinary.c:105`
- **Category / severity:** UB / low
- **Status:** NOT REPRODUCED — `c_defects/repro/cd111_dddmp_binary_unused_bit.c` (skipped)
- **Found by:** G6-dddmp (Deviations: 'C leaves the Unused bit of struct binary_dd_code uninitialised; the port writes 0')
- **Trigger:** any binary store of a non-constant BDD.
- **Expected:** every written byte is defined (Unused = 0).
- **Actual (libcudd 3.0.0, 2026-12-14):** not observable with the reference build: valgrind reports no uninitialised use and all files have the bit 0 (the compiler happens to build the byte from a zeroed register). The reproducer (run under valgrind) is kept with `//@ skip`.
- **Port:** defined behaviour for UB (writes 0); the port writes 0; binary files are byte-identical with C's in `cudd/tests/dddmp_testdddmp.rs` and `difftest/tests/dddmp_g6.rs`.
- **Suggested fix:** `code.Unused = 0` for every node.
- **Upstream report:** none written: NOT REPRODUCED (not observable; UPSTREAM-C skipped it)

## C++ wrapper (cuddObj.cc) (CD-112 to CD-116)

<a id="cd-112"></a>

### CD-112: C++ Cudd::Xeqy(vector<ADD>, vector<ADD>) passes x twice (result is the constant 1)

- **C location:** `src_c/cplusplus/cuddObj.cc:4691` (Cudd_addXeqy(mgr, N, X, X))
- **Category / severity:** wrong result / medium
- **Status:** VERIFIED — `c_defects/repro/cd112_cxx_add_xeqy.cc` (cxx)
- **Found by:** X-cpp (PROGRESS 'C++ bugs fixed')
- **Trigger:** `mgr.Xeqy({addVar(0)}, {addVar(1)})`.
- **Expected:** the 0-1 ADD of x0 == x1 (0 at x0 = 1, x1 = 0).
- **Actual (libcudd 3.0.0, 2026-12-14):** `Cudd::Xeqy({x0}, {x1}) at x0=1, x1=0 = 1 (expected 0); result is the constant 1: yes`.
- **Port:** fixed in the port (obj layer); fixed: `Cudd::add_xeqy` (cudd/src/obj/manager.rs:1392) passes x and y; no dedicated regression test.
- **Suggested fix:** `Cudd_addXeqy(mgr, N, X, Y)`.
- **Upstream report:** [upstream_reports/CD-112.md](upstream_reports/CD-112.md)

<a id="cd-113"></a>

### CD-113: C++ IteConstant/EvalConst/DiffConst wrap DD_NON_CONSTANT in a DD and Cudd_Ref it (crash)

- **C location:** `src_c/cplusplus/cuddObj.cc:3449-3459` (BDD::IteConstant), :2906-2916 (ADD::IteConstant), :2920-2928 (ADD::EvalConst), :6038-6046 (ZDD::DiffConst), :154-155 (DD::DD calls Cudd_Ref)
- **Category / severity:** crash / medium
- **Status:** VERIFIED — `c_defects/repro/cd113_cxx_iteconstant_nonconstant.cc` (cxx)
- **Found by:** X-cpp ('IteConstant/EvalConst wrap DD_NON_CONSTANT and Cudd_Ref it'); X-cpp update (ZDD::DiffConst returns Option); merged duplicates: both X-cpp notes
- **Trigger:** `x0.IteConstant(x1, x2)` (not a constant: C returns `(DdNode *) 1`).
- **Expected:** a defined 'not constant' answer, no crash.
- **Actual (libcudd 3.0.0, 2026-12-14):** `Cudd_bddIteConstant = 0x1`; `BDD::IteConstant(x0, x1, x2)`: child killed by SIGSEGV.
- **Port:** fixed in the port (obj returns Option); fixed: `Bdd::ite_constant`, `Add::ite_constant`, `Add::eval_const`, `Zdd::diff_const` return `Option` (cudd/src/obj/bdd.rs:219, add.rs:252/266, zdd.rs).
- **Suggested fix:** test for `DD_NON_CONSTANT` and report it (e.g. return an empty DD or throw).
- **Upstream report:** [upstream_reports/CD-113.md](upstream_reports/CD-113.md)

<a id="cd-114"></a>

### CD-114: C++ Cudd::Read(vector<BDD>& x, vector<BDD>& y) copies y with x's length

- **C location:** `src_c/cplusplus/cuddObj.cc:4968-4969` (for (j = 0; j < nx; ++j) ya[j] = y.at(j).node)
- **Category / severity:** memory safety / low
- **Status:** VERIFIED — `c_defects/repro/cd114_cxx_bddread_bounds.cc` (cxx)
- **Found by:** X-cpp ('Cudd::Read(.. vector<BDD>& y ..) bounds y by x's length')
- **Trigger:** x = (x0, x1), y = (x2), a 4x2 matrix file.
- **Expected:** the BDD of the matrix (as `Cudd_bddRead` returns with the same arrays), no exception.
- **Actual (libcudd 3.0.0, 2026-12-14):** `Cudd::Read threw std::out_of_range: vector::_M_range_check: __n (which is 1) >= this->size() (which is 1)`; `Cudd_bddRead with the same arrays -> 1`. With fewer x than y variables, `ya[nx..ny-1]` stay uninitialised and are passed to `Cudd_bddRead`.
- **Port:** fixed in the port (obj layer); fixed in `cudd::obj` (bounds y by its own length); no dedicated regression test.
- **Suggested fix:** loop `j < ny`.
- **Upstream report:** [upstream_reports/CD-114.md](upstream_reports/CD-114.md)

<a id="cd-115"></a>

### CD-115: C++ Cudd::Hamming(vector<ADD>) passes ADD projections to Cudd_addHamming, which needs BDDs (crash)

- **C location:** `src_c/cplusplus/cuddObj.cc:4843-4855` (Cudd::Hamming); `src_c/cudd/cuddPriority.c:1219` (Cudd_bddIte(dd, xVars[i], ...))
- **Category / severity:** crash / low
- **Status:** VERIFIED — `c_defects/repro/cd115_cxx_hamming_add_vars.cc` (cxx)
- **Found by:** V-panic (probe scratch-panic/c/ham.c, `hamming_takes_add_variables`)
- **Trigger:** `mgr.Hamming({addVar(0), addVar(1)}, {addVar(2), addVar(3)})`.
- **Expected:** the Hamming-distance ADD (H(10,00) = 1), as `Cudd_addHamming` gives with BDD variables.
- **Actual (libcudd 3.0.0, 2026-12-14):** `Cudd_addHamming with BDD variables: H(10,00) = 1`; the C++ call: child killed by SIGSEGV. The C doc ('identify the variables') does not say that BDD variables are required.
- **Port:** fixed in the port (obj maps to BDD variables; unmerged); `trans-v2-panic` (unmerged): `Cudd::hamming` maps the ADD variables to the BDD variables, pinned by `trans-v2-panic:cudd-rs/cudd/tests/panic_regress.rs::hamming_takes_add_variables`; on trans-v2 the obj method passes them on like C++.
- **Suggested fix:** take `vector<BDD>` in C++ (or convert), and document the requirement in cuddPriority.c.
- **Upstream report:** [upstream_reports/CD-115.md](upstream_reports/CD-115.md)

<a id="cd-116"></a>

### CD-116: C++ two-way decompositions report 'Unexpected error.' for a valid one-piece result

- **C location:** `src_c/cplusplus/cuddObj.cc:3909` (and :3927, :3945, :3963, :3981, :3999, :4017, :4035: checkReturnValue(result == 2)); `src_c/cudd/cuddDecomp.c:205-223` (one-piece results)
- **Category / severity:** wrong result / low
- **Status:** VERIFIED — `c_defects/repro/cd116_cxx_decomp_single_piece.cc` (cxx)
- **Found by:** X-cpp update ('Two-way decompositions: C returns a single piece ... C++ then throws "Unexpected error."')
- **Trigger:** `x0.ApproxConjDecomp(&g, &h)`.
- **Expected:** a valid pair (g = x0, h = 1), no error.
- **Actual (libcudd 3.0.0, 2026-12-14):** `C: Cudd_bddApproxConjDecomp(x0) returns 1 piece(s)`; `C++: ApproxConjDecomp threw: Unexpected error.` (the piece and the array leak).
- **Port:** fixed in the port (obj layer); fixed: `Bdd::approx_conj_decomp` etc. return the piece with one (conjunctive) or zero (disjunctive) (cudd/src/obj/bdd.rs:753-800); exercised by `cudd/tests/obj_refcount.rs`.
- **Suggested fix:** pad a one-piece result with 1 (conjunctive) or 0 (disjunctive).
- **Upstream report:** [upstream_reports/CD-116.md](upstream_reports/CD-116.md)

## nanotrav and the test suite (CD-117 to CD-121)

<a id="cd-117"></a>

### CD-117: nanotrav dereferences NULL results (e.g. -cofest -dumpfile on a constant output)

- **C location:** `src_c/nanotrav/ntrBddTest.c:1566` (errorVar = NULL) and :1610 (Cudd_Cofactor(dd, f, errorVar)), crash at :1616 (the dump: `Cudd_DumpDot` -> `ddFindSupport(dd, NULL)`, cuddUtil.c:4061; corrected 2026-12-14 from the upstream report: `Cudd_Cofactor(dd, f, NULL)` returns f for a constant f and does not crash); similar unchecked results in ntrShort.c, ntrMflow.c, a NULL output BDD and a NULL Ntr_buildTR result (main.c/ntr.c)
- **Category / severity:** crash / low
- **Status:** VERIFIED — `c_defects/repro/cd117_nanotrav_cofest_constant.c` (plain)
- **Found by:** G7/nanotrav (PROGRESS G2-reorder section, nanotrav bullet)
- **Trigger:** `nanotrav -p 2 -cofest -dumpfile dump.txt const.blif` with a constant output.
- **Expected:** the estimate report and the dump (or an error), no crash.
- **Actual (libcudd 3.0.0, 2026-12-14):** `T-c E : 0 -1` printed, then SIGSEGV (status 139).
- **Port:** fixed in the port (nanotrav fails cleanly); fixed: the Rust nanotrav returns 0 / exit status 2 on these paths (`cudd-rs/nanotrav`); golden tests in `cudd-rs/nanotrav/golden.py` do not cover the crash inputs.
- **Suggested fix:** skip the dump when `errorVar == NULL`; check every package result.
- **Upstream report:** [upstream_reports/CD-117.md](upstream_reports/CD-117.md)

<a id="cd-118"></a>

### CD-118: Ntr_maximum01Flow writes neW[MAXLAYER] out of bounds

- **C location:** `src_c/nanotrav/ntrMflow.c:197` (ALLOC(DdNode *, MAXLAYER)), loop :282, write `neW[l+1]` at :331 (l up to MAXLAYER-1; corrected 2026-12-14 from the upstream report: the write is at :331, not :282/:328)
- **Category / severity:** memory safety / low
- **Status:** VERIFIED (2026-12-14; was SOURCE-ONLY) — reproducer in [upstream_reports/CD-118.md](upstream_reports/CD-118.md) (a generated 10-bit counter BLIF with the all-ones sink, `nanotrav -p 0 -sink sink.txt counter.blif`, ASan build or valgrind; not copied to `c_defects/repro/`)
- **Found by:** G7/nanotrav (PROGRESS: 'C writes neW[MAXLAYER] out of bounds before exiting')
- **Trigger:** a flow network whose BFS needs 1000 layers (`nanotrav -maxflow`).
- **Expected:** the 'MAXLAYER exceeded' error without an out-of-bounds write.
- **Actual (libcudd 3.0.0, 2026-12-14):** not reproduced by this catalogue (needs a 1000-layer flow network). **Reproduced since (2026-12-14, upstream report):** a 10-bit counter needs 1023 layers; ASan: `heap-buffer-overflow ... WRITE of size 8 ... in Ntr_maximum01Flow nanotrav/ntrMflow.c:331` (valgrind on the plain build reports the same invalid write).
- **Port:** fixed in the port (MAXLAYER + 1 layers); fixed: the port allocates `MAXLAYER + 1` layers (cudd-rs/nanotrav ntr_mflow).
- **Suggested fix:** allocate `MAXLAYER + 1` entries or stop at `l < MAXLAYER - 1`.
- **Upstream report:** [upstream_reports/CD-118.md](upstream_reports/CD-118.md)

<a id="cd-119"></a>

### CD-119: nanotrav reads argv[argc] when an option value or the first network is missing (crash)

- **C location:** `src_c/nanotrav/main.c:629-1022` (ntrReadOptions: argv[++i] unchecked, e.g. :755-759 -clip, :996-998 -p); `src_c/nanotrav/main.c:1158` (open_file: strcmp(NULL, "-"))
- **Category / severity:** crash / low
- **Status:** VERIFIED — `c_defects/repro/cd119_nanotrav_missing_option_value.c` (plain)
- **Found by:** G7/nanotrav (PROGRESS: 'a missing option value prints option: (null) is not defined ... where C reads argv[argc]'; 'a missing second network for -clip/-dontcares')
- **Trigger:** `nanotrav c.blif -p`, `nanotrav c.blif -clip 0.5`, `nanotrav c.blif -dctest`, `nanotrav -clip 0.5 c.blif`.
- **Expected:** the usage message and `exit(-1)`, as for an unknown option (main.c:1024-1031).
- **Actual (libcudd 3.0.0, 2026-12-14):** all four: SIGSEGV.
- **Port:** fixed in the port (usage message); fixed: the Rust nanotrav prints `option: (null) is not defined` and the usage text (cudd-rs/nanotrav/src/main.rs option parser).
- **Suggested fix:** check `i + 1 < argc` before reading an option value and require `file1`.
- **Missed site (2026-12-14):** `-f` without a file name passes `argv[argc]` (NULL) to `ntrReadOptionsFile` (main.c:625-626), which calls `fopen(NULL)` and prints it with `%s` (`Error: can not find cmd file (null)` with glibc); recorded as CD-161 (DUPLICATE, reproducer `cd161_nanotrav_f_without_file.c`). The upstream report's diff already covers it.
- **Upstream report:** [upstream_reports/CD-119.md](upstream_reports/CD-119.md)

<a id="cd-120"></a>

### CD-120: nanotrav ntrPartCompare sorts parts by DdNode address (clustering order depends on the heap)

- **C location:** `src_c/nanotrav/ntr.c:2532-2535` (util_qsort(position, ..., ntrPartCompare) in `ntrUpdateQuantificationSchedule`), :2835-2843 (ntrPartCompare compares pointers)
- **Category / severity:** nondeterminism / low
- **Status:** SOURCE-ONLY — no reproducer
- **Found by:** nanotrav port (PROGRESS Design issues, 'ntrPartCompare')
- **Trigger:** `nanotrav -trav -image depend -depend` on a network with groups of identical parts.
- **Expected:** an order that does not depend on heap addresses.
- **Actual (libcudd 3.0.0, 2026-12-14):** not reproduced as a visible difference: s27c is identical to C at -p 1/-p 2; only the order in which equal groups are extracted depends on addresses (source review). Refined 2026-12-14 (upstream report, still source review): the grouping itself is deterministic; what depends on addresses is the order of the groups (heap insertion order) and, because the qsort is not stable, which part of a group is kept as its representative. Comparing pointers to different objects with `<` / `>` is also undefined in ISO C. No visible output difference found.
- **Port:** kept (handle order; deterministic); the port compares handles (allocation order): deterministic but not C's order; documented in PROGRESS Design issues.
- **Suggested fix:** sort by a stable key (e.g. node index/level and position).
- **Upstream report:** [upstream_reports/CD-120.md](upstream_reports/CD-120.md)

<a id="cd-121"></a>

### CD-121: test_obj.test.in: invalid sed filter makes the C++ test comparison pass vacuously

- **C location:** `src_c/cplusplus/test_obj.test.in:11` (sed_command with `-e:/[0-9][0-9]* ms//`), :26-28 and :48-50 (the testobj and testmulti comparisons; the second one was missed before, upstream report 2026-12-14); `src_c/cplusplus/test.out:82-83` (stale)
- **Category / severity:** other / low
- **Status:** VERIFIED — `c_defects/repro/cd121_testobj_sed_filter.c` (plain)
- **Found by:** X-cpp ('test_obj.test.in sed filter is invalid ... so the C harness always passes'); X-cpp found test.out stale at line 82 (EpdPrintMinterm prints no newline)
- **Trigger:** the script's own comparison (same `sed_command`, `IFS=:`) on two different files.
- **Expected:** the comparison fails for different files.
- **Actual (libcudd 3.0.0, 2026-12-14):** `sed: -e expression #5, char 17: unknown command: `/'`, `filtered sizes 0 0, diff status 0`.
- **Port:** fixed in the port's test (intended filter applied); the Rust test applies the intended filter against the C binary's output: `cudd/tests/obj_testobj.rs::testobj_reproduces_cpp_output`.
- **Suggested fix:** use `-e:s/[0-9][0-9]* ms//` and refresh test.out. With the fixed filter (upstream report): `multi.out` matches, `test.out` differs at line 82 because `ABDD::EpdPrintMinterm` (cuddObj.cc:3228-3241) prints no newline (refresh test.out, or add the newline: a decision for the maintainers); the reference build's test_obj.log has 4 sed errors.
- **Upstream report:** [upstream_reports/archive/CD-121.md](upstream_reports/archive/CD-121.md)


<a id="addendum"></a>

## Addendum: late-audit defects (CD-122 to CD-151), re-verified in round 2

These entries come from the audits of 2026-12-14, 02:20-05:00 UTC. SYNTH first listed them here as provisional
candidates CD-122 to CD-147. The defect agent then re-verified each one against the C source and the reference
libcudd, with a standalone reproducer, to the same standard as CD-001 to CD-121. It also checked STRESS's 14 C-side
items one by one, which added CD-148 to CD-151.

The full entries, reproducers and pinning tests are in **`C_DEFECTS_R2.md`**. That file is on the branch
`trans-v2-defects2` (380503c), which is merged separately, so until then neither the file nor the reproducers it
names are on this branch. The table below copies its verdicts.

Round-2 verdicts:
- of SYNTH's 26 candidates, 24 are VERIFIED;
- CD-131 is a DUPLICATE of CD-130;
- CD-140 is REFUTED as a use after free (`FREE` sets the pointer to NULL); only its memset-before-NULL-check part
  remains, as SOURCE-ONLY;
- CD-124 (c) was refuted as port-only in round 2; **corrected on 2026-12-23: it is a C defect** (C_DEFECTS_R2.md);
- of STRESS's items, 2 are new and verified (CD-149, CD-151), 2 were not reproduced (CD-148, and CD-150 until 2026-12-24), and the other
  10 are duplicates (C_DEFECTS_R2.md "STRESS's C-side items"). SYNTH's reading of STRESS had one wrong row: the
  NonSimCompose reordering item is CD-148 (and the STRESS crash there is CD-046), not CD-145.

| ID | Title | C location | Category / severity | Verdict (round 2) | Port |
|---|---|---|---|---|---|
| CD-122 | Dddmp load with DDDMP_VAR_MATCHPERMIDS into a manager with fewer levels writes invconvertids[-1] | `src_c/dddmp/dddmpLoad.c:733-736` | memory safety / medium | VERIFIED | defined behaviour for UB |
| CD-123 | SubsetShortPaths / SupersetShortPaths write past pathLengthArray when numVars is below a path length | `src_c/cudd/cuddSubsetSP.c:315` | memory safety / low | VERIFIED | defined behaviour for UB |
| CD-124 | dddmp loaders: unknown `.mode` byte dereferences a NULL root; CNF clause buffer overflow; CNF ids of 2^30 and more are written negative | (a) `src_c/dddmp/dddmpLoad.c:1316` | memory safety / low | VERIFIED (a, b); REFUTED (c, port-only) | fixed in the port |
| CD-125 | Cudd_Init never initialises dd->hooks: Cudd_ReadApplicationHook on a fresh manager returns heap garbage | `src_c/cudd/cuddTable.c:348` | memory safety / low | VERIFIED | fixed in the port |
| CD-126 | Cudd_SolveEqn leaks the partial solutions G[j] when the recursion fails (retried after a reordering) | `src_c/cudd/cuddSolve.c:222-289` | ref leak / medium | VERIFIED | kept faithful |
| CD-127 | Cudd_SubsetWithMaskVars: unchecked NULL from Cudd_Cofactor/Cudd_Support (SIGSEGV); weight[] overflow with more mask variables than manager variables | `src_c/cudd/cuddUtil.c:1701-1702` | crash / low | VERIFIED | fixed in the port |
| CD-128 | Cudd_ApaPrintExponential drops the leading digit when rounding carries past it (9999999 prints "e+06") | `src_c/cudd/cuddApa.c:713-722` | wrong result / low | VERIFIED | kept faithful |
| CD-129 | Mtr_MakeGroup for an existing group nests a duplicate group instead of returning it | `src_c/mtr/mtrGroup.c:203-207` | doc mismatch / low | VERIFIED | kept faithful |
| CD-130 | bddFixTree (after ZDD reordering with BDD realignment) sets group lows from the creation index: stale tree, root past the last level, next BDD sifting splits groups | `src_c/cudd/cuddReorder.c:1946-1964` | wrong result / medium | VERIFIED | kept faithful |
| CD-131 | (duplicate of CD-130) bddFixTree/zddFixTree recompute the root's low: root above level 0 and past size, Cudd_PrintGroupedOrder reads invperm out of range | `src_c/cudd/cuddReorder.c:1946-1964` | memory safety / low | DUPLICATE of CD-130 | trans-v2: the port panics on the index in `Cudd_PrintGroupedOrder` |
| CD-132 | RANDOM, ANNEALING and GENETIC reordering loop forever on a one-level range; RANDOM_PIVOT swaps a non-existent level | `src_c/cudd/cuddReorder.c:609-612` | crash / medium | VERIFIED | kept faithful |
| CD-133 | cuddExact getMatrix: cols * rows overflows int for 29 or more variables | `src_c/cudd/cuddExact.c:411` | UB / low | VERIFIED | trans-v2: panics on the overflow in debug builds, tries a ~10 GB allocation in release |
| CD-134 | Cudd_SetTree(dd, Cudd_ReadTree(dd)) frees the tree it then keeps (use after free); same in Cudd_SetZddTree | `src_c/cudd/cuddAPI.c:2399-2405` | memory safety / low | VERIFIED | defined behaviour for UB |
| CD-135 | Cudd_EpdCountMinterm / Cudd_EpdPrintMinterm of an ADD with a background (zero) leaf abort in EpdMultiply | `src_c/cudd/cuddUtil.c:3637-3653` | crash / medium | VERIFIED | fixed in the port on trans-v2-cov |
| CD-136 | DD_DEBUG assertion keys - isolated == size of ddPermuteWindow3/4 fails after linear sifting | `src_c/cudd/cuddWindow.c:396-398` | accounting / low | VERIFIED (-DDD_DEBUG build) | trans-v2: kept as `debug_assert!` |
| CD-137 | nanotrav Ntr_getStateCube uses uninitialised sink-state characters for an empty or short sink file | `src_c/nanotrav/ntr.c:1469-1474` | memory safety / low | VERIFIED | defined behaviour for UB |
| CD-138 | nanotrav Bellman-Ford shortest paths stop one round early and report a spurious "Negative cycle" | `src_c/nanotrav/ntrShort.c:303-305` | wrong result / low | VERIFIED | kept faithful |
| CD-139 | nanotrav Bnet_bddDump writes past its outputs array when a latch input is also a primary output | `src_c/nanotrav/bnet.c:856-860` | memory safety / low | VERIFIED | defined behaviour for UB |
| CD-140 | nanotrav Bnet_ReadNetwork: read of the freed savestring (refuted); memset before the NULL check (verified by malloc injection) | `src_c/nanotrav/bnet.c:405` | memory safety / low | REFUTED (use after free); VERIFIED (memset of a NULL ALLOC, 2026-12-14 upstream report) | n/a for the refuted part |
| CD-141 | nanotrav -f <options file> leaves argv[0] of the new argument vector uninitialised and prints it | `src_c/nanotrav/main.c:1066-1067` | UB / low | VERIFIED | defined behaviour for UB |
| CD-142 | testcudd: -d - closes stdout; uninitialised m/n after a failed read; Cudd_Ref(NULL) in testHamming (testXor item not reproduced) | `src_c/cudd/testcudd.c:609-611` | crash / low | VERIFIED (a, b, c); NOT REPRODUCED (d) | Rust testcudd: |
| CD-143 | testdddmp "bc": unchecked sscanf("%d-%d") leaves vi0/vi1 uninitialised and sizes an allocation with them | `src_c/dddmp/testdddmp.c:571-572` | UB / low | VERIFIED | the testdddmp port |
| CD-144 | Cudd_bddConstrainDecomp leaks the components already computed when the decomposition fails | `src_c/cudd/cuddGenCof.c:362-368` | ref leak / low | VERIFIED | kept faithful |
| CD-145 | Cudd_addNonSimCompose leaks the cube when building the replacement relation fails | `src_c/cudd/cuddCompose.c:698-711` | ref leak / low | VERIFIED | kept faithful |
| CD-146 | cuddAddIteRecur takes cuddT/cuddE of a constant condition that is not 0 or 1 | `src_c/cudd/cuddAddIte.c:484-486` | memory safety / low | VERIFIED | defined behaviour for UB |
| CD-147 | Cudd_bddSetPairIndex does not check pairIndex; lazy sifting then reads perm[pairIndex] out of bounds | `src_c/cudd/cuddAPI.c:4462-4471` | memory safety / low | VERIFIED | defined behaviour for UB |
| CD-148 | cuddAddNonSimComposeRecur calls Cudd_addIthVar, whose retry loop absorbs a reordering (suspected) | `src_c/cudd/cuddCompose.c:1494` | wrong result / low | NOT REPRODUCED | see entry |
| CD-149 | Cudd_addResidue does not release its projection function when Cudd_addIte fails | `src_c/cudd/cuddAddWalsh.c:213-224` | ref leak / low | VERIFIED | kept faithful |
| CD-150 | Cudd_DumpDDcal gives two nodes the same name when a reordering starts inside it | `src_c/cudd/cuddExport.c:745-771` | wrong result / medium | VERIFIED | C-style layer: kept faithful; object layer: fixed (no automatic reordering during the call) |
| CD-151 | One-key local hash tables lose entries on resize (rehash uses ddLCHash2(k,k), lookups use ddLCHash1(k)) | `src_c/cudd/cuddLCache.c:1346` | accounting / low | VERIFIED | kept faithful |
| CD-152 | EpdNormalize treats subnormal doubles as normal: EpdPow2(n < -1022) and EpdConvert(subnormal) are wrong by orders of magnitude | `src_c/epd/epd.c:802-816` | wrong result / low | VERIFIED | kept faithful |
| CD-153 | The epd NaN tests recognise only the negative default NaN: EpdConvert(+NaN) gives 2.696540e+308, EpdGetString of a raw +NaN fails an assertion | `src_c/epd/epd.c:1021-1034` | wrong result / low | VERIFIED | kept faithful |
| CD-154 | Cudd_addResidue's sanity check uses `&&` (n < 1 && m < 2): m = 0 divides by zero, odd negative n dereferences NULL, n = 0 returns a constant | `src_c/cudd/cuddAddWalsh.c:154` | crash / low | VERIFIED | kept faithful (check); panics instead of SIGFPE |
| CD-155 | Cudd_DebugCheck crashes in debugFindParent when the node with a reference-count error is a constant | `src_c/cudd/cuddCheck.c:767` | crash / low | VERIFIED | fixed in the port |
| CD-156 | A failed CNF load frees the caller's root-array variable (DDDMP_FREE(rootsPtrPtr) instead of rootsPtr) | `src_c/dddmp/dddmpLoadCnf.c:1070` | memory safety / medium | VERIFIED | fixed in the port |
| CD-157 | Dddmp_cuddBddDisplayBinary leaks its input and output FILEs on every error | `src_c/dddmp/dddmpDbg.c:93-148` | ref leak / low | VERIFIED | fixed in the port |
| CD-158 | `make install` installs neither mtr.h nor the util.h / config.h that the installed dddmp.h includes; cudd.h hides the group-tree API behind `#ifdef MTR_H_` | `src_c/Makefile.am:3-8` | other / low | VERIFIED | not applicable (no install step) |
| CD-159 | DD_NON_CONSTANT, a documented return value of four public functions, is not in cudd.h; Cudd_IsConstant on it dereferences NULL | `src_c/cudd/cuddInt.h:90` | doc mismatch / low | VERIFIED | fixed in the port (public `DD_NON_CONSTANT`) |
| CD-160 | testdddmp reads file names with fgets(..., 80): `make check` dddmp tests 2 and 4 fail when the source tree is at a long path | `src_c/dddmp/testdddmp.c:2281` | other / low | VERIFIED | kept faithful (test port) |
| CD-161 | (duplicate of CD-119) `nanotrav -f` without a file name passes argv[argc] (NULL) to fopen and to printf %s | `src_c/nanotrav/main.c:625-626` | UB / low | DUPLICATE of CD-119 (missed site; reproduced) | defined behaviour (same message) |
| CD-162 | cuddExact's checkSymmInfo compares an absolute level with a relative one: symmetry pruning is lost when the range does not start at level 0 | `src_c/cudd/cuddExact.c:934` | other / low | VERIFIED (performance only) | kept faithful |
| CD-163 | (duplicate of CD-132) ANNEALING never returns on one variable with a group of size 2 | `src_c/cudd/cuddAnneal.c:172-175` | crash / medium | DUPLICATE of CD-132 (reproduced) | kept faithful |
| CD-164 | The subset, superset and gen-decomposition functions return wrong results after linear sifting; Cudd_SubsetCompress crashes | `src_c/cudd/cuddSubsetSP.c:1500-1505` | wrong result / medium | VERIFIED | C-style layer: kept faithful (panics instead of the crash); object layer: `Err(InvalidArg)` |
| CD-165 | Cudd_addOuterSum returns a wrong ADD, or crashes, when a reordering starts in its inner Cudd_addApply | `src_c/cudd/cuddMatMult.c:646` | wrong result / medium | VERIFIED | C-style layer: kept faithful (never crashes); the object layer does not offer the operation |
| CD-166 | Cudd_bddMakePrime fails, returns a cube that is not prime, or crashes when a reordering starts inside it | `src_c/cudd/cuddSat.c:976-1000` | wrong result / medium | VERIFIED | C-style layer: kept faithful; object layer: fixed (no automatic reordering during the call) |
| CD-167 | The BDD and ADD stores generate variable names that overflow a 10-byte buffer or are given to two variables | `src_c/dddmp/dddmpStoreBdd.c:437-468` | memory safety / medium | VERIFIED | no overflow; duplicate names kept faithful |
| CD-168 | The dddmp header readers read past a list when its count comes later or changes, and use a NULL header after an error | `src_c/dddmp/dddmpLoad.c:1334-1425` | memory safety / medium | VERIFIED | defined behaviour |
| CD-169 | The dddmp loaders use the id lists of the header without checking that they exist and are in range | `src_c/dddmp/dddmpLoad.c:690-1160` | memory safety / medium | VERIFIED | no memory error possible |
| CD-170 | The dddmp loaders read words of any length into a stack buffer of 500 characters | `src_c/dddmp/dddmpUtil.c:237` | memory safety / medium | VERIFIED | can't happen |
| CD-171 | After a failed Cudd_bddIthVar the node counters are too high, and the next garbage collection aborts | `src_c/cudd/cuddTable.c:2793-2810` | accounting / medium | VERIFIED | fixed in the port |

CD-152 to CD-163 (round 3, 2026-12-14, CATFIX) come from the upstream reports' "Seen while writing, not reported"
list; CD-164 (2026-12-23) was found by the object-layer fuzz test, CD-165 and
CD-166 (2026-12-23) by the retry sweep; CD-167 to CD-170 (2026-12-24) while the dddmp reports were written; CD-171 (2026-12-24) when the core specification was checked in all tests. Their full entries are in C_DEFECTS_R2.md ("Round 3").

The round-2 additions to earlier entries are also in C_DEFECTS_R2.md ("Additions to round-1 entries"):
- CD-044: two sites now have a fault-injection reproducer (`cd044b`), and its double-deref site is `BuildConjuncts`;
- CD-086: a second consequence, linear sifting breaks the "variable" preconditions of other functions (`cd086b`);
- CD-087: a second trigger, a vetoing pre-GC hook (`cd087b`, SIGSEGV), also found by AUDITC2.
