> [!WARNING]
> Agent-written documentation for the **discontinued** 2025 translation in `trans_rs/`, which gives wrong results. Do not use it. For the new port, see [cudd-rs/README.md](cudd-rs/README.md).

# Migration Guide: C CUDD → Rust CUDD

This guide helps you migrate from the C version of CUDD to the safe Rust implementation.

## Overview

The Rust CUDD library provides the same core functionality as C CUDD, but with:
- **Memory safety** - No use-after-free, no memory leaks
- **Type safety** - Compile-time guarantees
- **Modern error handling** - `Result` instead of null pointers
- **Idiomatic Rust** - Follows Rust conventions and best practices

## Quick Comparison

| Aspect | C CUDD | Rust CUDD |
|--------|--------|-----------|
| **Manager creation** | `Cudd_Init(...)` | `DdManager::new()` |
| **Variable creation** | `Cudd_bddIthVar(mgr, i)` | `mgr.bdd_ith_var(i)` |
| **Reference counting** | `Cudd_Ref()`, `Cudd_RecursiveDeref()` | Automatic (Rust ownership) |
| **Error handling** | NULL pointers | `Result<NodeRef, CuddError>` |
| **Memory management** | Manual malloc/free | Automatic (RAII) |

## API Mapping Table

### Manager Operations

| C CUDD | Rust CUDD | Notes |
|--------|-----------|-------|
| `Cudd_Init(numVars, ...)` | `DdManager::new()` | Rust version grows dynamically |
| `Cudd_Quit(mgr)` | Drop `mgr` | Automatic cleanup |
| `Cudd_ReadSize(mgr)` | `mgr.num_vars()` | |
| `Cudd_ReadNodeCount(mgr)` | `mgr.read_node_count()` | |
| `Cudd_ReadPeakNodeCount(mgr)` | `mgr.read_peak_node_count()` | |

### BDD Operations

| C CUDD | Rust CUDD | Notes |
|--------|-----------|-------|
| `Cudd_bddIthVar(mgr, i)` | `mgr.bdd_ith_var(i)` | Returns `Result<NodeRef>` |
| `Cudd_bddNewVar(mgr)` | `mgr.bdd_new_var()` | Creates next variable |
| `Cudd_Not(f)` | `mgr.bdd_not(f)` | |
| `Cudd_bddAnd(mgr, f, g)` | `mgr.bdd_and(f, g)` | Returns `Result<NodeRef>` |
| `Cudd_bddOr(mgr, f, g)` | `mgr.bdd_or(f, g)` | Returns `Result<NodeRef>` |
| `Cudd_bddXor(mgr, f, g)` | `mgr.bdd_xor(f, g)` | Returns `Result<NodeRef>` |
| `Cudd_bddIte(mgr, f, g, h)` | `mgr.bdd_ite(f, g, h)` | Returns `Result<NodeRef>` |
| `Cudd_bddExistAbstract(mgr, f, cube)` | `mgr.bdd_exist(f, cube)` | Returns `Result<NodeRef>` |
| `Cudd_bddUnivAbstract(mgr, f, cube)` | `mgr.bdd_forall(f, cube)` | Returns `Result<NodeRef>` |
| `Cudd_bddCompose(mgr, f, g, v)` | `mgr.bdd_compose(f, v, g)` | Returns `Result<NodeRef>` |
| `Cudd_bddVectorCompose(mgr, f, vec)` | `mgr.bdd_vector_compose(f, vec)` | Returns `Result<NodeRef>` |
| `Cudd_bddPermute(mgr, f, perm)` | `mgr.bdd_substitute(f, perm)` | Returns `Result<NodeRef>` |
| `Cudd_bddConstrain(mgr, f, c)` | `mgr.bdd_constrain(f, c)` | Returns `Result<NodeRef>` |
| `Cudd_bddRestrict(mgr, f, c)` | `mgr.bdd_restrict(f, c)` | Returns `Result<NodeRef>` |
| `Cudd_Support(mgr, f)` | `mgr.bdd_support(f)` | Returns `Vec<NodeRef>` |
| `Cudd_DagSize(f)` | `mgr.bdd_dag_size(f)` | Returns `usize` |
| `Cudd_CountMinterm(mgr, f, nvars)` | `mgr.bdd_count_minterm(f, nvars)` | Returns `f64` |
| `Cudd_CountPath(f)` | `mgr.bdd_path_count(f)` | Returns `u64` |

