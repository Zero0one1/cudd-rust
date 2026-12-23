# `cudd::obj`: the RAII layer (port of `cplusplus/cuddObj.{hh,cc}`)

The crate has two API layers. `DdManager` + `DdNode` is the faithful C API: handles are
`Copy`, and the caller does `ref_`/`recursive_deref` by hand, exactly as in C. `cudd::obj`
is the port of CUDD's C++ wrapper. It is the layer most users should use: decision
diagrams are values that own a reference, and the compiler does the bookkeeping.

## Types

| C++ | Rust | notes |
|---|---|---|
| `Capsule` | `Capsule` (private) | the manager in a `RefCell`, the three error handlers, variable names, verbosity |
| `Cudd` | `Cudd` | `Rc<Capsule>`. `Clone` shares the manager, as the C++ copy constructor does |
| `DD` / `ABDD` | macros `impl_dd!` / `impl_abdd!` | the common methods, generated as inherent methods on each type |
| `BDD`, `ADD`, `ZDD` | `Bdd`, `Add`, `Zdd` | each is `{ mgr: Cudd, node: DdNode }` |
| `std::vector<BDD>` arguments | `&[Bdd]` | |
| `PFC` | `Pfc = fn(&str)` | |

- **Ownership.** Every `Bdd`/`Add`/`Zdd` holds one reference to its node. Constructing
  one calls `Cudd_Ref`, `Clone` calls `Cudd_Ref` (the C++ copy constructor), and `Drop`
  calls `Cudd_RecursiveDeref` (`Cudd_RecursiveDerefZdd` for `Zdd`), as the C++
  constructors and destructors do. Compound assignment (`f &= g`) builds the result
  first and then drops the old value, which is the C++ order (`Cudd_Ref(result)`, then
  `Cudd_RecursiveDeref(node)`).
- **Lifetime.** A DD holds an `Rc` to its manager, so the manager lives until the last
  `Cudd` handle and the last DD are gone. (In C++ a DD keeps a raw `Capsule *` and
  dangles if it outlives every `Cudd`.)
- **Borrowing the manager.** The manager sits in a `RefCell`; every method borrows it
  for the duration of one C call. While the user holds `cudd.manager()` (the C-style
  API), cloning and dropping DDs still work: their `Cudd_Ref`/`Cudd_RecursiveDeref` are
  queued and run in order at the next access. A queued `Cudd_Ref` is safe because the
  DD being cloned holds a reference until its own (queued, later) deref. The reference
  that a new DD takes on the result of a call (`Cudd::ref_node`) is the one access that
  does not run the queue first: a deref queued during the call, by a termination callback
  that drops the last handle to the same node, would otherwise kill the result (P-32 in
  VERIFICATION.md). Any other
  method of this module panics during the borrow with a message that says so
  ("the manager is already in use"); `RefCell` cannot give out a second mutable
  borrow, and there is no `unsafe` to work around it.
- **Callbacks.** The manager runs the termination callback (and hooks, and writes to
  its output streams) while it is borrowed, so callbacks cannot use this module: a call
  panics as above. The termination callback is wrapped: if it panics (for this reason
  or any other), the panic is caught, the callback answers "terminate", the running C
  operation unwinds through its own termination path (releasing its intermediate
  results), and the panic is resumed when the operation has returned. So a panicking
  callback leaves no references behind (C++ would re-enter non-reentrant C code).
  Hooks are `fn` pointers that receive the `DdManager`, so they need no `Cudd`.
- **Cycles.** Anything the manager owns (the termination callback, the stdout and
  stderr writers) must not own a `Cudd` or a DD of the same manager: that is an `Rc`
  cycle, and the manager is never freed. `unregister_termination_callback` (or
  replacing the writer) breaks the cycle. Since such a callback cannot use the manager
  anyway (see above), there is no reason to capture one.
- **Threads.** `Rc` and `RefCell` make `Cudd` and the DDs `!Send`. A manager and all its
  DDs belong to one thread. To use several threads, give each thread its own `Cudd`,
  created inside the thread (see `tests/obj_testmulti.rs`, the port of
  `testmulti.cc`). This is the CUDD rule too: a manager is not thread-safe.

## Integer types

The C++ wrapper takes and returns `int` everywhere. This layer uses the Rust types that
say what a number is, so that programs need no casts:

