//! Benchmarks for ZDD (Zero-suppressed Decision Diagram) operations.

use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};
use cudd::DdManager;

/// Benchmark ZDD variable creation
fn bench_zdd_var_creation(c: &mut Criterion) {
    let mut group = c.benchmark_group("zdd_var_creation");

    for size in [10, 50, 100].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            b.iter(|| {
                let mut mgr = DdManager::new();
                for i in 0..size {
                    black_box(mgr.zdd_ith_var(i).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark ZDD UNION operation
fn bench_zdd_union(c: &mut Criterion) {
    let mut group = c.benchmark_group("zdd_union");

    for num_vars in [10, 20, 50].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|i| mgr.zdd_ith_var(i).unwrap())
                .collect();

            b.iter(|| {
                let mut result = vars[0];
                for &v in &vars[1..] {
                    result = black_box(mgr.zdd_union(result, v).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark ZDD INTERSECT operation
fn bench_zdd_intersect(c: &mut Criterion) {
    let mut group = c.benchmark_group("zdd_intersect");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|i| mgr.zdd_ith_var(i).unwrap())
                .collect();

            // Create two sets
            let mut set1 = mgr.zdd_base();
            let mut set2 = mgr.zdd_base();
            for i in 0..num_vars / 2 {
                set1 = mgr.zdd_union(set1, vars[i]).unwrap();
                set2 = mgr.zdd_union(set2, vars[i + num_vars / 4]).unwrap();
            }

            b.iter(|| {
                black_box(mgr.zdd_intersect(set1, set2).unwrap());
            });
        });
    }

    group.finish();
}

/// Benchmark ZDD DIFF operation
fn bench_zdd_diff(c: &mut Criterion) {
    let mut group = c.benchmark_group("zdd_diff");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|i| mgr.zdd_ith_var(i).unwrap())
                .collect();

            // Create two sets
            let mut set1 = mgr.zdd_base();
            let mut set2 = mgr.zdd_base();
            for i in 0..num_vars / 2 {
                set1 = mgr.zdd_union(set1, vars[i]).unwrap();
            }
            for i in 0..num_vars / 4 {
                set2 = mgr.zdd_union(set2, vars[i]).unwrap();
            }

            b.iter(|| {
                black_box(mgr.zdd_diff(set1, set2).unwrap());
            });
        });
    }

    group.finish();
}

/// Benchmark ZDD ITE (If-Then-Else) operation
fn bench_zdd_ite(c: &mut Criterion) {
    let mut group = c.benchmark_group("zdd_ite");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|i| mgr.zdd_ith_var(i).unwrap())
                .collect();

            b.iter(|| {
                for i in 0..(num_vars - 2) {
                    let f = vars[i];
                    let g = vars[i + 1];
                    let h = vars[i + 2];
                    black_box(mgr.zdd_ite(f, g, h).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark ZDD SUBSET1 operation
fn bench_zdd_subset1(c: &mut Criterion) {
    let mut group = c.benchmark_group("zdd_subset1");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|i| mgr.zdd_ith_var(i).unwrap())
                .collect();

            // Create a set with all variables
            let mut set = mgr.zdd_base();
            for &v in &vars {
                set = mgr.zdd_union(set, v).unwrap();
            }

            b.iter(|| {
                for i in 0..num_vars {
                    black_box(mgr.zdd_subset1(set, i).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark ZDD SUBSET0 operation
fn bench_zdd_subset0(c: &mut Criterion) {
    let mut group = c.benchmark_group("zdd_subset0");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|i| mgr.zdd_ith_var(i).unwrap())
                .collect();

            // Create a set with all variables
            let mut set = mgr.zdd_base();
            for &v in &vars {
                set = mgr.zdd_union(set, v).unwrap();
            }

            b.iter(|| {
                for i in 0..num_vars {
                    black_box(mgr.zdd_subset0(set, i).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark ZDD CHANGE operation
fn bench_zdd_change(c: &mut Criterion) {
    let mut group = c.benchmark_group("zdd_change");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|i| mgr.zdd_ith_var(i).unwrap())
                .collect();

            b.iter(|| {
                for i in 0..num_vars {
                    black_box(mgr.zdd_change(vars[i], i).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark ZDD COUNT operation
fn bench_zdd_count(c: &mut Criterion) {
    let mut group = c.benchmark_group("zdd_count");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|i| mgr.zdd_ith_var(i).unwrap())
                .collect();

            // Create a set with all variables
            let mut set = mgr.zdd_base();
            for &v in &vars {
                set = mgr.zdd_union(set, v).unwrap();
            }

            b.iter(|| {
                black_box(mgr.zdd_count(set).unwrap());
            });
        });
    }

    group.finish();
}

/// Benchmark ZDD DAG_SIZE operation
fn bench_zdd_dag_size(c: &mut Criterion) {
    let mut group = c.benchmark_group("zdd_dag_size");

    for num_vars in [10, 20, 50].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|i| mgr.zdd_ith_var(i).unwrap())
                .collect();

            // Create a set with all variables
            let mut set = mgr.zdd_base();
            for &v in &vars {
                set = mgr.zdd_union(set, v).unwrap();
            }

            b.iter(|| {
                black_box(mgr.zdd_dag_size(set));
            });
        });
    }

    group.finish();
}

/// Benchmark sparse set operations (ZDD's strength)
fn bench_zdd_sparse_sets(c: &mut Criterion) {
    let mut group = c.benchmark_group("zdd_sparse_sets");

    for sparsity in [10, 20, 50].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(sparsity), sparsity, |b, &sparsity| {
            b.iter(|| {
                let mut mgr = DdManager::new();
                let mut sparse_set = mgr.zdd_base();

                // Create sparse set: only every Nth variable
                for i in 0..100 {
                    if i % sparsity == 0 {
                        let var = mgr.zdd_ith_var(i).unwrap();
                        sparse_set = mgr.zdd_union(sparse_set, var).unwrap();
                    }
                }

                black_box(sparse_set);
            });
        });
    }

    group.finish();
}

criterion_group!(
    benches,
    bench_zdd_var_creation,
    bench_zdd_union,
    bench_zdd_intersect,
    bench_zdd_diff,
    bench_zdd_ite,
    bench_zdd_subset1,
    bench_zdd_subset0,
    bench_zdd_change,
    bench_zdd_count,
    bench_zdd_dag_size,
    bench_zdd_sparse_sets,
);
criterion_main!(benches);
