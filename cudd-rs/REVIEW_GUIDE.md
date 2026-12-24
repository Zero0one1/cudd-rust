# Reading guide for a human code reviewer

`cudd-rs` is a port of the C library CUDD 3.0.0 to safe Rust. AI agents wrote the port, its tests and its audits.
**No human has reviewed the code yet.** This guide says where to look first, in what order, and what would count as a
problem. It assumes that you know what a BDD is and can read C or Rust. You need no knowledge of this repository.

An AI agent wrote this guide as well. It read most of the functions in §3 next to the C code (not
`cudd_destroy_subtables`), found no new difference on inputs where C is well defined, and ran no tests while doing so.
Treat that as a claim to challenge, not as a review.

**Paths and line numbers.**
- Rust paths are relative to `cudd-rs/`. In §3, `table.rs` means `cudd/src/cudd/table.rs`.
- C paths are relative to the repository root. `cuddTable.c` means `src_c/cudd/cuddTable.c`.
- Line ranges were checked on 2026-12-23. If they have moved, search for the function name: `bdd_and` carries
  `#[doc(alias = "Cudd_bddAnd")]`, so searching for the C name finds the Rust function.
- C ranges start at the line with the return type.
- `P-xx` is a bug of the port ([VERIFICATION.md](VERIFICATION.md) §c). `CD-xxx` is a defect of C CUDD
  ([C_DEFECTS.md](C_DEFECTS.md)).

**Shorter alternative:** [CORE_SPEC.md](CORE_SPEC.md) says in about 150 lines what the core must guarantee, without the
code. Reviewing that text first is the better use of limited time ([CORE_PLAN.md](CORE_PLAN.md) explains why). This
guide is for readers who also want to read the code.

## 1. How to use this guide

### If you only read one thing

Read these four Rust functions next to their C counterparts, after skimming §2. Everything else depends on them.

| Step | Rust | C | Why |
|---|---|---|---|
| 1 | `cudd_unique_inter`, `table.rs:657-725` | `cuddTable.c:1117-1313` | makes every BDD/ADD node; canonicity depends on it |
| 2 | `cudd_bdd_and_recur`, `bdd_ite.rs:806-930` | `cuddBddIte.c:969-1084` | the pattern that all recursive operations follow |
| 3 | `cudd_garbage_collect`, `table.rs:410-550` | `cuddTable.c:735-1012` | frees nodes; a mistake gives silently wrong BDDs |
| 4 | `cudd_swap_in_place`, `reorder.rs:593-946` | `cuddReorder.c:708-1169` | rewrites nodes in place; the most intricate function |

That is about 690 lines of Rust and 1,050 lines of C, comments included.

### Suggested order

Sizes are the sums of the line ranges listed in §3, comments included.

| Order | Part | Rust lines | C lines | Section |
|---|---|---:|---:|---|
| 1 | Representation: `cudd/src/cudd/cudd_int.rs` (whole file) | 698 | (`cuddInt.h`: 1,249) | §2 |
| 2 | Unique table and node allocation | 806 | 1,183 | §3.1 |
| 3 | ITE, And and the computed table | 736 | 871 | §3.2 |
| 4 | Reference counts and garbage collection | 441 | 619 | §3.3 |
| 5 | Variable swap and sifting | 872 | 1,162 | §3.4 |
| 6 | Object layer: `cudd/src/obj/mod.rs` | 576 | — | §4 |
| 7 | README claims | — | — | §5 |
| optional | C-ABI `unsafe` code: `capi/src/ffi.rs`, `manual.rs` | 516 + 1,403 | — | §4.3 |