### Advanced BDD Operations (v0.2.0+, v0.3.0+)

| C CUDD | Rust CUDD | Notes |
|--------|-----------|-------|
| `Cudd_bddAndAbstract(mgr, f, g, cube)` | `mgr.bdd_and_abstract(f, g, cube)` | v0.2.0: Returns `Result<NodeRef>` |
| `Cudd_bddXorExistAbstract(mgr, f, g, cube)` | `mgr.bdd_xor_exist_abstract(f, g, cube)` | v0.2.0: Returns `Result<NodeRef>` |
| `Cudd_bddPickOneCube(mgr, f)` | `mgr.bdd_pick_one_cube(f)` | v0.2.0: Returns `Result<Vec<u8>>` |
| `Cudd_UnderApprox(mgr, f, nvars, thresh, safe, quality)` | `mgr.bdd_under_approx(f, nvars, thresh, safe, quality)` | v0.3.0: Returns `Result<NodeRef>` |
| `Cudd_OverApprox(mgr, f, nvars, thresh, safe, quality)` | `mgr.bdd_over_approx(f, nvars, thresh, safe, quality)` | v0.3.0: Returns `Result<NodeRef>` |
| `Cudd_SubsetCompress(mgr, f, nvars, thresh)` | `mgr.bdd_subset_compress(f, thresh)` | v0.3.0: Returns `Result<NodeRef>` |
| `Cudd_SupersetCompress(mgr, f, nvars, thresh)` | `mgr.bdd_superset_compress(f, thresh)` | v0.3.0: Returns `Result<NodeRef>` |
| `Cudd_SupportIndices(mgr, f)` | `mgr.bdd_support_indices(f)` | v0.3.0: Returns `Vec<usize>` |
| `Cudd_ShortestPath(mgr, f)` | `mgr.bdd_shortest_path(f)` | v0.3.0: Returns `Result<NodeRef>` |
| `Cudd_MinHammingDist(mgr, f, g, nvars)` | `mgr.bdd_min_hamming_dist(f, g, nvars)` | v0.3.0: Returns `Result<usize>` |
| `Cudd_bddClippingAnd(mgr, f, g, maxDepth)` | `mgr.bdd_clipping_and(f, g, maxDepth)` | v0.3.0: Returns `Result<NodeRef>` |
| `Cudd_bddIsop(mgr, lower, upper)` | `mgr.bdd_isop(lower, upper)` | v0.3.0: Returns `Result<NodeRef>` |

### ADD Operations

| C CUDD | Rust CUDD | Notes |
|--------|-----------|-------|
| `Cudd_addConst(mgr, c)` | `mgr.add_const(c)` | Returns `Result<NodeRef>` |
| `Cudd_addIthVar(mgr, i)` | `mgr.add_ith_var(i)` | Returns `Result<NodeRef>` |
| `Cudd_addPlus(mgr, f, g)` | `mgr.add_plus(f, g)` | Returns `Result<NodeRef>` |
| `Cudd_addMinus(mgr, f, g)` | `mgr.add_minus(f, g)` | Returns `Result<NodeRef>` |
| `Cudd_addTimes(mgr, f, g)` | `mgr.add_times(f, g)` | Returns `Result<NodeRef>` |
| `Cudd_addDivide(mgr, f, g)` | `mgr.add_divide(f, g)` | Returns `Result<NodeRef>` |
| `Cudd_addMinimum(mgr, f, g)` | `mgr.add_minimum(f, g)` | Returns `Result<NodeRef>` |
| `Cudd_addMaximum(mgr, f, g)` | `mgr.add_maximum(f, g)` | Returns `Result<NodeRef>` |
| `Cudd_addIte(mgr, f, g, h)` | `mgr.add_ite(f, g, h)` | Returns `Result<NodeRef>` |
| `Cudd_addBddThreshold(mgr, f, val)` | `mgr.add_threshold(f, val)` | Returns `Result<NodeRef>` |
| `Cudd_addFindMax(mgr, f)` | `mgr.add_find_max(f)` | Returns `f64` |
| `Cudd_addFindMin(mgr, f)` | `mgr.add_find_min(f)` | Returns `f64` |
| `Cudd_addBddPattern(mgr, f)` | `mgr.add_to_bdd(f)` | Returns `Result<NodeRef>` |
| `Cudd_BddToAdd(mgr, f)` | `mgr.bdd_to_add(f)` | Returns `Result<NodeRef>` |
| `Cudd_addApply(mgr, op, f, g)` | `mgr.add_apply_fn(f, g, op)` | v0.2.0: Generic binary operation |
| `Cudd_addCompose(mgr, f, g, v)` | `mgr.add_compose(f, v, g)` | v0.2.0: Variable composition |
| `Cudd_addPermute(mgr, f, perm)` | `mgr.add_permute(f, perm)` | v0.2.0: Variable permutation |
| `Cudd_addMatrixMultiply(mgr, a, b, z)` | `mgr.add_matrix_multiply(a, b, num_vars)` | v0.2.0: Matrix operations |

