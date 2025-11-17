use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion};
use cudd::DdManager;

fn benchmark_bdd_basic_ops(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_basic");

    for &nvars in [10, 20, 50].iter() {
        group.bench_with_input(BenchmarkId::new("and", nvars), &nvars, |b, &nvars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..nvars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            b.iter(|| {
                let mut result = vars[0];
                for &v in &vars[1..] {
                    result = black_box(mgr.bdd_and(result, v).unwrap());
                }
                result
            });
        });

        group.bench_with_input(BenchmarkId::new("or", nvars), &nvars, |b, &nvars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..nvars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            b.iter(|| {
                let mut result = vars[0];
                for &v in &vars[1..] {
                    result = black_box(mgr.bdd_or(result, v).unwrap());
                }
                result
            });
        });

        group.bench_with_input(BenchmarkId::new("xor", nvars), &nvars, |b, &nvars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..nvars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            b.iter(|| {
                let mut result = vars[0];
                for &v in &vars[1..] {
                    result = black_box(mgr.bdd_xor(result, v).unwrap());
                }
                result
            });
        });
    }

    group.finish();
}

fn benchmark_bdd_ite(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_ite");

    for &nvars in [10, 20, 50].iter() {
        group.bench_with_input(BenchmarkId::new("ite", nvars), &nvars, |b, &nvars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..nvars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            b.iter(|| {
                let f = vars[0];
                let g = vars[1 % nvars];
                let h = vars[2 % nvars];
                black_box(mgr.bdd_ite(f, g, h).unwrap())
            });
        });
    }

    group.finish();
}

fn benchmark_bdd_quantification(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_quantification");

    for &nvars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::new("exist", nvars), &nvars, |b, &nvars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..nvars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            // Build f = x0 AND x1 AND ... AND x_{n-1}
            let mut f = vars[0];
            for &v in &vars[1..] {
                f = mgr.bdd_and(f, v).unwrap();
            }

            // Quantify out half the variables
            let cube: Vec<_> = vars.iter().step_by(2).copied().collect();

            b.iter(|| {
                let mut result = f;
                for &v in &cube {
                    result = mgr.bdd_exist(result, v).unwrap();
                }
                black_box(result)
            });
        });

        group.bench_with_input(BenchmarkId::new("forall", nvars), &nvars, |b, &nvars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..nvars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            // Build f = x0 OR x1 OR ... OR x_{n-1}
            let mut f = vars[0];
            for &v in &vars[1..] {
                f = mgr.bdd_or(f, v).unwrap();
            }

            // Quantify out half the variables
            let cube: Vec<_> = vars.iter().step_by(2).copied().collect();

            b.iter(|| {
                let mut result = f;
                for &v in &cube {
                    result = mgr.bdd_forall(result, v).unwrap();
                }
                black_box(result)
            });
        });
    }

    group.finish();
}

fn benchmark_bdd_composition(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_composition");

    for &nvars in [5, 10, 15].iter() {
        group.bench_with_input(BenchmarkId::new("compose", nvars), &nvars, |b, &nvars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..nvars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            let f = vars[0];
            let g = vars[1 % nvars];

            b.iter(|| {
                black_box(mgr.bdd_compose(f, vars[0], g).unwrap())
            });
        });

        group.bench_with_input(BenchmarkId::new("vector_compose", nvars), &nvars, |b, &nvars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..nvars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            // Build complex function
            let mut f = vars[0];
            for &v in &vars[1..] {
                f = mgr.bdd_and(f, v).unwrap();
            }

            // Create composition vector (rotate variables)
            // vector[i] should be the replacement for variable i
            let composition: Vec<_> = (0..nvars)
                .map(|i| vars[(i + 1) % nvars])
                .collect();

            b.iter(|| {
                black_box(mgr.bdd_vector_compose(f, &composition).unwrap())
            });
        });
    }

    group.finish();
}

fn benchmark_bdd_restrict(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_restrict");

    for &nvars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::new("restrict", nvars), &nvars, |b, &nvars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..nvars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            // Build complex function
            let mut f = vars[0];
            for &v in &vars[1..] {
                f = mgr.bdd_and(f, v).unwrap();
            }

            // Care set: first half of variables
            let mut care = vars[0];
            for &v in vars.iter().take(nvars / 2).skip(1) {
                care = mgr.bdd_and(care, v).unwrap();
            }

            b.iter(|| {
                black_box(mgr.bdd_restrict(f, care).unwrap())
            });
        });

        group.bench_with_input(BenchmarkId::new("constrain", nvars), &nvars, |b, &nvars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..nvars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            let mut f = vars[0];
            for &v in &vars[1..] {
                f = mgr.bdd_and(f, v).unwrap();
            }

            let mut care = vars[0];
            for &v in vars.iter().take(nvars / 2).skip(1) {
                care = mgr.bdd_and(care, v).unwrap();
            }

            b.iter(|| {
                black_box(mgr.bdd_constrain(f, care).unwrap())
            });
        });
    }

    group.finish();
}

fn benchmark_bdd_counting(c: &mut Criterion) {
    let mut group = c.benchmark_group("bdd_counting");

    for &nvars in [10, 20, 30].iter() {
        group.bench_with_input(BenchmarkId::new("count_minterm", nvars), &nvars, |b, &nvars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..nvars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            let mut f = vars[0];
            for &v in &vars[1..] {
                f = mgr.bdd_or(f, v).unwrap();
            }

            b.iter(|| {
                black_box(mgr.bdd_count_minterm(f, nvars))
            });
        });

        group.bench_with_input(BenchmarkId::new("dag_size", nvars), &nvars, |b, &nvars| {
            let mut mgr = DdManager::new();
            let vars: Vec<_> = (0..nvars)
                .map(|_| mgr.bdd_new_var().unwrap())
                .collect();

            let mut f = vars[0];
            for &v in &vars[1..] {
                f = mgr.bdd_and(f, v).unwrap();
            }

            b.iter(|| {
                black_box(mgr.bdd_dag_size(f))
            });
        });
    }

    group.finish();
}

criterion_group!(
    benches,
    benchmark_bdd_basic_ops,
    benchmark_bdd_ite,
    benchmark_bdd_quantification,
    benchmark_bdd_composition,
    benchmark_bdd_restrict,
    benchmark_bdd_counting
);
criterion_main!(benches);
