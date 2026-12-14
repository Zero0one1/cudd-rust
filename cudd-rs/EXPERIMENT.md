# The agentic process behind cudd-rs (trans-v2)

This is a short account of *how* cudd-rs was built: one orchestrating Claude session (the
"manager") delegated work to about 40 subagents over one night. What was built and how it was
verified are covered elsewhere: `VERIFICATION.md`, `PROGRESS.md` and `review.md` (the 2025
attempt, whose files are on branch `attempt-2025`). Sources for this file:
- `MANAGER.md`: roster, events, usage samples and lessons;
- the per-agent journals in `journal/` (most were back-filled by the synthesis agent);
- the git history of `trans-v2`, the branch now called `main` (renamed on 2026-12-14; below it keeps its
  name at the time).

All times are UTC, 2026-12-13/14. Where a MANAGER event label and a git commit time disagree, the
git time is used (see "timestamp drift" below).

## Setup

- **Goal** (user decisions, MANAGER 16:41): translate the core first so that "the core is done and
  usable", with strong empirical correctness; then the rest of CUDD, a RAII layer, and verification
  research. "Safe" means no `unsafe` in the library crate.
- **Budget:** the weekly token budget expired at about 06:05. The target was to use 85-95% of it,
  measured by sampling `/usage` through a helper session (`.temp/scripts/usage.sh`).
- **Contract:** `DESIGN.md` (a faithful port: same algorithm, same numbers) and `.temp/briefs/COMMON.md`
  (the shared rules for every agent: gates, hazards, conflict avoidance). Hard rules:
  - never delete files or stop processes (queue a script in `.temp/review_queue/` for the manager
    to review and run);
  - never push;
  - scratch only under `.temp/`;
  - from 01:50, an append-only journal per agent.

## Structure

- **Manager.** Plans, launches, reads reports, keeps MANAGER.md, samples usage, and is woken by a
  cron tick at :07/:27/:47 (re-created at 01:50 with a hang check). The rule was that it does no
  hands-on work. It broke that rule once early on, and the result was a wrong diagnosis about the
  2025 attempt (see below).
- **Porters.** One agent per work package, each in its own git worktree and branch
  (`trans-v2-<wp>`):
  - phase A: core, support, apimap, spec;
  - phase B, branched from the core skeleton at about 16:58: g1a, g1b, g2, g3, g4a, g6, then g5
    and g4b;
  - phase C: nanotrav, g7tests, xcpp, capi, docs, ergo, perf, perf2.
- **Integrator.** A single long-lived agent that re-ran every package's gates with fresh salts,
  probed C, merged into `trans-v2` and wrote the Integration log. It did 37 merges up to 01:42 and
  held 6 submissions from 5 branches. VERIFIER-2 was added at 18:46 to pre-verify in parallel when the integrator
  became a bottleneck.
- **Verification agents.** Each investigated one method:
  - spec2 and spec3 (executable spec), verif (Kani) and deduct (Verus);
  - mut (mutation study), gaps (fault injection), san (sanitizers), stress;
  - appdiff (application-level differential), panic (robustness);
  - cov (coverage), defects (C-defect catalogue);
  - five auditors (audit, audit2, auditz, auditr, audit5);
  - review (the 2025 attempt) and synth (this documentation).
- **Review queue.** Agents could not delete or stop anything themselves. They wrote Python
  scripts to `.temp/review_queue/`; the manager reviewed and ran them. This covered disk cleanups, a
  runaway 4.5 GB difftest, and the leftover SAN campaign.
- **Fix-up rounds** reused the original agent on a new worktree:
  - core-fixes: corefix1, corefix2;
  - flake fixes: g1a-flake, g1b-flake, flakefix (the g5 agent);
  - follow-ups: g3fix, g1a-r, xcpp2, capi2.

## Timeline

