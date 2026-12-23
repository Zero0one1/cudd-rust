//! A faithful, 100% safe Rust port of CUDD 3.0, the Colorado University
//! Decision Diagram package.
//!
//! This crate is 100% safe Rust (`#![forbid(unsafe_code)]`). The separate
//! C-ABI crate `cudd-capi` necessarily uses `unsafe`. That crate is tested,
//! not proven, to be memory-safe.
//!
//! CUDD manipulates three kinds of decision diagrams:
//!
//! - **BDDs** (binary decision diagrams): Boolean functions, with complement
//!   edges;
//! - **ADDs** (algebraic decision diagrams): functions from Boolean vectors
//!   to `f64`, for matrices, costs and probabilities;
//! - **ZDDs** (zero-suppressed decision diagrams): families of sets.
//!
//! This crate is a function-by-function port of the C library (and of its C++ wrapper
//! and the `dddmp` storage package), not a redesign. The same operations in
//! the same variable order build the same graphs as C, with the same node
//! counts, reordering results and printed output (apart from address-dependent
//! output; see "Deviations from C"), and this is checked by differential tests
//! against the C library on random operation sequences. The crate has no `unsafe` code
//! (`#![forbid(unsafe_code)]`) and no dependencies.
//!
//! # Quick start
//!
//! ```
//! use cudd::obj::Cudd;
//!
//! let mgr = Cudd::new();
//! let x = mgr.bdd_new_var()?;
//! let y = mgr.bdd_new_var()?;
//! let f = &x & &y | !&x;              // operators: & | ^ ! and - (and-not)
//! assert!(&x & &y <= f);              // <= is implication (Cudd_bddLeq)
//! assert_eq!(f.count_minterm(2)?, 3.0);
//! let g = f.exist_abstract(&x)?;      // exists x. f
//! assert!(g.is_one());
//! # Ok::<(), cudd::obj::CuddError>(())
//! ```
//!
//! The examples in `cudd/examples/` are complete programs (n-queens,
//! circuit equivalence, reordering, ADD matrices and shortest paths, ZDD set
//! families, dddmp storage, and the C-style API):
//! `cargo run --example n_queens`.
//!
//! # Two layers
//!
//! | | [`obj`] (recommended) | [`cudd`] (C-style) |
//! |---|---|---|
//! | Port of | the C++ wrapper `cuddObj.hh` | the C API `cudd.h` |
//! | Manager | [`obj::Cudd`], a cheap cloneable handle | [`DdManager`], owned |
//! | Diagrams | [`obj::Bdd`], [`obj::Add`], [`obj::Zdd`] own a reference | [`DdNode`], a `Copy` handle with no ownership |
//! | Reference counting | automatic (`Clone` refs, `Drop` derefs) | by hand: [`DdManager::ref_`], [`DdManager::recursive_deref`] |
//! | Errors | `Result<_, CuddError>`; operators panic | `Option<DdNode>` (`None` is C's `NULL`) plus [`DdManager::read_error_code`] |
//! | Names | C++ member names in snake_case | C function names without `Cudd_`, in snake_case |
//!
//! The layers mix freely. [`obj::Cudd::manager`] borrows the [`DdManager`]
//! behind a `Cudd`, [`obj::Bdd::node`] gives the raw handle of a DD, and
//! [`obj::Bdd::from_node`] / [`obj::Bdd::from_raw`] wrap a node returned by
//! a C-style call (taking a new reference), and [`obj::Bdd::from_referenced`]
//! takes over a reference the caller already holds. [`obj::Bdd::cudd`] is the
//! `Cudd` that owns a DD. Do not call the object layer while a `manager()`
//! borrow is alive: both use the same `RefCell`.
//!
//! Other modules: [`dddmp`] (store and load DDs in the `dddmp` text, binary
//! and CNF formats; C-style; the object layer has [`obj::Bdd::store`],
//! [`obj::Cudd::bdd_load`] and friends), and the support libraries [`st`] (hash tables),
//! [`mtr`] (variable group trees), [`epd`] (extended-precision doubles) and
//! [`util`] (C `printf` formatting, the UCB `qsort`, CPU time).
//!
//! # Finding the Rust name of a C function
//!
//! Every ported function carries `#[doc(alias = "...")]` with its C (or C++)
//! name, so **typing the C name in the rustdoc search box finds it**
//! (`Cudd_bddAnd`, `Cudd_RecursiveDeref`, `Dddmp_cuddBddStore`,
//! `BDD::ExistAbstract`, ...). Its doc comment starts with "Port of `...`".
//! The naming rules are:
//!
//! | C / C++ | Rust |
//! |---|---|
//! | `Cudd_bddAnd(dd, f, g)` | `dd.bdd_and(f, g)` ([`DdManager::bdd_and`]) |
//! | `Cudd_ReadOne(dd)` | `dd.read_one()` |
//! | `Cudd_Ref(f)` (a keyword clash) | `dd.ref_(f)` |
//! | `Cudd_zddUnion(dd, p, q)` | `dd.zdd_union(p, q)` |
//! | `Cudd_Not(f)`, `Cudd_Regular(f)`, `Cudd_IsComplement(f)` | `f.not()`, `f.regular()`, `f.is_complement()` ([`DdNode`] methods) |
//! | `Cudd_T(f)`, `Cudd_E(f)`, `Cudd_V(f)` | `dd.t(f)`, `dd.e(f)`, `dd.v(f)` |
//! | `Cudd_Init(..)`, `Cudd_Quit(dd)` | [`DdManager::init`] ([`DdManager::new`] for the default sizes), `drop(dd)` |
//! | `Dddmp_cuddBddStore(..)` | [`dddmp::cudd_bdd_store`] (free function) |
//! | internal `cuddBddAndRecur` | `cudd_bdd_and_recur` (crate-private) |
//! | `CUDD_REORDER_SIFT`, `CUDD_MEMORY_OUT`, ... | same names, re-exported at the crate root ([`CUDD_REORDER_SIFT`]); the types are enums ([`CuddReorderingType`], [`CuddErrorType`]) |
//! | C++ `BDD::ExistAbstract`, `Cudd::bddVar(i)` | [`obj::Bdd::exist_abstract`], [`obj::Cudd::bdd_var`] |
//!
//! Arguments keep the C order. Out-parameters become return values (tuples),
//! arrays become slices or `Vec`, `FILE *` becomes `&mut dyn std::io::Write`
//! (output) or a reader type (input), and `char **names` becomes
//! `Option<&[&str]>` or a slice of `Option<String>`. Functions that return
//! `int` status codes still do (1 for success, 0 for failure, as in C).
//! Printing functions write to the manager's output stream (C's `dd->out`,
//! [`DdManager::set_stdout`]) and produce the same text as C, except for
//! address-dependent node names.
//!
//! # Reference counting in the C-style layer
//!
//! The rules are exactly those of C CUDD:
//!
//! - A node returned by a function is **not referenced**. Reference it with
//!   [`DdManager::ref_`] before the next call that can create nodes (any such
//!   call can garbage-collect unreferenced nodes or reorder variables).
//! - Release it with [`DdManager::recursive_deref`] (BDDs and ADDs) or
//!   [`DdManager::recursive_deref_zdd`] (ZDDs) when it is no longer needed.
//!   [`DdManager::deref`] (`Cudd_Deref`) only decrements the count of the top
//!   node and is meant for returning a node to a caller.
//! - Projection functions ([`DdManager::bdd_ith_var`]) and constants are
//!   permanently referenced by the manager; referencing them is not required.
//! - Handles stay valid across garbage collection and reordering as long as
//!   they are referenced. Handle equality is function equality (canonicity).
//! - [`DdManager::check_zero_ref`] reports nodes still referenced at the end
//!   of a computation; [`DdManager::debug_check`] and
//!   [`DdManager::check_keys`] check the unique table.
//! - Functions that mark nodes while walking a graph (e.g. `dag_size`,
//!   `support_indices`) take `&mut self`, even where C treats them as
//!   read-only.
//!
//! `cargo run --example c_style_api` shows the pattern, including the clean-up
//! on failure paths.
//!
//! # Errors
//!
//! - **C-style layer.** A function that builds a node returns
//!   `Option<DdNode>`; `None` is C's `NULL` and [`DdManager::read_error_code`]
//!   gives the reason ([`CuddErrorType`]: out of memory, too many nodes, time
//!   limit, termination callback, invalid argument, ...). Clear it with
//!   [`DdManager::clear_error_code`]. Node limits (`bdd_and_limit`, ...) are
//!   checked when the node free list is empty, as in C, so they are not exact.
//! - **Object layer.** Fallible methods return `Result<_, obj::CuddError>`, whose
//!   `Display` is the C++ wrapper's message. Operators (`&`, `|`, `+`, ...)
//!   panic instead, as the C++ operators throw; use the named method
//!   (`and`, `or`, `plus`, ...) to handle the error. The C++ error handlers
//!   (`set_handler`, ...) are called before the `Err` is returned, except for
//!   a node limit exceeded by a DD method (`and_limit`, ...), as in C++.
//!   Each operation starts with a clear error code, so there is nothing to
//!   clear by hand ([`obj::Cudd::read_error_code`]).
//!   The object layer checks the arguments that C would read out of bounds
//!   (slices shorter than the number of variables, variable indices out of
//!   range) and returns `Err(CuddError::InvalidArg)` without calling C.
//!   Named methods given DDs of two managers return
//!   `Err(CuddError::DifferentManager)`; the operators panic.
//! - Running out of memory aborts the process, as Rust allocation failures do.
//!   C's `MMalloc`-returns-`NULL` paths are kept but unreachable; the manager's
//!   own memory limit (`max_memory`, `set_max_memory`) works as in C.
//! - **Threads.** A manager is single-threaded (in C as well). `obj::Cudd` and
//!   its DDs are not `Send`; use one manager per thread.
//! - **Panics (V-panic).** Where C returns an error code or `NULL`, the port
//!   does too and does not panic (checked by the seeded fuzzers
//!   `tests/fuzz_api.rs`, `tests/fuzz_obj.rs` and `tests/fuzz_files.rs`).
//!   Where C has undefined behaviour (out-of-range indices, short arrays,
//!   bad permutations, stale or foreign handles, re-entrant reordering, ...)
//!   the C-style layer may panic, or overflow the stack for handles of freed
//!   or foreign nodes. The object layer checks the arguments for which this
//!   is cheap and returns `Err(CuddError::DifferentManager)` for DDs of
//!   another manager and `Err(CuddError::InvalidArg)` for invalid arguments;
//!   methods without a `Result` panic with a message starting with
//!   `"Invalid argument:"`; see the panic contract in `src/obj/DESIGN_OBJ.md`.
//!   The unique table (`ddResizeTable`), the dddmp loaders and
//!   `Cudd_addHarwell` fail with `CUDD_MEMORY_OUT` or a load error when an
//!   allocation sized by an argument or a file fails, as in C; malformed
//!   dddmp files fail to load in both layers.
//!   On such a failure the port first calls the `MMoutOfMemory` handler
//!   (`cudd::api::install_out_of_memory_handler`), as C's `MMalloc` does:
//!   the default handler prints a message and exits with status 1; install
//!   `util::out_of_mem_silent` to get the error result instead.
//!
//! # Status
//!
//! Function counts are rows of the API inventory (`api/api_map.csv`, all C
//! functions including `static` helpers) that have a Rust port, measured by
//! `python3 api/coverage.py`. "Verified" means truth-table oracle tests,
//! invariant checks, and differential tests against the C library (same
//! results, same node counts) pass; see `PROGRESS.md`.
//!
//! | Package | C files | Status |
//! |---|---|---|
//! | Core | cuddInit, cuddTable, cuddRef, cuddCache, cuddCheck, cuddAPI, cuddBddIte, cuddUtil (part) | verified; 256/256 |
//! | Support | st, mtr, epd, util, cuddApa | verified; 130/139 (the rest are C allocation helpers) |
//! | BDD operations | cuddBddAbs, cuddAndAbs, cuddCof, cuddCompose, cuddGenCof, cuddSat, cuddLiteral, cuddEssent, cuddClip, cuddPriority, cuddSign, cuddSolve, cuddBddCorr, cuddUtil (part) | verified; 198/206 (the other 8 are C memory and `st` callback helpers that owned Rust values replace) |
//! | BDD reordering | cuddReorder, cuddWindow, cuddSymmetry, cuddGroup, cuddLinear, cuddAnneal, cuddGenetic, cuddExact, cuddInteract, cuddLevelQ | verified; all 21 methods, 142/142 |
//! | ADDs | cuddAddAbs, cuddAddApply, cuddAddFind, cuddAddInv, cuddAddIte, cuddAddNeg, cuddAddWalsh, cuddMatMult, cuddHarwell, cuddBridge | verified; 77/77 |
//! | ZDD algebra | cuddZddSetop, cuddZddFuncs, cuddZddCount, cuddZddIsop, cuddZddPort, cuddZddMisc, cuddZddUtil | verified; 140/140 for all ZDD files |
//! | ZDD reordering | cuddZddReord, cuddZddGroup, cuddZddLin, cuddZddSymm | verified; [`DdManager::zdd_reduce_heap`], ZDD auto-reordering, `Cudd_zddShuffleHeap`, `Cudd_zddSymmProfile`, `Cudd_MakeZddTreeNode`, and `Cudd_zddVarsFromBddVars` with existing ZDD variables |
//! | Approximation, decomposition, export | cuddApprox, cuddSubsetHB, cuddSubsetSP, cuddDecomp, cuddSplit, cuddExport, cuddLCache, cuddRead | verified; 103/105 |
//! | dddmp | dddmp/*.c | ported, verified against C (byte-identical files); 111/111 |
//! | C++ wrapper | cuddObj.hh, cuddObj.cc | ported: 490/496 (449 matched by `coverage.py`, plus 41 constructors and overloads whose C++ names rustdoc cannot alias); not ported on purpose: the empty DDs and `DD::operator bool`; plus Rust conveniences (dddmp store/load, `from_referenced`, `Zdd::count_u64`, ...). testobj matches the C++ binary on all 602 filtered lines |
//! | Applications | nanotrav, testcudd, testextra | done, in the workspace crates `nanotrav` (13/13 golden configurations) and `ctests` (testcudd 319/319, testextra 31/31 golden lines) |
//!
//! # Deviations from C
//!
//! The port follows the C source, including its quirks. The full list, with
//! reasons and the checks behind each entry, is in `PROGRESS.md` ("Deviations
//! from C"). The ones a user can observe:
//!
//! - **No addresses.** A [`DdNode`] is an arena index with a complement bit.
//!   Where C hashes or compares pointers, the port uses the handle. Results,
//!   node counts and variable orders are the same as C, but cache hit
//!   statistics, cache size and memory-in-use figures can differ slightly,
//!   and printed node IDs and `st` table iteration order (e.g. in `DumpDot`)
//!   differ from C's address-based ones.
//! - **At most 2^28 nodes** per manager (handles are 32 bits). Beyond that,
//!   node allocation fails with `CUDD_MEMORY_OUT`, as a failed allocation
//!   does in C.
//! - **Undefined behaviour in C is defined here.** Where C reads out of
//!   bounds, dereferences `NULL` or uses an uninitialised value, the port does
//!   the evident intended thing or panics, and the entry in `PROGRESS.md`
//!   says which. Example: `Cudd_bddIsVar(!x)` returns 0.
//! - **C defects that are kept** (so that results match C), for example: a
//!   binary `dddmp` load dereferences the constant one once without having
//!   referenced it (the object layer's loads give the reference back);
//!   `Cudd_SplitSet` leaks references; `Cudd_addResidue`
//!   rejects some arguments the documentation allows.
//! - **Callbacks.** Hooks (`Cudd_AddHook`) are `fn` pointers (they are
//!   compared by identity); termination and timeout callbacks are closures;
//!   `ddReportRefMess` panics where C calls `abort()`.
//! - **C++ wrapper.** No "empty" DDs; C++ bugs fixed (`Cudd::Xeqy` for
//!   ADDs, `IteConstant`/`EvalConst` now return `Option`, `Cudd::Read` for
//!   BDDs, `ZDD::operator<=` no longer breaks the next garbage collection);
//!   see `cudd/src/obj/DESIGN_OBJ.md`.
//!
//! # More documentation
//!
//! In the source repository: `README.md` (overview, status, how to run the
//! tests), `DESIGN.md` (the porting contract), `cudd/CORE_API.md` (core
//! conventions for contributors), `cudd/src/obj/DESIGN_OBJ.md` (the object
//! layer), `PROGRESS.md` (status, verification log and deviations), and the
//! original CUDD documentation for the semantics of each function.
#![forbid(unsafe_code)]

pub mod epd;
pub mod mtr;
pub mod st;
pub mod util;

pub mod cudd;
pub mod dddmp;
pub mod obj; // X-cpp: RAII layer (port of cplusplus/cuddObj)

#[cfg(kani)]
#[doc(hidden)]
pub mod verif_kani; // VERIF-1: Kani proof harnesses (cargo kani only)

pub use crate::cudd::cudd_h::*;
pub use crate::cudd::cudd_int::{DdManager, DdNode, CUDD_CONST_INDEX, CUDD_MAXINDEX, DD_NON_CONSTANT};
pub use crate::cudd::util::DdGen;
pub use crate::cudd::add_apply::{DdAop, DdMaop}; // G3-add
