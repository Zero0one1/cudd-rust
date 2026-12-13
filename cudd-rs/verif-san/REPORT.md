# ASan + UBSan on the C side of the harnesses

Date: 2026-12-13. Branch `trans-v2-san` (from trans-v2 4d16555). The SAN agent did this work; the manager saved its report here, because subagents can't write report files.

We built C CUDD with `-fsanitize=address,undefined` into `.temp/cinstall-san`. Then we linked every C-side harness against that build: difftest, spec-vs-c conformance, support-difftest, and the upstream C tests. Every report was classified against the project's list of C defects in PROGRESS.md and spec/REPORT.md. Full dedup: `.temp/scratch-san/dedup-final.txt` (50 distinct signatures).

**The upstream C test suite is clean under the sanitizers:**
- `make check`: 30/30 PASS, with no memory errors in testcudd, testextra, testdddmp, testmtr, testst, testobj or testmulti.
- The only reports are signed overflow in hashing. These are benign: the values are masked to a modulus.

## Deduplicated findings

| # | Site | Kind | Trigger | Class |
|---|------|------|---------|-------|
| CofMinterm | cuddSign.c:137/140 | heap OOB read | constant arg | (a) known; conformance+bdd_util. Port fills constant value |
| cuddExact | cuddExact.c:241 | heap OOB read | any EXACT reorder | (a) known; reorder_g2. Port treats level as used |
| Harwell shift | cuddHarwell.c:359/496 | UB shift-by-(-1) | 1 col + rhs (lny=0) | (a) known; readers_g3. Port `wrapping_shl` |
| addDoIthBit / addBddDoIthBit | cuddAddFind.c:258 / cuddBridge.c:771 | float-cast overflow | ±inf/huge leaf | (a) known; difftest_g3. Port x86 `c_double_to_int` |
| zddDiffConst | cuddCache.c:558 | NULL deref/SEGV | repeat DiffConst | (a) known; spec-vs-c zdd. Core-fix skips reclaim |
| zddVarsFromBddVars | addMultiplicityGroups cuddAPI.c | SEGV | m>1, 0 BDD vars | (a) known; spec-vs-c zdd. Port returns INVALID_ARG |
| AndAbstract neg cube | cuddBddAbs.c:390 | misaligned/SEGV | complemented cube | (a) known B-1; spec-vs-c bdd. Port `Cudd_Regular` |
| bddIsVar(!x) | cuddAPI.c:241 | misaligned read | complemented handle | (a) known B-21; conformance. Port explicit 0 |
| ApaIntDivision | cuddApa.c:327 | float-cast overflow | large APA divide | (a) known-ish; diff_apa. Port `c_double_to_uint`, values match C |
| **Inequality/Disequality** | cuddPriority.c:724/764/779/794/912/951/966/981 | UB shift-by-(-1), left-shift of negative | N=0 / small N | **(b) NEW**, behind spec D-B1; conformance. Port `wrapping_shl` is defined and reproduces C's values |
| **st_strhash** | st.c:923/926 → st.c:536 | signed overflow (benign) **plus a negative bin index from INT_MIN, causing a heap overflow** | routine (benign); a crafted 6-char string crashes nanotrav | **(b/c) NEW**, latent. The port uses wrapping arithmetic; it would panic on the bin index and never corrupt memory |
| MarkCacheHash / array_hash | cuddGenCof.c:1885, cuddGenetic.c:647, testst.c:372 | signed overflow | hashing | (c) benign; conformance/nanotrav/testst. Port wrapping/HashMap |
| addNonSimCompose | cuddCompose.c:1547/1559 | heap OOB write + bad free | unsubst. var above subst. | (a) known; **probe only** (non_sim_filter drops it). Port sizes arrays |
| cuddEssent | cuddEssent.c:793-825/1368 | heap OOB read/SEGV | var0 not top | (a) known; **probe only** (difftest skips). Port never reads exhausted list |
| Mtr_ReadGroups | mtrGroup.c:742/762/763 | stack OOB | >32-char flag token | (a) known; **probe only** (diff_mtr skips). Port rejects |
| ddWindowConv2 | cuddWindow.c:237 | stack overflow (∞ recursion) | 1-level window | (a) known; **probe only**. Port returns 0 |
| genetic roulette | cuddGenetic.c:882 | heap OOB read | population < nvars | (a) known; **probe only** (harness keeps pop≥nvars). Port wheel[popsize-1] |
| ApaPrintExponential | cuddApa.c:691 | heap OOB read | negative precision | (a) known; **probe only**. Port reads 0 outside array |
| dddmp LoadCnf | dddmpLoadCnf.c:123 | stack OOB + SEGV | >1 root, `*rootsPtrPtr[i]` | (a) known; **probe only** (harness uses ArrayLoad). Port `(*rootsPtrPtr)[i]` |
| zddIthVar | cuddAPI.c:356 / cuddTable.c:1488 | heap OOB + NULL deref | out-of-order ZDD universe | (a) known; **probe only** (difftest skips). Port DD_ONE |
| SplitSet infeasible m | cuddSplit.c | stack overflow | m>\|S\| | (a) known U-15; spec-vs-c bdd_util child-process test |
| group past size | cuddReorder.c:2047 | SEGV | group beyond vars + Shuffle | (a) known; **probe only** (difftest defines groups within size). Port own convention |

