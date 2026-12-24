# Core verification: progress log

What was tried, what worked, and what did not, newest entry last. The plan is [CORE_PLAN.md](CORE_PLAN.md), the text to
review is [CORE_SPEC.md](CORE_SPEC.md). This work is an attempt and lives on the branch `core-verification`.

| Stage | State |
|---|---|
| 1. Text, and a test for it | done (on `main`); **waits for human review** |
| 2. A wall around the core | first version works, 0.4% slower, results identical (entry 2) |
| Spec checks in the other tests | see below |
| 3. Proof, pilot | not started: waits for the review and for permission to download Verus |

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
