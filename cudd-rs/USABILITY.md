# Usability study of `cudd::obj` (V-usable, 2026-12-14)

An agent acting as a new user (knows Rust and BDDs, has never seen this
crate) wrote seven programs against the object layer. It used only what a
user sees: the two READMEs, the rustdoc (`//!`/`///`), and the examples.
Source bodies were read only to confirm a suspected bug. The programs are in
the scratch project `.temp/scratch-usable/src/bin/t*.rs`. Three of them,
reworked, are now examples: `usable_mutex_reach`, `usable_exact_cover` and
`usable_node_limit`.

## Tasks and time to working code

Wall-clock times for an AI reader, from the first look at the relevant docs
to a correct run. Treat them as relative, not as human times. Before the
first task, reading the READMEs, the crate and `obj` overviews and the
method lists took about 2 minutes.

| # | Task | Time | Result | Compiled at first try |
|---|------|------|--------|---|
| 1 | N-queens, N = 8..10 | ~2 min | 92 / 352 / 724 solutions (release: 0.04 s / 0.24 s / 3.5 s) | yes |
| 2 | Reachability: Peterson's mutex, and a 12-bit counter (`and_abstract`, `swap_variables`, fixpoint) | ~2 min | 10 states (matches an explicit-state Python check), mutual exclusion holds; counter 4096 states | yes |
| 3 | ZDD exact cover and k-subsets | ~2 min | Knuth's DLX example: 1 cover; domino tilings 36 (4x4), 6728 (6x6), 12988816 (8x8, 0.34 s); C(20,5) = 15504 | yes |
| 4 | ADD: weighted function (max, min, sum), matrix product, min-plus shortest paths | ~2 min | all entries checked | yes (1 unused-variable warning) |
| 5 | Automatic sifting during task 2 | (inside task 2) | 12-bit counter with split order: T 10237 → 103 nodes (interleaved: 55); peak 58254 → 23506 | yes |
| 6 | dddmp store/load, check equality | ~1 min | text, same manager: same node; binary array by names into a manager with the reverse order; after sifting | yes |
| 7 | Errors: `and_limit`, two managers, bad arguments | ~4 min + 2 min C cross-check | see findings | yes |

The object layer is predictable: all seven programs compiled and gave correct
results at the first attempt. Most of the friction is in areas where the
port keeps C semantics: integer types, unchecked lengths, and the error-code
and limit rules.

## Findings

Class: **doc** = doc fix, **api** = API ergonomics suggestion (not made),
**bug**. "Applied" means a doc fix committed on `trans-v2-usable`.

