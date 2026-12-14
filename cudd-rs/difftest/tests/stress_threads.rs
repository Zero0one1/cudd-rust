//! V-stress regime 6: several managers in several threads (Rust only).
//!
//! A manager and its DDs are `!Send` (`Box<dyn Write>` streams, `Rc` in
//! `cudd::obj`), so concurrency means one manager per thread; what can still
//! go wrong is process-global state (the out-of-memory handler `Mutex`, the
//! CPU clock `OnceLock`) and anything that makes one manager's result depend
//! on what other managers do. Each job is run once sequentially and then by
//! eight threads at the same time (each thread taking jobs in a different
//! order, some twice); every outcome must be identical, and no thread may
//! panic.
//!
//! * `raw_api_jobs_in_threads`: structured workloads through the C-style API
//!   ([`limit_run`]: per-operation counter traces, final CheckZeroRef,
//!   DebugCheck, reachability), with automatic reordering (several methods,
//!   storms), node limits and termination callbacks.
//! * `obj_layer_jobs_in_threads`: the RAII layer (`cudd::obj`) under
//!   automatic reordering: BDD/ADD/ZDD operations, explicit reorderings,
//!   minterm counts, orders, the manager's random generator, and a
//!   termination callback that panics (caught and resumed by the layer).
//!
//! Sizes: `CUDD_STRESS_SCALE`.

use std::panic::{catch_unwind, AssertUnwindSafe};

use cudd::obj::{Add, Bdd, Cudd, Zdd};
use cudd::CuddReorderingType as M;
use difftest::stress::dd::RDd;
use difftest::stress::regimes::*;
use difftest::stress::{scale, seed};

const THREADS: usize = 8;