| Time | Event (source: MANAGER.md events; git for merges) |
|---|---|
| 16:20 | `trans-v2` branch, DESIGN.md, PROGRESS.md, C reference built with `make check` passing; core and support launched |
| 16:30 | apimap and spec launched |
| 16:51-16:58 | compilable core skeleton + CORE_API.md; **phase B launched** (6 porters) |
| 16:55-17:04 | apimap and support merged (support after a hold: C `Mtr_ReadGroups` UB found by a fresh salt) |
| 17:35-18:19 | core, g1a, g3, g1b, g1a-ADD, g2 merged |
| 18:12 | xcpp, g7tests, verif launched |
| 18:33 | spec found stalled since 16:58; stopped; spec2 launched to salvage |
| 18:35-19:13 | corefix1, g5, corefix2, g6 (after a hold), spec, xcpp, spec2 merged |
| 18:50 | mutation study (mut) launched |
| 19:38 | g4a merged after a hold |
| 19:52 | capi and docs launched |
| 20:03-20:41 | perf, g1a-r + spec2, g7tests, xcpp2, docs, capi merged |
| 20:32 | san, ergo launched |
| 20:56-20:57 | review and stress launched |
| 21:18 | **g4b merged: every CUDD package is on trans-v2**; review.md saved |
| 21:25-21:42 | ergo, san, capi2, nanotrav (13/13 golden), mut, g1a-flake merged |
| 21:30 | perf2 and gaps launched; manager notes its event labels ran up to 35 min ahead |
| 22:12-22:50 | panic, spec3, appdiff, audit launched |
| 22:15-23:01 | flakefix, verif, g1b-flake, g3fix, perf2 merged |
| 23:00-01:25 | **no manager ticks** (context compaction); usage rate fell to about 1.2%/h |
| 01:30 | user back; cov, deduct, defects launched; spec3 resumed |
| 01:42 | gaps merged (37th merge) |
| 01:50 | per-agent journal rule, timeout rule, hang check added to COMMON.md / cron |
| 01:58-02:10 | stress, audit, defects done; audit2 and auditz launched |
| 02:20 | PENDING_FIXES.md written after duplicated fixes; auditr, audit5, synth launched |
| 02:25-02:50 | auditz done (hook walk found a 3rd time); synth pass 1 done; panic held at fresh salts; disk cleanup 98G → 129G free |
| 02:50 | audit2 done; the same agent reused as audit7; audit6 and sweep launched |
| 03:00 | cov round 1 done (lines 85.96% → 90.38%); deduct round 1 done (183 Verus VCs) |
| 03:05 | spec3 and defects merged (trans-v2 ef721fd) |
| 03:10 | auditr done (3 port bugs; hook walk 4th find); stress held for an oracle bug at salt 84001 |
| 03:17 | auditn and mut2 launched |
| 03:25-03:35 | g1b-assert and auditz round 2 done; audit7 done (4 port bugs); stress resubmitted (874aba1); **audit6 finds the capi heap overflow with valgrind** |
| 03:37 | auditc2, meta and usable launched |
| 03:43-03:48 | audit5 (CD-044/CD-089 corrections), auditn (8 app/test I/O divergences), deduct round 2 (261 VCs) done; auditr triages the 85002 C assert |
| 03:56 | review2 (adversarial claim check) and perf3 launched; trans-v2 at 5ca2355 |
| 04:10 | review2 and auditc2 done (auditc2: 0 port bugs; missed the hook walk); synth update round |
| ~04:20 | panic done after its hold (74c0ec6: 2 more port fixes, all fuzzers clean at fresh salts) |
| 04:42-04:55 | usable round 2 (obj API fixes), perf3 (Rust/C 0.92 over 52, no regression) and meta (about 450k law checks, no port bug) done; mut2, sweep and appdiff still running |
| ~04:40-05:10 | defects round 2 re-verifies the 26 late candidates (24 verified, 1 duplicate, 1 refuted) plus STRESS's items; deduct round 3 (287 VCs) |
| ~04:50 onwards | the integrator merges the late stack: audit, audit2, auditr and the first synth and deduct rounds were in trans-v2 at 05:12 (4cec0b9); the rest was still queued |
| ~05:30 | stack 2 pushed (trans-v2 3f614f3): stress, auditz, audit5/6/7, auditn, auditc2, cov, deduct rounds 2-3, spec4, g1b-assert. Panic was dropped from it (its obj `Err` contract conflicted with earlier tests) and returns with usable as obj-contract. Stack 3 (analysis, perf3, meta, defects2, sweep, synth) queued next |
| 05:43 | stack 3 pushed (trans-v2 ca8bc69): analysis, perf3, meta, defects2, sweep, synth |
| 05:57-06:02 | stack 4 pushed (5cf873d): appdiff (13,753 cases, 0 open mismatches, port fix P-31) and stress2 (two salt-specific gate failures diagnosed: a C cache collision and a dump-filter harness bug) |
| 06:12-06:22 | stack 5 pushed (a346164): meta2, defects3, docs2, auditb2 (0 port bugs). obj-contract (panic + usable) held once more for a fuzzer panic at salt 89002, a C-UB input the fuzzer did not tag; fixed as objfix |
| 06:19 | mut2 done: original mutant set saturated at 93%; new set 66/78 killed, 71/78 with new tests |
| 06:22-06:33 | stack 6 pushed (1f637f2): objfix (obj-contract with panic's port fixes P-15/16/17/30) and mut2. Every agent branch is merged; nothing is held (MANAGER 06:33) |

## Agents and tokens

- About 40 distinct agents were launched by 02:20, plus about 10 fix-up rounds that resumed an
  existing agent (MANAGER roster). About 15 more ran after 02:20: audit2/audit7 (one agent, reused),
  auditz, auditr, audit5, audit6, auditn, auditc2, synth, sweep, mut2, meta, usable, review2, perf3,
  and the g1b-assert fix-up.
- Concurrency peaked at 10 (16:59, 17:10). Most of the night it held at 5-9.
- Recorded per-agent costs:
  - typical: about 100-400k tokens each, e.g. apimap 225k, core 380k, g4b 330k, mut 361k, perf2 367k;
  - spec plus spec2: about 1M, including the stall;
  - integrator: about 110-135k per merge;
  - VERIFIER-2: 62k for one verdict;
  - late audits (MANAGER 03:10-03:47): auditr 308k, audit7 313k, audit6 294k, audit5 108k,
    auditn 56k; deduct 305k plus 147k for round 2.

### Usage curve

Weekly budget used, as sampled by the manager (MANAGER "Usage samples", sorted by time):

| Time | 16:48 | 17:10 | 17:30 | 18:10 | 18:50 | 19:30 | 20:10 | 20:50 | 21:30 | 22:10 | 22:50 | 01:30 | 01:57 | 02:17 | 02:50 | 03:17 | 03:37 | 03:56 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| % used | 5 | 9 | 12 | 14 | 18 | 20 | 23 | 25 | 28 | 32 | 34 | 37 | 41 | 43 | 47 | 51 | 53 | 55 |
| agents | 4 | 10 | 9 | 5→8 | 8 | – | – | – | – | – | – | – | – | – | – | – | – | – |

("–": the sample records no agent count; at 19:10 it was 7 and at 21:50 6.)

How the rate moved:
- **17:10-17:30**, the burst of phase B: about 9-11%/h. The manager held new launches, because the
  projection was 124-150%.
- **18:00-22:50**: it settled at 3-6%/h. Projections stayed between 60% and 85%, under the 85-95%
  target, and the manager added verification agents in pairs whenever the rate dipped.
- **22:50-01:30**: only 1.2%/h, because the manager stopped ticking.
- **After 01:30**: back to 6-9%/h.

The 02:17 projection was about 65%. Later projections ranged from 67% to 75%: 75% at 03:17, 67% at
03:56. So the budget stayed under the 85-95% target, mostly because of the lost ticks. The later
samples (MANAGER "Usage samples") were 57% at 04:16, 59% at 04:36, 61% at 04:56, 62% at 05:16, 63%
at 05:37 and **64% at 05:56**, the final figure before the 06:00 reset (MANAGER 05:56, 06:35). The
late rate stayed near 6%/h with 10-12 agents, and late agents added merge load that the single
integrator could not absorb (MANAGER 04:56).

## What went wrong

- **Stalls.**
  - The spec agent stopped writing at 16:58. No one noticed until 18:33 (7.3k lines uncommitted);
    spec2 salvaged the work.
  - mut went 87 min without a commit.
  - verif was quiet for 64 min inside CBMC. That was legitimate, but it looks the same from outside.
  - Lesson: watch for agents with no commits or file writes for 30+ minutes, and require
    checkpoint commits.
- **The manager itself stalled.** Context compaction at about 23:00 lost the cron loop: 2.5 hours
  with no ticks, no launches and no usage samples. The tick was re-created at 01:50 with a hang check.
- **Lost merge content.** g7tests' own merge of trans-v2 (959e818) dropped 18 G4a design-issue lines
  from PROGRESS.md. The integrator merged that without noticing, and nanotrav restored the lines
  later. The integrator then audited all 64 merges; this was the only loss.
- **Flaky harnesses.** C's computed table hashes heap addresses, so C's counters, and sometimes its
  results, vary between runs under ASLR. Lockstep harnesses that compared these strictly failed
  intermittently:
  - the g4a GC count;
  - the g1b and g5 small tables;
  - NonSimCompose at salt 1;
  - MinHammingDist at salt 271828;
  - the g3fix test at salt 79003.

  It took four rounds and two integrator holds to arrive at the shared soft rule (VERIFICATION.md
  §b.1). Environment-dependent tests failed too: testdddmp's 80-char line limit with long worktree
  paths, and the g4b shrink test's seeds.
- **Duplicated work.** Agents on unmerged branches could not see each other's fixes:
  - the hook-list walk was fixed 4 times (stress, audit, auditz, auditr). A fifth, unanchored
    audit (auditc2) read the same code and missed it;
  - the `Mtr_ReadGroups` separators twice (auditr, audit7);
  - `SwapVariables` with n<0 twice (panic, audit2);
  - WINDOW_CONV twice (perf2, appdiff).

  A leftover duplicate SAN campaign kept running after its report. `.temp/briefs/PENDING_FIXES.md`
  (02:20) then listed the unmerged fixes; its final snapshot is `process/PENDING_FIXES_2026-12-14.md`,
  and everything in it is merged (HANDOFF §4). The duplicates did have value as independent
  rediscovery.
- **Disk pressure.** `.temp` grew from 36 to 54 GB in 80 min, and `/utils` reached 93% used. Sources
  of growth:
  - per-worktree `target/` directories;
  - the integrator's trial trees: 23 GB;
  - a 12 GB harness blow-up (listing ZDD families at ≥ 16 variables);
  - spec3's 9,120 scratch files.

  Reviewed cleanup scripts at 21:15, 21:55, 22:10 and 02:00 each freed 15-21 GB.
- **Timestamp drift.** The manager estimated event times instead of reading the clock:
  - "17:05" was about 16:55;
  - the 19:40/20:00 and 21:25-22:05 labels ran up to 35 min ahead;
  - e.g. "21:45 G4b merged" is git 21:18.

  From 21:30 the labels come from `date -u`. Agents' journals show the same slip (an audit heading
  02:40 that was really 01:56).
