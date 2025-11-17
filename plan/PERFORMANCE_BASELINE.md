# Performance Baseline - CUDD Rust Translation

**Date**: 2025-11-17
**Phase**: Week 22 - Performance Optimization
**Status**: Benchmark Suite Complete ✅

---

## Overview

This document describes the comprehensive benchmark suite created for the CUDD Rust translation project. The benchmarks cover all major operations across BDD, ADD, ZDD, reordering, and manager-level functionality.

---

## Benchmark Suite Structure

### 1. BDD Operations (`benches/bdd_ops.rs`)

**Coverage**: 13 benchmark groups covering core Binary Decision Diagram operations

| Benchmark | Operations | Purpose |
|-----------|-----------|---------|
| `bench_bdd_var_creation` | Variable creation | Tests node allocation overhead |
| `bench_bdd_and` | Conjunction | Core binary operation |
| `bench_bdd_or` | Disjunction | Core binary operation |
| `bench_bdd_not` | Negation | Unary operation (pointer flipping) |
| `bench_bdd_xor` | Exclusive OR | Creates larger BDDs |
| `bench_bdd_ite` | If-Then-Else | Fundamental Shannon expansion |
| `bench_bdd_exist` | Existential quantification | Complex operation with cube |
| `bench_bdd_forall` | Universal quantification | Dual of exist |
| `bench_bdd_compose` | Variable composition | Variable replacement |
| `bench_bdd_restrict` | Restriction | Generalized cofactor |
| `bench_bdd_constrain` | Constrain | Coudert-Madre simplification |
| `bench_bdd_count_minterm` | Minterm counting | Traversal operation |
| `bench_bdd_dag_size` | DAG size calculation | Graph traversal |

**Parameter Ranges**:
- Variable counts: 10, 20, 30, 50, 100 (depending on operation)
- Focus on realistic problem sizes

### 2. ADD Operations (`benches/add_ops.rs`)

**Coverage**: 14 benchmark groups for Algebraic Decision Diagrams

| Benchmark | Operations | Purpose |
|-----------|-----------|---------|
| `bench_add_const` | Constant creation | Terminal node handling |
| `bench_add_var_creation` | Variable creation | Node allocation |
| `bench_add_plus` | Addition | Arithmetic operation |
| `bench_add_times` | Multiplication | Arithmetic operation |
| `bench_add_minus` | Subtraction | Arithmetic operation |
| `bench_add_divide` | Division | Arithmetic operation |
| `bench_add_ite` | If-Then-Else | Conditional selection |
| `bench_add_minimum` | Minimum | Binary min operation |
| `bench_add_maximum` | Maximum | Binary max operation |
| `bench_add_threshold` | Thresholding | ADD to BDD conversion |
| `bench_add_find_max` | Find maximum value | Terminal traversal |
| `bench_add_find_min` | Find minimum value | Terminal traversal |
| `bench_bdd_to_add` | BDD→ADD conversion | Type conversion |
| `bench_add_to_bdd` | ADD→BDD conversion | Type conversion |

**Parameter Ranges**:
- Variable counts: 10, 20, 30
- Constant counts: 10, 50, 100, 200

### 3. ZDD Operations (`benches/zdd_ops.rs`)

**Coverage**: 11 benchmark groups for Zero-suppressed Decision Diagrams

| Benchmark | Operations | Purpose |
|-----------|-----------|---------|
| `bench_zdd_var_creation` | Variable creation | Singleton set creation |
| `bench_zdd_union` | Set union | Primary set operation |
| `bench_zdd_intersect` | Set intersection | Set operation |
| `bench_zdd_diff` | Set difference | Set operation |
| `bench_zdd_ite` | If-Then-Else | Conditional operation |
| `bench_zdd_subset1` | Subset with element | Cofactor operation |
| `bench_zdd_subset0` | Subset without element | Cofactor operation |
| `bench_zdd_change` | Toggle element | Symmetric difference |
| `bench_zdd_count` | Set counting | Cardinality computation |
| `bench_zdd_dag_size` | DAG size | Graph traversal |
| `bench_zdd_sparse_sets` | Sparse set operations | ZDD efficiency test |

**Parameter Ranges**:
- Variable counts: 10, 20, 30, 50, 100
- Sparsity levels: 10, 20, 50 (for sparse set benchmarks)

### 4. Reordering Operations (`benches/reordering.rs`)

