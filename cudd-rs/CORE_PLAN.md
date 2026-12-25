# Plan: a core that humans can trust

**Status: proposal of 2026-12-24 for the repository owner.** Nothing beyond stage 1 has been started.

The idea comes from the owner: nobody can review 100,000 lines, so write down what the core must do, let humans review
that text, and check the code against it. This file proposes how, says what exists, and ends with four questions.

## 1. What the core is

A BDD library keeps all its data in a few tables: nodes, computed results, variable order, counts. If these tables
are right, equal functions are equal edges and nothing in use is freed. If they are wrong, every later result can be
wrong, silently. So:

> **Core = the code that writes these tables, plus the few operations that everything else is built on.**

| Part of the core | File | Code lines |
|---|---|---:|
| Edges and nodes | `cudd_int.rs` | 83 |
| Node table: look up, create, grow, new variables | `table.rs` | 622 |
| Garbage collection | `table.rs` | 141 |
| Reference counts | `refs.rs` | 189 |
| Computed table | `cache.rs` | 100 |
| `and`, `or`, `xor`, `ite` | `bdd_ite.rs` | 386 |
| `exists`, `and_exists` | `bdd_abs.rs`, `and_abs.rs` | 279 |
| Swap of two neighbouring variables | `reorder.rs` | 375 |
| **Total** | | **2,175** |

The library has about 50,000 code lines (without comments, blank lines and tests), so this is 4%.

The remaining 96% falls into two groups:

- **Operations built on the core**: compose, decompositions, minterm counts, ADDs, file formats, and so on. A mistake
  there gives a wrong result of *that* operation. It cannot damage the tables, as long as it calls the core
  correctly.
- **Choice of a variable order**: sifting and the other methods, about 4,200 lines. They only choose which neighbouring
  variables to swap. A mistake gives a bad order, not a wrong function.

ZDDs have their own tables and their own swap. They would be a second core, later.

## 2. How trust would work

| Step | Who | What they look at |
|---|---|---|
| 1. The text says the right thing | **humans** | [CORE_SPEC.md](CORE_SPEC.md), about 150 lines |
| 2. The formal version says the same as the text | **humans**, once | the first 215 lines of `cudd/src/cudd/core_spec.rs`; later the same in the proof tool |
| 3. The code does what the formal version says | machine | tests now, proofs later |
| 4. Code outside the core cannot write the tables | the Rust compiler | private fields (stage 2) |

After step 4, someone who trusts the text does not need to read the core.

## 3. Stages

| Stage | Result | State |
|---|---|---|
| **1. Text and test** | The text, the same rules as code, and a test that checks all of them after every step | **done, waits for human review** |
| **2. A wall around the core** | The table fields become private to one module, so the compiler rejects any other code that writes them | done, see [CORE_PROGRESS.md](CORE_PROGRESS.md) |
| **3. Proof, pilot** | `cudd_unique_inter` and `cudd_bdd_and_recur` proved against the text, with the real table | proposed, decides about stage 4 |
| **4. Proof, the rest** | the other operations, counts and garbage collection, table growth; the swap last | only if the pilot goes well |

**Stage 1** already gives more than we had. The existing checker `Cudd_DebugCheck` does not notice duplicate nodes
or unsorted chains, and it does not know what an edge means. The new test accepts the library and rejects all 34
versions with a deliberate mistake.

**Stage 2** is needed for the claim "a mistake outside the core cannot damage the tables". Today it is not true by
construction: all fields are visible in the whole crate. Outside the core, these files write node or table fields:

- `util.rs`, `util_g1.rs`, `exact.rs`, `interact.rs`, `obj/dddmp_io.rs` and three dddmp files put temporary marks or
  numbers into nodes. Three of our upstream reports are about C code of this kind (CD-095, CD-103) or about linear
  sifting (CD-164).
- `linear.rs` rewrites nodes (linear sifting).
- `approx.rs` and `priority.rs` correct a counter by hand.
- The ZDD files write the ZDD tables, which share the array of nodes.

These places would go through a small set of checked functions. About 40 more files only change counts, with
`cudd_ref` and `cudd_deref`. That stays possible: a forgotten reference can still break rule S5. The compiler cannot
see this, only tests and proofs can.

**Stage 3** uses Verus, a proof tool for Rust, which has already proved 287 smaller facts here, among them the
terminal cases of `and`, `xor` and `ite`. What is new, and may fail: linked chains inside one large array, and
functions that change the table while they recurse. The proof works on a copy of the code, and a script checks that
the copy is identical, token by token. That way the library itself does not depend on the tool.

**What the pilot costs.** The proofs so far needed 3 to 7 lines of annotation for each line of code, on easier code than
this. My estimate is a few hours of my time for the pilot. For stage 4 I can't give an honest number before the
pilot. The swap is the hardest part: it changes live nodes in place while the rules are broken for a moment.

## 4. The other 96%

No proofs there. What exists, and what I would add:

| Check | Exists | To add |
|---|---|---|
| Side-by-side comparison with C on random input | yes, for most modules ([VERIFICATION.md](VERIFICATION.md)) | — |
| Truth-table definition of each operation, written without looking at the code | yes (`spec/`, `spec-vs-c/`) | — |
| Reordering started at every possible point of an operation | yes, 64 operations | — |
| The rules S1 to S9 after each operation of the *whole* library | no | call `core_spec::check` in these tests: cheap, and it finds damage at the operation that causes it |
| Requirements of the core calls (children below, no mark on `T`) checked in debug builds | no | a few `debug_assert!` in `cudd_unique_inter` |

## 5. What this does not give

- Tests and proofs compare the code with the text. If the text is wrong or too weak, so is the result. That is why
  humans should spend their time there.
- A proof also trusts Verus, the solver behind it, and the Rust compiler.
- Speed, memory use and termination are not covered.
- Known defects that the port keeps from C are exceptions to the promises. Section 7 of the text lists them. A proof has
  to exclude them, or we decide to fix them and differ from C.

## 6. Questions for the owner

1. **Is this the right core?** Mainly: should ADDs (numbers instead of true/false) belong to the first round? I would
   leave them out.
2. **Who reviews [CORE_SPEC.md](CORE_SPEC.md)?** Ideally two people, one of whom knows BDDs. Section 7 of that file lists
   what to look at first.
3. **May I do stage 2?** (Answered yes on 2026-12-24, and done.) It touches about 15 files and the inner loops. I would keep results and node counts
   identical to C and measure the speed before and after. I recommend it even without proofs.
4. **May I do the pilot of stage 3?** (Answered yes on 2026-12-25; starts after the review.) It needs the Verus release (a download from GitHub). I would do it after the text
   has been reviewed, because a proof of a wrong text is wasted.