| ID | Task | Finding | Class | Status |
|----|------|---------|-------|--------|
| F1 | 7 | `and_limit(g, 0)` means *no limit*. The limit is checked only when the free list is empty, and a result in the computed table bypasses it: after `f.and(&g)`, `f.and_limit(&g, 1)` succeeds. The method doc only said "exceeding the limit gives `Err`". The behaviour is identical in C: limits 1, 10, 100, 1000 fail and 100000 succeeds (4019 nodes) in both, checked with a C program | doc | applied (`Bdd::and_limit`) |
| F2 | 7 | The crate docs said that handlers are called before every `Err`. For `TooManyNodes` from DD methods they are not (as in C++, `checkReturnValue` breaks without calling the handler). The doc was wrong | doc | applied (lib.rs, `set_handler`) |
| F3 | 7 | The error code stays set after an `Err`: `read_error_code()` is still `TooManyNodes` after later successful calls, until `clear_error_code()` | api | done in round 4 (each operation starts with a clear code) |
| F4 | 7 | Mixed managers: the named fallible methods (`and`, `leq`, `bdd_compute_cube`) panic instead of returning `Err`, and `<=` panics while `==` returns `false`. The README documents this, but the crate and `obj` docs did not | api + doc | doc applied (obj module "Several managers"); proposed: `Err(InvalidArg)`, `partial_cmp → None` |
| F5 | 7 | Slice lengths are not checked. `permute`, `eval` and `vector_compose` with too few entries, `swap_variables` with `y` shorter than `x`, `bdd_compute_cube` with a short `phase`, and `shuffle_heap` with a short permutation all panic with an internal "index out of bounds" in `cudd/src/cudd/*.rs` (or `obj/bdd.rs:409`). C++ has UB here. The manager stays consistent (`debug_check` passes after the caught panics) | bug (minor) | "Panics" sections applied; proposed: validate in obj → `Err(InvalidArg)` |
| F6 | 3 | `Zdd::count()` returns `Ok(0)` for the 2^40 subsets of 40 elements: it silently wraps `i32`, in debug builds too (C: signed overflow, UB). `count_u64` and `count_double` are correct | bug | doc applied; proposed: `Err`/`None` on overflow, or point users to `count_u64` |
| F7 | 7 | `compose(g, 99)` (index out of range) returns `Err(Unexpected)`, because C returns NULL without setting an error code. `InvalidArg` would be expected | api | proposed |
| F8 | 7 | `count_minterm(-3)` returns 0.0625. Negative `nvars` is accepted (`i32` from C) | api | done in round 4 (`usize`) |
| F9 | 7 | `indices_to_cube(&[0, 99])` silently creates variables 1..99. This is C semantics, but it was undocumented | doc | applied |
| F10 | 3 | There is no obj-level iterator over ZDD members, BDD cubes or minterms. Users must drop to `mgr.manager().zdd_first_path(z.node())`, loop on `is_gen_empty() == 0` (a C `int` bool), and decode `0/1/2` `i32` literals. The `zdd_sets` example does the same | api | proposed |
| F11 | 3 | `zdd_var(i)` is the family of *all subsets containing i*, not `{i}`, and its doc said only "Port of `Cudd::zddVar`". `zdd_one(i)` (a power set) is an unhelpful name | doc + api | doc applied (with a doctest) |
| F12 | 3, 4 | `Bdd` has `Display` (the factored form), but `Zdd` and `Add` have none, and their `Debug` is `Zdd(#7)` | api | proposed |
| F13 | 2 | Counting the states of a set over the current-state variables needs `count_minterm(read_size())` divided by 2^(other vars). `count_minterm`'s doc did not say what `nvars` means | doc + api | doc applied; `count_minterm_over(&vars)` done in round 4 |
| F14 | all | `i32` is used throughout for indices, counts and flags: `bdd_var(i32)`, `change(i32)`, `subset1(i32)`, `read_size() -> i32`, `node_count() -> i32`, `eval(&[i32])`, `phase: Option<&[i32]>`, `pick_one_cube -> Vec<i8>` with 2 meaning don't care. Programs need many `as i32` casts | api | done in round 4 |
| F15 | 2, 5 | Reordering methods are on `cudd::obj::Cudd`, but their argument lives at the crate root (`cudd::CUDD_REORDER_SIFT` or `cudd::CuddReorderingType::Sift`), so programs import from two layers. The `CuddReorderingType` variants are undocumented | api + doc | proposed |
| F16 | 4 | ADD matrix docs were thin. `triangle` and `times_plus` had no description, and the variable roles of `matrix_multiply` were not stated (the `add_matrix` example explains them) | doc | applied |
| F17 | 4 | Building an ADD from a table or closure takes one `add_compute_cube` plus one `ite` per entry. No helper exists | api | done in round 4 (`add_from_fn`, `add_from_matrix`) |
| F18 | 1 | There is no `and_all`/`or_all` (or `Sum`/`Product`-style) over an iterator of BDDs. `fold(mgr.bdd_one(), ...)` works | api | done in round 4 (`bdd_and_all`, `bdd_or_all`) |
| F19 | 1 | BDDs have no exact integer count: `count_minterm` is `f64`, and exact counts go through `apa_count_minterm` → `DdApaNumber`. ZDDs have `count_u64` | api | done in round 4 (`Bdd::count_u64`, `count_u128`) |
| F20 | 6 | dddmp docs and options are good: task 6 worked at the first attempt. Minor: `StoreOptions::var_info` has type `DddmpVarInfoType`, which `cudd::obj` does not re-export | api | proposed (minor) |
| F21 | 2 | `Cudd::with_vars(num_vars, num_vars_z)` and `with_params` (5 positional numbers) are unclear at the call site | api | proposed (minor) |
| F22 | 7 | `Debug` for `Cudd` prints a raw pointer (`Cudd(0x5bde…)`) | api | proposed (minor) |

