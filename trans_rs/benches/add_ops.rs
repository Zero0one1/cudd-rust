//! Benchmarks for ADD (Algebraic Decision Diagram) operations.

use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};
use cudd::DdManager;

/// Benchmark ADD constant creation
fn bench_add_const(c: &mut Criterion) {
    let mut group = c.benchmark_group("add_const");

    for size in [10, 50, 100, 200].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            b.iter(|| {
                let mut mgr = DdManager::new();
                for i in 0..size {
                    black_box(mgr.add_const(i as f64).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark ADD variable creation
fn bench_add_var_creation(c: &mut Criterion) {
    let mut group = c.benchmark_group("add_var_creation");

    for size in [10, 50, 100].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            b.iter(|| {
                let mut mgr = DdManager::new();
                for i in 0..size {
                    black_box(mgr.add_ith_var(i).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark ADD PLUS operation
fn bench_add_plus(c: &mut Criterion) {
    let mut group = c.benchmark_group("add_plus");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|i| mgr.add_ith_var(i).unwrap())
                .collect();

            b.iter(|| {
                let mut result = vars[0];
                for &v in &vars[1..] {
                    result = black_box(mgr.add_plus(result, v).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark ADD TIMES operation
fn bench_add_times(c: &mut Criterion) {
    let mut group = c.benchmark_group("add_times");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|i| mgr.add_ith_var(i).unwrap())
                .collect();

            b.iter(|| {
                let mut result = vars[0];
                for &v in &vars[1..] {
                    result = black_box(mgr.add_times(result, v).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark ADD MINUS operation
fn bench_add_minus(c: &mut Criterion) {
    let mut group = c.benchmark_group("add_minus");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|i| mgr.add_ith_var(i).unwrap())
                .collect();

            b.iter(|| {
                let mut result = vars[0];
                for &v in &vars[1..] {
                    result = black_box(mgr.add_minus(result, v).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark ADD DIVIDE operation
fn bench_add_divide(c: &mut Criterion) {
    let mut group = c.benchmark_group("add_divide");

    for num_ops in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_ops), num_ops, |b, &num_ops| {
            let mut mgr = DdManager::new();
            let base = mgr.add_const(100.0).unwrap();
            let divisors: Vec<_> = (1..=num_ops)
                .map(|i| mgr.add_const((i + 1) as f64).unwrap())
                .collect();

            b.iter(|| {
                for &divisor in &divisors {
                    black_box(mgr.add_divide(base, divisor).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark ADD ITE (If-Then-Else) operation
fn bench_add_ite(c: &mut Criterion) {
    let mut group = c.benchmark_group("add_ite");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|i| mgr.add_ith_var(i).unwrap())
                .collect();
            let high = mgr.add_const(100.0).unwrap();
            let low = mgr.add_const(0.0).unwrap();

            b.iter(|| {
                for &v in &vars {
                    black_box(mgr.add_ite(v, high, low).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark ADD MINIMUM operation
fn bench_add_minimum(c: &mut Criterion) {
    let mut group = c.benchmark_group("add_minimum");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|i| mgr.add_const((i * 10) as f64).unwrap())
                .collect();

            b.iter(|| {
                let mut result = vars[0];
                for &v in &vars[1..] {
                    result = black_box(mgr.add_minimum(result, v).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark ADD MAXIMUM operation
fn bench_add_maximum(c: &mut Criterion) {
    let mut group = c.benchmark_group("add_maximum");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|i| mgr.add_const((i * 10) as f64).unwrap())
                .collect();

            b.iter(|| {
                let mut result = vars[0];
                for &v in &vars[1..] {
                    result = black_box(mgr.add_maximum(result, v).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark ADD THRESHOLD operation
fn bench_add_threshold(c: &mut Criterion) {
    let mut group = c.benchmark_group("add_threshold");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let var = mgr.add_ith_var(0).unwrap();
            let high = mgr.add_const(100.0).unwrap();
            let low = mgr.add_const(50.0).unwrap();

            // Build: if var then 100 else 50
            let f = mgr.add_ite(var, high, low).unwrap();

            b.iter(|| {
                for i in 0..num_vars {
                    let threshold = (i * 10) as f64;
                    black_box(mgr.add_threshold(f, threshold).unwrap());
                }
            });
        });
    }

    group.finish();
}

/// Benchmark ADD FIND_MAX operation
fn bench_add_find_max(c: &mut Criterion) {
    let mut group = c.benchmark_group("add_find_max");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|i| mgr.add_ith_var(i).unwrap())
                .collect();

            // Build a complex ADD
            let mut f = vars[0];
            for &v in &vars[1..] {
                f = mgr.add_plus(f, v).unwrap();
            }

            b.iter(|| {
                black_box(mgr.add_find_max(f));
            });
        });
    }

    group.finish();
}

/// Benchmark ADD FIND_MIN operation
fn bench_add_find_min(c: &mut Criterion) {
    let mut group = c.benchmark_group("add_find_min");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|i| mgr.add_ith_var(i).unwrap())
                .collect();

            // Build a complex ADD
            let mut f = vars[0];
            for &v in &vars[1..] {
                f = mgr.add_plus(f, v).unwrap();
            }

            b.iter(|| {
                black_box(mgr.add_find_min(f));
            });
        });
    }

    group.finish();
}

/// Benchmark BDD to ADD conversion
fn bench_bdd_to_add(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_to_add");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            // Build a BDD: AND of all variables
            let mut f = vars[0];
            for &v in &vars[1..] {
                f = mgr.bdd_and(f, v).unwrap();
            }

            b.iter(|| {
                black_box(mgr.bdd_to_add(f).unwrap());
            });
        });
    }

    group.finish();
}

/// Benchmark ADD to BDD conversion
fn bench_add_to_bdd(c: &mut Criterion) {
    let mut group = c.benchmark_group("add_to_bdd");

    for num_vars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(num_vars), num_vars, |b, &num_vars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..num_vars)
                .map(|i| mgr.add_ith_var(i).unwrap())
                .collect();
            let one = mgr.add_const(1.0).unwrap();
            let zero = mgr.add_const(0.0).unwrap();

            // Build a boolean-valued ADD
            let mut f = mgr.add_ite(vars[0], one, zero).unwrap();
            for &v in &vars[1..] {
                let term = mgr.add_ite(v, one, zero).unwrap();
                f = mgr.add_times(f, term).unwrap();
            }

            b.iter(|| {
                black_box(mgr.add_to_bdd(f).unwrap());
            });
        });
    }

    group.finish();
}

criterion_group!(
    benches,
    bench_add_const,
    bench_add_var_creation,
    bench_add_plus,
    bench_add_times,
    bench_add_minus,
    bench_add_divide,
    bench_add_ite,
    bench_add_minimum,
    bench_add_maximum,
    bench_add_threshold,
    bench_add_find_max,
    bench_add_find_min,
    bench_bdd_to_add,
    bench_add_to_bdd,
);
criterion_main!(benches);