### I/O and Visualization (v0.2.0+)

| C CUDD | Rust CUDD | Notes |
|--------|-----------|-------|
| `Cudd_DumpDot(mgr, f, ...)` | `mgr.dump_dot(nodes, var_names, path)` | Export to Graphviz DOT format |
| `Cudd_PrintMinterm(mgr, f)` | `mgr.print_minterm(f)` | Print minterms for debugging |

### ZDD Operations

| C CUDD | Rust CUDD | Notes |
|--------|-----------|-------|
| `Cudd_ReadZero(mgr)` | `mgr.zdd_empty()` | Returns `Result<NodeRef>` |
| `Cudd_ReadZddOne(mgr, i)` | `mgr.zdd_base()` | Returns `Result<NodeRef>` |
| `Cudd_zddIthVar(mgr, i)` | `mgr.zdd_ith_var(i)` | Returns `Result<NodeRef>` |
| `Cudd_zddUnion(mgr, f, g)` | `mgr.zdd_union(f, g)` | Returns `Result<NodeRef>` |
| `Cudd_zddIntersect(mgr, f, g)` | `mgr.zdd_intersect(f, g)` | Returns `Result<NodeRef>` |
| `Cudd_zddDiff(mgr, f, g)` | `mgr.zdd_diff(f, g)` | Returns `Result<NodeRef>` |
| `Cudd_zddIte(mgr, f, g, h)` | `mgr.zdd_ite(f, g, h)` | Returns `Result<NodeRef>` |
| `Cudd_zddSubset1(mgr, f, var)` | `mgr.zdd_subset1(f, var)` | Returns `Result<NodeRef>` |
| `Cudd_zddSubset0(mgr, f, var)` | `mgr.zdd_subset0(f, var)` | Returns `Result<NodeRef>` |
| `Cudd_zddChange(mgr, f, var)` | `mgr.zdd_change(f, var)` | Returns `Result<NodeRef>` |
| `Cudd_zddCount(mgr, f)` | `mgr.zdd_count(f)` | Returns `f64` |
| `Cudd_zddDagSize(f)` | `mgr.zdd_dag_size(f)` | Returns `usize` |

### Variable Reordering

| C CUDD | Rust CUDD | Notes |
|--------|-----------|-------|
| `Cudd_ReduceHeap(mgr, CUDD_REORDER_SIFT, ...)` | `mgr.reorder_sift()` | Sifting algorithm |
| `Cudd_ReduceHeap(mgr, CUDD_REORDER_WINDOW*, ...)` | `mgr.reorder_window(size)` | v0.3.0: Window permutation |
| `Cudd_ShuffleHeap(mgr, perm)` | `mgr.shuffle_heap()` | v0.2.0: Random shuffle |
| | `mgr.set_variable_order(order)` | Set specific order |
| `Cudd_ReadPerm(mgr, i)` | `mgr.get_variable_order()[i]` | |
| `Cudd_AutodynEnable(mgr, method)` | `mgr.autodyn_enable(method)` | v0.2.0: Enable automatic reordering |
| `Cudd_AutodynDisable(mgr)` | `mgr.autodyn_disable()` | v0.2.0: Disable automatic reordering |
| `Cudd_ReorderingStatus(mgr, method)` | `mgr.autodyn_status()` | v0.2.0: Returns `Option<ReorderMethod>` |

