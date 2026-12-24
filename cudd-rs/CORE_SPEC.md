# What the core must do (draft for human review)

**Status: draft of 2026-12-24, written by an AI agent. No human has reviewed it yet.** The plan around it is in
[CORE_PLAN.md](CORE_PLAN.md).

This file says what the core of cudd-rs has to guarantee, without saying how. The core is about 2,200 lines of Rust
(4% of the library). This text is meant to be short enough to check completely. If you agree with it, nobody has to
read those 2,200 lines to know what they promise: tests now, and proofs later, compare the code with this text.

The same rules exist as code, in [`cudd/src/cudd/core_spec.rs`](cudd/src/cudd/core_spec.rs) (functions `meaning` and
`check`, about 200 lines). It uses the same numbers, and it runs after every step of a random test.

**What to look for as a reviewer:** a rule that is wrong, a rule that is missing, and a rule that is so weak that
broken code could satisfy it. Section 7 lists the points where I am least sure.

## 1. Words

- A **node** has a variable `v` and two children, `T` ("then", used when `v` is true) and `E` ("else").
- An **edge** is a reference to a node, plus a **mark** that says "take the opposite". `!f` is the edge `f` with the
  mark flipped. An edge without the mark is called *regular*. A Rust `DdNode` value is an edge.
- There is one constant node, `1`. False is `!1`.
- The variables are arranged in **levels**, from the top (0) down. Reordering changes the level of a variable, never its
  number.
- A node has a **count** of the references to it. A node with count 0 is **dead**: it is still stored and can be
  used again, until the next garbage collection frees it. A result that was just made also has count 0 until you
  reference it; it isn't counted as dead (S6).
- You **hold** an edge if you have called `ref_` on it and have not released it yet.

## 2. The meaning of an edge

An edge stands for a Boolean function. For an assignment `a`, which gives each variable a value:

```
meaning(1, a)            = true
meaning(!f, a)           = not meaning(f, a)
meaning(node(v,T,E), a)  = meaning(T, a)  if a(v) is true
                           meaning(E, a)  otherwise
```

Everything below refers to this definition. It does not mention levels, tables or counts.

## 3. What a user can rely on

| | Promise |
|---|---|
| **P1** | **Right results.** If you hold `f`, `g` and `h`, then the result of an operation has the meaning in the table below. |
| **P2** | **Nothing changes behind your back.** An edge that you hold keeps its meaning during every later call, also when a garbage collection or a reordering runs inside that call. |
| **P3** | **Same function, same edge.** Two edges that you hold are equal exactly when they have the same meaning. So `f == g` is a complete equivalence check. |
| **P4** | **Failure is clean.** An operation may return `None` (a limit, a time-out, a callback that says stop, out of memory, or CD-012). P1 to P5 then still hold for everything else. |
| **P5** | **No leaks.** When you release everything you hold, a garbage collection can free every node that is not a variable or a constant. |

| Operation | Meaning of the result, for every `a` |
|---|---|
| `bdd_and(f, g)` | `f` and `g` |
| `bdd_or(f, g)` | `f` or `g` |
| `bdd_xor(f, g)` | exactly one of `f`, `g` |
| `bdd_ite(f, g, h)` | `g` if `f` is true, otherwise `h` |
| `bdd_exist_abstract(f, c)` | some change of the variables in the cube `c` makes `f` true |
| `bdd_and_abstract(f, g, c)` | the same for "`f` and `g`" |

`c` must be a positive cube: a conjunction of variables without negation.

## 4. The state between two calls

The core keeps these rules true whenever no core function is running. "Stored" means: in the node table.

