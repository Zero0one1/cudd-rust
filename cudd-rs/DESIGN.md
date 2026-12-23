# cudd-rs v2: design contract

This is a **faithful, 100% safe Rust port of CUDD 3.0** (`../src_c`, upstream `cuddorg/cudd`
commit `774ee84`). It is *not* a redesign. Every agent working on this crate must follow this
document. If something here is wrong or blocks you, write it in `PROGRESS.md` under "Design issues"
instead of silently deviating.

The previous attempt (`../trans_rs`) is kept for later review. **Do not copy code from it.** Its
core representation is unsound: there are two terminals plus complement edges, so false can be
`0` or `!1`; several operations return wrong results, and `bdd_get_one_assignment` loops forever on
40% of inputs. (An earlier note here said that constrain, restrict, and_abstract and xor_exist_abstract
hang. That was a probe artefact, corrected in `review.md`.)

## 1. Goals

1. A pure safe-Rust CUDD that people can use: full feature coverage over time, an API that maps
   1:1 onto the C API (so C users can migrate and so we can test against C), and speed within a
   small factor of C.
2. A testbed for verification. The port must be *checkable* against the C implementation
   (differential testing) and against a spec (truth tables and invariants). Because the port is
   faithful, the same operations in the same variable order must give the **same DAG sizes** as C,
   and nanotrav must reproduce the C golden outputs.

## 2. Workspace layout

```
cudd-rs/
  Cargo.toml          workspace
  cudd/               library crate `cudd`; #![forbid(unsafe_code)]
    src/lib.rs
    src/st/ mtr/ epd/ util/    support libraries (port of st/, mtr/, epd/, util/)
    src/cudd/<file>.rs         one Rust module per C file: cuddTable.c -> table.rs,
                               cuddBddIte.c -> bdd_ite.rs, cuddZddSetop.c -> zdd_setop.rs, ...
    src/dddmp/                 port of dddmp/
    tests/                     truth-table oracle tests, invariant tests, ported C tests
  difftest/           crate that links the C libcudd via FFI (unsafe FFI, as in the other C-linking test crates) and
                      runs random operation sequences against both implementations
  nanotrav/           (later) port of nanotrav; must reproduce ../src_c/nanotrav/*.out
```

The C library is prebuilt (scratch, not in git) at `/utils/trans_proj/.temp/cinstall`
(`lib/libcudd.a`, `include/cudd.h`). `difftest/build.rs` reads env `CUDD_C_PREFIX`, defaulting to
that path. Scratch files go in `/utils/trans_proj/.temp/`, **never `/tmp`**.

## 3. Core representation (mirrors cuddInt.h)

- **Edge handle**: `pub struct DdNode(u32)` — `Copy`, `Eq`, `Hash`, `Ord`. This plays the role
  of a C `DdNode *`: bit 0 is the complement bit, bits 4.. are the arena index (bits 1..3
  are zero, so the value is the pseudo address `index << 4 | c` the hash functions use;
  the arena holds at most 2^28 nodes; PERF). Use the accessors, never the raw bits. Provide
  `Cudd_Not` -> `.not()`, `Cudd_Regular` -> `.regular()`, `Cudd_Complement` -> `.complement()`,
  `Cudd_IsComplement` -> `.is_complement()`, `Cudd_NotCond` -> `.not_cond(bool)`.
  Ordering (`<`) on handles replaces C pointer comparison (the unique-table chains are sorted by
  `(T, E)` and several algorithms normalise argument order by pointer value).
- **Arena**: `Vec<Node>` in the manager. A node has `index: u32`, `ref_: u32` (wraps at 2^32, as
  in 64-bit C), `next: u32` (unique-table chain, a NIL sentinel), and `T`/`E` edges **or**
  a constant value `f64`. Encode the union safely, e.g. store the value's `to_bits()` across the
  two child words, or use an enum.
- **Constants**: exactly as in C. There is one `one` node (value 1.0); BDD false is `one.not()`.
  `zero` (value 0.0), `plusinfinity` and `minusinfinity` are distinct ADD constants. ADD/ZDD
  constants are unique per value (`cuddUniqueConst`, with an epsilon comparison as in C).
- **Canonical form**: as in CUDD, the *then* child of a stored BDD node is never complemented.
  Do not invent other normalisation rules.
- **Unique table**: per-level subtables (`DdSubtable`) with bucket arrays and chains through
  `next`, using the same hash (`ddHash` with `DD_P1`, `DD_P2`), resizing (`cuddRehash`), keys and
  dead counts, and `maxKeys` policy. ZDDs have their own subtables (`subtableZ`, `permZ`). A
  constant table. `perm`/`invperm` (plus the `Z` variants).
- **Reference counting and GC**: C semantics exactly. A node with `ref_ == 0` is *dead* but stays
  in the unique table until `cuddGarbageCollect`, and can be resurrected (`cuddReclaim`). GC
  frees dead nodes to a free list and clears cache entries that mention dead nodes. Recursive
  procedures `cuddRef`/`cuddDeref`/`Cudd_RecursiveDeref` intermediates exactly as the C code does.
