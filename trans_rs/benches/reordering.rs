//! Benchmarks for variable reordering operations.

use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};
use cudd::DdManager;

/// Benchmark single variable sifting
fn bench_sift_variable(c: &mut Criterion) {
    let mut group = c.benchmark_group("sift_variable");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            // Build a BDD that would benefit from reordering
            let mut f = vars[0];
            for i in 1..num_vars {
                // Interleave dependencies to make order matter
                let idx = if i % 2 == 0 { i } else { num_vars - i };
                f = mgr.bdd_and(f, vars[idx]).unwrap();
            }
            mgr.ref_node(f);

            b.iter(|| {
                // Sift the middle variable
                black_box(mgr.sift_variable(num_vars / 2).unwrap());
            });
        });
    }

    group.finish();
}

/// Benchmark full sifting reordering
fn bench_reorder_sift(c: &mut Criterion) {
    let mut group = c.benchmark_group("reorder_sift");
    group.sample_size(10); // Reduce sample size as reordering is expensive

    for num_vars in [8, 12, 16].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            b.iter_with_setup(
                || {
                    // Setup: create a manager with a BDD that benefits from reordering
                    let mut mgr = DdManager::new();
                    let vars: Vec<_> = (0..num_vars)
                        .map(|_| mgr.bdd_new_var().unwrap())
                        .collect();

                    // Build interleaved XOR chain (bad for BDD size)
                    let mut f = vars[0];
                    for i in 1..num_vars {
                        let idx = (i * 3) % num_vars; // Poor ordering
                        f = mgr.bdd_xor(f, vars[idx]).unwrap();
                    }
                    mgr.ref_node(f);

                    mgr
                },
                |mut mgr| {
                    black_box(mgr.reorder_sift().unwrap());
                },
            );
        });
    }

    group.finish();
}

/// Benchmark variable order setting
fn bench_set_variable_order(c: &mut Criterion) {
    let mut group = c.benchmark_group("set_variable_order");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            // Build a simple BDD
            let mut f = vars[0];
            for &v in &vars[1..] {
                f = mgr.bdd_and(f, v).unwrap();
            }
            mgr.ref_node(f);

            // Create reversed order
            let new_order: Vec<usize> = (0..num_vars).rev().collect();

            b.iter(|| {
                black_box(mgr.set_variable_order(new_order.clone()).unwrap());
            });
        });
    }

    group.finish();
}

/// Benchmark get variable order
fn bench_get_variable_order(c: &mut Criterion) {
    let mut group = c.benchmark_group("get_variable_order");

    for num_vars in [10, 50, 100].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            for _ in 0..num_vars {
                mgr.bdd_new_var().unwrap();
            }

            b.iter(|| {
                black_box(mgr.get_variable_order());
            });
        });
    }

    group.finish();
}

/// Benchmark the impact of variable order on BDD size
fn bench_variable_order_impact(c: &mut Criterion) {
    let mut group = c.benchmark_group("variable_order_impact");

    for num_vars in [8, 12, 16].iter() {
        group.bench_with_input(
            BenchmarkId::new("good_order", num_vars),
            num_vars,
            |b, &num_vars| {
                b.iter(|| {
                    let mut mgr = DdManager::new();
                    let vars: Vec<_> = (0..num_vars)
                        .map(|_| mgr.bdd_new_var().unwrap())
                        .collect();

                    // Good order: sequential
                    let mut f = vars[0];
                    for i in 1..num_vars {
                        f = mgr.bdd_xor(f, vars[i]).unwrap();
                    }

                    black_box(f);
                });
            },
        );

        group.bench_with_input(
            BenchmarkId::new("bad_order", num_vars),
            num_vars,
            |b, &num_vars| {
                b.iter(|| {
                    let mut mgr = DdManager::new();
                    let vars: Vec<_> = (0..num_vars)
                        .map(|_| mgr.bdd_new_var().unwrap())
                        .collect();

                    // Bad order: interleaved access
                    let mut f = vars[0];
                    for i in 1..num_vars {
                        let idx = (i * 3) % num_vars;
                        f = mgr.bdd_xor(f, vars[idx]).unwrap();
                    }

                    black_box(f);
                });
            },
        );
    }

    group.finish();
}

criterion_group!(
    benches,
    bench_sift_variable,
    bench_reorder_sift,
    bench_set_variable_order,
    bench_get_variable_order,
    bench_variable_order_impact,
);
criterion_main!(benches);