### Iterator API (v0.4.0+)

| C CUDD | Rust CUDD | Notes |
|--------|-----------|-------|
| `Cudd_FirstCube(mgr, f, &gen, cube)` | `mgr.first_cube(f, gen)` | v0.4.0: C-style cube iteration |
| `Cudd_NextCube(mgr, gen, cube)` | `mgr.next_cube(gen)` | v0.4.0: Continue cube iteration |
| | `mgr.cube_iterator(f)` | v0.4.0: Rust iterator for cubes ⭐ |
| `Cudd_FirstPrime(mgr, l, u, &gen, prime)` | `mgr.first_prime(lower, upper, gen)` | v0.4.0: C-style prime iteration |
| `Cudd_NextPrime(mgr, gen, prime)` | `mgr.next_prime(gen)` | v0.4.0: Continue prime iteration |
| | `mgr.prime_iterator(lower, upper)` | v0.4.0: Rust iterator for primes ⭐ |
| `Cudd_FirstNode(mgr, f, &gen)` | `mgr.first_node(f, gen)` | v0.4.0: C-style node iteration |
| `Cudd_NextNode(mgr, gen)` | `mgr.next_node(gen)` | v0.4.0: Continue node iteration |
| | `mgr.node_iterator(f)` | v0.4.0: Rust iterator for nodes ⭐ |

**Note**: The Rust iterator wrappers (marked with ⭐) are idiomatic and work with `for` loops and iterator combinators.

### Hooks and Callbacks

| C CUDD | Rust CUDD | Notes |
|--------|-----------|-------|
| `Cudd_AddHook(mgr, f, where)` | `mgr.add_pre_gc_hook(f)` | Uses closures |
| | `mgr.add_post_gc_hook(f)` | |
| | `mgr.add_pre_reordering_hook(f)` | |
| | `mgr.add_post_reordering_hook(f)` | |
| | `mgr.set_timeout_handler(f)` | |
| | `mgr.set_oom_handler(f)` | |

### Serialization (DDDMP)

#### Text Format

| C CUDD | Rust CUDD | Notes |
|--------|-----------|-------|
| `Dddmp_cuddBddStore(...)` | `dddmp::save_bdd_text(&mgr, node, path)` | Returns `Result<()>` |
| `Dddmp_cuddBddLoad(...)` | `dddmp::load_bdd_text(path)` | Returns `Result<(DdManager, NodeRef)>` |
| `Dddmp_cuddAddStore(...)` | `dddmp::save_add_text(&mgr, node, path)` | Returns `Result<()>` |
| `Dddmp_cuddAddLoad(...)` | `dddmp::load_add_text(path)` | Returns `Result<(DdManager, NodeRef)>` |

#### Binary Format (v0.5.0+)

| C CUDD | Rust CUDD | Notes |
|--------|-----------|-------|
| `Dddmp_cuddBddStoreBinary(...)` | `dddmp::save_bdd_binary(&mgr, node, path)` | Returns `Result<()>`, more compact |
| `Dddmp_cuddBddLoadBinary(...)` | `dddmp::load_bdd_binary(path)` | Returns `Result<(DdManager, NodeRef)>` |
| `Dddmp_cuddAddStoreBinary(...)` | `dddmp::save_add_binary(&mgr, node, path)` | Returns `Result<()>`, more compact |
| `Dddmp_cuddAddLoadBinary(...)` | `dddmp::load_add_binary(path)` | Returns `Result<(DdManager, NodeRef)>` |

## Migration Examples

### Example 1: Basic BDD Operations

**C CUDD:**
```c
#include "cudd.h"

int main() {
    DdManager *mgr = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);

    DdNode *x = Cudd_bddIthVar(mgr, 0);
    Cudd_Ref(x);

    DdNode *y = Cudd_bddIthVar(mgr, 1);
    Cudd_Ref(y);

    DdNode *result = Cudd_bddAnd(mgr, x, y);
    Cudd_Ref(result);

    // Use result...

    Cudd_RecursiveDeref(mgr, result);
    Cudd_RecursiveDeref(mgr, y);
    Cudd_RecursiveDeref(mgr, x);
    Cudd_Quit(mgr);

    return 0;
}
```