| | Rule | What goes wrong without it |
|---|---|---|
| **S1** | Each variable has one level and each level one variable (`perm` and `invperm` are inverse to each other). | Operations split on the wrong variable. |
| **S2** | Each stored node is in one chain only: the one given by the level of its variable and by the hash of `(T, E)`. A chain is sorted by `(T, E)`, descending. | A lookup misses a node that exists, and a duplicate is made. |
| **S3** | For each stored node: `T` is regular, `T` and `E` are different edges, and both children are stored at lower levels or are constants. | One function gets two representations; recursions do not end. |
| **S4** | No two stored nodes have the same `(v, T, E)`. | P3 fails: equal functions look different. |
| **S5** | Count of a node = number of edges from *live* parents + number of references held from outside. Held from outside means: by you, by the manager itself (variables, constants), or by the queue of delayed releases. | Too low: a node in use is freed (P2 fails). Too high: a leak (P5 fails). |
| **S6** | The counters for stored and dead nodes are right, per level and in total. One exception: a new result that you haven't referenced yet has count 0, but is not counted as dead. Therefore you must reference it before the next call. | Garbage collection aborts, or runs at the wrong time. |
| **S7** | Each entry of the computed table names stored nodes only, and is true: the stored result has the meaning of the operation applied to the operands. | A later call returns an old, wrong result. |
| **S8** | Each slot for a node is either stored or free, never both, and none is lost. | A node in use is overwritten. |
| **S9** | The edge that the manager keeps for variable `v` is `node(v, 1, !1)`, with a count of at least 1. | `bdd_ith_var(v)` is not the variable. |

## 5. What each core function must do

Every function keeps S1 to S9 and P2, unless the table says otherwise. "Needs" is the duty of the caller.

| Function | Needs | Does |
|---|---|---|
| `cudd_unique_inter(v, t, e)` | `t` regular, `t` ≠ `e`, both alive, both below the level of `v` | Returns the only stored node `(v, t, e)`, and creates it if necessary. No count changes for the user. Or `None`. |
| `cudd_ref`, `cudd_deref` | the edge is stored; for `cudd_deref`: count ≥ 1, and the caller answers for a node that reaches 0 | Count + 1; count − 1. |
| `recursive_deref`, `iter_deref_bdd` | you hold the edge | Gives back one reference. If the node dies, its children lose one reference each, and so on down. |
| `delayed_deref_bdd` | you hold the edge | The same, but at some later time, at the latest before the next collection or reordering. |
| `cudd_reclaim` | the node is dead and stored | The opposite of dying: the children get their references back. |
| `cudd_garbage_collect` | — | Frees dead nodes only, and removes every computed-table entry that names a freed node. It may refuse to run; then nothing changes. |
| `cudd_cache_insert…` | the entry is true (S7) | Remembers it, or replaces another entry. |
| `cudd_cache_lookup…` | — | Returns nothing, or the result of a true entry *for the same operation and the same operands*; a dead result is reclaimed first. |
| `cudd_bdd_and_recur` and the other recursions | operands alive | P1. The caller must reference the result before it calls anything else. `None` leaves no reference behind. |
| `cudd_swap_in_place(x, x+1)` | the two levels hold nodes but no dead ones, and the computed table is empty | Exchanges the two variables. Every node that stays keeps its meaning, its edge and its outside references. |
| the public wrappers (`bdd_and`, …) | operands held | Call the recursion, and start again if a reordering ran inside it. |

## 6. Why the rules give the promises

**P3 follows from S3 and S4.** (a) Follow `T` from any regular edge: all edges on the way are regular (S3), so the walk
ends at `1`. A regular edge is therefore true when all variables are true, and a marked edge is false there. So a
regular and a marked edge never have the same meaning. (b) Take two different regular edges with the same meaning such
that no smaller such pair exists. If their top variable is the same, their `T` children have the same meaning, and so
do their `E` children. These are smaller, so they are equal, and by S4 the two nodes are one node. If the top variables
differ, the node with the higher one does not depend on its own variable, so its `T` and `E` have the same meaning and
are equal, against S3.

