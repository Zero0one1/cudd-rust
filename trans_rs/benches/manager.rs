//! Benchmarks for manager-level operations including cache, GC, and memory.

use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};
use cudd::DdManager;

/// Benchmark manager creation
fn bench_manager_creation(c: &mut Criterion) {
    c.bench_function("manager_creation", |b| {
        b.iter(|| {
            black_box(DdManager::new());
        });
    });
}

/// Benchmark cache performance with different hit rates
fn bench_cache_hits(c: &mut Criterion) {
    let mut group = c.benchmark_group("cache_hits");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            b.iter(|| {
                // Perform operations that should hit the cache
                for i in 0..num_vars - 1 {
                    let _ = mgr.bdd_and(vars[i], vars[i + 1]).unwrap();
                    // Repeat the same operation - should hit cache
                    let _ = black_box(mgr.bdd_and(vars[i], vars[i + 1]).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark cache misses
fn bench_cache_misses(c: &mut Criterion) {
    let mut group = c.benchmark_group("cache_misses");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            b.iter(|| {
                // Perform many different operations - will miss cache
                for i in 0..num_vars {
                    for j in (i + 1)..num_vars {
                        black_box(mgr.bdd_and(vars[i], vars[j]).unwrap());
                    }
                }
            });
        });
    }

    group.finish();
}

/// Benchmark garbage collection
fn bench_garbage_collection(c: &mut Criterion) {
    let mut group = c.benchmark_group("garbage_collection");
    group.sample_size(10); // GC is expensive

    for num_vars in [50, 100, 200].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            b.iter_with_setup(
                || {
                    // Setup: create many nodes
                    let mut mgr = DdManager::new();
                    let vars: Vec<_> = (0..num_vars)
                        .map(|_| mgr.bdd_new_var().unwrap())
                        .collect();

                    // Create many temporary BDDs (not referenced)
                    for i in 0..num_vars - 1 {
                        for j in (i + 1)..num_vars.min(i + 10) {
                            mgr.bdd_and(vars[i], vars[j]).unwrap();
                        }
                    }

                    mgr
                },
                |mut mgr| {
                    black_box(mgr.garbage_collect());
                },
            );
        });
    }

    group.finish();
}

/// Benchmark reference counting
fn bench_ref_counting(c: &mut Criterion) {
    let mut group = c.benchmark_group("ref_counting");

    for num_refs in [100, 500, 1000].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_refs), num_refs, |b, &num_refs| {
            let mut mgr = DdManager::new();
            let var = mgr.bdd_new_var().unwrap();

            b.iter(|| {
                // Reference and dereference many times
                for _ in 0..num_refs {
                    mgr.ref_node(var);
                }
                for _ in 0..num_refs {
                    mgr.deref_node(var);
                }
            });
        });
    }

    group.finish();
}

/// Benchmark unique table lookup
fn bench_unique_table_lookup(c: &mut Criterion) {
    let mut group = c.benchmark_group("unique_table_lookup");

    for num_vars in [10, 50, 100].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            b.iter(|| {
                // Perform operations that require unique table lookups
                for i in 0..num_vars - 1 {
                    // This should find the existing node in unique table
                    black_box(mgr.bdd_and(vars[i], vars[i + 1]).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark node allocation
fn bench_node_allocation(c: &mut Criterion) {
    let mut group = c.benchmark_group("node_allocation");

    for num_nodes in [100, 500, 1000].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_nodes), num_nodes, |b, &num_nodes| {
            b.iter(|| {
                let mut mgr = DdManager::new();
                let var1 = mgr.bdd_new_var().unwrap();
                let var2 = mgr.bdd_new_var().unwrap();

                // Allocate many nodes by creating complex BDDs
                let mut f = var1;
                for _ in 0..num_nodes {
                    f = mgr.bdd_xor(f, var2).unwrap();
                    f = mgr.bdd_and(f, var1).unwrap();
                }

                black_box(f);
            });
        });
    }

    group.finish();
}

/// Benchmark memory usage patterns
fn bench_memory_pressure(c: &mut Criterion) {
    let mut group = c.benchmark_group("memory_pressure");
    group.sample_size(10);

    for num_vars in [20, 40, 60].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            b.iter(|| {
                let mut mgr = DdManager::new();
                let vars: Vec<_> = (0..num_vars)
                    .map(|_| mgr.bdd_new_var().unwrap())
                    .collect();

                // Create large BDDs to put pressure on memory
                let mut kept = Vec::new();
                for i in 0..num_vars / 2 {
                    let mut f = vars[i * 2];
                    for j in 0..10 {
                        let idx = (i + j) % num_vars;
                        f = mgr.bdd_xor(f, vars[idx]).unwrap();
                    }
                    kept.push(f);
                }

                black_box(kept);
            });
        });
    }

    group.finish();
}

/// Benchmark statistics gathering
fn bench_stats_collection(c: &mut Criterion) {
    let mut group = c.benchmark_group("stats_collection");

    for num_vars in [10, 50, 100].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            // Create some BDDs
            for i in 0..num_vars - 1 {
                mgr.bdd_and(vars[i], vars[i + 1]).unwrap();
            }

            b.iter(|| {
                black_box(mgr.stats());
                black_box(mgr.node_count());
                black_box(mgr.cache_hit_rate());
            });
        });
    }

    group.finish();
}

criterion_group!(
    benches,
    bench_manager_creation,
    bench_cache_hits,
    bench_cache_misses,
    bench_garbage_collection,
    bench_ref_counting,
    bench_unique_table_lookup,
    bench_node_allocation,
    bench_memory_pressure,
    bench_stats_collection,
);
criterion_main!(benches);
