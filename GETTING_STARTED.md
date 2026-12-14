> [!WARNING]
> Agent-written documentation for the **discontinued** 2025 translation in `trans_rs/`, which gives wrong results. Do not use it. For the new port, see [cudd-rs/README.md](cudd-rs/README.md).

# Getting Started with Rust CUDD

This tutorial will guide you through using the Rust CUDD library for Binary Decision Diagrams (BDDs), Algebraic Decision Diagrams (ADDs), and Zero-Suppressed BDDs (ZDDs).

## Installation

Add this to your `Cargo.toml`:

```toml
[dependencies]
cudd = "0.1"
```

## What are Decision Diagrams?

**Binary Decision Diagrams (BDDs)** are data structures for efficiently representing and manipulating Boolean functions. They're widely used in:
- Formal verification
- Model checking
- Logic synthesis
- Combinatorial optimization

**Algebraic Decision Diagrams (ADDs)** extend BDDs to represent functions with numeric values (not just 0/1).

**Zero-Suppressed BDDs (ZDDs)** are optimized for representing sparse sets and combinations.

## Your First BDD Program

Let's create a simple program that builds a BDD for the formula: `(x AND y) OR (NOT x AND z)`

```rust
use cudd::DdManager;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Step 1: Create a DD manager
    let mut mgr = DdManager::new();

    // Step 2: Create three Boolean variables
    let x = mgr.bdd_new_var()?; // Creates variable 0
    let y = mgr.bdd_new_var()?; // Creates variable 1
    let z = mgr.bdd_new_var()?; // Creates variable 2

    // Step 3: Build the formula (x AND y)
    let x_and_y = mgr.bdd_and(x, y)?;

    // Step 4: Build (NOT x)
    let not_x = mgr.bdd_not(x);

    // Step 5: Build (NOT x AND z)
    let not_x_and_z = mgr.bdd_and(not_x, z)?;

    // Step 6: Build final formula: (x AND y) OR (NOT x AND z)
    let result = mgr.bdd_or(x_and_y, not_x_and_z)?;

    // Step 7: Count satisfying assignments
    let num_vars = 3;
    let count = mgr.bdd_count_minterm(result, num_vars);
    println!("Number of satisfying assignments: {}", count);

    // Step 8: Get the size of the BDD
    let size = mgr.bdd_dag_size(result);
    println!("BDD has {} nodes", size);

    Ok(())
}
```

**Output:**
```
Number of satisfying assignments: 4
BDD has 4 nodes
```

## Core BDD Operations

### Creating Variables

```rust
// Create a specific variable by index
let x0 = mgr.bdd_ith_var(0)?;
let x1 = mgr.bdd_ith_var(1)?;

// Or create the next variable
let x = mgr.bdd_new_var()?;
let y = mgr.bdd_new_var()?;
```

### Boolean Operations

```rust
// Basic operations
let and_result = mgr.bdd_and(x, y)?;
let or_result = mgr.bdd_or(x, y)?;
let xor_result = mgr.bdd_xor(x, y)?;
let not_result = mgr.bdd_not(x);

// More operations
let implies = mgr.bdd_implies(x, y)?;
let nand = mgr.bdd_nand(x, y)?;
let nor = mgr.bdd_nor(x, y)?;
```

### The ITE Operation

The If-Then-Else (ITE) operation is fundamental. All other BDD operations can be implemented using ITE.

```rust
// ITE(f, g, h) = (f AND g) OR (NOT f AND h)
let result = mgr.bdd_ite(f, g, h)?;

// Example: XOR can be implemented as ITE(x, NOT y, y)
let not_y = mgr.bdd_not(y);
let xor = mgr.bdd_ite(x, not_y, y)?;
```

### Quantification

Existential and universal quantification let you eliminate variables:

```rust
let x = mgr.bdd_ith_var(0)?;
let y = mgr.bdd_ith_var(1)?;

// Create a formula: x AND y
let formula = mgr.bdd_and(x, y)?;

// Existential quantification: ∃x. (x AND y) = y
let exists_x = mgr.bdd_exist(formula, x)?;

// Universal quantification: ∀x. (x AND y) = NOT x OR y
let forall_x = mgr.bdd_forall(formula, x)?;
```

### Checking Properties

```rust
// Check if BDD represents a tautology (always true)
if mgr.bdd_is_tautology(result) {
    println!("Formula is always true!");
}

// Check if BDD is unsatisfiable (always false)
if mgr.bdd_is_unsat(result) {
    println!("Formula is always false!");
}

// Get one satisfying assignment
if let Some(assignment) = mgr.bdd_get_one_assignment(result) {
    println!("Satisfying assignment: {:?}", assignment);
}
```

## Working with ADDs

ADDs represent functions that map Boolean inputs to numeric outputs.