/// Runs `jobs` sequentially, then in `THREADS` threads concurrently; checks
/// the outcomes are equal. Thread `t` takes the jobs `i` with
/// `i % THREADS == t`, in reverse order for odd `t`, and runs its first job
/// twice.
fn sequential_vs_threads<J: Sync, O: PartialEq + std::fmt::Debug + Send>(what: &str, jobs: &[J], run: impl Fn(&J) -> O + Sync) {
    let seq: Vec<O> = jobs.iter().map(&run).collect();
    let par: Vec<Vec<(usize, O)>> = std::thread::scope(|sc| {
        let handles: Vec<_> = (0..THREADS)
            .map(|t| {
                let run = &run;
                sc.spawn(move || {
                    let mut mine: Vec<usize> = (0..jobs.len()).filter(|i| i % THREADS == t).collect();
                    if t % 2 == 1 {
                        mine.reverse();
                    }
                    if let Some(&first) = mine.first() {
                        mine.push(first);
                    }
                    mine.into_iter().map(|i| (i, run(&jobs[i]))).collect::<Vec<_>>()
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("thread panicked")).collect()
    });
    let mut n = 0;
    for (i, o) in par.into_iter().flatten() {
        assert_eq!(o, seq[i], "{}: job {} differs between the sequential and the threaded run", what, i);
        n += 1;
    }
    eprintln!("{}: {} jobs, {} threaded runs, all equal to the sequential run", what, jobs.len(), n);
}

#[test]
fn raw_api_jobs_in_threads() {
    let s = seed(60);
    let mut workloads = vec![
        "mult-bad:5".to_string(),
        "adder-bad:7".to_string(),
        "queens:5".to_string(),
        format!("cnf:20:60:3:6:{}", s % 1000),
        format!("mixed:9:200:{}", s % 100_000),
    ];
    for i in 1..scale() {
        workloads.push(format!("mixed:11:400:{}", seed(60 + i as u64) % 100_000));
        workloads.push("queens:6".to_string());
    }
    let mut jobs = Vec::new();
    for (j, w) in workloads.iter().enumerate() {
        jobs.push(LimitSpec::new(w, Limit::None));
        for (k, m) in [M::Sift, M::Window3, M::SymmSift, M::GroupSift, M::Linear].into_iter().enumerate() {
            let mut spec = LimitSpec::new(w, Limit::None);
            spec.autodyn = Some((m, 20 + 10 * ((j + k) as u32 % 4)));
            spec.storm = ((j + k) % 2 == 0).then_some(30);
            spec.trace_dag = true;
            jobs.push(spec);
        }
        let mut spec = LimitSpec::new(w, Limit::MaxLive(60 + 40 * j as u32));
        spec.autodyn = Some((M::Sift, 30));
        jobs.push(spec);
        jobs.push(LimitSpec::new(w, Limit::Terminate(5 + 7 * j as u64)));
    }
    sequential_vs_threads("raw API", &jobs, limit_run::<RDd>);
}

/* ---- obj layer -------------------------------------------------------- */

#[derive(Debug, PartialEq)]
struct ObjOutcome {
    lines: Vec<String>,
    zero_ref: i32,
    debug_check: i32,
    /// Live nodes unreachable from the projection functions (the leak
    /// oracle under linear sifting, where CheckZeroRef counts the
    /// transformed projection functions).
    unreachable: i64,
    panicked_callback: Option<String>,
}

/// A deterministic job on its own `Cudd`: `n` variables, method `m`.
fn obj_job(&(n, m, k): &(i32, M, u64)) -> ObjOutcome {
    let mgr = Cudd::with_params(0, n as u32, 256, 1 << 14, 0);
    mgr.autodyn_enable(m);
    let x: Vec<Bdd> = (0..n).map(|_| mgr.bdd_new_var().unwrap()).collect();
    let mut lines = Vec::new();
    let mut rng = difftest::stress::work::Rng::new(k);

    // Random sum of products, then a chain of operations on it.
    let mut f = mgr.bdd_zero();
    for _ in 0..(3 * n) {
        let mut cube = mgr.bdd_one();
        for _ in 0..3 {
            let v = &x[rng.below(n as usize)];
            cube = if rng.below(2) == 0 { &cube & v } else { &cube & &!v };
        }
        f |= cube;
    }
    let g = x[0].ite(&x[1], &x[2]).unwrap() ^ &x[n as usize - 1];
    let h = (&f & &g) | (&!&f & &x[3]);
    let cube = &x[1] & &x[4];
    let e = h.exist_abstract(&cube).unwrap();
    let c = e.compose(&g, 2).unwrap();
    let perm: Vec<i32> = (0..n).rev().collect();
    let p = c.permute(&perm).unwrap();
    for (name, b) in [("f", &f), ("h", &h), ("e", &e), ("c", &c), ("p", &p)] {
        lines.push(format!("{} nodes {} minterms {}", name, b.node_count(), b.count_minterm(n).unwrap()));
    }

    // ADD: 0-1 ADD of f plus that of g, then back to a BDD by threshold.
    let fa: Add = f.to_add().unwrap();
    let ga: Add = g.to_add().unwrap();
    let sum = &fa + &ga;
    lines.push(format!("sum nodes {}", sum.node_count()));
    let thr = sum.bdd_threshold(2.0).unwrap();
    lines.push(format!("threshold == f&g: {}", thr == (&f & &g)));

    // ZDD: the cover of f's support.
    let zs: Vec<Zdd> = (0..n.min(6)).map(|i| mgr.zdd_var(i).unwrap()).collect();
    let mut z = mgr.zdd_zero();
    for v in &zs {
        z = z.union(v).unwrap();
    }
    lines.push(format!("zdd count {}", z.count_minterm(n.min(6)).unwrap()));

    mgr.reduce_heap(M::SiftConverge, 0).unwrap();
    lines.push(format!("after sifting: {} nodes, order {}", p.node_count(), mgr.order_string()));
    mgr.srandom(k as i32);
    lines.push(format!("random {}", mgr.random()));

    // A termination callback that panics: the layer catches the panic,
    // terminates the operation and resumes the panic when it returns. CUDD
    // asks the callback after a dynamic reordering (and before a GC), so
    // one is made due at the next new node.
    let panicked_callback = if k % 2 == 0 {
        mgr.register_termination_callback(Box::new(|| panic!("callback panic in a worker thread")));
        mgr.set_next_reordering(mgr.read_keys());
        let r = catch_unwind(AssertUnwindSafe(|| {
            let mut acc = mgr.bdd_one();
            for v in &x {
                acc = acc.xnor(v).unwrap();
            }
            acc.node_count()
        }));
        mgr.unregister_termination_callback();
        Some(match r {
            Ok(v) => format!("no panic ({})", v),
            Err(p) => p.downcast_ref::<&str>().map(|s| s.to_string()).unwrap_or_else(|| "non-str panic".to_string()),
        })
    } else {
        None
    };

    drop((x, f, g, h, cube, e, c, p, fa, ga, sum, thr, zs, z));
    let mut dd = mgr.manager();
    let zero_ref = dd.check_zero_ref();
    let unreachable = difftest::stress::dd::r_unreachable_live(&mut dd);
    ObjOutcome { lines, zero_ref, debug_check: dd.debug_check(), unreachable, panicked_callback }
}

#[test]
fn obj_layer_jobs_in_threads() {
    let methods = [M::Sift, M::Window3, M::SymmSift, M::GroupSift, M::Annealing, M::Linear, M::Random, M::LazySift];
    let jobs: Vec<(i32, M, u64)> = (0..(16 * scale()) as u64)
        .map(|i| (10 + (i % 6) as i32 + 2 * (scale() as i32 - 1), methods[i as usize % methods.len()], seed(61 + i)))
        .collect();
    // Keep the expected callback panics off stderr; others still print.
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if info.payload().downcast_ref::<&str>() != Some(&"callback panic in a worker thread") {
            default(info);
        }
    }));
    sequential_vs_threads("obj layer", &jobs, obj_job);
    for j in &jobs {
        let o = obj_job(j);
        let zero_ref = if is_linear(Some(j.1)) { 0 } else { o.zero_ref };
        assert_eq!((zero_ref, o.debug_check, o.unreachable), (0, 0, 0), "{:?}: {:?}", j, o);
        if j.2 % 2 == 0 {
            assert_eq!(o.panicked_callback.as_deref(), Some("callback panic in a worker thread"), "{:?}", j);
        }
    }
}