Classes:
- (a): already in the project's defect list;
- (b): new;
- (c): benign.

## Coverage of the known defects

Every defect that ASan/UBSan flags *under the harnesses* is one the port already documents and does not reproduce. The `cudd` crate has no `unsafe`.

Under the harnesses, the sanitizers do **not** flag these known defects:
- Mtr_ReadGroups
- the addNonSimCompose heap overflow
- the cuddEssent overrun
- ddWindowConv2 recursion
- genetic roulette
- ApaPrintExponential
- dddmp LoadCnf
- zddIthVar
- group-past-size

They are missed because the harnesses skip the exact inputs that trigger the UB, on purpose: they compare C against the port, and on those inputs C would crash or diverge. `known-defects.c` removes those guards and reproduces every one of them, which confirms they are real.

These all run green under ASan:
- difftest seeds 1-100 and 5001-5100 ×3000;
- difftest_g3 1-200;
- difftest_g4a 50×100000 plus 197 one-shot runs;
- reorder_g2/g1a/g1b/g5/g4a;
- conformance s1 and s2;
- support-difftest.

## Reproduce

```
cd cudd-rs
verif-san/build-c-san.sh            # -> .temp/cinstall-san
verif-san/run-san.sh build          # link harnesses against it
verif-san/run-all.sh                # or: run-san.sh {ctests|known|conformance N|difftest BIN ...|test PKG T SALT SCALE}
python3 -I verif-san/dedup-san.py /utils/trans_proj/.temp/scratch-san/logs2
```

## Differential testing vs sanitizers

The two methods complement each other and their findings barely overlap.

**What C-vs-port differential testing finds, and what it misses:**
- It finds *wrong answers and port bugs*.
- It is blind, on purpose, to C defects that the port reproduces faithfully.
- Its guards against C UB remove exactly the inputs that would expose the C memory bugs: it skips over-long tokens, keeps the population at least as large as the number of variables, and avoids degenerate windows. So the differential harness runs clean over precisely the code paths that ASan would flag.

**What sanitizers find, and what they miss:**
- They find *latent memory corruption with no visible effect at these sizes*. Examples are the addNonSimCompose and cuddEssent overruns, which both the port's node-count checks and the spec oracle report as passing.
- They also found one new latent bug that the port's wrapping arithmetic quietly neutralises: st_strhash producing INT_MIN and then a negative bin index.
- But a sanitizer on the unguarded binary only says that an input causes UB. It cannot say that the *answer* is wrong.
- It reports nothing for bugs that never touch out-of-bounds memory, such as RESIDUE_TC, cache keys missing arguments, or zddDagSize. Those need the doc-based spec.

The clean `make check` makes the same point: upstream's own tests reach none of these paths. Neither differential testing nor sanitizers is enough alone:
- the randomised differential harness is needed to generate adversarial inputs;
- running it, or a targeted probe, on an *unguarded* sanitized build is needed to turn "the port diverges here" into "here is the C memory bug".
