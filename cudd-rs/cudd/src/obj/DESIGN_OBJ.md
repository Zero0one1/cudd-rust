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
  DD being cloned holds a reference until its own (queued, later) deref. Any other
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
- **Mixing managers** is a programming error. C++ calls the handler with
  `"Operands come from different manager."`. Rust calls the handler and then panics.
  Exception: `==` returns `false` for DDs of different managers, because `PartialEq`
  must be total. (C++ throws.)
- There is no "empty DD" (C++ `BDD()`): a Rust DD always has a node. The C++ errors
  `"empty DD."` cannot happen.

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
then `Cudd_CheckZeroRef`/`Cudd_DebugCheck`/`Cudd_CheckKeys`).

| Addition | What it is |
|---|---|
| `Bdd/Add/Zdd::from_referenced(&Cudd, DdNode)` | Wraps a node and takes over a reference the caller already owns (no `Cudd_Ref`). For results of C-style calls followed by `ref_`, and for dddmp roots, which C returns referenced. `from_node` adds a reference instead. Needs no manager borrow, so it works inside a `manager()` borrow. Misuse unbalances counts (a leak or an early free) but is not UB. |
| `Bdd/Add/Zdd::cudd()` | The owning `Cudd` handle, same as `manager()` (C++ `DD::manager`). `Cudd::manager()` borrows the C-style `DdManager`; the new name avoids the clash. `manager()` stays. |
| `DdManager::new()`, `Default`, `DdManager::with_vars(n, nz)` | `Cudd_Init(n, nz, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0)`; panic if `init` fails (it does not for lack of memory). |
| `Cudd::with_vars(n, nz)` | `Cudd::with_params(n, nz, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0)` (C++ `Cudd(n, nz)`). |
| `Bdd::is_tautology()` | `is_one()` under the name users look for. `Bdd::leq` (bool) already existed. |
| `Zdd::leq(&Zdd) -> bool` | Set inclusion, the test behind `<=`, now public. |
| `Zdd::count_u64() -> Option<u64>` | Exact number of sets, `None` past `u64::MAX`. `count()` (`Cudd_zddCount`, `i32`) overflows past 2^31-1, `count_double()` is exact only up to 2^53. One memoized pass over the DAG (no manager allocation). |
| `Cudd::zdd_empty_set_family()` | `{{}}`, the ZDD terminal `DD_ONE`. It does not depend on the number of ZDD variables (unlike `zdd_one(i)`, whose meaning changes when variables are added). Equals `zdd_one(read_zdd_size())`. |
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
- Not changed: text files hold ADD values as `printf("%g")`, so 6 significant digits
  (C format); `VarMatch::AuxIds` keeps the C matching bug (correct only when the file's
  support contains every target variable); dddmp prints its diagnostics on the process's
  stderr, as in C.

`Zdd::leq` and `<=` also deviate from C++ (listed here because the fix came with this
work): `Cudd_zddDiffConst` can return a dead `Cudd_zddDiff` result that its cache lookup
revived without a reference. Such a node is neither live nor counted as dead, and the next
garbage collection aborts in C ("dead count != deleted", reproduced with libcudd). The obj
method references and releases the result, which counts a revived node as dead and
changes nothing else.

Not done: `Zdd::count` and the C-style `Cudd_zddCount` keep their `i32`. There is no
`Bdd::is_contradiction` (it would be `is_zero`). The C-style `cudd::dddmp` functions are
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