```rust
use cudd::DdManager;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut mgr = DdManager::new();

    // Create constants
    let five = mgr.add_const(5.0)?;
    let three = mgr.add_const(3.0)?;

    // Arithmetic operations
    let sum = mgr.add_plus(five, three)?;      // 8.0
    let diff = mgr.add_minus(five, three)?;    // 2.0
    let prod = mgr.add_times(five, three)?;    // 15.0
    let quot = mgr.add_divide(five, three)?;   // 1.666...

    // Find maximum and minimum
    let max = mgr.add_find_max(prod);
    let min = mgr.add_find_min(prod);
    println!("Max: {}, Min: {}", max, min);

    // Create a decision diagram
    let x = mgr.add_ith_var(0)?;
    let y = mgr.add_ith_var(1)?;

    // If x then 10 else 5
    let result = mgr.add_ite(x, mgr.add_const(10.0)?, mgr.add_const(5.0)?)?;

    // Threshold: convert to BDD where value >= 7.5
    let threshold_bdd = mgr.add_threshold(result, 7.5)?;

    Ok(())
}
```

## Working with ZDDs

ZDDs are excellent for representing sparse sets and combinations.

```rust
use cudd::DdManager;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut mgr = DdManager::new();

    // Create variables
    let a = mgr.zdd_ith_var(0)?;
    let b = mgr.zdd_ith_var(1)?;
    let c = mgr.zdd_ith_var(2)?;

    // Set operations
    let union = mgr.zdd_union(a, b)?;          // {a} ∪ {b}
    let intersect = mgr.zdd_intersect(a, b)?;  // {a} ∩ {b}
    let diff = mgr.zdd_diff(a, b)?;            // {a} \ {b}

    // Count number of combinations
    let count = mgr.zdd_count(union);
    println!("Number of sets: {}", count);

    Ok(())
}
```

## Example: N-Queens Problem

Here's a practical example using BDDs to solve the N-Queens problem:

```rust
use cudd::DdManager;

fn n_queens(n: usize) -> Result<(), Box<dyn std::error::Error>> {
    let mut mgr = DdManager::new();

    // Create variables: queen[row][col]
    let mut vars = vec![vec![]; n];
    for row in 0..n {
        for col in 0..n {
            vars[row].push(mgr.bdd_new_var()?);
        }
    }

    // Start with "true"
    let one = mgr.bdd_one();
    let mut constraints = one;

    // Constraint: Exactly one queen per row
    for row in 0..n {
        let mut row_constraint = mgr.bdd_zero();
        for col in 0..n {
            // This queen is placed...
            let mut this_placement = vars[row][col];
            // ...and all others in the row are not placed
            for other_col in 0..n {
                if other_col != col {
                    let not_other = mgr.bdd_not(vars[row][other_col]);
                    this_placement = mgr.bdd_and(this_placement, not_other)?;
                }
            }
            row_constraint = mgr.bdd_or(row_constraint, this_placement)?;
        }
        constraints = mgr.bdd_and(constraints, row_constraint)?;
    }

    // Constraint: At most one queen per column
    for col in 0..n {
        for r1 in 0..n {
            for r2 in (r1 + 1)..n {
                // Not both in same column
                let not_both = mgr.bdd_nand(vars[r1][col], vars[r2][col])?;
                constraints = mgr.bdd_and(constraints, not_both)?;
            }
        }
    }

    // Count solutions
    let num_vars = n * n;
    let solutions = mgr.bdd_count_minterm(constraints, num_vars);
    println!("{}-Queens has {:.0} solutions", n, solutions);

    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    n_queens(4)?;
    n_queens(8)?;
    Ok(())
}
```

## Variable Reordering

Variable order affects BDD size. Use reordering to optimize:

```rust
// Get current variable order
let order = mgr.get_variable_order();
println!("Current order: {:?}", order);

// Apply sifting algorithm to find better order
mgr.reorder_sift()?;

// Or set a specific order
let new_order = vec![2, 1, 0]; // Reverse order
mgr.set_variable_order(&new_order)?;
```

## Serialization

The CUDD library supports saving and loading BDDs, ADDs, and ZDDs to/from files in two formats:

- **Text format**: Human-readable, good for debugging and small diagrams
- **Binary format**: Compact and efficient, ideal for large diagrams

### Text Format

```rust
use cudd::dddmp;
use std::path::Path;

// Save a BDD in text format
dddmp::save_bdd_text(&mgr, result, "my_bdd.txt")?;

// Load a BDD (returns new manager and root node)
let (new_mgr, loaded_bdd) = dddmp::load_bdd_text("my_bdd.txt")?;

// Same for ADDs
dddmp::save_add_text(&mgr, add_result, "my_add.txt")?;
let (new_mgr, loaded_add) = dddmp::load_add_text("my_add.txt")?;
```

### Binary Format

For large decision diagrams, the binary format is more efficient:

```rust
use cudd::dddmp;

// Save a BDD in binary format (more compact)
dddmp::save_bdd_binary(&mgr, result, "my_bdd.bin")?;

// Load from binary format
let (new_mgr, loaded_bdd) = dddmp::load_bdd_binary("my_bdd.bin")?;

// Same for ADDs
dddmp::save_add_binary(&mgr, add_result, "my_add.bin")?;
let (new_mgr, loaded_add) = dddmp::load_add_binary("my_add.bin")?;
```

**When to use each format:**

