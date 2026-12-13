# Core API for later work packages (P0-core)

The full contract is `../DESIGN.md`. This file lists the concrete core signatures and
the conventions that every package built on the core must follow. All items live in
`cudd/src/cudd/`. "Internal" means `pub(crate)`.

## Changes

- 2026-12-13 (PERF, additive for callers that use the accessors):
  - Handle layout: `DdNode.0` is now the pseudo address `index << 4 | complement`
    (was `index << 1 | complement`), so `ptr()` is free. Order (`<`) and all
    accessor results are unchanged. Code that stores its own integers in a
    `DdNode` (`DdNode(x)` / `.0`, e.g. dddmp's ids in `next`) is unaffected.
  - The node arena is limited to `DD_MAX_ARENA_NODES` = 2^28 nodes; beyond that
    `cuddAllocNode` and `cuddDynamicAllocNode` take C's failed-ALLOC path
    (`CUDD_MEMORY_OUT`).
  - `DdCache` keys are `u32` (`uptr` of the pseudo pointers); code outside
    `cache.rs` should not touch cache entries.

- 2026-12-13 (`trans-v2-corefix1`, behaviour fix, no signature change): a timeout handler
  may call `register_timeout_handler` while it runs (e.g. `None` to unregister itself, or
  another handler), and that registration now sticks as in C; before, the running handler
  was put back whenever the slot was empty. While a handler runs,
  `read_timeout_handler()` returns `None`.
- 2026-12-13 (merge of P0-support into `trans-v2-core`; all additive, nothing renamed):
  - Crate layout: `crate::{st, mtr, epd, util}` are top-level modules; `apa.rs` moved
    into `crate::cudd` (`crate::cudd::apa`). Note `crate::util` (support: cfmt, qsort,
    cpu time) vs `crate::cudd::util` (cuddUtil.c).
  - `impl StKeyBits for DdNode` (`st_ptrhash` sees `n.ptr()`), so
    `StTable<DdNode, V>::new_ptr()` works. Iteration order of such tables differs
    from C (PROGRESS.md, Design issues).
  - `impl ApaDdView for DdManager` (`cudd/apa_dd.rs`) and wrappers
    `dd.apa_count_minterm(f, nvars)`, `dd.apa_print_minterm(fp, f, nvars)`,
    `dd.apa_print_minterm_exp(fp, f, nvars, prec)`, `dd.apa_print_density(fp, f, nvars)`.
  - Manager fields `mtr: MtrArena`, `tree: Option<MtrNode>`, `tree_z: Option<MtrNode>`
    (internal) and public `read_tree`, `set_tree(Option<MtrNode>)`, `free_tree`,
    `mtr()`, `mtr_mut()`. Trees given to `set_tree` must be built in `dd.mtr_mut()`.
    `cuddInsertSubtables`/`ddResizeTable` now update `tree` as in C. **G2/G4: do not
    add your own tree fields; use these.** `Cudd_ReadZddTree/SetZddTree/FreeZddTree`,
    `Cudd_zddVarsFromBddVars` and `addMultiplicityGroups` are still G4's.
  - `print_grouped_order` (api.rs) now has its tree branch (`Mtr_PrintGroupedOrder`).
  - New internal: `cudd_print_var_groups(root, zdd, silent)` (check.rs),
    `cudd_collect_nodes(f, &mut StTable<DdNode, V>)` and `cudd_st_countfree` (util.rs).
    New public: `install_out_of_memory_handler` (free fn in api.rs),
    `estimate_cofactor`, `node_ref_count`.
  - Printing: `port_util::{fmt_g, fmt_g_space, fmt_g_left9}` now delegate to
    `crate::util::cfmt`; new code should call `crate::util::cfmt::{fmt_e, fmt_f, fmt_g,
    fmt_g6}` directly for every `%e/%f/%g`. Use `crate::util::util_qsort` wherever C
    calls `util_qsort`. `port_util::util_cpu_time()` (`u64`) wraps
    `crate::util::util_cpu_time`.

## Handles and nodes (`cudd_int.rs`)

- `pub struct DdNode(pub(crate) u32)` stands for C's `DdNode *`. Bit 0 is the complement
  bit; bits 4.. are the arena index (bits 1..3 are zero; since PERF, see Changes). Use
  `idx()`/`from_idx()`/`ptr()`, never `.0 >> 1`. It is `Copy + Eq + Ord + Hash`, and `<` replaces
  pointer comparison.
  - `n.not()`, `n.not_cond(bool)`, `n.regular()`, `n.complement()`, `n.is_complement()`.
    `Cudd_Complement` *sets* the bit (`complement()`), `Cudd_Not` *toggles* it (`not()`);
    do not mix them up (difftest caught this once).
  - `dd.node_ref_count(n)` reads `Cudd_Regular(n)->ref` (C apps read the field directly).
  - Internal: `DdNode::NULL` (C `NULL`, also the unique-table sentinel), `n.is_null()`,
    `n.idx()`, `n.ptr()` (pseudo address `idx<<4 | c`, used for hashing).
  - `DD_NON_CONSTANT == DdNode(1)`.
- Internal node accessors on `DdManager`. Each takes an edge and ignores its complement
  bit.
  - `cudd_t(n)`, `cudd_e(n)` (`cuddT`, `cuddE`), `cudd_v(n)` (`cuddV`),
    `index_of(n)` (`n->index`), `is_constant_int(n)` (`cuddIsConstant`).
  - `node(n) -> &DdNodeData` and `node_mut(n)`. Their fields are `index`, `ref_`,
    `next`, `t`, `e`.
  - `cudd_i(index) -> i32` and `cudd_iz(index)` (`cuddI`, `cuddIZ`).
  - `perm`, `invperm`, `perm_z`, `invperm_z` are `Vec<i32>` fields; `vars` is
    `Vec<DdNode>`; `univ` is `Option<Vec<DdNode>>`.
  - `dd_one()` (`DD_ONE`), `dd_zero()` (`DD_ZERO`, the ADD zero). The BDD logical zero
    is `dd_one().not()`. Also the fields `plusinfinity`, `minusinfinity` and
    `background`.
- Public accessors (`api.rs`):
  - `t(n)`, `e(n)`, `v(n)`, `node_read_index(n)`, `is_constant(n)`,
    `is_non_constant(n)`.
  - `read_one`, `read_zero`, `read_logic_zero`, `read_zdd_one(i)`, `read_size`,
    `read_zdd_size`, `read_perm(i)`, `read_inv_perm(i)`, `read_perm_zdd`,
    `read_inv_perm_zdd`, `read_vars(i)`.
  - `read_keys`, `read_dead`, `read_node_count`, `zdd_read_node_count`,
    `read_error_code`, `clear_error_code`.
  - The rest of the `read_*`/`set_*` functions of cuddAPI.c.

## Manager and unique table (`init.rs`, `table.rs`)

- `DdManager::init(num_vars, num_vars_z, num_slots, cache_size, max_memory) -> Option<DdManager>`.
  `Cudd_Quit` is `Drop` (or `dd.quit()`).
- Internal unique-table functions:
  - `cudd_unique_inter(index: i32, t, e) -> Option<DdNode>`. It may trigger GC and auto
    reordering; after a reordering it returns `None` with `reordered == 1`.
  - `cudd_unique_inter_ivo(index, t, e)`.
  - `cudd_unique_inter_zdd(index, t, e)`.
  - `cudd_zdd_get_node(id, t, e)`.
  - `cudd_zdd_get_node_ivo` has a signature only; G4 supplies the body.
  - `cudd_unique_const(value: f64)`.
  - `cudd_alloc_node`.
- Other internal table functions:
  - `cudd_garbage_collect(clear_cache: i32) -> i32` (the public form is
    `garbage_collect()`).
  - `cudd_rehash`, `cudd_shrink_subtable`, `cudd_insert_subtables`,
    `cudd_destroy_subtables`, `cudd_resize_table_zdd`, `cudd_slow_table_growth`.
- Variables: `bdd_new_var`, `bdd_new_var_at_level`, `bdd_ith_var(i)`, `add_new_var`,
  `add_ith_var`, `zdd_ith_var`, `add_const(c)`.

## Reference counting (`refs.rs`, `cudd_int.rs`)

- Public: `ref_(n)` (`Cudd_Ref`), `deref(n)` (`Cudd_Deref`), `recursive_deref(n)`,
  `iter_deref_bdd(n)`, `delayed_deref_bdd(n)`, `recursive_deref_zdd(n)`.
- Internal macros: `cudd_ref(n)`, `cudd_deref(n)` (`cuddRef`, `cuddDeref`; no
  saturation, exactly as C on 64-bit), and `cudd_reclaim`, `cudd_reclaim_zdd`.

### Convention for intermediates

Use exactly the C pattern:

```rust
let t = self.cudd_xxx_recur(a, b)?;      // NULL -> return None
self.cudd_ref(t);
let e = match self.cudd_xxx_recur(c, d) {
    Some(e) => e,
    None => { self.recursive_deref(t); return None; }   // or iter_deref_bdd, as in C
};
self.cudd_ref(e);
let r = if t == e { t } else {
    match self.cudd_unique_inter(index as i32, t, e) {
        Some(r) => r,
        None => { self.recursive_deref(t); self.recursive_deref(e); return None; }
    }
};
self.cudd_deref(t);
self.cudd_deref(e);
```

Keep the C choice between `Cudd_RecursiveDeref` and `Cudd_IterDerefBdd`, and keep the C
canonical-form handling (complemented `t`: build `!unique(!t, !e)`).

## Computed table (`cache.rs`)

- Three operands, tag scheme exactly as in C:
  - `cudd_cache_lookup(op: u64, f, g, h) -> Option<DdNode>`
  - `cudd_cache_insert(op: u64, f, g, h, data)`
  - `cudd_cache_lookup_zdd`
  - `cudd_constant_lookup`

  `op` is one of the `DD_*_TAG` constants in `cudd_int.rs`, with the same values as
  cuddInt.h. Tags for 3-operand operators that are not in cuddInt.h must follow the C
  encoding (`0x?2 | 0x?6 | 0x?a | 0x?e`).
- Two and one operands:
  - `cudd_cache_lookup2(op: CacheOp, f, g)`, `cudd_cache_insert2(op, f, g, data)`,
    `cudd_cache_lookup2_zdd`.
  - `cudd_cache_lookup1(op, f)`, `cudd_cache_insert1(op, f, data)`,
    `cudd_cache_lookup1_zdd`.
- **Adding a 2-/1-operand tag.** C uses the function pointer (`Cudd_bddAnd`, ...) as the
  key. Add one variant per such C function to `enum CacheOp` in `cache.rs`, named after
  the C function (for example `AddPlus` for `Cudd_addPlus`). Never reuse a variant for a
  different C function. Merge conflicts in this enum are expected; resolve them by
  keeping all variants. Discriminants are assigned implicitly.
- `cudd_cache_flush()`, `cudd_cache_resize()`.

## Retry loop for public wrappers (`bdd_ite.rs` shows examples)

Every public function that calls a recursive procedure keeps the C loop:

```rust
pub fn bdd_and(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
    let mut res;
    loop {
        self.reordered = 0;
        res = self.cudd_bdd_and_recur(f, g);
        if self.reordered != 1 { break; }
    }
    self.timeout_handler_check();   // if (errorCode == CUDD_TIMEOUT_EXPIRED && timeoutHandler) ...
    res
}
```

Recursive procedures call `self.check_whether_to_give_up()` where C has
`checkWhetherToGiveUp(dd)`, and return `None` when it returns true.

## Errors, hooks, callbacks

- `error_code: CuddErrorType`, with the C constants `CUDD_MEMORY_OUT`, ... in `cudd_h.rs`.
- Hooks are `DdHfp = fn(&mut DdManager, &str, usize) -> i32`. These are function
  pointers, not closures, because `Cudd_RemoveHook` and `Cudd_IsInHook` compare hooks by
  identity. The `void *` argument becomes a `usize`.
- The termination callback and the timeout handler are boxed closures (`DdThfp`,
  `DdTohfp`).

## Local hash tables (`lcache.rs`)

- `DdHashTable::cudd_hash_table_init(dd, keysize, init_size)`, `cudd_hash_table_quit(dd)`
  and `cudd_hash_table_generic_quit()`.
- `cudd_hash_table_insert{,1,2,3}(dd, keys.., value, count)`,
  `cudd_hash_table_lookup{,1,2,3}(dd, keys..)` and
  `cudd_hash_table_generic_insert/lookup` (the value is a `usize`).
- Local caches live inside the manager, so that garbage collection can clear them.
  `cudd_local_cache_init(keysize, cache_size, max_cache_size) -> Option<DdLocalCache>`
  returns a `Copy` handle. Then use `cudd_local_cache_insert(cache, &keys, value)`,
  `cudd_local_cache_lookup(cache, &keys) -> Option<DdNode>` and
  `cudd_local_cache_quit(cache)`. Every handle must be quit, like in C, so that the
  `memused` accounting stays right.

## Visited flags

As in C, DFS helpers mark nodes by complementing `next`. Use `dd_clear_flag(f)` (from
`util.rs`) to clear the marks. Such functions take `&mut self`.

## Reordering

`reduce_heap` and `zdd_reduce_heap` are faithful at the top level. The algorithms are
stubs (TODO G2): `cudd_tree_sifting`, `cudd_zdd_tree_sifting` and `cudd_init_interact`
in `reorder.rs` and `zdd_reord.rs`.

## Differential tests (`difftest/`)

`cargo test -p difftest` runs C and Rust in lockstep; `target/release/difftest SEED STEPS
COUNT MAXVARS POOLMAX SLOTS CACHE [-v]` runs longer campaigns (`-v` prints the steps and,
on a scalar mismatch, comparable listings of the first operand on both sides). To test a
new function:

1. declare it in `difftest/src/ffi.rs`;
2. add a variant to `Op` (and to `Op::first_operand`);
3. generate it in `gen_op` (reuse an existing roll with a sub-choice so other ops keep
   their frequencies);
4. implement it in `CSide::apply` and `RSide::apply`. Node results are referenced and
   pushed on the pool; scalars are compared as strings.

Hard counters (keys, dead, slots, GC count, ...) must match after every step. Cache
hits, cache size and memory in use are "soft" counters: they may differ because slots
are hashed from pseudo-addresses (see PROGRESS.md, Deviations).