- **Wait loops that never end.** `while pgrep -f X` matches its own command line. SAN and GAPS each
  left such a loop running for hours, and stress stopped two. Since 01:50, every long command gets
  a timeout, and waits use a PID or a "done" file.
- **Subagents were told not to write report files** (a harness rule, unless the task asks for the file). The manager
  wrote spec/REPORT.md, verif/REPORT.md, verif-san/REPORT.md and review.md from the agents' text replies; later briefs named the
  report as a deliverable (e.g. C_DEFECTS.md, VERIFICATION.md), and the agents wrote it themselves.
- **Hands-on manager work produced a wrong result.** The manager's own early probe of the 2025 crate
  blamed an unlabelled infinite loop on four innocent functions. It went into DESIGN.md and the
  lessons, and the REVIEW agent corrected it at 21:30.
- **Silent placeholders** (a `TODO(G4b)` returning 0, a tree-sifting stub returning 1) passed their
  packages' gates. Downstream integration found them (VERIFICATION.md (c), P-06/P-07).
- **Side effects outside the sandbox.** deduct's toolchain install self-updated the shared `rustup`
  (harmless; recorded in its journal).
- **Output diffs missed memory corruption.** The C-ABI layer passed `run_diff.sh` on every program
  while every matrix read overflowed the heap (a 4-byte instead of an 8-byte realloc). AUDIT6 found it
  only by running valgrind (03:35). `run_valgrind.sh` is now a gate.
