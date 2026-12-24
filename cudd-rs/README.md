# cudd-rs

A port of CUDD 3.0 (the Colorado University Decision Diagram package) to
safe Rust (the library crate has `#![forbid(unsafe_code)]` and no dependencies).
It covers BDDs, ADDs and ZDDs, garbage collection, dynamic variable reordering
(BDD and ZDD), the C++ object wrapper, the `dddmp` storage format and the
nanotrav application. A separate crate, `cudd-capi`, exports the C API
(`cudd.h`) over the port, so C programs can link against it.

The port is faithful: it follows the C sources function by function. The
same operations in the same variable order give the same graphs as C, with
the same node counts, variable orders after reordering, and printed output
(apart from address-dependent output such as node names in dumps and cache
statistics). Differential tests against the C library check this on random
operation sequences; the documented deviations are listed in `PROGRESS.md`.

The library is the package `cudd-rs` (directory `cudd/`; the name `cudd` is
taken on crates.io), whose crate name is `cudd`, so code writes `use cudd::...`.
Its API documentation
(`cargo doc -p cudd-rs --open`) starts with an overview of the API, the naming
rules, reference counting, errors, status and deviations.

## Quick start

```toml
[dependencies]
# Not on crates.io yet: use the git repository,
cudd-rs = { git = "https://github.com/Zero0one1/cudd-rust", branch = "main" }
# or a checkout of it:
# cudd-rs = { path = "cudd-rs/cudd" }
```

The package is `cudd-rs`, but the library (crate) name is `cudd`, so the
code uses `cudd::...` either way.

```rust
use cudd::obj::Cudd;

fn main() -> Result<(), cudd::obj::CuddError> {
    let mgr = Cudd::new();
    let x = mgr.bdd_new_var()?;
    let y = mgr.bdd_new_var()?;
    let f = &x & &y | !&x;            // operators: & | ^ ! - (and-not), += etc.
    assert!(&x & &y <= f);            // <= is implication (Cudd_bddLeq)
    assert_eq!(f.count_minterm(2)?, 3.0);
    let g = f.exist_abstract(&x)?;    // C++ method names in snake_case
    assert!(g.is_one());
    Ok(())
}
```

The crate has two layers:

- `cudd::obj` is the object layer, ported from CUDD's C++ wrapper
  (`cplusplus/cuddObj.hh`). Its types count references for you. Most programs
  should use this layer. See `cudd/src/obj/DESIGN_OBJ.md`.
- `cudd::cudd` is a faithful port of the C API. Its centre is `DdManager`, and
  nodes are `DdNode` handles that you reference and dereference yourself, as
  in C (`ref_`, `recursive_deref`). See `cudd/CORE_API.md`.

**Finding a C function.** `Cudd_bddAnd(dd, f, g)` is `dd.bdd_and(f, g)`. In
general you drop `Cudd_` and write the rest in snake_case: `Cudd_ReadOne` is
`read_one` and `Cudd_zddUnion` is `zdd_union`. `Cudd_Ref` is `ref_`. Every
function carries `#[doc(alias = "Cudd_bddAnd")]`, so you can type the C name
into the rustdoc search box. dddmp functions are free functions in
`cudd::dddmp`: `Dddmp_cuddBddStore` is `cudd_bdd_store`. C++ members are
methods of `cudd::obj` types: `BDD::ExistAbstract` is `Bdd::exist_abstract`.

### Using the object layer

- **Types.** `Cudd` is a cheap, cloneable handle to a manager. `Bdd`, `Add`
  and `Zdd` are decision diagrams. Each one holds the manager handle and one
  reference to its node. `clone()` adds a reference and dropping removes it,
  so you never call `Cudd_Ref`/`Cudd_RecursiveDeref`. A manager lives as long
  as its last DD.
- **Method names** are the C++ names in snake_case, with
  `#[doc(alias = "BDD::ExistAbstract")]`. Arguments that C++ passes as
  pointers become slices or return values. For example, `BDD::SolveEqn`
  returns `(Bdd, Vec<Bdd>, Vec<usize>)`.