Positive findings: the operators (`&`, `|`, `^`, `!`, `-`, `&=`, `<=`), `Eq`,
`Hash` and `Debug` on DDs, `Result` returns with `?`, `transfer`, dddmp
`StoreOptions`/`LoadOptions`, and the alias search (typing a C name in the
rustdoc search box) all worked as expected. The doc examples compile.

## Bugs

1. **F6**: `Zdd::count()` silently wraps `i32` and returns a wrong `Ok` value
   (0 for 2^40 sets). Severity: wrong result without error. The workaround is
   `count_u64`/`count_double`.
2. **F5**: unchecked slice lengths in `permute`, `eval`, `vector_compose`,
   `swap_variables`, `bdd_compute_cube` and `shuffle_heap`. They panic with
   internal index-out-of-bounds messages instead of `Err(InvalidArg)` or a
   clear message. Severity: low (C++ has UB here), and now documented under
   "Panics".
3. **F2** (documentation bug): the crate docs promised a handler call that does
   not happen for `TooManyNodes`. Fixed.

No wrong BDD, ZDD or ADD result was found. Every count was checked against
an independent oracle: OEIS values, explicit-state search, or plain Rust
loops.

## Top 10 improvements (ranked)

1. **Iterators in obj**: `Zdd::sets() -> impl Iterator<Item = Vec<u32>>`,
   `Bdd::cubes()` (literals as an enum, not `0/1/2`), and
   `Bdd::minterms(&vars)` (F10, F14).
2. **Validate arguments in obj and return `Err(CuddError::InvalidArg)`**:
   slice lengths, variable indices and negative counts (F5, F7, F8).
3. **Fix `Zdd::count` overflow**: return `Err` on overflow, or document it as
   deprecated in favour of `count_u64` (F6).
4. **Mixed managers as errors**: `Err(InvalidArg)` from the named methods,
   and `partial_cmp` returning `None` instead of panicking (F4).
5. **Reordering types in obj**: re-export `CuddReorderingType` (and
   `DddmpVarInfoType`) from `cudd::obj`, and document the variants (F15, F20).
6. **Rust integer types in obj**: `u32`/`usize` indices and counts, and
   `bool` phases and inputs (`eval(&[bool])`), so that programs need no
   casts (F14).
7. **Counting helpers**: `count_minterm_over(&vars)` and an exact
   `Bdd::count_u64`/`u128` (F13, F19).
8. **`Display` for `Zdd`** (set notation `{{0,1},{2}}`) and for `Add` (F12).
9. **ADD construction helpers**: an ADD from a closure over an assignment, or
   from a matrix with given row and column variables (F17).
10. **Error-code hygiene**: clear the manager's error code at the start of
    each obj call, or offer `last_error()`, so that a stale `TooManyNodes`
    does not linger (F3). Add `and_all`/`or_all` helpers too (F18).

## Doc fixes applied (commits on `trans-v2-usable`)

`Bdd::and_limit` (limit semantics), `Bdd::permute`, `Bdd::eval`,
`Bdd::swap_variables`, `Cudd::shuffle_heap` and `Cudd::bdd_compute_cube`
(Panics sections), `Cudd::zdd_var` (semantics and a doctest),
`Cudd::zdd_one`, `Zdd::count` (overflow), `count_minterm` (meaning of
`nvars`), `Add::matrix_multiply`/`times_plus`/`triangle`,
`Cudd::set_handler`, `Cudd::indices_to_cube`, the crate docs' "Errors"
section, and the obj module docs ("Several managers").

