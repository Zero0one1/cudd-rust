# Core verification: progress log

What was tried, what worked, and what did not, newest entry last. The plan is [CORE_PLAN.md](CORE_PLAN.md), the text to
review is [CORE_SPEC.md](CORE_SPEC.md). This work is an attempt. Entries 1 to 4 were made on the branch `core-verification`, merged into `main` on 2026-12-25. The core
itself is **tested against the text, not proved**.

| Stage | State |
|---|---|
| 1. Text, and a test for it | done (on `main`); **waits for human review** |
| 2. A wall around the core | works; no measurable loss of speed, results identical (entries 2 and 4) |
| Spec checks in the other tests | done: 0 unexplained violations; found 3 real problems (entry 3) |
| 3. Proof, pilot | not started: waits for the review; the download of Verus is approved |

## 1. 2026-12-24: starting point

Stage 1 was finished before this log began. The test `core_spec` checks nine rules (S1 to S9) and five promises (P1 to
P5) after every step of random runs, and rejects 34 of 34 versions of the core with a deliberate mistake. Two things that
went wrong then are in [MISTAKES.md](MISTAKES.md) (W-6): the first version of the test never made an operation
fail, and three broken versions survived.

## 2. 2026-12-24: the wall (stage 2)

**Goal.** Code outside the core cannot write the tables: the compiler rejects it.

**Idea that worked.** All table fields moved into an inner struct `Tables`. The manager holds it in a field that is private
to the module `kernel`, and lends it out read-only (`Deref` without `DerefMut`). So `dd.keys` still reads everywhere, and
`dd.keys += 1` compiles only inside `kernel`. Thousands of reads did not have to change.

**Ideas not used.** A getter for each field: it would touch several thousand lines, for the same effect. Moving the files into a
`kernel/` directory: cleaner, but many documents and scripts refer to the old paths. For now `kernel/mod.rs` includes
the files from where they are.

**What had to change.** The compiler listed about 370 places. Inside the core a script added `.tables`. Outside it, about
120 writes in 17 files were left, and they fell into a few groups. Each group now has a function in
`cudd/src/cudd/kernel/gates.rs`:

| Group | Where from | Gate |
|---|---|---|
| marks on nodes during a search | `util`, `util_g1`, `exact`, `zdd_util`, dddmp | `set_mark`, `clear_mark` |
| links between the levels of a group | `group`, `symmetry`, ZDD versions | `set_group_next` |
| options of a variable | `api` | five setters |
| a number kept as a constant node dies again | `util`, `approx`, `priority` | `recount_dead_constant` |
| the death row shrinks; ZDD order copied from the BDD order | `api`, `api_zdd` | `shrink_death_row`, `zdd_order_from_bdd` |
| dddmp takes nodes out of the unique table to number them | three dddmp files | four functions, see below |

**Checks.**

- `verif/harness/wall_probe.py`: 11 ways of writing from outside are all rejected by the compiler; reading is accepted.
- `verif/harness/core_mutants.py`: still 34 of 34 broken cores rejected.
- All tests: 688 passed, 1 failed. The failure is not from this change: `main` fails with the same random seed. It turned
  out to be a defect of C that we could not reproduce before (CD-150).
- Speed, old against new, 52 benchmark workloads: **0.4% slower** (geometric mean), agreed limit 2%. Results and
  counters are identical in all 52.

**What the wall does not give.**

- *It is thicker than planned.* `CORE_PLAN.md` counts 2,175 lines of core. Behind the wall there are now about 5,900, because
  whole files are inside: `reorder.rs` also contains the sifting method, and `linear.rs` and the ZDD files are there too.
- *Counts.* Everybody may call `cudd_ref` and `cudd_deref`. A forgotten reference still breaks rule S5.
- *The dddmp gates.* While dddmp numbers the nodes, they are not in the unique table, and rule S2 does not hold. The gate
  can't enforce that they are put back. A better solution is a separate table for the numbers. It would differ from C
  in memory use, not in results.
- *Replacing the whole manager* (`std::mem::replace`) is possible for anyone who holds it mutably.

## 3. 2026-12-24: the specification checked inside all tests

**Goal.** Until now only one test checked the rules S1 to S9, on managers with 6 variables. The workspace has about 690 other tests
that use every function of the library. Let the check run inside them.

**How.** The checker became available to all tests (`DdManager::fault_spec_point`, not in normal builds). It runs after each call of
the object layer, in each comparison with C, in `Cudd_DebugCheck`, after each garbage collection and reordering, and
when a manager is destroyed. `verif/harness/run_all_tests.py OUT --spec` runs everything in 2 minutes and compares the violations with
a list of known ones.

**What it found.** The first run reported 322 violations. They were:

| Cause | What we did |
|---|---|
| **Our specification was wrong.** S6 said that every node with count 0 is counted as dead. A new result that isn't referenced yet is not. | text and checker corrected |
| **The checker was wrong.** It forgot that ZDD nodes share the computed table, crashed when the node of a variable was missing, and overflowed the stack on deep BDDs. | corrected |
| **A new defect of C, CD-171.** `Cudd_bddIthVar` creates several variables, fails halfway, and leaves two counters too high. The next garbage collection aborts. | fixed in the port; report with tested patch |
| **A gap in our object layer (CD-103).** After a store to a full disk, the nodes stayed outside the unique table, and equal functions could compare as different. Broke S3. | fixed |
| Tests that show known defects of C, or that make invalid calls on purpose | 17 tests in the list, each with its CD number, and the test of the checker itself |

After the corrections, three runs with different seeds have no unexplained violation.

**What it did not find.** While this was going on, a new seed of an old test failed: after linear sifting, C loses nodes and aborts later
(an unknown consequence of CD-086). It also reached our object layer when an automatic linear sifting started inside a call;
fixed. The new check does not notice this one: a lost node looks like a result that somebody will reference in a moment.
`Cudd_DebugCheck` did notice it.

**Why older tests missed these problems.** They compare the port with C, and C had the same defects. `Cudd_CheckKeys` even prints
a message for CD-171, but returns 0. A specification is independent of C.

**Limits.** A check costs time that grows with the manager, so only about 1% of 18 million possible points are checked.
`CORE_SPEC_EVERY=1` checks all of them; that is practical for a single test.

## 4. 2026-12-24: the wall again, after the merge

- Broken cores: 34 of 34 rejected with the changed checker. Writes from outside: 11 of 11 rejected by the compiler.
- Speed of the version with the wall and the fixes, against `main` before the wall: geometric mean 0.99, so no loss. The 7% that one
  workload (`reord-linear:12`) lost in entry 2 was noise: 0.99 with 25 repetitions.
- `core_mutants.py` reused old copies of the crate and failed to build after new files were added. It now updates them.

**Next, in this order.** (a) A person reviews `CORE_SPEC.md`. (b) Make the wall thinner: only the variable swap has to write the tables,
the methods that choose the swaps don't. (c) Try the proof tool on one small function. (b) can start now; (c) needs (a).