This guide does not cover ADD and ZDD operations, approximation, dddmp, the support libraries and nanotrav.
[VERIFICATION.md](VERIFICATION.md#which-methods-ran-on-which-components) shows which checks each part had. If you have
time left, dddmp and the approximation code are good choices: mutation testing never covered them.

### What counts as a problem

1. **A difference from C** in a result, node count, variable order or counter, on input where C is well defined.
2. **A wrong result that C shares.** Comparing with C can't find these, so a human who knows BDDs is valuable here.
3. **A broken invariant**: two nodes with the same (index, T, E), a complemented T edge, a wrong reference or dead count.
4. **A panic, abort or hang** that a caller can trigger with valid input.
5. **A comment or document that the code contradicts.**

These are known and intended: C defects that the port keeps ("kept faithful" in `C_DEFECTS.md`), different
computed-table statistics, and different `DumpDot` line order (§2).

### Running the tests

```sh
cd cudd-rs
cargo test -p cudd-rs --test oracle_bdd_ite        # "oracle" tests: no C library needed
export CUDD_C_PREFIX=<root>/cinstall CUDD_C_BUILD=<root>/src_c
CUDD_DIFFTEST_SALT=12345 cargo test -p difftest --test audit_core_c2   # C and Rust side by side
```

[README.md](README.md#building-and-testing) explains how to build the C library first. Choose your own salt (a decimal
number): it changes the random sequences, so you don't just repeat the runs of the agents. Add a function name to run
one test.

## 2. What is represented differently

Know these before you compare with C. The code is in `cudd/src/cudd/cudd_int.rs` unless another file is named.
[DESIGN.md](DESIGN.md) and [cudd/CORE_API.md](cudd/CORE_API.md) have the long version. They were written early; where they
disagree with the code, trust the code.

| C | Rust | What to keep in mind |
|---|---|---|
| `DdNode *` | `DdNode`, a `u32` handle (line 136): arena index × 16, plus tag bits | A stale handle or one from another manager is not undefined behaviour, but it can silently name a different node. |
| Complement bit in the pointer | Bit 0 of the handle: `not` 169, `regular` 183, `complement` 190, `is_complement` 197 | `not` toggles the bit, `complement` sets it. Mixing them up was P-01. |
| `malloc`ed node chunks | One `Vec` of nodes. New nodes are cut from it in chunks, in C's order. | Growing the `Vec` moves it, so the code copies fields or re-indexes instead of keeping references. |
| `NULL` and the end-of-chain sentinel | Both are handle 0, arena slot 0 | A chain ends at `DdNode::NULL`. No real node may use slot 0. |
| Pointer order (`f < g`, sorted chains) | Handle order | Argument order can differ from C, so computed-table hits can differ. Results must not. |
| Pointer hash | Hash of `ptr()` (line 232), a 64-bit number made from the handle | Chain contents differ from C; key counts must not. |
| `union { value; kids }` | `DdNodeData` 265-286. A constant's `f64` bits are stored in the `t` and `e` fields. | Reading `t`/`e` of a constant gives garbage, not a crash. Look for a missing constant check. |
| `cuddSatInc`, `cuddSatDec` | `cudd_ref` 569-572, `cudd_deref` 576-579 | **Not saturating.** Both wrap at 2^32, as 64-bit C does (`cuddInt.h:907-928`). |
| Function pointer as cache key | `CacheOp` tag (`cache.rs:23-183`) | One tag per C function. Two operations that share a tag would read each other's results. |
| 32-byte cache entry | 16-byte `DdCache` 293-298 with 32-bit keys | This is why the arena is capped at 2^28 nodes (`DD_MAX_ARENA_NODES`, line 110). |
| Returned `NULL` | `None` | The reason is in `error_code` or `reordered`. |
| `malloc` failure | Arena cap, or a test-only hook. Real memory exhaustion usually aborts the process. | Large tables use `try_reserve_exact` instead (P-17, P-30). |
| `sizeof` in memory accounting | C's sizes as constants, lines 118-123 | `read_memory_in_use` reports C's sizes, not what Rust really uses. |
| `cuddT(f)` on a pointer | `self.cudd_t(f)` 539-553, or direct indexing `self.nodes[f.idx()]` | `idx()` drops the complement bit silently, so a missing `Cudd_Regular` doesn't show. |

**The retry loop.** When automatic reordering runs inside an operation, `reordered` is set to 1, the recursion returns
`None`, and the public wrapper starts again. This is the same as in C. Example: `bdd_and`, `bdd_ite.rs:215-226`. Two
things can go wrong: a wrapper without the loop, or a recursive function that returns early without releasing its
intermediate results.

**The death row.** `delayed_deref_bdd` (`refs.rs:144-186`) puts a reference in a queue instead of releasing it at once.
The count stays one too high until the entry leaves the queue. Garbage collection and reordering must empty the queue
first (`cudd_clear_death_row`, `refs.rs:445-455`).

**Dead nodes.** A node whose count drops to 0 stays in the unique table and is counted in `dead`. A later lookup can
bring it back ("reclaim"). Only garbage collection frees it.

## 3. The core, part by part

### 3.1 Unique table and node allocation

| Rust (`table.rs`) | Lines | C (`cuddTable.c`) | Lines |
|---|---|---|---|
| `cudd_alloc_node` to `cudd_alloc_node_refill` | 88-172 | `cuddAllocNode` | 224-328 |
| `find_insertion_point` | 632-645 | (inline in `cuddUniqueInter`) | |
| `cudd_unique_inter` | 657-725 | `cuddUniqueInter` | 1117-1313 |
| `unique_inter_give_up` to `unique_inter_make_room` (4 slow paths) | 734-806 | (same) | |
| `cudd_unique_const` | 937-1000 | `cuddUniqueConst` | 1508-1582 |
| `cudd_rehash` | 1005-1117 | `cuddRehash` | 1594-1752 |
| `cudd_insert_subtables` | 1209-1370 | `cuddInsertSubtables` | 1856-2157 |
| `cudd_destroy_subtables` | 1377-1486 | `cuddDestroySubtables` | 2175-2289 |
| `dd_resize_table` | 1645-1760 | `ddResizeTable` | 2589-2818 |

**Invariants to check**
- No two nodes of a subtable have the same (T, E). `find_insertion_point` must stop at the right place in every chain.
- Chains are sorted by T, then E, in descending handle order. Every function that links a node must keep this,
  for example `cudd_rehash` and `cudd_swap_in_place` (§3.4).
- T is never complemented, and T and E lie strictly below the node. `cudd_unique_inter` doesn't check this; the callers
  must guarantee it.
- A new node adds one reference to T and to E, and one to `keys`, exactly once on every path.
- If the lookup finds a dead node, the node is reclaimed before it is returned.

**Where the port deviates, or once had a bug**
- `cudd_unique_inter` may run garbage collection or grow the table between the search and the insertion. The insertion
  point is then out of date and is searched again (lines 690-695 and 702-705). Check that no other path skips this.
- C's debug-only checks (`DD_DEBUG`) of levels and of chain order (`cuddCheckCollisionOrdering`,
  `cuddTable.c:3155-3181`) are not ported.