## Implemented (round 2, object layer only)

The manager approved fixes in `cudd::obj`. They may deviate from C/C++ to fix
bugs and UB; the C-style layer is unchanged. Tests: `cudd/tests/obj_usable.rs`
(10 tests; `debug_check` and `check_keys` after every `Err` path), plus
doctests on each new item.

| Finding | Change |
|---------|--------|
| F5, F7 | **Argument checks.** These methods return `Err(CuddError::InvalidArg)` before calling C, instead of panicking with an internal index-out-of-bounds. The error handler is called, and the manager and its error code are unchanged. Methods: `permute` (BDD and ADD: one entry per variable, each a variable index); `eval` (BDD and ADD); `vector_compose`; `non_sim_compose`; `swap_variables` (equal lengths, no constants); `adj_permute_x`, `pick_one_minterm`, `split_set`, `matrix_multiply`/`times_plus`/`triangle` (no constants); `verify_sol`; `shortest_path`/`shortest_length` (weights, support); `bdd_compute_cube`/`add_compute_cube` (`phase` length); `shuffle_heap`/`zdd_shuffle_heap` (a real permutation); `xgty`, `xeqy`, `add_xeqy`, `dxygtdxz`, `dxygtdyz`, `inequality`, `disequality`, `walsh` (slice lengths); `compose` (index range; was `Err(Unexpected)`). The "Panics" doc sections are now "Errors" sections. **API change:** `Bdd::eval` and `Add::eval` return `Result`; 4 examples and 2 tests were updated. |
| F6 | **`Zdd::count`** returns `Err(CuddError::InvalidArg)` when the count does not fit in `i32`. `InvalidArg` was chosen as the closest existing variant: the argument is too large for this function. It was a silent wrap (2^40 sets gave `Ok(0)`, and 2^32 − 1 sets gave a bogus out-of-memory error). `count_u64` and `count_double` are unchanged. |
| F4 | **Mixed managers.** A new variant, `CuddError::DifferentManager` ("Operands come from different manager."), is returned by every named method that returns a `Result`; the handler is called first. `partial_cmp` is `None`, and `<`, `<=`, `>`, `>=` are `false`; `==` stays `false`. The operators and the methods returning plain values (`leq`, `correlation`, `ite_constant`, ...) still panic, because they cannot return an error. `hamming` was left unchanged: a fix is pending on trans-v2-panic. |
| F10 | **Iterators** in the new module `obj/iter.rs`: `Bdd::cubes()` yields `Vec<Option<bool>>`, `Add::cubes()` yields `(cube, value)`, and `Zdd::sets()` yields `Vec<u32>`. They wrap the C generators. Each iterator borrows the DD and holds the manager's borrow until it is dropped, so reordering or garbage collection cannot invalidate the generator's stack. Any other obj call during the iteration panics with the "manager is already in use" message. Clones and drops are queued, and are applied when the iterator is dropped. `usable_exact_cover` now uses `sets()` lazily. |
| F12 | **`Display`** for `Zdd` (`{{0, 2}, {1}, {}}`) and for `Add` (its value if constant, otherwise `[0-1: 0.5, 1-0: 2]`). |
| F15, F20 | **Re-exports** in `cudd::obj`: `CuddReorderingType`, `CuddErrorType`, `CuddHookType`, `CuddAggregationType`, `CuddValueType` and `DddmpVarInfoType`. |

Rediscovered port bug. The first iterator test failed `debug_check`. A DD
cloned during the iteration had its `Cudd_Ref` queued. When it was dropped
after the iteration, the drop dereferenced it at once, before the queued ref
had run. This is the `deref_node` ordering bug that trans-v2-panic e0db32f
fixes ("obj: run queued refs before a direct deref"). The iterators work
around it: their `Drop` applied the queued operations while the borrow was
still held (removed in round 3, see below). `deref_node` itself was not edited.

Not done (from the top 10): unsigned and `bool` argument types (6), counting
helpers (7), ADD construction helpers (9), and error-code hygiene and
`and_all` (10). Round 4 did all of these.