- **Text format**: Best for debugging, version control, or when you need to inspect the file contents manually
- **Binary format**: Best for production use, large diagrams, or when file size and I/O speed matter

Both formats preserve the complete structure of your decision diagrams, including variable ordering and all nodes.

## Hooks for Custom Behavior

Register callbacks for events like garbage collection:

```rust
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

let gc_count = Arc::new(AtomicUsize::new(0));
let gc_count_clone = gc_count.clone();

// Pre-GC hook
mgr.add_pre_gc_hook(move |mgr| {
    let count = gc_count_clone.fetch_add(1, Ordering::SeqCst);
    println!("Garbage collection #{} starting...", count + 1);
    Ok(())
});

// Post-GC hook
mgr.add_post_gc_hook(|mgr| {
    println!("Garbage collection complete. Nodes: {}", mgr.read_node_count());
    Ok(())
});
```

## Error Handling Best Practices

Always handle errors properly:

```rust
// Using ? operator (recommended)
let result = mgr.bdd_and(x, y)?;

// Using match for custom handling
let result = match mgr.bdd_and(x, y) {
    Ok(node) => node,
    Err(e) => {
        eprintln!("BDD operation failed: {}", e);
        return Err(e.into());
    }
};

// DON'T use unwrap() in production code
// let result = mgr.bdd_and(x, y).unwrap(); // Will panic on error!
```

## Performance Tips

1. **Use release builds** for production:
   ```bash
   cargo build --release
   ```

2. **Reorder variables** when BDDs get large:
   ```rust
   mgr.reorder_sift()?;
   ```

3. **Reuse BDDs** instead of rebuilding:
   ```rust
   // Good: Reuse intermediate results
   let intermediate = mgr.bdd_and(x, y)?;
   let result1 = mgr.bdd_or(intermediate, z)?;
   let result2 = mgr.bdd_and(intermediate, w)?;
   ```

4. **Profile your code** to find bottlenecks:
   ```bash
   cargo build --release
   cargo run --release --example your_example
   ```

## Common Patterns

### Building a BDD from a Formula

```rust
// Formula: (a AND b) OR (c AND d)
let a = mgr.bdd_ith_var(0)?;
let b = mgr.bdd_ith_var(1)?;
let c = mgr.bdd_ith_var(2)?;
let d = mgr.bdd_ith_var(3)?;

let left = mgr.bdd_and(a, b)?;
let right = mgr.bdd_and(c, d)?;
let formula = mgr.bdd_or(left, right)?;
```

### Checking Equivalence

```rust
// Check if two formulas are equivalent
let f = ...; // Some BDD
let g = ...; // Another BDD

let f_xor_g = mgr.bdd_xor(f, g)?;
if mgr.bdd_is_unsat(f_xor_g) {
    println!("Formulas are equivalent!");
}
```

### Computing All Satisfying Assignments

```rust
// This is a simplified example - full implementation would be recursive
fn enumerate_solutions(mgr: &DdManager, bdd: NodeRef) {
    if mgr.bdd_is_unsat(bdd) {
        return;
    }

    if let Some(assignment) = mgr.bdd_get_one_assignment(bdd) {
        println!("Solution: {:?}", assignment);
        // To find all solutions, you would need to
        // exclude this one and recurse
    }
}
```

## Next Steps

- Read the [Migration Guide](MIGRATION_GUIDE.md) if you're coming from C CUDD
- Check out the `examples/` directory for more examples:
  - `simple_bdd.rs` - Basic BDD operations
  - `simple_add.rs` - ADD arithmetic
  - `simple_zdd.rs` - ZDD set operations
  - `simple_reorder.rs` - Variable reordering
- Read the API documentation: `cargo doc --open`
- Explore the benchmarks in `benches/` for performance examples

## Advanced Features (v0.3.0+)

The library includes many advanced operations beyond the basics:

**Approximation** - Create smaller BDDs that approximate the original:
- `bdd_under_approx` - Under-approximation (subset)
- `bdd_over_approx` - Over-approximation (superset)

**Compression** - Reduce BDD size using heavy-path heuristics:
- `bdd_subset_compress` - Subset compression
- `bdd_superset_compress` - Superset compression

**Analysis** - Inspect and analyze BDD properties:
- `bdd_support_indices` - Get variable indices in support
- `bdd_shortest_path` - Find shortest path to ONE terminal
- `bdd_min_hamming_dist` - Compute minimum Hamming distance

**Advanced Operations**:
- `bdd_clipping_and` - Approximate AND with depth limit
- `bdd_isop` - Irredundant sum of products
- `reorder_window` - Window permutation reordering

See the API documentation (`cargo doc --open`) for detailed usage.

## Further Reading

- **Original CUDD**: http://vlsi.colorado.edu/~fabio/CUDD/
- **Bryant (1986)**: "Graph-Based Algorithms for Boolean Function Manipulation"
- **BDD Tutorial**: https://www.itu.dk/people/hra/notes/bdd-eap.pdf

## Getting Help

If you encounter issues or have questions:
1. Check the API documentation
2. Look at the examples
3. File an issue on GitHub
4. Read the planning documents in `plan/` for implementation details

Happy coding with BDDs! 🎉
