//! Benchmarks for core BDD operations.

use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};
use cudd::DdManager;

/// Benchmark basic BDD variable creation
fn bench_bdd_var_creation(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_var_creation");

    for size in [10, 50, 100, 200].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            b.iter(|| {
                let mut mgr = DdManager::new();
                for _ in 0..size {
                    black_box(mgr.bdd_new_var().unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark BDD AND operation
fn bench_bdd_and(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_and");

    for num_vars in [10, 20, 50].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            b.iter(|| {
                let mut result = vars[0];
                for &v in &vars[1..] {
                    result = black_box(mgr.bdd_and(result, v).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark BDD OR operation
fn bench_bdd_or(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_or");

    for num_vars in [10, 20, 50].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            b.iter(|| {
                let mut result = vars[0];
                for &v in &vars[1..] {
                    result = black_box(mgr.bdd_or(result, v).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark BDD NOT operation
fn bench_bdd_not(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_not");

    for num_vars in [10, 50, 100].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            b.iter(|| {
                for &v in &vars {
                    black_box(mgr.bdd_not(v));
                }
            });
        });
    }

    group.finish();
}

/// Benchmark BDD XOR operation
fn bench_bdd_xor(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_xor");

    for num_vars in [10, 20, 50].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            b.iter(|| {
                let mut result = vars[0];
                for &v in &vars[1..] {
                    result = black_box(mgr.bdd_xor(result, v).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark BDD ITE (If-Then-Else) operation
fn bench_bdd_ite(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_ite");

    for num_vars in [10, 20, 50].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            b.iter(|| {
                for i in 0..(num_vars - 2) {
                    let f = vars[i];
                    let g = vars[i + 1];
                    let h = vars[i + 2];
                    black_box(mgr.bdd_ite(f, g, h).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark BDD EXIST (existential quantification) operation
fn bench_bdd_exist(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_exist");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            // Create a function: AND of all variables
            let mut f = vars[0];
            for &v in &vars[1..] {
                f = mgr.bdd_and(f, v).unwrap();
            }

            // Create quantification cube (half the variables)
            let mut cube = vars[0];
            for &v in &vars[1..num_vars / 2] {
                cube = mgr.bdd_and(cube, v).unwrap();
            }

            b.iter(|| {
                black_box(mgr.bdd_exist(f, cube).unwrap());
            });
        });
    }

    group.finish();
}

/// Benchmark BDD FORALL (universal quantification) operation
fn bench_bdd_forall(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_forall");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            // Create a function: OR of all variables
            let mut f = vars[0];
            for &v in &vars[1..] {
                f = mgr.bdd_or(f, v).unwrap();
            }

            // Create quantification cube (half the variables)
            let mut cube = vars[0];
            for &v in &vars[1..num_vars / 2] {
                cube = mgr.bdd_and(cube, v).unwrap();
            }

            b.iter(|| {
                black_box(mgr.bdd_forall(f, cube).unwrap());
            });
        });
    }

    group.finish();
}

/// Benchmark BDD COMPOSE operation
fn bench_bdd_compose(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_compose");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            // Create a function: AND of all variables
            let mut f = vars[0];
            for &v in &vars[1..] {
                f = mgr.bdd_and(f, v).unwrap();
            }

            // Compose var[0] with var[1]
            let replacement = vars[1];

            b.iter(|| {
                black_box(mgr.bdd_compose(f, vars[0], replacement).unwrap());
            });
        });
    }

    group.finish();
}

/// Benchmark BDD RESTRICT operation
fn bench_bdd_restrict(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_restrict");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            // Create a function: XOR chain
            let mut f = vars[0];
            for &v in &vars[1..] {
                f = mgr.bdd_xor(f, v).unwrap();
            }

            // Create care set: first half of variables
            let mut care = vars[0];
            for &v in &vars[1..num_vars / 2] {
                care = mgr.bdd_and(care, v).unwrap();
            }

            b.iter(|| {
                black_box(mgr.bdd_restrict(f, care).unwrap());
            });
        });
    }

    group.finish();
}

/// Benchmark BDD CONSTRAIN operation
fn bench_bdd_constrain(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_constrain");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            // Create a function: XOR chain
            let mut f = vars[0];
            for &v in &vars[1..] {
                f = mgr.bdd_xor(f, v).unwrap();
            }

            // Create care set: first half of variables
            let mut care = vars[0];
            for &v in &vars[1..num_vars / 2] {
                care = mgr.bdd_and(care, v).unwrap();
            }

            b.iter(|| {
                black_box(mgr.bdd_constrain(f, care).unwrap());
            });
        });
    }

    group.finish();
}

/// Benchmark BDD COUNT_MINTERM operation
fn bench_bdd_count_minterm(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_count_minterm");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            // Create a function: OR of all variables
            let mut f = vars[0];
            for &v in &vars[1..] {
                f = mgr.bdd_or(f, v).unwrap();
            }

            b.iter(|| {
                black_box(mgr.bdd_count_minterm(f, num_vars));
            });
        });
    }

    group.finish();
}

/// Benchmark BDD DAG_SIZE operation
fn bench_bdd_dag_size(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_dag_size");

    for num_vars in [10, 20, 50].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            // Create a function: XOR chain (creates large BDD)
            let mut f = vars[0];
            for &v in &vars[1..] {
                f = mgr.bdd_xor(f, v).unwrap();
            }

            b.iter(|| {
                black_box(mgr.bdd_dag_size(f));
            });
        });
    }

    group.finish();
}

criterion_group!(
    benches,
    bench_bdd_var_creation,
    bench_bdd_and,
    bench_bdd_or,
    bench_bdd_not,
    bench_bdd_xor,
    bench_bdd_ite,
    bench_bdd_exist,
    bench_bdd_forall,
    bench_bdd_compose,
    bench_bdd_restrict,
    bench_bdd_constrain,
    bench_bdd_count_minterm,
    bench_bdd_dag_size,
);
criterion_main!(benches);