- **Shared build directories.** Two integrator worktrees shared one `CARGO_TARGET_DIR` and ran stale
  test binaries. The integrator now uses one trial worktree (MANAGER 03:35). The manager also
  collided with an in-progress merge by pulling in the integrator's checkout (02:55; nothing lost).
- **Published claims drifted past the evidence.** REVIEW2 checked 70 claims in the docs against the
  evidence (`CLAIMS_REVIEW.md`). It found overclaims in this synthesis, e.g. Kani "C ≡ Rust for all
  inputs", where it is 10 harnesses within bounds, and a soft-counter rule described as universal.
  All were corrected on its branch.
- **Docs drift.** `cudd-rs/README.md` still called ZDD reordering "in progress" hours after G4b merged, until the
  synthesis agent updated it (8b41221). Agents updated PROGRESS.md reliably; nobody owned the user-facing README.

## Process lessons

1. **Separate author and verifier.** The integrator's fresh-salt re-runs held 6 submissions (5 branches) before 37 merges,
   each for a real reason. Pairing a single integrator with a lighter pre-verifier relieved the
   bottleneck.
2. **Delegate everything, including probing.** A manager doing hands-on work stops responding, and
   its quick probes are not reviewed.
3. **Make progress observable.** Use checkpoint commits, append-only journals with `date -u`
   timestamps from the start (introduced late here: most journals had to be back-filled), and a
   hang check on every tick. Treat silence beyond 30 minutes as a stall until shown otherwise.
