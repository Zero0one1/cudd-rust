# cudd-rs

A port of CUDD 3.0 (the Colorado University Decision Diagram package) to
safe Rust (`#![forbid(unsafe_code)]`). The crate `cudd` has two layers:

- `cudd::cudd`: a faithful port of the C API. Its centre is `DdManager`, and
  nodes are `DdNode` handles that you reference and dereference yourself, as
  in C (`Cudd_Ref`/`Cudd_RecursiveDeref`). See `cudd/CORE_API.md`.
- `cudd::obj`: the object layer ported from CUDD's C++ wrapper
  (`cplusplus/cuddObj.hh`). Its types count references for you. Most
  programs should use this layer. See `cudd/src/obj/DESIGN_OBJ.md`.

## Using cudd-rs

```rust
use cudd::obj::Cudd;

fn main() -> Result<(), cudd::obj::CuddError> {
    let mgr = Cudd::new();
    let x = mgr.bdd_new_var()?;
    let y = mgr.bdd_new_var()?;
    let f = &x & &y | !&x;            // operators: & | ^ ! - (and-not), += etc.
    assert!(&x & &y <= f);            // <= is implication (Cudd_bddLeq)
    let g = f.exist_abstract(&x)?;    // C++ method names in snake_case
    assert!(g.is_one());
    Ok(())
}
```

- **Types.** `Cudd` is a cheap, cloneable handle to a manager. `Bdd`, `Add`
  and `Zdd` are decision diagrams. Each one holds the manager handle and one
  reference to its node. `clone()` adds a reference and dropping removes it,
  so you never call `Cudd_Ref`/`Cudd_RecursiveDeref`. A manager lives as long
  as its last DD.
- **Method names** are the C++ names in snake_case. Every method carries a
  `#[doc(alias = "BDD::ExistAbstract")]`, so rustdoc search finds the C++
  name. Arguments that C++ passes as pointers are slices or return values.
  Example: `BDD::SolveEqn` returns `(Bdd, Vec<Bdd>, Vec<i32>)`.
- **Errors.** Methods that can fail return `Result<_, CuddError>`. Failures
  include running out of memory, the node limit (`and_limit`, `ite_limit`,
  ...), timeouts and termination. Operators (`&`, `+`, ...) panic instead, as
  the C++ wrapper throws. Use the named method when you want the error. An
  error handler installed with `set_handler` receives the same messages as
  the C++ one.
- **Mixing managers.** Combining DDs from two managers panics. `==` between
  them is `false`. Use `Bdd::transfer` to copy a BDD to another manager.
- **Threads.** A `Cudd` and its DDs are not `Send`: use one manager per
  thread. `cudd/tests/obj_testmulti.rs` runs four managers in four threads.
- **Dropping to the C API.** `mgr.manager()` borrows the `DdManager` for any
  function of the C-style port. `Bdd::from_node(&mgr, node)` wraps a raw node
  and adds a reference, and `f.node()` returns the raw handle. While that borrow
  is alive, DDs can be cloned and dropped (the reference counting is queued), but
  any other call into the object layer panics.
- **Callbacks** (the termination callback, hooks, output writers) run while the
  manager is busy, so they cannot call the object layer either. A panic in the
  termination callback is resumed after the interrupted operation has cleaned up.
  Do not let them own a `Cudd` or a DD: that is an `Rc` cycle, and the manager is
  never freed.
- **Output.** Printing methods write to the manager's stdout stream, which
  can be redirected with `set_stdout`. Methods with a `_to` suffix take an
  explicit writer.

Examples (`cargo run --release --example <name>` in `cudd/`):

| Example | Shows |
|---------|-------|
| `n_queens` | building a BDD with operators, `count_minterm`, `pick_one_minterm` |
| `reachability` | a fixpoint loop with `and_abstract` (relational product) and `swap_variables` |
| `add_arithmetic` | ADD `+ * max`, `find_max`, `eval`, `bdd_threshold`, `exist_abstract` as a sum |

The C++ test programs are ported as `cudd/tests/obj_testobj.rs` (checked
against `test.out`) and `cudd/tests/obj_testmulti.rs` (checked against
`multi.out`). The status of the port is in `PROGRESS.md`.
