# trans-v2 manager log: plan, progress, lessons

The manager (orchestrating Claude session) maintains this file. All times are UTC. The detailed
per-module status is in `PROGRESS.md`; the design contract is in `DESIGN.md`.

## Budget and timeline

- Weekly token budget expires at about **2026-12-14 06:05** (13.5 h after 16:35 on 12-13).
- Target: use **85–95%** of the remaining budget. If the projection says we'll overrun, pause
  agents (the work resumes in a later session).
- Usage meter: `/utils/trans_proj/.temp/scripts/usage.sh` (helper `claude` CLI in tmux session
  `cudd-usage2`, which runs `/usage`). Sample it on every tick and project to 06:00. Aim for about
  6–7% per hour of the remaining budget.
- Wrap-up starts at **05:00**: stop launching packages, merge what passes, final verification,
  push, summary.

## User decisions (2026-12-13)

1. Priority: translate the **core** first so we can say "the core is done and usable", with strong
   empirical correctness from tests (differential testing against C, oracles, golden outputs).
   Verification research starts with something clean and simple.
2. Two API layers: a faithful C-style API, plus later a RAII safe wrapper (a port of `cuddObj`).
3. "Safe" means no `unsafe` in the library crate. Test crates that call C via FFI may use it.
4. The manager must not be blocked by work: delegate implementation, merging and verification to
   subagents, and stay responsive.
5. Push `trans-v2` to GitHub (via `gh` credentials). Commit occasionally, never huge commits.

## Plan

Phase A (now): P0-core, P0-support, API map, executable spec. These run in parallel.
Phase B (after the core merges): G1-bdd, G2-reorder (sifting and window first), G3-add, G4-zdd
(basic set ops), G6-dddmp, in parallel. A verifier/integrator agent merges each package after
re-running the gates with fresh seeds.
Phase C (if budget remains): G5-approx, the rest of G2, G7 (testcudd, nanotrav golden outputs),
the RAII layer, performance comparison with C.
Verification track: start simple. Run the spec agent's C-vs-spec conformance, then the same spec
against the Rust port. Possibly Kani bounded proofs of the unique-table normal form.

## Agents

| Agent | Work package | Worktree / branch | Started | Ended | Tokens | Result |
|-------|--------------|-------------------|---------|-------|--------|--------|
| core | P0-core + P0-test | .temp/wt/core · trans-v2-core | 16:20 | | | |
| support | P0-support | .temp/wt/support · trans-v2-support | 16:20 | 17:05 | 374k | MERGED after a fix round |
| apimap | API inventory | .temp/wt/apimap · trans-v2-apimap | 16:30 | 16:52 | 225k | done |
| spec | Executable spec + C conformance | .temp/wt/spec · trans-v2-spec | 16:30 | | | |
| integrator | verify + merge (reused) | .temp/integrator | 16:51 | | | |
| nanotrav | G7 nanotrav port | .temp/wt/nanotrav · trans-v2-nanotrav | 16:58 | | | |
| g1a | BDD abs/AndAbs/Cof/Compose/GenCof | .temp/wt/g1a | 17:03 | | | |
| g1b | Sat/Essent/Priority/Clip/Literal/Sign/Solve/Corr/Util-rest | .temp/wt/g1b | 17:03 | | | |
| g2 | reordering (sift first) | .temp/wt/g2 | 17:03 | | | |
| g3 | ADD + bridge + Harwell + cuddRead | .temp/wt/g3 | 17:03 | | | |
| g4a | ZDD algebra | .temp/wt/g4a | 17:03 | | | |
| g6 | dddmp | .temp/wt/g6 | 17:03 | | | |

The phase-B agents branch from trans-v2-core and follow `.temp/briefs/COMMON.md` (the shared brief:
rules, gates, hazards, conflict-avoidance).

## Lessons (process)

- From the 2025 attempt: the agent's self-reports and self-reviews ("A+, no critical issues", 100%
  tests passing) hid a broken core invariant and hanging functions. Never accept a package
  on its own report. Gates are re-run by a separate agent with fresh seeds.
- A manager doing hands-on work (probing, reading C) stops responding. Delegate it.

## Events