- **Numbers.** Indices, levels, counts and sizes are `usize`, phases and
  evaluation inputs are `bool`, and C's sentinel results (-1,
  `CUDD_CONST_INDEX`) are `None`, so programs need no casts. A number that does
  not fit C's `int` is an invalid argument.
- **Helpers beyond C++.** Exact counts (`count_u64`, `count_u128`,
  `count_minterm_over`), ADDs from a closure or a matrix (`add_from_fn`,
  `add_from_matrix`), `bdd_and_all`/`bdd_or_all`.
- **Errors.** Methods that can fail return `Result<_, CuddError>`. Failures
  include running out of memory, the node limit (`and_limit`, `ite_limit`,
  ...), timeouts and termination. Operators (`&`, `+`, ...) panic instead,
  because the C++ wrapper throws. Use the named method when you want the
  error. An error handler installed with `set_handler` receives the same
  messages as the C++ one. Each operation starts with a clear error code, so
  `read_error_code` is always that of the last one.
- **Mixing managers.** Named methods given DDs from two managers return
  `Err(CuddError::DifferentManager)`; operators and `bool`-returning methods
  such as `leq` panic. `==` between them is `false` and `partial_cmp` is
  `None`. Use `Bdd::transfer` to copy a BDD to another manager.
- **Argument checks.** Slices that C would read past the end (a `permute`
  map or `eval` input shorter than `read_size()`, `swap_variables` slices of
  different lengths, ...) give `Err(CuddError::InvalidArg)`.
- **Threads.** A `Cudd` and its DDs are not `Send`, so use one manager per
  thread. `cudd/tests/obj_testmulti.rs` runs four managers in four threads.
- **Dropping to the C API.** `mgr.manager()` borrows the `DdManager` for any
  function of the C-style port (`f.cudd()` is the `Cudd` that owns `f`).
  `Bdd::from_node(&mgr, node)` wraps a raw node and adds a reference;
  `Bdd::from_referenced(&mgr, node)` takes over a reference you already hold
  (after `ref_`, or a root returned by a `cudd::dddmp` loader). `f.node()`
  returns the raw handle. While that borrow is alive, DDs can be cloned and
  dropped (the reference counting is queued), but any other call into the
  object layer panics.
- **Storing and loading.** `f.store(path, &StoreOptions::default())`,
  `mgr.bdd_load(path, &LoadOptions::default())` and the `_to`/`_from`
  (writer/reader) and `array` variants store `Bdd`s and `Add`s in the dddmp
  text or binary format. They work around three C bugs that the C-style
  `cudd::dddmp` functions keep: the reference count of the constant one after a
  binary load, the dead counts after an ADD load, and the constant table after
  a store (`cudd/src/obj/DESIGN_OBJ.md`).
- **Callbacks** (the termination callback, hooks, output writers) run while the
  manager is busy, so they cannot call the object layer either. A panic in the
  termination callback is resumed after the interrupted operation has cleaned up.
  Do not let them own a `Cudd` or a DD: that is an `Rc` cycle, and the manager is
  never freed.
- **Iterating.** `f.cubes()` (BDD), `a.cubes()` (ADD, with values) and
  `z.sets()` (ZDD) iterate lazily over cubes and sets. They hold the manager's
  borrow until dropped, so collect them first if the loop body needs the
  manager. `Bdd`, `Zdd` and `Add` implement `Display`.
- **Output.** Printing methods write to the manager's stdout stream, which
  you can redirect with `set_stdout`. Methods with a `_to` suffix take an
  explicit writer.

### Examples

`cargo run --example <name>` (in `cudd-rs/`). Each example checks its own
result with `assert!`. Times are for the debug build (`cargo run`), excluding compilation.

