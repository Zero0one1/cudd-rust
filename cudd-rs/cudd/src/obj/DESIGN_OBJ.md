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
  `Cudd(0, 2)` and calls `Cudd_zddShuffleHeap` (ZDD reordering, G4b, not ported; the
  port returns `CUDD_INVALID_ARG`). The main test skips the rest of `testZdd2` and
  reproduces its one visible side effect (`Cudd_zddDumpDot` grows the BDD variables
  from 7 to 14, so later minterm lines have 14 columns). A second test runs `testZdd2`
  in a manager without ZDD variables, where `zddVarsFromBddVars` takes its all-new
  path (the C++ shuffle is the identity, since no BDD reordering has happened), and
  compares the whole `testZdd2` section. Together the two tests compare all 602
  filtered reference lines (2 of them emulated "empty DD." lines).
- `Cudd_SplitSet` leaks references in C (53 of 2000 random calls in libcudd; the port
  reproduces it), so `split_set` is tested for its contract but not for balanced
  reference counts.
- `tests/obj_testmulti.rs` ports `testmulti.cc`: four threads, each with its own manager,
  automatic sifting and `ReduceHeap(SIFT_CONVERGE)`. Its output equals `multi.out` byte
  for byte.

## Pending (C function not on `trans-v2` yet)

- `Cudd::zddShuffleHeap`, `Cudd::zddSymmProfile`, `Cudd::MakeZddTreeNode`: ZDD
  reordering and groups (G4b). Also the case of `Cudd_zddVarsFromBddVars` with
  existing ZDD variables (it calls `Cudd_zddShuffleHeap`).
- `ADD::Restrict`: `Cudd_addRestrict` is not ported yet (see G1a in `PROGRESS.md`).

Deliberately not ported: the empty constructors `DD()`, `ABDD()`, `BDD()`, `ADD()`,
`ZDD()`, and `DD::operator bool`. A Rust DD always has a node.

## Coverage

`python3 -I api/coverage.py --wp X-cpp` counts a row as covered when some item carries
`#[doc(alias = "<c_name>")]`. It reports 445/496. Of the 51 rows it misses:

- 41 are ported but cannot be matched, because their api_map name contains spaces
  (overloads such as `Cudd::SharingSize(DD *, int)`, `DD::DD(Capsule *, DdNode *)`,
  `DD::checkReturnValue(int, int)`), and rustdoc rejects whitespace in an alias;
- 4 are pending (above);
- 6 are not ported on purpose (above).

So 486 of 496 rows are ported.