- P-17: `dd_resize_table` aborted where C returns an error. `reserve_tables` (`table.rs:1765-1775`) now allocates first.
  P-30 was the same kind of bug for other large allocations.
- `cudd_unique_const` counts the key before it allocates, so a failure leaves the count too high. C does this too (CD-003).

**Tests that cover it**

| Test file | Functions | Command (from `cudd-rs/`) |
|---|---|---|
| `cudd/tests/oracle_bdd_ite.rs` | `constants_and_vars_are_canonical`, `rebuild_after_gc_gives_same_handles_semantics` | `cargo test -p cudd-rs --test oracle_bdd_ite` |
| `cudd/tests/oracle_v_gaps.rs` | `destroy_subtables_releases_projection_functions` | `cargo test -p cudd-rs --test oracle_v_gaps` |
| `cudd/src/cudd/table.rs` | `arena_limit_is_a_failed_alloc` | `cargo test -p cudd-rs --lib arena_limit_is_a_failed_alloc` |
| `difftest/tests/audit_core_c2.rs` | `rehash_insert_subtables_resize_strict`, `constant_table_rehash_and_gc`, `insert_then_destroy_subtables` | `cargo test -p difftest --test audit_core_c2` |
| `difftest/tests/audit_core.rs` | `audit_table_growth`, `audit_small_max_memory`, `audit_max_live` | `cargo test -p difftest --test audit_core` |
| `difftest/tests/fault_injection.rs` | `out_of_nodes_at_every_allocation_matches_c`, `max_memory_exceeded_matches_c` | `cargo test -p difftest --test fault_injection` |

**Not covered**
- `debug_check` (`check.rs:22-249`) doesn't notice an unsorted chain or a duplicate (T, E), and C's `Cudd_DebugCheck` has
  the same gap. Many tests end with it. The test `core_spec` does check both, after every step, for the core operations.
- The proof about insertion (`verif-deduct/src/unique.rs`) covers a copy of `find_insertion_point` for one
  well-formed chain. That the table as a whole holds no duplicates is **not proven**.
- Most random runs use at most 20 variables. P-12 changed only the size of large tables, and small runs missed it.
- The 2^28-node limit is tested with an artificially lowered cap, not with 268 million nodes.

### 3.2 ITE, And and the computed table