- 16:20 Branch trans-v2, DESIGN.md and PROGRESS.md; C reference built in .temp/cinstall with its
  `make check` passing. The core and support agents launched.
- 16:30 The apimap and spec agents launched. Orchestrator cron tick at :07, :27, :47.
- 16:41 trans-v2 pushed to origin. User decisions recorded above.
- 16:48 Usage meter working: tmux helper Claude + `.temp/scripts/usage.sh`; **5% used**, reset
  Dec 14 06:00. Budget is ample, so scale up. Asked the core agent to commit a compilable API skeleton
  plus CORE_API.md early, so G1–G6 can start in parallel. New user rule: no `rm`/`kill` in shell;
  use careful Python scripts instead. All agents notified.

- 16:48 support DONE (347k tokens, 28 min): st/mtr/epd/util/apa ported, difftests match C
  (hundreds of thousands of comparisons). The integrator agent launched to independently verify it, then
  merge it and push. The core agent was told to add StKeyBits/ApaDdView, use util::cfmt, and watch the
  hash-order hazard.
- 16:52 apimap DONE (225k tokens, 23 min): 1,176 C functions (603 public). Plan changes adopted:
  cuddLCache moves to P0-core; G4 splits into **G4a** (ZDD algebra, needs only P0) and **G4b** (ZDD
  reordering, after G2); cuddLevelQ moves to G5; new WP **X-cpp** (cuddObj port = RAII layer).
  Hazards to brief every porter on: `util_qsort` tie order (never `sort_unstable`); the
  `Cudd_Random` sequence; pointer-order swaps (`if f > g`); address-dependent printing (needs
  test filters like C's sed). The apimap merge is queued with the integrator.

- 16:58 nanotrav agent launched (G7, stage 1: BLIF parser and options; stage 2 after the core skeleton).
  New user rule: subagents never delete or kill; they queue scripts in `.temp/review_queue/`
  and the manager reviews and runs them. All agents notified.

- 17:05 integrator (110k tokens, 7 min): **apimap merged and pushed**. **support HELD**: a fresh seed
  found that C `Mtr_ReadGroups` has UB (`fscanf %s` overflows `char attrib[33]`; gcc -O2 removed
  the `strlen > 32` check, so the binary accepts what the source rejects). Rust follows the
  source. The support agent was resumed to skip such inputs in the test, record the deviation, make
  seeds overridable (env salt and scale), and fix minor issues. The apimap agent was resumed to fix
  coverage.py undercounting (102/139).

- 16:58 The core agent committed a compilable core (9.4k lines, 0 `todo!`, CORE_API.md). **Phase B
  launched**: g1a, g1b, g2, g3, g4a, g6 (6 agents) on worktrees from trans-v2-core. The apimap
  coverage.py fix is done (support coverage 129/139); its merge is queued for the integrator.
  (Note: the 17:05 timestamp above was a mis-estimate; the actual time was about 16:55.)

- 17:05 The support agent fixed all four findings (27k tokens). Integrator asked to re-verify with new salts,
  merge support and the apimap fix, then push.

- 17:10 **P0-support MERGED** into trans-v2 (02a90a8) after re-verification with new salts 4711 and 987654321
  at scale 10, all green. The apimap fix was merged too (support coverage 130/139; the 9 missing items are
  documented skips). trans-v2 builds with 0 warnings and passes 29/29 tests. Pushed at 273930d.
  The integrator costs about 110–135k tokens per merge.

## Lessons (verification)

- Fresh-seed re-runs by a separate agent pay off at once: the author's fixed seeds never
  produced a 33-char flag token. Make seeds overridable in every difftest.
- The differential "oracle" (compiled C) is not the spec. The C binary and the C source disagree
  where there's UB, and a faithful port follows the source. A research data point: C-vs-Rust
  differential testing found a C memory-safety bug.

## Usage samples

| time | weekly % used | concurrent agents |
|------|---------------|-------------------|
| 16:48 | 5% | 4 |
| 16:50 | 6% | 4 (2 just finished) |

Per-package size from api_map (functions/LoC): P0-core 256/6.6k, G1 206/10k, G2 142/8.1k,
G3 77/3.2k, G4 140/7.8k, G5 105/7.7k, G6 111/6.6k, G7 177/12k, X-cpp 496/3.6k.