## Round 3: merged with V-panic's object layer

V-panic built argument checks in the same places. Its code is the base: its
`check_permutation`, `check_substitution` and `check_index_vec` checks are
kept, including its `is_add_var` check. So is its rule that `y` may be longer
than `x` in `swap_variables`; round 2 required equal lengths. Its variant name
`CuddError::DifferentManager` (singular) replaces round 2's
`DifferentManagers`. The following round-2 changes were added on top:

- `eval` returns `Result` (V-panic panicked).
- The `compose` index check, and the `verify_sol` index-value check.
- The constant or complemented `z` check of the ADD matrix products.
- The `Zdd::count` overflow `Err`.
- `partial_cmp` is `None` and the comparisons are `false` across managers
  (V-panic panicked in `<` and `>`).
- The iterators, `Display` and the re-exports.

With V-panic's `deref_node` fix (e0db32f), the iterators no longer need to
apply the queued operations in their `Drop`. The workaround was removed, and
`iterators_are_safe_under_drop_and_misuse` passes without it.

## Round 4: types, error code and helpers (2026-12)

The items that rounds 2 and 3 left open. The object layer only; the C-style
layer is unchanged. The crate is unpublished, so signatures changed without
aliases. The rules are in `cudd/src/obj/DESIGN_OBJ.md` ("Integer types", "The
error code"), the tests in `cudd/tests/obj_ergo2.rs` (20 tests).

| Finding | Change |
|---------|--------|
| F8, F14 | **Types.** Indices, levels, counts, sizes and thresholds are `usize` as arguments and results, so an index that was read is passed back without a cast. Phases, `eval` inputs and other 0/1 numbers are `bool`. `pick_one_cube` returns `Vec<Option<bool>>`, as `cubes()` does. Sentinels are `None`: `read_perm`, `read_inv_perm` (and the ZDD forms), `node_read_index` of a constant, `shortest_path`, `shortest_length` and `largest_cube` of the zero function, `min_hamming_dist`. A `usize` that does not fit C's `int` is `Err(InvalidArg)`, or the "Invalid argument:" panic where there is no `Result`; nothing is truncated. Knobs, APA digits, signed quantities and `u32` limits keep their types. |
| F3 | **Error code.** Each operation starts with a clear code, so a stale `TooManyNodes` is neither left by later successful operations nor reported by a later failure for which C sets no code. Reads, comparisons, settings, clones, drops and rejected calls keep the code. A code set by C-style calls through `Cudd::manager()` stays visible until the next operation. |
| F13 | **`Bdd::count_minterm_over(&vars)`** counts over exactly the given variables and checks that they contain the support. `usable_mutex_reach` no longer divides by a power of two. |
| F19 | **`Bdd::count_u64(nvars)`, `count_u128(nvars)`**: exact, `None` on overflow or if `nvars` is smaller than the support. |
| F17 | **`Cudd::add_from_fn(&vars, f)`** and **`Cudd::add_from_matrix(&rows, &cols, &m)`**. The `add_matrix` example lost its 18-line helper. |
| F18 | **`Cudd::bdd_and_all`, `bdd_or_all`** over `Bdd` or `&Bdd` items. |

Before, programs needed casts such as `f.count_minterm(2 * n as i32)?` and
`names[mgr.read_inv_perm(level) as usize]`. The twelve object-layer examples now
have no cast for an index or a count of the layer.

The fuzz test found two missing checks from before this round; both cases are
`Err(InvalidArg)` now. `Add::compose`, `vector_compose` and `non_sim_compose`
panicked with an index error when a substituted ADD was not a 0-1 ADD. The
approximations `short_paths`, `heavy_branch` and `compress` returned wrong
functions or panicked after a linear reordering that changed the projection
functions, as in C. A follow-up probe showed the same for `gen_conj_decomp` and
`gen_disj_decomp`, which are rejected in the same case.

Still open: `Bdd::minterms(&vars)` (improvement 1), and F21 and F22.