| Rust (`bdd_ite.rs`) | Lines | C (`cuddBddIte.c`) | Lines |
|---|---|---|---|
| `bdd_ite` | 33-44 | `Cudd_bddIte` | 103-121 |
| `bdd_and` | 215-226 | `Cudd_bddAnd` | 313-330 |
| `bdd_leq` | 441-530 | `Cudd_bddLeq` | 619-698 |
| `cudd_bdd_ite_recur` | 542-681 | `cuddBddIteRecur` | 715-841 |
| `cudd_bdd_and_recur` | 806-930 | `cuddBddAndRecur` | 969-1084 |
| `cudd_bdd_xor_recur` | 935-1048 | `cuddBddXorRecur` | 1099-1203 |
| `bdd_var_to_canonical` | 1060-1139 | `bddVarToCanonical` | 1256-1340 |
| `bdd_var_to_canonical_simple` | 1147-1188 | `bddVarToCanonicalSimple` | 1357-1406 |
| `bdd_var_to_const` | 1193-1211 | `bddVarToConst` | 1222-1243 |

| Rust (`cache.rs`) | Lines | C (`cuddCache.c`) | Lines |
|---|---|---|---|
| `h` (the key of a `CacheOp` tag) | 199-201 | (function address) | |
| `cudd_cache_insert` | 260-275 | `cuddCacheInsert` | 189-220 |
| `cudd_cache_insert2` | 281-294 | `cuddCacheInsert2` | 232-259 |
| `cudd_cache_lookup` | 330-349 | `cuddCacheLookup` | 311-357 |
| `cudd_cache_lookup2` | 380-395 | `cuddCacheLookup2` | 431-470 |
| `cudd_cache_resize` | 517-549 | `cuddCacheResize` | 834-935 |

**Invariants to check**
- Each terminal case is a correct Boolean identity. Work through the complemented variants by hand.
- `bdd_var_to_canonical` must preserve `ite(f,g,h)`, up to the returned complement flag, and leave f and g regular.
- The first argument of `cudd_unique_inter` (T) is made regular first, and the complement is moved to the result.
- Every `None` exit releases what was built before it, and every intermediate result is referenced while the next one
  is computed.
- Insert and lookup of one operation use the same tag and the same operand order.
- A cache hit on a dead result reclaims it before returning it.

**Where the port deviates, or once had a bug**
- P-05: tags lay so close together that different keys always shared a cache slot. The results stayed right, but node
  counts drifted from C. The fix is the spacing in `CacheOp::h`.
- P-09: `add_apply` (not in this file) gave wrong ADDs when an operator failed in a terminal case during reordering. It
  shows what a mishandled `None` can do.
- Three-operand entries are told apart from two-operand ones by bit 1 of the first key. Check that no plain handle can
  have that bit set.
- `cudd_cache_lookup2_zdd` (`cache.rs:426-441`) doesn't reclaim `DD_NON_CONSTANT`. C would dereference an invalid
  pointer there.

**Tests that cover it**

| Test file | Functions | Command (from `cudd-rs/`) |
|---|---|---|
| `cudd/tests/oracle_bdd_ite.rs` | `random_formulas_no_gc`, `random_formulas_with_gc_cycles` | `cargo test -p cudd-rs --test oracle_bdd_ite` |
| `cudd/tests/oracle_g1a.rs` | `exhaustive3_identity_order`, `exhaustive3_reversed_order`, `exhaustive3_mixed_order`, `limit_variants_fail_and_recover` | `cargo test -p cudd-rs --test oracle_g1a` |
| `cudd/tests/oracle_mutation_gaps.rs` | `ops_retry_after_forced_reordering`, `cache_grows_under_hits`, `repeated_call_is_a_cache_hit` | `cargo test -p cudd-rs --test oracle_mutation_gaps` |
| `cudd/tests/oracle_v_gaps.rs` | `cache_contract_more_ops`, `cache_normalisation_contract` | `cargo test -p cudd-rs --test oracle_v_gaps` |
| `difftest/tests/audit_core_c2.rs` | `terminal_cases_all_complement_combinations`, `auto_reordering_inside_recursions` | `cargo test -p difftest --test audit_core_c2` |
| `difftest/tests/lockstep.rs` | `lockstep_seeds`, `lockstep_20_vars_sampled` | `cargo test -p difftest --test lockstep` |