| What | C | Rust |
|---|---|---|
| Variable indices, levels, positions, bit numbers, and slices of them (`permute`, `shuffle_heap`, `indices_to_cube`, `y_index`, `VarMatch::ComposeIds`, `Zdd::sets()` items) | `int` | `usize` |
| Counts, sizes, thresholds, minimum sizes, `nvars`, clipping depth (`node_count`, `support_size`, `Zdd::count`, `read_size`, ...) | `int`, `long` | `usize` |
| Phases, evaluation inputs, the direction of clipping, `summary`'s mode, 0/1 results (`bdd_bind_var`, `read_linear`) | `int` | `bool` |
| Literals of a cube (`pick_one_cube`, `cubes()`): 0, 1, 2 | `int`, `char` | `Option<bool>` (`None`: not in the cube) |
| Sentinels: -1 or `CUDD_CONST_INDEX` from the four permutation readers, `CUDD_CONST_INDEX` from `node_read_index`, 100000000 from `shortest_path`, `shortest_length` and `largest_cube` of the zero function, `CUDD_OUT_OF_MEM` from `min_hamming_dist` | `int` | `None` |

These keep their C types: tuning knobs and verbosity (`recomb`, `symmviolation`,
`arcviolation`, `verbosity`, Harwell's `pr`, option masks), the APA digit functions,
`random`/`srandom`, signed quantities (the constant of `inequality`, path weights and
lengths, `round_off`'s number of places, the modulus of `add_residue`), values that are
already unsigned and not indices (`u32` slots, keys, node limits; `u32` bounds of
`interval`), times, and dddmp auxiliary ids (names chosen by the user).

C still works with `int`. `c_int` in `obj/mod.rs` is the one conversion of a caller's
`usize`: a number that does not fit is `Err(CuddError::InvalidArg)` (after calling the
handler), or a panic with "Invalid argument: ..." from a method that cannot return a
`Result`, or "nothing there" where the result can say so (`read_perm`, `bdd_bind_var`,
`make_tree_node`, `apa_count_minterm`). Nothing is truncated: `tests/obj_ergo2.rs` passes
`usize::MAX`, 2^31, 2^32 and 2^32 + 1 to every such method.

## Errors

C++ reports failures through `checkReturnValue`. It reads `Cudd_ReadErrorCode` and calls
the error handler (by default `defaultError`, which throws `std::logic_error`), the
timeout handler, or the termination handler. The Rust mapping:

- Every method for which C++ calls `checkReturnValue` returns `Result<T, CuddError>`.
  `CuddError` has one variant per error code. Its `Display` is the C++ message
  (`"Out of memory."`, `"Invalid argument."`, `"Timeout expired.  Lag = N ms."`, ...).
  A C++ `try { .. } catch (logic_error&)` becomes `match`, or `?`.
- The handlers still exist (`set_handler`, `set_timeout_handler`,
  `set_termination_handler`, each a `fn(&str)`). They are called with the C++ message
  before the `Err` is returned. The default handler does nothing, because the `Err`
  already plays the role of the exception.
- `CUDD_TOO_MANY_NODES` (a node `limit` was exceeded): the C++ DD methods call no
  handler and return an empty DD. Rust returns `Err(CuddError::TooManyNodes)` with no
  handler call. `Cudd` methods call the handler with `"Too many nodes."`, as in C++.
- **Operators** (`&`, `|`, `^`, `!`, `+`, `*`, `-`, and the `op=` forms) cannot return a
  `Result`. They panic with the C++ message on failure, which is what an uncaught
  `logic_error` does in C++. The named methods (`and`, `or`, `xor`, `plus`, ...) are the
  fallible forms. Without limits (node, time or memory) the BDD operators fail only when
  memory runs out.
- **Mixing managers**: C++ calls the handler with `"Operands come from different
  manager."` and throws. Rust calls the handler; the methods that return a `Result`
  then return `Err(CuddError::DifferentManager)`, the operators and the methods that
  return a plain value (`leq`, `var_is_dependent`, `correlation`, `ite_constant`,
  `eval_const`, ...) panic with that message. `==` returns `false` for DDs of
  different managers, because `PartialEq` must be total, and `partial_cmp` returns
  `None` (so `<`, `<=`, `>`, `>=` are `false`; V-usable). (C++ throws.)
- There is no "empty DD" (C++ `BDD()`): a Rust DD always has a node. The C++ errors
  `"empty DD."` cannot happen.

### The error code

C's error code is sticky: it stays until `Cudd_ClearErrorCode`, also after calls that
succeed. A later failure for which C sets no code (many return only `NULL` or 0) was
therefore reported with the old code (USABILITY.md, F3). Here:

- **An operation starts with a clear code.** An operation is a call of a C function that
  can set the code or report a failure: it builds a DD, allocates, reorders, prints or
  checks. It runs under `Cudd::op`, which clears the code first. So the error of an
  operation comes from that operation, and `read_error_code()` gives the code of the last
  operation until the next one.
- **Everything else keeps the code** and runs under `Cudd::with`: reads of the manager and
  of DDs, comparisons and tests that cannot fail in C, settings, constants, clones, drops,
  iterators, `Cudd::manager()`. A call that is rejected by an argument check or for mixed
  managers did not run an operation, so it keeps the code too (the `Err` says what was
  wrong; it is not C's code).
- **C-style calls.** A code set through `Cudd::manager()` is visible to
  `read_error_code()` and `from_raw` until the next operation.
- **Internal accesses.** The accesses between a failure and the reading of its code use
  `with` (`error_from_code`, `dddmp_failure`, the reference that `ref_node` takes).
  `transfer` runs in the destination, so it clears and sets the code there.
  `resume_callback_panic` still removes the `Termination` code that the callback's wrapper
  caused, because no callback asked to terminate.

Clearing once in `with` would be simpler, but then `read_size()` after a failure would
wipe the code. Clearing it when the error is reported would lose the code for
`read_error_code()`.

### Panic contract (V-panic)

C has no argument checks in most functions: misuse is undefined behaviour (an
out-of-bounds read or write, a crash, an endless recursion). The object layer checks
the arguments for which this is cheap, so that misuse gives an error instead:

- **`Err(CuddError::InvalidArg)`**, after calling the handler with `"Invalid
  argument."`, from methods that return a `Result`: substitution vectors shorter than
  the number of variables or with entries that are not variables (`permute`,
  `vector_compose`); permutations of the wrong length or with duplicates
  (`shuffle_heap`, `zdd_shuffle_heap`); `y` shorter than `x` (`swap_variables`,
  `xeqy`, `xgty`, `dxygtdxz`, `inequality`, `walsh`, `hamming`, `verify_sol`, ...);
  variable indices or levels out of range (`decreasing`, `increasing`,
  `estimate_cofactor`, `boolean_diff`, `*_new_var_at_level`, ZDD `subset1`,
  `subset0`, `change`); constants or complemented nodes where C reads `x[i]->index`
  (`swap_variables`, `adj_permute_x`, `pick_one_minterm`); vectors of ADDs that are
  not variables (`add_xeqy`, `walsh`, `hamming`); ADD `ite` conditions and ADDs
  substituted by `compose`, `vector_compose` and `non_sim_compose` that are not 0-1
  ADDs; indices, counts and sizes that do not fit C's `int` (see "Integer types");
  `nvars == i32::MAX` where C computes in arbitrary precision (`summary`,
  `apa_print_minterm*`; `apa_count_minterm` returns `None`); `num_vars` below the support size (`subset_short_paths`,
  `superset_short_paths`, `subset_compress`, `superset_compress`); `split_set` with
  repeated variables, variables that do not cover the support, or a non-integral or
  too large `m`; `solve_eqn` with `n` other than the size of the cube; `add_residue`
  with `m < 1` or variables beyond the largest index; `and_abstract` and
  `clipping_and_abstract` with a complemented cube; 31-bit `disequality` with
  `c >= i32::MAX - 1`; `compute_cube` with a short phase vector; ZDD `divide`,
  `divide_f`, `weak_div` and `weak_div_f` by the empty ZDD; ZDD `product`, `weak_div`
  and `weak_div_f` after a ZDD reordering (a C defect: `cuddZddGetCofactors3` reads
  `permZ` of a level as if it were an index and corrupts the unique table);
  `zdd_vars_from_bdd_vars` with more ZDD variables than `size * multiplicity` and no
  BDD group tree; `subset_`/`superset_` `short_paths`, `heavy_branch` and `compress`
  after a linear reordering that changed the projection function of a variable in the
  support (a C defect, CD-164: C rebuilds nodes from `vars[i]`, returns functions that are not
  subsets and crashes in `Cudd_SubsetCompress`), and `gen_conj_decomp` and `gen_disj_decomp`
  in the same situation (their pieces do not give the function back); `eval` with fewer inputs than variables, `compose` with an index
  that is not a variable, `matrix_multiply`/`times_plus`/`triangle` with a constant
  or complemented `z`, `verify_sol` with a `y_index` entry that is not a variable,
  and `Zdd::count` when the count is above `i32::MAX` (V-usable); the matrix readers with
  `xn`/`yn_` shorter than `x`/`y`, or index steps that could overflow C's `int`; and the
  arguments that the helpers below reject (`count_minterm_over`, `add_from_fn`,
  `add_from_matrix`).
- **Checks that the types made impossible** (round 4): negative indices, counts, depths
  and sizes, for which C reads out of bounds or overflows (`max_depth == i32::MIN`,
  `count_minterm(i32::MIN)`, `add_residue(-1, ..)`, ...), and phases or inputs other than
  0 and 1.
- **Malformed dddmp files** give `Err(DddmpError::Failed)` from the load methods (the
  C-style loader rejects node and root ids that are not nodes of the file, missing or
  short header arrays and ADD leaves under BDD nodes, and fails when an allocation
  sized by the header fails, see PROGRESS.md, V-panic). Checked by
  `tests/fuzz_files.rs`.
- **Panics** with a message that starts with `"Invalid argument:"` from the methods
  that cannot return a `Result`: `min_hamming_dist`
  with fewer entries than variables, `correlation_weights` with fewer
  probabilities, `var_is_dependent` with a constant, ADD `ite_constant` and
  `eval_const` with a non 0-1 ADD, `is_var_essential` with an index that C could not
  create, `symm_profile`/`zdd_symm_profile` with levels that do not exist, `read_linear`
  without a matrix entry, and a number that does not fit C's `int` for
  `var_are_symmetric`, `estimate_cofactor_simple`, `Cudd::with_vars`/`with_params`,
  `set_sift_max_var`, `set_sift_max_swap`, `set_population_size` and
  `set_number_xovers`.
- **Re-entrant calls** panic with the "already in use" message (see "Borrowing
  the manager" under "Types"); a
  panicking termination callback is resumed after the operation has released its
  intermediate results. No reference is leaked by either (checked by
  `tests/fuzz_obj.rs`).
- **Still undefined, may panic or overflow the stack**: DDs built from stale handles
  (`from_node`, `from_referenced` with a node that is no longer referenced),
  `Bdd`/`Add`/`Zdd` wrappers around nodes of the wrong kind, and C-style calls made
  through `manager()`. Requests for huge sizes (for example `bdd_var(2_000_000_000)`,
  `add_residue` with a huge modulus) allocate accordingly: the unique table and the
  dddmp and Harwell readers fail with `CUDD_MEMORY_OUT` / a load error when the
  allocation fails, as C does (after calling the `MMoutOfMemory` handler, whose default
  exits the process as in C; `Cudd_OutOfMemSilent` makes it return), but other
  allocations abort the process. ZDD `product`, `weak_div` and `weak_div_f` also need
  an even number of ZDD variables (`Err(InvalidArg)` otherwise). Reordering
  (`reduce_heap`, `shuffle_heap`) after the time limit has expired works on a table
  with dead nodes (a C defect: `cuddGarbageCollect` returns at once); debug builds
  stop at the `DD_DEBUG` assertion of `cuddSwapInPlace`. ADD loads can leave wrong
  dead counts when the file's variables are not variables of the manager (C bug kept
  in `cudd::dddmp`, see `Cudd::add_load`).

`tests/fuzz_obj.rs` (seeded, `catch_unwind`) checks this contract: every `Result`
method returns `Ok` or the expected `Err` on hostile arguments, every panic has one of
the messages above, and both managers are clean (`Cudd_CheckZeroRef`,
`Cudd_DebugCheck`, `Cudd_CheckKeys`) at the end of every run.

## Comparisons

`==` compares handles. Canonicity makes handle equality the same as function equality.
`Hash` is consistent with it. `PartialOrd` follows C++: `f <= g` is `Cudd_bddLeq(f, g)`
(`Cudd_addLeq` for ADDs), and `f < g` is `f != g && f <= g`. `partial_cmp` returns `None`
for incomparable functions.

## Output

C++ writes some messages to `std::cout` (verbose constructor traces) and passes
`stdout` as the default `FILE *`. Rust uses the manager's output stream (`set_stdout`)
for all of these, so a program can capture everything the manager prints in one
ordered stream. Each method with a `FILE *fp = stdout` parameter has two forms: `name()`,
which writes to the manager's stdout, and `name_to(.., fp: &mut dyn Write)`.

## Naming

Method names are the C++ names in snake_case (`ExistAbstract` -> `exist_abstract`,
`bddVar(int)` -> `bdd_var`). Each method carries `#[doc(alias = "BDD::ExistAbstract")]`,
and its doc comment names the C++ member (`Port of BDD::ExistAbstract`). Overloads get
distinct names:

| C++ | Rust |
|---|---|
| `bddVar()` / `bddVar(int)` | `bdd_new_var()` / `bdd_var(i)` |
| `addVar()` / `addVar(int)` | `add_new_var()` / `add_var(i)` |
| `Xeqy(vector<BDD>..)` / `Xeqy(vector<ADD>..)` | `xeqy` / `add_xeqy` |
| `Read(.. vector<ADD>..)` / `Read(.. vector<BDD>..)` | `add_read` / `bdd_read` |
| `computeCube(vector<BDD>)` / `computeCube(vector<ADD>)` | `compute_cube(&[D])`, generic over `Bdd`/`Add` |
| `bddComputeCube(..)` / `addComputeCube(..)` | `bdd_compute_cube(vars, phase)` / `add_compute_cube(vars, phase)` |
| `PrintCover()` / `PrintCover(u)` | `print_cover()` / `print_cover_with(u)` |
| `DumpDot(vector<BDD/ADD/ZDD>)` | `dump_dot(&[D])` for any `D: DdHandle` (`Cudd_zddDumpDot` for `Zdd`) |
| `ApproxConjDecomp(BDD *g, BDD *h)` and the other decompositions | `approx_conj_decomp() -> (Bdd, Bdd)` |
| `zddIsop(U, ZDD *zdd_I)` | `zdd_isop(u) -> (Bdd, Zdd)` |
| `operator<<(ostream &, const BDD &)` | `impl Display for Bdd` |
| `DumpDot(vector<BDD/ADD/ZDD>)`, `SupportIndices`, `VectorSupport`, ... | one generic method over `&[D]` with `D: DdHandle` |
| `SharingSize(DD*, int)` / `SharingSize(vector<BDD>)` | `sharing_size(&[D])` |

Default arguments become explicit parameters, plus a short form for the common case:
`and(g)`, `and_limit(g, limit)`; `exist_abstract(cube)`, `exist_abstract_limit(cube, limit)`;
`ite(g, h)`, `ite_limit(g, h, limit)`. Out-parameters become return values (tuples).

## Fixed C++ bugs (deviations)

- `Cudd::Xeqy(vector<ADD> x, vector<ADD> y)` passes `x` twice to `Cudd_addXeqy`. Rust
  passes `x, y`.
- `BDD::IteConstant`, `ADD::IteConstant` and `ADD::EvalConst` wrap `DD_NON_CONSTANT` in a
  DD and call `Cudd_Ref` on it (undefined behaviour in C++). Rust returns `Option`, with
  `None` meaning "not constant".
- `Cudd::Read(.. vector<BDD>& y ..)` copies `y` with the bound of `x`. Rust copies `y`
  using its own length.
- `ZDD::DiffConst` wraps `DD_NON_CONSTANT` too. Rust returns `Option<Zdd>`: `Some(empty)`
  means inclusion; otherwise the C function returns a non-empty ZDD or
  `DD_NON_CONSTANT` (`None`).
- The two-way decompositions (`BDD::ApproxConjDecomp`, ...) check `result == 2`, so
  C++ reports "Unexpected error." when C returns a single piece (a trivial
  decomposition, legal in C). Rust returns that piece with the neutral element: one for
  the conjunctive, zero for the disjunctive decompositions.

- `Cudd::Hamming(vector<ADD>, vector<ADD>)` passes ADD projection functions to
  `Cudd_addHamming`, which treats them as BDDs; C crashes. Rust passes the BDD
  variables of the same indices (other ADDs give `Err(InvalidArg)`).
- `Cudd::Read` (ADD and BDD) and `Cudd::Harwell` leak references. C returns the new
  row/column variables and `E` referenced; C++ wraps each new variable with one more
  reference and never drops C's, and when C fails on a bad entry line (after building
  the variables and `E`) C++ throws without releasing them. `add_read`, `bdd_read`
  and `harwell` leave each node with exactly its wrapper's reference, and release
  everything on failure (AUDIT6; `tests/obj_audit6.rs`, `*_read_*balanced`).

- `ZDD::operator<=` (`Cudd_zddDiffConst` discarded after a cache revival) can abort the
  next garbage collection in C. `Zdd::leq` and `<=` reference and release the result (see
  "Rust conveniences beyond cuddObj").

## Other differences from C++

- `Bdd::transfer(&dest)` borrows the source manager immutably and the destination
  mutably, and reads the error code from the destination (where `Cudd_bddTransfer`
  allocates). Transferring to the same manager returns a clone.
- `Add::value()` (`Cudd_V`, `None` for a non-constant) is an addition: C++ code uses
  `Cudd_V(f.getNode())`.
- `MakeTreeNode` returns `Option<MtrNode>` (the group lives in the manager's `MtrArena`).
  C++ returns a raw `MtrNode *` and does not check it, so `None` is not reported to the
  handler.

## Notes from the test ports

- `tests/obj_testobj.rs` ports `testobj.cc`. The `test_obj.test.in` filter is broken in C:
  `-e /[0-9][0-9]* ms//` is not a valid `sed` command, so the C harness always passes.
  The port applies the intended filter. The reference is the output of the C binary
  (`tests/data/obj/testobj_c.ref`). It differs from `test.out` at one line: the current
  `EpdPrintMinterm` prints no newline, so "Two-literal clauses of f:" follows the number
  on the same line.
- `testErrorHandling` exhausts memory on purpose. Afterwards `Cudd_CheckKeys` reports
  "Wrong number of total keys found" in C as well. This is a bug on CUDD's failure path,
  and the port reproduces it. The failure is not counted in the return value.
- In the C++ run, `zddVarsFromBddVars(2)` in `testZdd2` finds the two ZDD variables of
  `Cudd(0, 2)` and calls `Cudd_zddShuffleHeap` (G4b), so the main test compares all 602
  filtered reference lines in sequence (2 of them emulated "empty DD." lines). A second
  test runs `testZdd2` in a manager without ZDD variables, where `zddVarsFromBddVars`
  takes its all-new path, and compares the whole `testZdd2` section again.
- `Cudd_SplitSet` leaks references in C (53 of 2000 random calls in libcudd; the port
  reproduces it), so `split_set` is tested for its contract but not for balanced
  reference counts.
- `tests/obj_testmulti.rs` ports `testmulti.cc`: four threads, each with its own manager,
  automatic sifting and `ReduceHeap(SIFT_CONVERGE)`. Its output equals `multi.out` byte
  for byte.

## Pending (C function not on `trans-v2` yet)

None: `Cudd::zddShuffleHeap`, `Cudd::zddSymmProfile` and `Cudd::MakeZddTreeNode` were
added with the G4b merge.

Deliberately not ported: the empty constructors `DD()`, `ABDD()`, `BDD()`, `ADD()`,
`ZDD()`, and `DD::operator bool`. A Rust DD always has a node.

## Rust conveniences beyond cuddObj

Additions with no C++ counterpart (`src/obj/extra.rs`, `src/obj/dddmp_io.rs`, and
`DdManager::new` in `src/cudd/init.rs`). The C-style API keeps its C signatures; these only
call it. Tests: `tests/obj_ergo.rs` (random cases checked against the existing functions,
then `Cudd_CheckZeroRef`/`Cudd_DebugCheck`/`Cudd_CheckKeys`), and `tests/obj_ergo2.rs` for
the counts, the ADD constructors and `bdd_and_all`/`bdd_or_all`.

| Addition | What it is |
|---|---|
| `Bdd/Add/Zdd::from_referenced(&Cudd, DdNode)` | Wraps a node and takes over a reference the caller already owns (no `Cudd_Ref`). For results of C-style calls followed by `ref_`, and for dddmp roots, which C returns referenced. `from_node` adds a reference instead. Needs no manager borrow, so it works inside a `manager()` borrow. Misuse unbalances counts (a leak or an early free) but is not UB. |
| `Bdd/Add/Zdd::cudd()` | The owning `Cudd` handle, same as `manager()` (C++ `DD::manager`). `Cudd::manager()` borrows the C-style `DdManager`; the new name avoids the clash. `manager()` stays. |
| `DdManager::new()`, `Default`, `DdManager::with_vars(n, nz)` | `Cudd_Init(n, nz, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0)`; panic if `init` fails (it does not for lack of memory). |
| `Cudd::with_vars(n, nz)` | `Cudd::with_params(n, nz, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0)` (C++ `Cudd(n, nz)`). |
| `Bdd::is_tautology()` | `is_one()` under the name users look for. `Bdd::leq` (bool) already existed. |
| `Zdd::leq(&Zdd) -> bool` | Set inclusion, the test behind `<=`, now public. |
| `Zdd::count_u64() -> Option<u64>` | Exact number of sets, `None` past `u64::MAX`. `count()` (`Cudd_zddCount`) is an error past 2^31-1, `count_double()` is exact only up to 2^53. One memoized pass over the DAG (no manager allocation). |
| `Cudd::zdd_empty_set_family()` | `{{}}`, the ZDD terminal `DD_ONE`. It does not depend on the number of ZDD variables (unlike `zdd_one(i)`, whose meaning changes when variables are added). Equals `zdd_one(read_zdd_size())`. |
| `Bdd::count_u64(nvars) -> Option<u64>`, `count_u128(nvars) -> Option<u128>` | Exact number of minterms over `nvars` variables; `None` if it does not fit or `nvars` is smaller than the support. One bottom-up pass over the DAG with checked arithmetic, in the order of the levels: no recursion, no manager allocation, so it cannot fail otherwise. Only the levels of the support are counted; the other variables double the result. |
| `Bdd::count_minterm_over(&vars) -> Result<f64>` | `count_minterm` over exactly the distinct variables of `vars`. `InvalidArg` if an entry is not a variable or the support is not contained in them. |
| `Cudd::add_from_fn(&vars, f) -> Result<Add>` | The ADD with value `f(assignment)`, where `assignment[i]` is the value of `vars[i]`. One call per assignment, at most 30 variables. Built from the bottom of the order up like a binary counter, so equal subtrees merge at once and only one path of partial results is alive. The partial results are `Add`s and the manager is not borrowed while `f` runs: `f` may use it, and an error or a panic of `f` leaks nothing. NaN is rejected: it differs from itself, so C's constant table never finds it again and the ADD would not be canonical. |
| `Cudd::add_from_matrix(&row_vars, &col_vars, &rows) -> Result<Add>` | A `2^r x 2^c` matrix as an ADD. Bit `i` of the row number is `row_vars[i]` (the first variable is the least significant bit), the same for columns, as in `examples/add_matrix.rs`. |
| `Cudd::bdd_and_all(iter)`, `bdd_or_all(iter)` | Conjunction and disjunction of `Bdd` or `&Bdd` items from left to right; the constant for no items. |
| dddmp: `Bdd::store(path, &StoreOptions)`, `Bdd::store_to(&mut dyn Write, ..)`, `Add::store`/`store_to`, `Cudd::{bdd,add}_array_store(&[D], path, ..)`/`_store_to`, `Cudd::{bdd,add}_load(path, &LoadOptions)`/`_load_from(&mut dyn Read, ..)`, `Cudd::{bdd,add}_array_load`/`_array_load_from` | Store and load through `Dddmp_cudd{Bdd,Add}ArrayStore` and `DddmpCuddDdArrayLoad`. `StoreOptions` (all `Default`): `mode: DddmpMode` (`Text` default, `Binary`), `dd_name`, `var_names`, `aux_ids`, `root_names`, `var_info` (`VarIds`). `LoadOptions { var_match: VarMatch }` with `VarMatch::{Ids (default), PermIds, AuxIds(v), Names(v), ComposeIds(v)}`. The format of a load is read from the file. Roots are matched by list (`DDDMP_ROOT_MATCHLIST`); single loads return the first root, as `Dddmp_cuddBddLoad`. Errors: `DddmpError::{Io, InvalidOptions, Failed, Cudd}`. |

What the dddmp methods do that a user of the C functions must do by hand:

- **Binary load and the constant one.** A binary load never references the terminal
  entries of the file (the constant one) but dereferences them at the end, so each load
  leaves the constant one with one reference less (C bug, kept in `cudd::dddmp`; after a
  few loads C frees the constant). The internal `dddmp_cudd_dd_array_load_counting`
  counts these entries; the obj load references the constant one that many times after a
  successful load, under a guard reference taken before the load.
- **ADD load and projection nodes.** The ADD loader builds each node as
  `Cudd_addIte(var, T, E)` between `Cudd_Ref`/`Cudd_RecursiveDeref` of
  `var = Cudd_addIthVar(..)` and then `cuddRef`s the result. When the result is the
  projection node itself (`T = 1`, `E = 0`) and nothing else references it, the deref
  kills it and `cuddRef` revives it without fixing the dead counts: `Cudd_DebugCheck`
  fails and the next garbage collection aborts (C bug, reproduced with libcudd; kept in
  `cudd::dddmp`; PROGRESS.md's "exp/1.add ... difference=1" is this). The obj ADD loads
  reference the projection nodes of all existing variables and of the file's target
  variables (`Ids`, `ComposeIds`) for the duration of the load. Not covered: with
  `Names`/`AuxIds`, a file variable that matches nothing falls back to its support
  position, and if that index is beyond the manager's variables the C bug can still
  occur.
- **Store and the constant table.** The stores (BDD and ADD) set the `next` field of the
  stored constants to `NULL` when relinking ("StQ bug fix" in C), which cuts the
  collision lists of the constant table: later lookups of the cut-off constants create
  duplicates, and `Cudd_DebugCheck` fails (C bug, kept in `cudd::dddmp`). The obj stores
  save the `next` fields of the reachable constants, run the store with garbage
  collection and automatic reordering paused (so the constant table cannot change), and
  restore them. `tests/obj_ergo.rs` shows the C-style store breaking canonicity of
  constants and the obj store keeping it.
- **Options checked first.** Options the C functions would index out of bounds, or that
  make them write files they cannot read back, return `InvalidOptions` and write
  nothing: names or auxids shorter than the number of variables, names with whitespace,
  `root_names` of the wrong length, `var_info` `VarNames`/`VarAuxIds` without the names
  or ids, binary ADD stores, and on load `Names`/`AuxIds`/`ComposeIds`/`PermIds` tables
  that do not cover the file's variables (checked against the header first).
- Not changed: a load that fails after building some nodes leaves them referenced, as in C
  (`cudd::dddmp` keeps this; the manager stays consistent, but `Cudd_CheckZeroRef` counts
  them). Text files hold ADD values as `printf("%g")`, so 6 significant digits
  (C format); `VarMatch::AuxIds` keeps the C matching bug (correct only when the file's
  support contains every target variable); dddmp prints its diagnostics on the process's
  stderr, as in C.

`Zdd::leq` and `<=` also deviate from C++ (listed here because the fix came with this
work): `Cudd_zddDiffConst` can return a dead `Cudd_zddDiff` result that its cache lookup
revived without a reference. Such a node is neither live nor counted as dead, and the next
garbage collection aborts in C ("dead count != deleted", reproduced with libcudd). The obj
method references and releases the result, which counts a revived node as dead and
changes nothing else.

Not done: `Zdd::count` still counts in C's `int` (`Err` above `i32::MAX`; use `count_u64`).
There is no `Bdd::is_contradiction` (it would be `is_zero`). The C-style `cudd::dddmp` functions are
unchanged, quirks included.

## Coverage

`python3 -I api/coverage.py --wp X-cpp` counts a row as covered when some item carries
`#[doc(alias = "<c_name>")]`. It reports 449/496. Of the 47 rows it misses:

- 41 are ported but cannot be matched, because their api_map name contains spaces
  (overloads such as `Cudd::SharingSize(DD *, int)`, `DD::DD(Capsule *, DdNode *)`,
  `DD::checkReturnValue(int, int)`), and rustdoc rejects whitespace in an alias;
- 6 are not ported on purpose (above).

So 490 of 496 rows are ported; none is pending (the three ZDD reordering members came with
the G4b merge).