**Rust CUDD:**
```rust
use cudd::DdManager;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut mgr = DdManager::new();

    let x = mgr.bdd_ith_var(0)?;
    let y = mgr.bdd_ith_var(1)?;

    let result = mgr.bdd_and(x, y)?;

    // Use result...
    // No manual cleanup needed!

    Ok(())
}
```

**Key differences:**
- No manual reference counting in Rust
- Error handling with `Result` type
- Automatic memory cleanup

### Example 2: Quantification

**C CUDD:**
```c
DdNode *f = ...; // Some BDD
DdNode *x = Cudd_bddIthVar(mgr, 0);
DdNode *y = Cudd_bddIthVar(mgr, 1);

// Create cube for {x, y}
DdNode *cube = Cudd_bddAnd(mgr, x, y);
Cudd_Ref(cube);

// Existential quantification
DdNode *result = Cudd_bddExistAbstract(mgr, f, cube);
Cudd_Ref(result);

Cudd_RecursiveDeref(mgr, cube);
```

**Rust CUDD:**
```rust
let f = ...; // Some BDD
let x = mgr.bdd_ith_var(0)?;
let y = mgr.bdd_ith_var(1)?;

// Create cube for {x, y}
let cube = mgr.bdd_and(x, y)?;

// Existential quantification
let result = mgr.bdd_exist(f, cube)?;
```

### Example 3: ADD Arithmetic

**C CUDD:**
```c
DdNode *a = Cudd_addConst(mgr, 5.0);
Cudd_Ref(a);

DdNode *b = Cudd_addConst(mgr, 3.0);
Cudd_Ref(b);

DdNode *sum = Cudd_addPlus(mgr, a, b);
Cudd_Ref(sum);

DdNode *product = Cudd_addTimes(mgr, a, b);
Cudd_Ref(product);

Cudd_RecursiveDeref(mgr, product);
Cudd_RecursiveDeref(mgr, sum);
Cudd_RecursiveDeref(mgr, b);
Cudd_RecursiveDeref(mgr, a);
```

**Rust CUDD:**
```rust
let a = mgr.add_const(5.0)?;
let b = mgr.add_const(3.0)?;

let sum = mgr.add_plus(a, b)?;
let product = mgr.add_times(a, b)?;

// Automatic cleanup!
```

### Example 4: Error Handling

**C CUDD:**
```c
DdNode *result = Cudd_bddAnd(mgr, x, y);
if (result == NULL) {
    fprintf(stderr, "Operation failed\n");
    return 1;
}
Cudd_Ref(result);
```

**Rust CUDD:**
```rust
let result = match mgr.bdd_and(x, y) {
    Ok(node) => node,
    Err(e) => {
        eprintln!("Operation failed: {}", e);
        return Err(e.into());
    }
};

// Or more idiomatically with ?:
let result = mgr.bdd_and(x, y)?;
```

### Example 5: Hooks

**C CUDD:**
```c
int my_gc_hook(DdManager *mgr, const char *str, void *data) {
    printf("GC triggered: %s\n", str);
    return 1;
}

Cudd_AddHook(mgr, my_gc_hook, CUDD_PRE_GC_HOOK);
```

**Rust CUDD:**
```rust
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

let gc_count = Arc::new(AtomicUsize::new(0));
let gc_count_clone = gc_count.clone();

mgr.add_pre_gc_hook(move |mgr| {
    let count = gc_count_clone.fetch_add(1, Ordering::SeqCst);
    println!("GC triggered #{}", count + 1);
    Ok(())
});
```

### Example 6: Iterator API (v0.4.0+)

**C CUDD:**
```c
DdGen *gen;
int *cube;
CUDD_VALUE_TYPE value;

// Enumerate all cubes (satisfying assignments)
Cudd_ForeachCube(mgr, f, gen, cube, value) {
    // Process cube...
    for (int i = 0; i < nvars; i++) {
        printf("%d ", cube[i]);
    }
    printf("\n");
}

// Or using FirstCube/NextCube
DdGen *gen;
int *cube = (int *)malloc(nvars * sizeof(int));
int result = Cudd_FirstCube(mgr, f, &gen, cube);
while (result) {
    // Process cube...
    result = Cudd_NextCube(mgr, gen, cube);
}
Cudd_GenFree(gen);
free(cube);
```