**Not covered**
- The random core runs (`lockstep.rs`) never reorder variables. Reordering inside an operation has its own, smaller tests.
- C's cache hits depend on memory addresses. Some test suites therefore stop comparing key and dead counts once cache
  statistics differ, and check only leaks, size and variable order. A bug visible only in that window could hide.
- A missing cache insert changes speed, not results. Only the listed `cache_*` and `repeated_call_*` tests look for it.
- The Verus proofs cover copies of the terminal cases and of the normalisation (`verif-deduct/src/ite.rs`). They
  assume that the rest of each function is right.

### 3.3 Reference counting and garbage collection

| Rust (`refs.rs`) | Lines | C (`cuddRef.c`) | Lines |
|---|---|---|---|
| `recursive_deref` to `recursive_deref_dies` | 38-88 | `Cudd_RecursiveDeref` | 119-162 |
| `iter_deref_bdd` to `iter_deref_bdd_dies` | 96-138 | `Cudd_IterDerefBdd` | 180-218 |
| `delayed_deref_bdd` | 144-186 | `Cudd_DelayedDerefBdd` | 236-331 |
| `check_zero_ref` | 257-342 | `Cudd_CheckZeroRef` | 424-523 |
| `cudd_reclaim` | 350-390 | `cuddReclaim` | 539-579 |
| `cudd_clear_death_row` | 445-455 | `cuddClearDeathRow` | 674-694 |

| Rust (`table.rs`) | Lines | C (`cuddTable.c`) | Lines |
|---|---|---|---|
| `cudd_garbage_collect` | 410-550 | `cuddGarbageCollect` | 735-1012 |
| `gc_sweep_list` | 556-580 | (loop inside `cuddGarbageCollect`) | |

**Invariants to check**
- `dead` equals the number of nodes with count 0, in total and for each subtable.
- When a node dies, its children lose one reference each. When it is reclaimed, they get it back. The two walks must be
  exact opposites: compare `recursive_deref_dies` with `cudd_reclaim`.
- Garbage collection clears every place that can still name a freed node: the computed table (`table.rs:446-466`), the
  local caches (`cudd_local_cache_clear_dead`, `lcache.rs:572-587`) and the death row. Can you find another one? Since
  slots are reused, a missed place gives a wrong function, not a crash.
- The free list is rebuilt in C's order (`table.rs:520-541`), so later nodes get the same relative order as in C.

**Where the port deviates, or once had a bug**
- P-13: hooks ran over a copy of the hook list, while C walks the live list (`run_hooks`, `api.rs:42-55`).
- P-15: the object layer released a node before it applied queued references (§4).
- A garbage collection can return early, for example when a hook refuses it. Dead nodes then remain, and reordering
  goes on anyway. C does the same (CD-087).
- Where C aborts on a wrong count, `dd_report_ref_mess` (`table.rs:1836-1849`) panics.
- `recursive_deref` on a node whose count is already 0 corrupts the counts silently, as in C.

**Tests that cover it**

| Test file | Functions | Command (from `cudd-rs/`) |
|---|---|---|
| `cudd/tests/oracle_bdd_ite.rs` | `random_formulas_with_gc_cycles`, `rebuild_after_gc_gives_same_handles_semantics` | `cargo test -p cudd-rs --test oracle_bdd_ite` |
| `cudd/tests/oracle_v_gaps.rs` | `pre_gc_hook_returning_one_lets_collection_run` | `cargo test -p cudd-rs --test oracle_v_gaps` |
| `cudd/tests/hook_traversal.rs` | `hook_added_during_traversal_runs_in_it`, `hook_removed_during_traversal_does_not_run` | `cargo test -p cudd-rs --test hook_traversal` |
| `difftest/tests/audit_core_c2.rs` | `reclaim_through_unique_table_and_cache`, `gc_during_recursion` | `cargo test -p difftest --test audit_core_c2` |
| `difftest/tests/audit_core.rs` | `audit_gc_disabled_and_count_dead` | `cargo test -p difftest --test audit_core` |
| `difftest/tests/stress_hooks.rs` | `hook_list_fuzz`, `c_bug_gc_veto_inside_reordering` | `cargo test -p difftest --test stress_hooks` |

**Not covered**
- That garbage collection never frees a node in use is tested, **not proven**.
- A count that wraps at 2^32 is not tested.
- A leak that C has too looks like a match. The oracle tests check for zero references on their own, but only for the
  operations they call.

### 3.4 Variable swap and sifting