- **Computed table**: port of `cuddCache.c` (`cuddCacheInsert`/`Lookup` with 1, 2 and 3 operands,
  the operator tags, hashing, resizing, and flush on GC). Operator tags (`DD_BDD_ITE_TAG` etc.)
  are the same constants. Functions that C caches through their own function pointer (`cuddCacheLookup2(dd, Cudd_bddAnd, ...)`)
  get a unique tag per function (an enum or `const` table).
- **NULL and errors**: internal `cudd*Recur` functions return `Option<DdNode>`; `None` is C's
  `NULL`. The manager keeps `error_code: CuddErrorType` as in C. Public `Cudd_*` wrappers keep the
  reordering retry loop (`do { dd->reordered = 0; res = recur(..) } while (dd->reordered == 1)`)
  and return `Option<DdNode>` too, so we can test C failure behaviour. A thin `Result`
  layer can come later.
- **Dynamic reordering** can happen inside `cuddUniqueInter` exactly as in C (auto-dyn sets
  `reordered = 1` and returns `NULL`, the outer loop retries). Do not simplify this away.
- **Hooks, time limits, termination callbacks, out-of-memory handlers**: termination and timeout
  callbacks are Rust closures (`Box<dyn FnMut(..)>`); hooks and out-of-memory handlers are `fn`
  pointers, as in C. Port behaviour, including the
  periodic checks in `cuddUniqueInter`.
- **Recursion**: keep the C recursion structure. (Stack depth is bounded by the number of
  variables times a small constant, as in C.)

## 4. API

- `pub struct DdManager` with methods named after the C function: drop `Cudd_`, keep the rest
  snake_cased. For example `Cudd_bddAnd` -> `bdd_and`, `Cudd_RecursiveDeref` -> `recursive_deref`,
  `Cudd_Ref` -> `ref_`, `Cudd_ReadOne` -> `read_one`, `Cudd_zddUnion` -> `zdd_union`.
  Internal `cudd*` functions keep their names too: `cuddBddAndRecur` -> `cudd_bdd_and_recur`
  (`pub(crate)`).
- Every ported function has a doc comment naming its C origin and `#[doc(alias = "Cudd_bddAnd")]`.
- Argument order is the same as C. Out-parameters become return values (tuples), arrays become
  slices or `Vec`, `FILE *` becomes `&mut dyn std::io::Write` or `Read`, `char **names` becomes
  `Option<&[&str]>`.
- `Cudd_Init(numVars, numVarsZ, numSlots, cacheSize, maxMemory)` -> `DdManager::init(..)` with the
  same defaults (`CUDD_UNIQUE_SLOTS`, `CUDD_CACHE_SLOTS`).
- Printing functions (`Cudd_PrintInfo`, `Cudd_PrintDebug`, `Cudd_DumpDot`, ...) must produce the
  **same text** as C (needed for the nanotrav golden outputs).
- Numbers: `double`→`f64`, `int`→`i32`/`usize` as appropriate, `long`→`i64`, `DdApaNumber`→`Vec<u32>`
  (`DdApaDigit` = `u32`), `EpDouble` from `epd`.
- Global mutable state in C (e.g. static variables in reordering code, `util` random seeds)
  becomes manager fields or a local context struct. `Cudd_Random` must reproduce C's generator
  bit for bit (used by reordering methods and the tests).

## 5. Verification gates (a module is "done" only when all of these pass)

1. `cargo build` with zero warnings, `cargo test` green, `#![forbid(unsafe_code)]` in `cudd`.
2. **Invariants**: `Cudd_DebugCheck` and `Cudd_CheckKeys` (port of `cuddCheck.c`) report no errors
   after every test. Tests use the helper `assert_invariants(&dd)`.
3. **Truth-table oracle** (`cudd/tests/oracle_*.rs`): for small n (≤ 8 variables), each function's
   result is compared with its mathematical spec on all assignments, **and canonicity is
   asserted**: functions with equal truth tables get equal handles.
4. **Differential** (`difftest`): random operation sequences run in both C and Rust, comparing
   truth tables, `Cudd_DagSize`, `Cudd_ReadNodeCount`, and (for reordering) the resulting
   variable order and size. Same algorithm ⇒ same numbers. Each module adds its functions to the
   random-operation generator.
5. **Ported C tests**: `testcudd.c`, `testextra.c`, `testmtr.c`, `testdddmp.c`, and later nanotrav
   golden outputs. Run them the way `../src_c/*/test_*.test.in` does, with the same timing filter.
6. No test may hang. Use small sizes and keep the whole suite under a few minutes.

## 6. Working rules for agents

- Read the C source of the functions you port; port them function by function. Don't port from
  memory of what CUDD "probably" does.
- Keep the C structure (same helper functions, same names, same terminal cases, same cache
  usage). Idiomatic changes are fine *inside* a function only if they keep behaviour identical.
- If something cannot be done in safe Rust without a semantic change, record it in
  `PROGRESS.md` → "Deviations" with the reason.
- Update `PROGRESS.md` (your module rows plus a short log line) and commit with a clear message
  after each coherent step. Never push. Never rewrite history.
- Report honestly. A function counts as ported only when its C body has been fully translated and
  the gates pass. Note stubs or partial ports as such. Never mark anything complete with failing
  or skipped tests.