**Rust CUDD:**
```rust
// Idiomatic Rust iterator (recommended)
for cube in mgr.cube_iterator(f)? {
    // Process cube...
    println!("{:?}", cube);
}

// Use iterator combinators
let first_10: Vec<_> = mgr.cube_iterator(f)?.take(10).collect();
let count = mgr.cube_iterator(f)?.count();

// Prime iteration (minimal covers)
for prime in mgr.prime_iterator(lower, upper)? {
    println!("Prime: {:?}", prime);
}

// Node iteration (structural traversal)
for node in mgr.node_iterator(f)? {
    println!("Node: {:?}", node);
}

// Filter solutions where first variable is true
let solutions: Vec<_> = mgr.cube_iterator(f)?
    .filter(|cube| cube[0] == 1)
    .collect();
```

**Key differences:**
- Rust iterators work with `for` loops and combinators (`.map()`, `.filter()`, `.take()`, etc.)
- No manual memory management or generator cleanup
- Lazy evaluation (only compute solutions as needed)
- Type-safe and memory-safe

## Common Pitfalls

### 1. Forgetting Error Handling

**Wrong:**
```rust
let result = mgr.bdd_and(x, y).unwrap(); // Panics on error!
```

**Right:**
```rust
let result = mgr.bdd_and(x, y)?; // Propagates error
```

### 2. Trying to Manage References Manually

The Rust version handles reference counting automatically. Don't try to implement manual ref counting.

### 3. Assuming Same Performance Characteristics

While the Rust version aims for parity, some operations may have different performance characteristics. Profile before optimizing.

## Safety Improvements

The Rust version eliminates entire classes of bugs:

1. **Use-after-free**: Impossible due to Rust's ownership system
2. **Memory leaks**: Automatic with RAII (unless you create reference cycles)
3. **Buffer overflows**: Prevented by bounds checking
4. **NULL pointer dereferences**: Prevented by type system
5. **Data races**: Prevented by borrow checker (in future parallel version)

## Performance Considerations

- The Rust version uses the same core algorithms as C CUDD
- Benchmark results show similar performance (see `plan/PERFORMANCE_BASELINE.md`)
- Some operations may be slightly slower due to bounds checking
- Consider using `--release` builds for production use

## Not Yet Implemented

The following C CUDD features are not yet in the Rust version:

1. **Advanced reordering** - Only sifting and window permutation are implemented
2. **Some specialized operations** - Will be added in future versions

## Getting Help

- See `GETTING_STARTED.md` for a tutorial
- Check the `examples/` directory for sample code
- Read the API documentation: `cargo doc --open`
- File issues on GitHub for bugs or questions

## Version Compatibility

This guide covers Rust CUDD v0.1.0 through v0.4.0:

**v0.1.0** (Base release):
- All core BDD operations (24 operations)
- All core ADD operations (15 operations)
- All core ZDD operations (10 operations)
- Variable reordering (sifting)
- Hook system
- Text-based serialization

**v0.2.0** (Advanced operations):
- BDD advanced operations (and_abstract, xor_exist_abstract, pick_one_cube)
- ADD advanced operations (apply_fn, compose, permute, matrix_multiply)
- I/O & visualization (dump_dot, print_minterm)
- Automatic dynamic reordering (autodyn_enable/disable/status)
- Random shuffle reordering (shuffle_heap)

**v0.3.0** (Analysis & optimization):
- Approximation operations (under_approx, over_approx)
- Compression operations (subset_compress, superset_compress)
- Analysis utilities (support_indices, shortest_path, min_hamming_dist)
- Advanced BDD operations (clipping_and, isop)
- Window permutation reordering

**v0.4.0** (Iterator API):
- Cube iteration (enumerate satisfying assignments)
- Prime iteration (enumerate prime implicants)
- Node iteration (traverse BDD structure)
- Idiomatic Rust iterators with full combinator support

Future versions will add more features and optimize performance.