| Rust (`reorder.rs`) | Lines | C (`cuddReorder.c`) | Lines |
|---|---|---|---|
| `find_link` to `chain_link` (3 list helpers) | 86-137 | (inline loops in `cuddSwapInPlace`) | |
| `reduce_heap` | 237-318 | `Cudd_ReduceHeap` | 126-273 |
| `cudd_dynamic_alloc_node` to `dynamic_alloc_new_chunk` | 382-430 | `cuddDynamicAllocNode` | 360-435 |
| `cudd_sifting` | 452-490 | `cuddSifting` | 456-534 |
| `cudd_swap_in_place` | 593-946 | `cuddSwapInPlace` | 708-1169 |
| `swap_out_of_mem` | 951-957 | (label `cuddSwapOutOfMem`) | |
| `dd_sifting_aux` | 1101-1186 | `ddSiftingAux` | 1435-1528 |
| `dd_sifting_up` | 1194-1247 | `ddSiftingUp` | 1542-1627 |
| `dd_sifting_down` | 1255-1303 | `ddSiftingDown` | 1641-1717 |
| `dd_sifting_backward` | 1310-1329 | `ddSiftingBackward` | 1732-1755 |
| `dd_reorder_preprocess` | 1340-1363 | `ddReorderPreprocess` | 1771-1797 |

| Rust (`interact.rs`) | Lines | C (`cuddInteract.c`) | Lines |
|---|---|---|---|
| `cudd_test_interact` | 39-52 | `cuddTestInteract` | 164-190 |
| `cudd_init_interact` | 59-100 | `cuddInitInteract` | 209-270 |

`cudd_swap_in_place` is easier to read in pieces:

| Lines | Step |
|---|---|
| 621-623 | if the two variables don't interact, no node changes: go to the last step |
| 643-703 | split the upper level into nodes that stay and nodes that must be rewritten |
| 704-742 | resize the upper table |
| 750-860 | give each rewritten node its new children |
| 866-900 | free lower nodes that nobody uses any more |
| 907-945 | swap the subtable fields and permutations, update `keys` |

**Invariants to check**
- A handle denotes the same function before and after a swap. The node is rewritten; it doesn't move.
- The new T child stays regular (the new children are built in lines 750-860).
- After a swap, `perm` and `invperm` are inverse to each other, and `keys` and `isolated` are right. Sifting decides by
  `keys - isolated`, so an error here gives worse orders, not wrong functions.
- No dead nodes exist when sifting starts, and the computed table has been emptied (`dd_reorder_preprocess`).
- In `dd_sifting_up` and `dd_sifting_down`, compare every lower-bound update and every `<` or `<=` with C.

**Where the port deviates, or once had a bug**
- The swap takes both node lists out of the manager (`std::mem::take`) and puts them back at the end. An early return
  must put them back too. A panic in between would lose them.
- **Out of memory during a swap** leaves the tables half swapped. C does too (CD-088). Only the return value and error
  code are meaningful afterwards. If the upper table was already resized, `swap_out_of_mem` also puts back a list that
  doesn't match the stored `slots` and `shift`, so using the manager again may panic. (Found by reading, not run; C
  keeps a pointer to freed memory in this case.) It can be reached through the arena
  cap.
- P-02 and P-07: unfinished stubs reported success, so "reordering" did nothing. Both are replaced by real code.
- P-12: `cudd_window_reorder` (`window.rs:96-112`) ran a second pass that C has only in debug builds.
- P-18, P-20 and P-21: edge cases in grouping (`make_tree_node`, `group.rs:60-103`) and in windows of one level
  (`dd_window_conv2`, `window.rs:157-206`).

**Tests that cover it**

| Test file | Functions | Command (from `cudd-rs/`) |
|---|---|---|
| `cudd/tests/oracle_g2.rs` | `methods_preserve_functions`, `shuffle_heap_all_permutations_and_exact_optimum`, `groups_stay_contiguous`, `automatic_reordering` | `cargo test -p cudd-rs --test oracle_g2` |
| `difftest/tests/reorder_g2.rs` | `sift`, `sift_converge`, `sift_parameters`, `autodyn_sift`, `window` | `cargo test -p difftest --test reorder_g2` |
| `difftest/tests/audit_core_c2.rs` | `swap_in_place_after_deaths` | `cargo test -p difftest --test audit_core_c2` |
| `difftest/tests/audit_reorder.rs` | `extreme_parameters_all_methods`, `termination_callback_at_every_poll`, `one_level_partial_group` | `cargo test -p difftest --test audit_reorder` |
| `difftest/tests/window_conv_mult.rs` | `window_conv_on_multiplier` | `cargo test -p difftest --test window_conv_mult` |
| `difftest/tests/fault_injection.rs` | `reordering_out_of_memory` | `cargo test -p difftest --test fault_injection` |