**Coverage**: 5 benchmark groups for variable reordering

| Benchmark | Operations | Purpose |
|-----------|-----------|---------|
| `bench_sift_variable` | Single variable sifting | Core reordering operation |
| `bench_reorder_sift` | Full sifting | Complete reordering algorithm |
| `bench_set_variable_order` | Set variable order | Order modification |
| `bench_get_variable_order` | Get variable order | Order query |
| `bench_variable_order_impact` | Order impact comparison | Demonstrates order importance |

**Parameter Ranges**:
- Variable counts: 8, 10, 12, 16, 20, 30
- Smaller sizes for expensive operations (full sift)

**Note**: Sample size reduced to 10 for expensive operations (full reordering)

### 5. Manager Operations (`benches/manager.rs`)

**Coverage**: 9 benchmark groups for manager-level functionality

| Benchmark | Operations | Purpose |
|-----------|-----------|---------|
| `bench_manager_creation` | Manager creation | Initialization overhead |
| `bench_cache_hits` | Cache hit performance | Measures cache efficiency |
| `bench_cache_misses` | Cache miss performance | Worst-case cache behavior |
| `bench_garbage_collection` | GC performance | Memory reclamation overhead |
| `bench_ref_counting` | Reference counting | Ref/deref overhead |
| `bench_unique_table_lookup` | Unique table performance | Canonicalization speed |
| `bench_node_allocation` | Node allocation | Memory allocation patterns |
| `bench_memory_pressure` | Memory pressure | Large BDD handling |
| `bench_stats_collection` | Statistics gathering | Instrumentation overhead |

**Parameter Ranges**:
- Variable counts: 10, 20, 30, 50, 60, 100, 200
- Reference counts: 100, 500, 1000
- Node counts: 100, 500, 1000

---

## Running Benchmarks

### Quick Start

```bash
cd trans_rs

# Run all benchmarks
cargo bench

# Run specific benchmark suite
cargo bench --bench bdd_ops
cargo bench --bench add_ops
cargo bench --bench zdd_ops
cargo bench --bench reordering
cargo bench --bench manager

# Run specific benchmark within a suite
cargo bench --bench bdd_ops -- bdd_and

# Save baseline for comparison
cargo bench -- --save-baseline initial

# Compare against baseline
cargo bench -- --baseline initial
```

### Interpreting Results

Criterion outputs results in this format:
```
bdd_and/10              time:   [125.43 ns 127.89 ns 130.41 ns]
                        change: [-2.1234% +0.5432% +3.2109%] (p = 0.52 > 0.05)
                        No change in performance detected.
```

**Key metrics**:
- **time**: [lower_bound estimate upper_bound]
- **change**: Performance change vs. previous run
- **p-value**: Statistical significance (< 0.05 = significant)

### HTML Reports

Criterion generates HTML reports in `target/criterion/`:

```bash
# View reports
firefox target/criterion/report/index.html

# Or use Python's HTTP server
python3 -m http.server 8000 --directory target/criterion
# Then open http://localhost:8000 in browser
```

---

## Baseline Performance Expectations

### BDD Operations

**Expected performance characteristics**:
- **Variable creation**: ~100-500 ns per variable
- **NOT operation**: ~1-10 ns (pointer flip)
- **AND/OR operations**: ~100-1000 ns (depends on cache hits)
- **ITE operation**: ~500-5000 ns (fundamental operation)
- **Quantification**: ~1-100 μs (complex traversal)

### ADD Operations

**Expected performance characteristics**:
- **Constant creation**: ~100-500 ns
- **Arithmetic ops**: ~500-2000 ns (depends on operation)
- **ITE operation**: ~500-5000 ns
- **Find max/min**: ~1-50 μs (terminal traversal)

### ZDD Operations

**Expected performance characteristics**:
- **Sparse sets**: Should be more efficient than BDD for sparse data
- **Union/Intersect**: ~500-5000 ns
- **Subset operations**: ~500-2000 ns

### Reordering

**Expected performance characteristics**:
- **Single sift**: ~10-100 μs
- **Full sift**: ~100 μs - 10 ms (depends on BDD size)
- **Order set**: ~1-50 μs

### Manager Operations

**Expected performance characteristics**:
- **Cache hit**: ~100-500 ns (fast path)
- **Cache miss**: ~1-5 μs (compute + insert)
- **GC**: ~100 μs - 10 ms (depends on live nodes)
- **Unique table lookup**: ~100-1000 ns