**P2 follows from S5 and S8.** A held node has count ≥ 1, so it is alive. Its children are alive too, because an edge
from a live parent counts. Collections free dead nodes only. So the whole diagram under a held edge stays. The one
function that rewrites live nodes is the swap, and its contract says that the meaning stays.

**Reordering adds nothing new.** Sifting, windows, annealing, genetic, symmetric, group and exact reordering only choose
*which* swaps to make. A mistake there gives a bad order, not a wrong function. This is why about 4,200 lines of
reordering code can stay outside the core. Linear sifting is the exception, see section 7.

**P1** is an induction over the levels. Each recursion splits all operands on the highest variable, solves both halves,
and joins them with `cudd_unique_inter`. The terminal cases are proved already (`verif-deduct/src/ite.rs`).

## 7. Limits and open points

Please check these with special care.

1. **Known exceptions, taken over from C.** The port copies C's behaviour here, so the promises do *not* hold:
   - a reordering that starts although the garbage collection was refused, by an expired time limit or by a hook
     ([CD-087](upstream_reports/CD-087.md));
   - memory runs out in the middle of a swap ([CD-088](upstream_reports/CD-088.md));
   - `CUDD_REORDER_LINEAR` and `LINEAR_CONVERGE` replace variables by combinations of variables. S9 fails, and
     functions that use the variables go wrong: wrong results, and lost nodes that break S6
     ([CD-086](upstream_reports/CD-086.md), CD-164). This includes `cudd_bdd_exist_abstract_recur`, which is in the core.
     The test does not use these two methods.
2. **A count is a 32-bit number.** After 2³² references to one node it wraps, as in 64-bit C, and S5 fails.
3. **Wrong use.** Releasing an edge twice, or using an edge that you don't hold, breaks the rules. In the object layer
   (`cudd::obj`) the Rust types prevent this. That layer (about 350 lines) should be the next part to get such a text.
4. **Speed and memory are not promised.** "The table is not needlessly large" is not a rule here.
5. **Ending is not promised.** S3 bounds the depth of every recursion by the number of variables, but nothing here says
   how long a call takes.
6. **ADDs and ZDDs are left out.** ADD nodes live in the same tables, so S1 to S6 and S8 cover them. Their meaning
   (numbers instead of true and false) is not defined here. ZDDs have tables of their own.
7. **S7 is checked by the test for `and`, `xor`, `ite` and `exists` only.** For other operations the test checks that the
   entry names stored nodes, not that it is true. `bdd_and_abstract` belongs to this second group.

8. **A result that is never referenced** breaks S6 at the next call. The check of all tests (section 8) can't see this, because it doesn't
   know which results the user still wants to reference. The test `core_spec` can.

## 8. How strong is this text?

Three checks on 2026-12-24, all repeatable:

- **It accepts the library.** 24 random runs of 400 calls on 6 variables, in four kinds: with collections and all 17
  reordering methods between the calls; with reorderings inside the calls; with memory full of garbage, so that
  collections run inside the calls; and with a limit on the number of nodes, so that calls fail. After every call the test
  checks S1 to S9, P2 and P3, and P1 for the result. At the end of a run it releases everything and checks P5. Ten more
  seeds passed as well. (`cargo test -p cudd-rs --lib core_spec`, about 15 s; `SPEC_SEED` sets the seed.)
- **It rejects broken cores.** 34 versions of the library, each with one deliberate mistake in a core function: all 34
  are rejected. (`verif/harness/core_mutants.py`.)

- **It holds in all other tests.** The same check of S1 to S9 runs inside all 692 tests of the workspace, about 200,000 times per run,
  with managers of many sizes. With more than 6 variables, S7 is checked at 64 random assignments. The rules are
  broken only by tests that show known defects of C (17 tests, listed with their defect numbers).
  This found one new defect of C and two gaps in the object layer, see [CORE_PROGRESS.md](CORE_PROGRESS.md), entry 3.
  (`verif/harness/run_all_tests.py OUT --spec`.)

These are tests. They are not a proof.