**Not covered**
- Oracle tests can't tell a good order from a bad one: in the mutation study they caught 46% of the reordering mutants,
  the comparison with C 88% (VERIFICATION.md §b.1). For heuristics, C is the only strong check.
- `reordering_out_of_memory` runs only the Rust side. After a failure inside a swap it checks the return value and error
  code, not the tables.
- Some settings loop forever in C and in the port (CD-085, CD-089, CD-130). The tests skip them.
- Nothing about reordering is proven.

## 4. The object layer

Most users will use `cudd::obj` (`Cudd`, `Bdd`, `Add`, `Zdd`), which counts references for them. In the C-style layer,
counting is the user's job, as in C. The rules are in `cudd/src/obj/mod.rs`. This section gives function names only, because
the layer changed recently (`journal/objapi.md`).

### 4.1 Ownership rules

- All handles of one manager share a `Capsule` (`Rc`), which holds the manager in a `RefCell`. The manager is freed when
  its last handle is dropped. Handles can't be sent to another thread.
- `with` borrows the manager, applies the queued count changes, then runs one operation. It panics if the manager is
  already borrowed.
- `manager` gives the user direct access to the C-style layer for as long as the borrow lives.
- While the manager is borrowed, a handle that is cloned (`ref_copy`) or dropped (`deref_node`) can't change the count at
  once. The change goes into the `pending` queue, and `apply_pending` runs the queue in order at the next access.
- `deref_node` must apply the queue **before** its own release. The wrong order was P-15.
- `ref_node` takes the reference for a new result. `check_same` and `assert_same` reject operands of another manager.

### 4.2 Questions to ask

1. Is every result referenced before anything else can release nodes? It was not until 2026-12-23: a callback that
   dropped the last handle of the result during the operation broke the counts (P-32, found while writing this guide).
   Now the operation and the reference share one borrow. Is there another way to release a node too early?
2. What can safe code break through `manager`? It can release a reference it doesn't own, or replace the whole manager
   with `std::mem::replace`. That isn't undefined behaviour, but results can be silently wrong. Is that documented
   clearly enough?
3. `from_node` and `from_referenced` trust the caller to pass a node of the right manager. Is that acceptable?
4. If an operation panics halfway, the manager can still be used afterwards. Can it be inconsistent?
5. The error code is now cleared before each operation that can fail. Can `error_from_code` still report an old error?
6. Which operations does C get wrong for arguments that the types allow, or when a reordering starts inside? The layer
   rejects or repairs the known ones (P-33, P-34, CD-065, CD-164, CD-166). Which are missing? One is known and open: after
   linear sifting, operations with a variable argument return wrong results without an error (CD-086).

**Tests:** `cargo test -p cudd-rs --test obj_refcount` (for example `drop_while_manager_is_borrowed_is_deferred`,
`clone_while_manager_is_borrowed_is_deferred`, `bdd_random_sequences_balance_refcounts`), `--test panic_regress`
(`queued_ref_runs_before_a_later_drop`, for P-15), `--test obj_audit6` (`exact_refcounts_random_sequences`) and
`--test fuzz_obj` (`fuzz_obj_api`).

**Not covered:** this layer is never run step by step against C++. The mutation study didn't cover it.
`obj_audit6.rs` ignores one test, for a leak in C's `Cudd_SolveEqn` that the port keeps.

### 4.3 Optional: the `unsafe` code

The library crate has no `unsafe`. The C-ABI library `capi/` does. Tests, valgrind and an audit covered it, but no proof.
- `capi/src/ffi.rs` holds the helpers that dereference C pointers. Start with `node_out`, `node_in`, `mgr`, `mgr_free`,
  `nodes_in`, `arr_in` and `arr_out`. For each array, ask where its length comes from.
- `capi/src/manual.rs` holds the hand-written exports. `generated.rs` (2,791 lines) is repetitive, so sampling is enough.
- P-26 was a heap overflow here that left all outputs identical. P-27 was state that survived `Cudd_Quit`.
- The header of `capi/src/lib.rs` admits one formal violation of Rust's aliasing rules: a C termination callback that
  calls back into the library.
