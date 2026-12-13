# trans-v2 manager log: plan, progress, lessons

The manager (orchestrating Claude session) maintains this file. All times are UTC. The detailed
per-module status is in `PROGRESS.md`; the design contract is in `DESIGN.md`.

## Budget and timeline

- Weekly token budget expires at about **2026-12-14 06:05** (13.5 h after 16:35 on 12-13).
- Target: use **85–95%** of the remaining budget. If the projection says we'll overrun, pause
  agents (the work resumes in a later session).
- The manager has no direct token meter. It records each agent's start and end and any
  `total_tokens` from its completion notice, and asks the user for the `/usage` percentage
  when possible.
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
| support | P0-support | .temp/wt/support · trans-v2-support | 16:20 | | | |
| apimap | API inventory | .temp/wt/apimap · trans-v2-apimap | 16:30 | | | |
| spec | Executable spec + C conformance | .temp/wt/spec · trans-v2-spec | 16:30 | | | |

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