| Example | Shows | Time |
|---------|-------|------|
| `quick_start` | the example of the root README: operators, `count_minterm`, `exist_abstract`, canonicity, `reduce_heap` | < 0.01 s |
| `n_queens` | building a BDD with operators, automatic sifting, `count_minterm`, `pick_one_minterm` (`cargo run --release --example n_queens -- 10` for 10 queens) | 1.4 s |
| `circuit_equiv` | equivalence of a ripple-carry and a carry-lookahead adder by node identity; a counterexample for a buggy adder | < 0.01 s |
| `reorder_sift` | `reduce_heap(CUDD_REORDER_SIFT)` taking `x0 y0 \| .. \| x9 y9` from 2047 to 21 nodes, `read_perm`/`read_inv_perm`, `shuffle_heap` | 0.01 s |
| `reachability` | a fixpoint loop with `and_abstract` (relational product) and `swap_variables` | 0.03 s |
| `add_arithmetic` | ADD `+ * max`, `find_max`, `eval`, `bdd_threshold`, `exist_abstract` as a sum | < 0.01 s |
| `add_matrix` | matrices as ADDs: `add_from_matrix`, `matrix_multiply`, and all-pairs shortest paths with the min-plus `triangle` | < 0.01 s |
| `zdd_sets` | families of sets with ZDDs: union, intersection, difference, `subset1`, unate product, inclusion, exact counting (`count_u64`), path enumeration | < 0.01 s |
| `dddmp_roundtrip` | storing BDDs with `dddmp` (text and binary, one or several roots), loading them into another manager, matching variables by name | 0.01 s |
| `usable_mutex_reach` | model checking Peterson's mutual exclusion (reachable states, invariant), and a counter's transition relation in a bad order with and without automatic sifting | 0.2 s |
| `usable_exact_cover` | exact covers with ZDDs (Knuth's example, domino tilings of a 6x6 board), k-subsets, enumerating members | 0.3 s |
| `usable_node_limit` | handling `Err(TooManyNodes)` from `and_limit` with a retry loop, the computed-table and free-list caveats, two managers and `transfer` | 1.4 s |
| `c_style_api` | the C-style API with explicit `ref_`/`recursive_deref`, `None` plus `read_error_code` on failure, `check_zero_ref` | 0.02 s |

## Status

Ported functions per package, from `python3 api/coverage.py`. The counts are
rows of the API inventory `api/api_map.csv`, which lists every C function,
including `static` helpers. A row counts as ported when a Rust item carries its
C name as `#[doc(alias)]`. "Verified" means that oracle, invariant and
differential tests against the C library pass (see `PROGRESS.md`).

| Package | C files | Ported | Status |
|---------|---------|-------:|--------|
| Core | cuddInit, cuddTable, cuddRef, cuddCache, cuddCheck, cuddAPI, cuddBddIte, cuddUtil (part) | 256/256 | verified |
| Support | st, mtr, epd, util, cuddApa | 130/139 | verified. Not ported: C allocation helpers, `util_pipefork` |
| BDD operations | cuddBddAbs, cuddAndAbs, cuddCof, cuddCompose, cuddGenCof, cuddSat, cuddLiteral, cuddEssent, cuddClip, cuddPriority, cuddSign, cuddSolve, cuddBddCorr, cuddUtil (part) | 198/206 | verified. The 8 missing rows are C memory and `st` callback helpers that owned Rust values replace |
| BDD reordering | cuddReorder, cuddWindow, cuddSymmetry, cuddGroup, cuddLinear, cuddAnneal, cuddGenetic, cuddExact, cuddInteract, cuddLevelQ | 142/142 | verified (all 21 methods) |
| ADDs | cuddAddAbs, cuddAddApply, cuddAddFind, cuddAddInv, cuddAddIte, cuddAddNeg, cuddAddWalsh, cuddMatMult, cuddHarwell, cuddBridge | 77/77 | verified |
| ZDDs | algebra: cuddZddSetop, cuddZddFuncs, cuddZddCount, cuddZddIsop, cuddZddPort, cuddZddMisc, cuddZddUtil; reordering: cuddZddReord, cuddZddGroup, cuddZddLin, cuddZddSymm | 140/140 | verified (algebra and reordering) |
| Approximation, export | cuddApprox, cuddSubsetHB, cuddSubsetSP, cuddDecomp, cuddSplit, cuddExport, cuddLCache, cuddRead | 103/105 | verified. The 2 missing rows are local-cache list helpers that a `Vec` replaces |
| dddmp | dddmp/*.c | 111/111 | testdddmp ported, and written files are byte-identical to C |
| C++ wrapper | cuddObj.hh, cuddObj.cc | 449/496 | 490 counting the 41 constructors and overloads whose C++ names (with spaces) rustdoc cannot alias. Not ported on purpose: the empty DDs and `DD::operator bool` (6 rows). Plus Rust conveniences such as dddmp store/load (`cudd/src/obj/DESIGN_OBJ.md`). testobj: all 602 filtered lines equal to the C++ binary; testmulti equals `multi.out` |
| Applications | nanotrav, testcudd, testextra | | done. nanotrav (`nanotrav/`): 13/13 golden configurations. testcudd and testextra (`ctests/`): 319/319 and 31/31 golden lines, and testcudd output identical to C for every reordering method |
| C ABI | `cudd.h` (crate `cudd-capi`, `capi/`; `unsafe` only there) | 468/468 functions | 7 project-written C test programs give the same output linked against the port as against the C library (`capi/ctests/run_diff.sh`); so do CUDD's testextra, testmulti and the full testobj (`run_upstream.sh`). Tested, not proven memory-safe: the crate's FFI code is `unsafe`. Valgrind found a heap overflow in the matrix readers that the output diffs had missed. It is fixed, and `capi/ctests/run_valgrind.sh` is now a gate |

### Caveat: linear sifting changes what the variables mean

`CUDD_REORDER_LINEAR` and `CUDD_REORDER_LINEAR_CONVERGE` (`CuddReorderingType::Linear` and `LinearConverge`) are not
plain reorderings. As in C, they apply XOR transformations to the variables. Afterwards a node's index denotes a
linear combination of the original variables, and the projection functions (`Cudd_bddIthVar`) are rewritten to
match. So `Cudd_Eval` with an assignment to the *original* variables can give a different answer from the function
you built: 164 of 5,760 points in one test, identical in C and the port. Functions built from the projection
functions after the reordering are consistent. Avoid the linear methods if you evaluate or interpret functions in
terms of the original variables. Other consequences, shared with C, are listed in `C_DEFECTS.md` (CD-086: leak
reports from `Cudd_CheckZeroRef`, and functions that expect `Cudd_bddIthVar` to be a single variable) and in
`C_DEFECTS_R2.md` (CD-164: the short-path and heavy-branch subsets and supersets and the `Gen` decompositions are
wrong, and `Cudd_SubsetCompress` crashes in C). In a test of 33 C functions, `Cudd_bddPickOneCube`, `Cudd_LargestCube`,
`Cudd_ShortestPath`, `Cudd_FindEssential`, `Cudd_bddCharToVect`, `Cudd_bddRestrict` and `Cudd_bddMakePrime` also
failed for some functions; the C-style layer of the port follows C in all of these.

**Functions with a variable argument silently return wrong results** after linear sifting: `exist_abstract`,
`univ_abstract`, `and_abstract`, `compose`, `cofactor`, `boolean_diff` (in a C test 12 to 45% of the results, CD-086).
The C-style layer and the C ABI follow C here. The **object layer refuses** such calls with `Err(InvalidArg)` (methods
with a plain result panic), and so do `eval`, `transfer`, `pick_one_cube`, dddmp storing and others that name variables.
The documentation of `Bdd` has the rules, and `cudd/tests/linear_refused.rs` checks about 100 operations. Printing,
dumping and `support` still work, but their indices then mean the combinations.

Linear sifting of **ZDDs** (`zdd_reduce_heap` with these methods) changes the families of sets themselves, without an
error (CD-077). All layers follow C in this. Don't use it.

## Verification

- **`PROGRESS.md`** has the status of each package, the integration log, and
  the list of deviations from C with their reasons. It also has the numbers
  behind every merge: difftest seeds and steps, and node counts compared
  with C.
- **Differential tests** (`difftest/`, `support-difftest/`) run random
  operation sequences in lockstep in the C library (through FFI) and in the
  port. After each step they compare truth tables, `Cudd_DagSize`, variable
  orders and printed output strictly. The manager counters (keys, dead nodes,
  slots, GC count, peak nodes) are compared strictly in the core, g1a (BDD), g2,
  g4b and g6 suites. The other suites compare them strictly until C's
  address-hashed computed table makes a cache hit on one side a miss on the
  other; from then on only the live state (`Cudd_CheckZeroRef`, size,
  order, `Cudd_DebugCheck`) is compared (the soft
  rule, `check_counters_soft` in `difftest/src/lib.rs`; see
  `VERIFICATION.md` §b.1).
- **Oracle tests** (`cudd/tests/oracle_*.rs`) compare each function with its
  truth-table meaning on small variable counts. They assert canonicity and
  run `Cudd_DebugCheck`/`Cudd_CheckKeys` after every test.
- **Ported C test programs** with their golden outputs: `testcudd`, `testextra`
  (`ctests/`), `testobj`, `testmulti`, `testdddmp`, `testmtr`, `testst`, and the
  nanotrav golden tests (`nanotrav/golden.py`).
- **Executable specification** (`spec/`, `spec-vs-c/`, report in
  `spec/REPORT.md`): it checks both C CUDD and the port against the
  documentation of each function. `spec/AMBIGUITIES.md` lists the places
  where the documentation is unclear.
- **Performance** (`bench/`, report in `bench/RESULTS.md`): it runs the same
  workloads on C and Rust. The geometric mean of the Rust/C time ratio over 52
  workloads is 0.95 (2026-12-23, on a quiet machine), with peak memory 11-45%
  below C (38% on average), and results equal to C. The hard counters are equal too, except on one
  cache-dependent workload (`image:40:gc`) where C itself varies between runs.
- **`VERIFICATION.md`** brings all methods together: differential testing,
  oracles, golden outputs, the C ABI, the executable spec, sanitizers on C,
  mutation testing (`verif/MUTATION_REPORT.md`), fault injection and Kani
  proofs (`verif/REPORT.md`), with the port bugs they found and the remaining
  gaps.

## Building and testing

```sh
cd cudd-rs
cargo build                       # whole workspace
cargo test -p cudd-rs             # library, oracle and ported C tests, doc-tests (no C needed)
cargo test --workspace            # also the differential tests against the C library
cargo doc -p cudd-rs --no-deps --open
cargo run --example n_queens
```

The crates `difftest`, `support-difftest`, `spec-vs-c` and `bench` link the
C library. They look for `lib/libcudd.a` and `include/cudd.h` under
`$CUDD_C_PREFIX`. The golden test of `ctests` also runs the C test binaries
from the C build tree (`$CUDD_C_BUILD`), and the scripts in `capi/ctests/`
build their C programs against `$CUDD_C_PREFIX`. To build the C library and
its test programs from `src_c/`, starting at the repository root:

```sh
# A git checkout gives the autotools files new timestamps, so make would try to
# regenerate them (and fail without automake 1.15); the four variables stop that.
AT='ACLOCAL=true AUTOCONF=true AUTOMAKE=true AUTOHEADER=true'
cd src_c && ./configure --prefix=$PWD/../cinstall --enable-obj --enable-dddmp CFLAGS='-O2 -g'
make -j4 $AT && make $AT install
make -j4 $AT check            # 30/30; also builds testcudd, testextra, nanotrav, testdddmp
cd ..
export CUDD_C_PREFIX=$PWD/cinstall CUDD_C_BUILD=$PWD/src_c
```

The defaults of both variables are paths on the machine where the port was
developed, so set them on any other machine.

The differential tests use fixed seeds by default. Set
`CUDD_DIFFTEST_SALT=<n>` for new random sequences and
`CUDD_DIFFTEST_SCALE=<n>` for longer runs (see `PROGRESS.md`, "Re-running the
differential tests"). With a debug build, `cargo test --workspace` took about
5–6 minutes when it had 242 tests (the integrator's last full run, the
stack-6 gate on 2026-12-14, passed 623 with 0 failed; some tests are ignored
by design, mostly strict `spec-vs-c` tests that fail on C), and
`cargo test -p cudd-rs` under a minute (timings from the X-docs work package;
after the package rename it ran 43 test binaries: 343 passed (59
doc-tests), 0 failed, 3 ignored; `journal/rename.md`).

## License

BSD-3-Clause, the license of CUDD. The original copyright notice is in
`LICENSE`.