4. **Keep the tick alive across context loss.** A cron tick that dies with the manager's context
   cost 2.5 hours of the night and about a third of the target budget.
5. **Share in-flight fixes.** With many parallel branches, keep a list of pending fixes on unmerged
   branches, and merge small fixes quickly.
6. **Hand-merged shared files lose lines.** After every merge, diff PROGRESS.md section by section,
   or give each package its own file.
7. **Budget by measurement.** Sampling `/usage` every 20 minutes and projecting to the deadline
   worked. The plan "add agents in pairs when the rate dips" kept the rate near 6%/h whenever ticks ran.
8. **Use real clocks.** Take every timestamp from `date -u`; estimated labels drifted by up to 35 minutes.
9. **Guard shared resources.** Every agent uses `CARGO_BUILD_JOBS=4` and timeouts, scratch dirs go in
   a review-queued cleanup, and disk is checked on every tick.
10. **Check `unsafe` glue with a memory checker.** Differential testing compares outputs; an FFI
    layer can corrupt memory and still print the same output. Run valgrind or ASan as a gate.
11. **Have an adversary check the write-up.** A separate agent that checks every published number
    against its source caught overclaims the synthesis had made. Plan it before the deadline, not
    after.
12. **Never delete, queue.** Routing every deletion or process stop through a reviewed script was
    slower, but no work was lost to a stray `rm`, and the manager could save uncommitted work
    before a cleanup (g7tests, integrator).