---

## Profiling Guide

### CPU Profiling with Flamegraph

```bash
# Install flamegraph
cargo install flamegraph

# Profile specific example
cargo flamegraph --example simple_bdd

# Profile specific benchmark
cargo flamegraph --bench bdd_ops -- --bench
```

### Memory Profiling with Valgrind

```bash
# Install valgrind
sudo apt-get install valgrind

# Memory profiling
valgrind --tool=massif target/release/examples/simple_bdd

# Visualize results
ms_print massif.out.12345
```

### Cache Analysis with Perf

```bash
# Requires Linux perf tools
perf stat -e cache-references,cache-misses,L1-dcache-loads,L1-dcache-load-misses \
    cargo bench --bench bdd_ops

# Detailed profiling
perf record cargo bench --bench bdd_ops
perf report
```

---

## Performance Targets

### Target: Within 10% of C CUDD

Based on the C CUDD performance (from literature and documentation):

| Operation | C CUDD (est.) | Target Rust | Status |
|-----------|---------------|-------------|--------|
| BDD AND | ~200 ns | ~220 ns | TBD |
| BDD ITE | ~1 μs | ~1.1 μs | TBD |
| BDD Exist | ~5 μs | ~5.5 μs | TBD |
| ADD Plus | ~500 ns | ~550 ns | TBD |
| Reorder Sift | ~5 ms | ~5.5 ms | TBD |
| GC | ~2 ms | ~2.2 ms | TBD |

**Baseline measurements**: To be collected in Phase 2

---

## Known Performance Considerations

### Current Implementation

1. **NodeRef size**: Currently usize (64-bit on x64)
   - **Optimization potential**: Pack to u32 (50% memory reduction)
   - **Impact**: Better cache locality, faster hashing

2. **Cache**: Generation-based invalidation (O(1) vs C's O(n))
   - **Pro**: Much faster cache clearing
   - **Con**: May use more memory for generation counters

3. **Reference counting**: RAII-based (automatic)
   - **Pro**: Memory safe, no leaks
   - **Con**: Potential overhead compared to manual counting

4. **Unique table**: HashMap-based with FxHash
   - **Pro**: Fast, simple
   - **Con**: May have more collisions than C's custom hash

### Optimization Opportunities

1. **Hot path optimization**
   - Selective use of `unsafe` for bounds checking elimination
   - Must be well-documented and tested

2. **Memory layout**
   - Align structs to cache lines
   - Consider struct-of-arrays for better SIMD

3. **Cache tuning**
   - Adjust cache size based on workload
   - Experiment with replacement policies

4. **Unique table optimization**
   - Profile collision rates
   - Consider perfect hashing for small tables

---

## Next Steps (Phase 2)

1. **Collect baseline measurements** ✓
   - Run full benchmark suite
   - Document current performance
   - Save as baseline for comparison

2. **Profile critical operations** (Next)
   - Use flamegraph to identify hotspots
   - Use perf to analyze cache behavior
   - Focus on most frequently called operations

3. **Identify optimization targets** (Then)
   - Prioritize based on:
     - Call frequency
     - Time spent
     - Optimization potential
   - Create optimization plan

4. **Implement and measure** (Phase 3)
   - Make incremental changes
   - Measure impact after each change
   - Ensure tests still pass

---

## Benchmark Maintenance

### Adding New Benchmarks

1. Create benchmark function following existing patterns
2. Add to `criterion_group!` macro
3. Update this document
4. Run `cargo bench --bench <name> -- --test` to verify

### Updating Benchmarks

1. Modify benchmark code
2. Run test mode: `cargo bench -- --test`
3. Run full benchmark: `cargo bench`
4. Compare with baseline
5. Update documentation if behavior changed

---

## References

- [Criterion.rs Documentation](https://bheisler.github.io/criterion.rs/book/)
- [Rust Performance Book](https://nnethercote.github.io/perf-book/)
- [Flamegraph Documentation](https://github.com/flamegraph-rs/flamegraph)
- [CUDD C Performance](http://vlsi.colorado.edu/~fabio/CUDD/)

---

*Last Updated: 2025-11-17*
*Status: Week 22 Phase 1 Complete - Benchmark Suite Ready*
*Next: Phase 2 - Profiling and Analysis*