- Checks: `capi/ctests/run_diff.sh` compares output with C, and `capi/ctests/run_valgrind.sh` checks memory. They cover
  only the paths of eight small C programs.

## 5. README claims worth challenging

Claims are from the main `README.md` at the repository root.

| Claim | Evidence | How to check it yourself |
|---|---|---|
| The library has no `unsafe` and no dependencies, so no undefined behaviour | `cudd/src/lib.rs:231`, `cudd/Cargo.toml` | Search `cudd/src` for `unsafe`; run `cargo tree -p cudd-rs -e normal`. The claim rests on the compiler and standard library, and "no undefined behaviour" doesn't mean "no wrong results". |
| Same node counts, orders and counters as C | `difftest/`, VERIFICATION.md §b.1 | Run `difftest` with your own salt. Then break something on purpose (say, one comparison in `dd_sifting_up`) and see whether a test fails. Read `run` in `difftest/src/lib.rs` to see what is compared. |
| Functions carry their C names | `api/coverage.py`, `api/api_map.csv` | The README itself gives 1,606 of 1,672 rows. Pick 20 names from `cudd.h` and search for them. |
| 468 of 468 `cudd.h` functions exported | `capi/src/`, VERIFICATION.md §b.4 | Compare `nm` on the built library with the names in `cudd.h`. Exported isn't the same as fully supported: some functions abort with a message (README, "What drop-in means"). |
| Speed 0.95 of C, 11–45% less memory | `bench/RESULTS.md` | Run `bench/` yourself ("Reproducing" in that file). The authors chose the workloads. |
| Golden outputs match | VERIFICATION.md §b.3 | Run `cargo test -p ctests --test golden`, and read which lines the filters drop or rename before comparing. |
| 34 port bugs found, all fixed | VERIFICATION.md §c | Pick three, undo each fix locally, and check that a test fails. The number counts bugs that were found, not bugs that exist. |
| Mutation tests kill every non-equivalent mutant that was run | `verif/MUTATION_REPORT.md` | Agents judged which mutants are "equivalent": re-judge a few of the 18 survivors of round 1 and the 16 of round 2. No mutants in dddmp or the obj layer, and only retry loops in the approximation code. |
| Formal proofs: 287 Verus conditions, Kani harnesses | `verif-deduct/REPORT.md`, `verif/REPORT.md` | Verus checked **copies** of small functions; the Kani harnesses also cover small functions, and those that compare with C hold only within bounds. Nothing is proven about the manager as a whole. Run `python3 -I verif-deduct/check_sync.py` to compare copies and source, and read the `requires` lines for hidden assumptions. |
| Line-by-line audits of everything | VERIFICATION.md §b.11 | AI agents of one model family did them. Your review is the first independent one. |
| 163 defects in C CUDD, 157 verified | `C_DEFECTS.md`, `C_DEFECTS_R2.md`, `c_defects/repro/` | Run a few reproducers against your own C build, and judge whether each is a defect or a misuse of the API. None has been reported to the maintainers yet, so none is confirmed by them. |

The README also states limits: "This is extensive testing, not a proof" and "Equal to C is not correct". Check whether
its other claims respect them.

## 6. Recording findings

Write down each finding, even if you are unsure. "I couldn't convince myself that this is right" is useful too. Also log
the line ranges where you found **no** problem, and whether you read them line by line or skimmed them. Without that,
nobody knows what has been reviewed.

```text
Title:
Rust:        cudd/src/cudd/<file>.rs:<line>   (function)
C:           src_c/cudd/<file>.c:<line>       (function), or "no counterpart"
Commit:      <output of: git rev-parse --short HEAD>
What's wrong:
Expected:    (C's behaviour, the documentation, or a mathematical argument)
Severity:    high | medium | low | question
Same in C?:  yes | no | not checked
Reproduce:   (test name and salt, a short program, or "by reading only")
```

Severity: **high** = wrong result, corrupted counts or memory error in normal use; **medium** = the same in unusual use,
a panic or hang on valid input, or another difference from C; **low** = only after out-of-memory or misuse, or a
misleading comment; **question** = you can't tell.

If C has the same problem, look for it in `C_DEFECTS.md` first. If it isn't there, it is a new finding about CUDD
itself. The port usually keeps C's behaviour in that case and documents it.
