//! The same computations as some of the workloads in [`crate::workloads`],
//! written with the RAII layer `cudd::obj` (`Cudd`, `Bdd`, `Zdd`) instead of
//! the C-style `DdManager` API: no manual `Cudd_Ref`/`Cudd_RecursiveDeref`,
//! operators instead of calls. The CUDD operations and their operand order
//! are the same as in the generic workloads, so the result checksums must
//! agree with the C and Rust sides. Reference counts can differ in timing
//! (temporaries are dropped at the end of a statement, and `!f` holds its
//! own reference), so the hard counters may differ; the results may not.
//!
//! `cudd-bench run obj <workload>` runs one of them;
//! `cudd-bench objsuite [reps]` compares C, Rust (C-style) and obj.

use crate::mgr::{rust_stats, Stats};
use crate::workloads::{Rng, DEFAULT, GC_HEAVY};
use cudd::obj::{Bdd, Cudd, Zdd};

/// Workloads with an obj version (each also exists on the C and Rust sides).
pub const OBJ_SUITE: &[&str] = &[
    "queens:9",
    "queens:10",
    "adder-bad:16",
    "image:60",
    "zsetops:30",
    "queens:10:gc",
    "image:40:gc",
];

/// N-queens, as [`crate::workloads::queens`].
fn queens(c: &Cudd, n: usize) -> String {
    let x: Vec<Vec<Bdd>> =
        (0..n).map(|i| (0..n).map(|j| c.bdd_var((i * n + j) as i32).expect("var")).collect()).collect();
    let mut queen = c.bdd_one();
    /* At least one queen per row. */
    for row in x.iter() {
        let mut e = c.bdd_zero();
        for v in row.iter() {
            e |= v;
        }
        queen &= e;
    }
    /* No two queens attack each other. */
    for i in 0..n {
        for j in 0..n {
            let mut a = c.bdd_one();
            let mut attacked = Vec::new();
            for k in 0..n {
                if k != j {
                    attacked.push((i, k));
                }
                if k != i {
                    attacked.push((k, j));
                }
            }
            for k in 1..n {
                let (i, j) = (i as isize, j as isize);
                let k = k as isize;
                for (di, dj) in [(-1, -1), (-1, 1), (1, -1), (1, 1)] {
                    let (a, b) = (i + di * k, j + dj * k);
                    if a >= 0 && b >= 0 && (a as usize) < n && (b as usize) < n {
                        attacked.push((a as usize, b as usize));
                    }
                }
            }
            for (a2, b2) in attacked {
                a &= !&x[a2][b2];
            }
            /* x[i][j] -> a */
            queen &= !&x[i][j] | a;
        }
    }
    let sols = queen.count_minterm((n * n) as i32).expect("minterm");
    let size = queen.node_count();
    format!("solutions={} dag={}", sols, size)
}

/// An n-bit adder in the bad order, as [`crate::workloads::adder`] with
/// `good == false`.
fn adder_bad(c: &Cudd, n: usize) -> String {
    let a: Vec<Bdd> = (0..n).map(|i| c.bdd_var(i as i32).expect("var")).collect();
    let b: Vec<Bdd> = (0..n).map(|i| c.bdd_var((n + i) as i32).expect("var")).collect();
    let mut carry = c.bdd_zero();
    let mut s = Vec::with_capacity(n + 1);
    for i in 0..n {
        let axb = &a[i] ^ &b[i];
        s.push(&axb ^ &carry);
        /* carry' = a&b | carry&(a^b) */
        let ab = &a[i] & &b[i];
        let cx = &carry & &axb;
        carry = ab | cx;
    }
    s.push(carry);
    let total: i64 = s.iter().map(|f| f.node_count() as i64).sum();
    let top = s[n - 1].node_count();
    format!("bit{}={} sum={}", n - 1, top, total)
}

/// Reachability fixpoint, as [`crate::workloads::image`].
fn image(c: &Cudd, n: usize, max_iter: usize) -> String {
    let x: Vec<Bdd> = (0..n).map(|i| c.bdd_var(2 * i as i32).expect("var")).collect();
    let y: Vec<Bdd> = (0..n).map(|i| c.bdd_var(2 * i as i32 + 1).expect("var")).collect();
    /* Rule 110: (c ^ r) | (c & r & !l). */
    let rule = |l: &Bdd, c: &Bdd, r: &Bdd| -> Bdd { (c ^ r) | (c & r) & !l };
    let eq: Vec<Bdd> = (0..n).map(|i| !(&y[i] ^ &x[i])).collect();
    let mut t = c.bdd_zero();
    for i in 0..n {
        let f = rule(&x[(i + n - 1) % n], &x[i], &x[(i + 1) % n]);
        let mut move_i = !(&y[i] ^ &f);
        drop(f);
        for (j, e) in eq.iter().enumerate() {
            if j != i {
                move_i &= e;
            }
        }
        t |= move_i;
    }
    drop(eq);
    let tsize = t.node_count();
    let xidx: Vec<i32> = (0..n).map(|i| 2 * i as i32).collect();
    let xcube = c.indices_to_cube(&xidx).expect("cube");
    /* Initial states: cells 0 and n/2 set, all others clear. */
    let mut init = c.bdd_one();
    for (i, xi) in x.iter().enumerate() {
        if i == 0 || i == n / 2 {
            init &= xi;
        } else {
            init &= !xi;
        }
    }
    let mut reached = init.clone();
    let mut frontier = init;
    let mut iters = 0;
    let mut sizes = Vec::new();
    while iters < max_iter {
        iters += 1;
        let img = t.and_abstract(&frontier, &xcube).expect("and_abstract").swap_variables(&x, &y).expect("swap");
        let new = img & !&reached;
        if new.is_zero() {
            break;
        }
        reached = &reached | &new;
        frontier = new;
        sizes.push(reached.node_count());
    }
    drop(frontier);
    let states = reached.count_minterm(n as i32).expect("minterm");
    let rsize = reached.node_count();
    let maxr = sizes.iter().copied().max().unwrap_or(0);
    format!("T={} iters={} states={} reached={} maxreached={}", tsize, iters, states, rsize, maxr)
}

/// `Cudd_zddDagSize` (the generic workloads count ZDD nodes with it).
fn zdag(c: &Cudd, f: &Zdd) -> i32 {
    c.manager().zdd_dag_size(f.node())
}

/// Random ZDD set operations, as [`crate::workloads::zsetops`].
fn zsetops(c: &Cudd, seed: u64, nvars: usize, steps: usize, pool_max: usize) -> String {
    const CAP: i32 = 5000;
    let mut rng = Rng::new(seed);
    c.zdd_vars_from_bdd_vars(1).expect("zdd vars");
    let mut pool: Vec<Zdd> = (0..nvars).map(|i| c.zdd_var(i as i32).expect("zdd var")).collect();
    let base = pool.len();
    for _ in 0..nvars {
        let i = rng.below(nvars as u64) as i32;
        let j = rng.below(nvars as u64) as i32;
        let e = c.zdd_one(nvars as i32).expect("zdd one");
        let s = e.change(i).expect("change").change(j).expect("change");
        pool.push(s);
    }
    let mut checksum: i64 = 0;
    let mut dropped = 0;
    for _ in 0..steps {
        let f = &pool[rng.below(pool.len() as u64) as usize];
        let g = &pool[rng.below(pool.len() as u64) as usize];
        let res = match rng.below(10) {
            0..=2 => f.union(g),
            3..=4 => f.intersect(g),
            5..=6 => f.diff(g),
            7..=8 => {
                let v = rng.below(nvars as u64) as i32;
                f.change(v)
            }
            _ => {
                let h = &pool[rng.below(pool.len() as u64) as usize];
                f.ite(g, h)
            }
        }
        .expect("zdd op");
        let size = zdag(c, &res);
        checksum = checksum.wrapping_mul(31).wrapping_add(size as i64);
        if size > CAP {
            dropped += 1;
            continue;
        }
        if pool.len() < pool_max {
            pool.push(res);
        } else {
            let k = base + rng.below((pool.len() - base) as u64) as usize;
            pool[k] = res;
        }
    }
    let mut total: i64 = 0;
    let mut count = 0.0;
    for f in &pool {
        total += zdag(c, f) as i64;
        count += f.count_double().expect("count");
    }
    format!("checksum={} pooldag={} count={} dropped={}", checksum, total, count, dropped)
}

/// Runs `kind:param[:gc]` with the obj layer; same contract as
/// [`crate::workloads::dispatch`] (the time excludes manager creation and
/// destruction).
pub fn dispatch(name: &str) -> (String, Stats, f64) {
    let parts: Vec<&str> = name.split(':').collect();
    let kind = parts[0];
    let p: usize = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let cfg = if parts.get(2) == Some(&"gc") { GC_HEAVY } else { DEFAULT };
    let nvars: u32 = match kind {
        "queens" => (p * p) as u32,
        "adder-bad" | "image" => (2 * p) as u32,
        "zsetops" => p as u32,
        _ => panic!("no obj version of {}", kind),
    };
    let c = Cudd::with_params(nvars, 0, cfg.slots, cfg.cache, cfg.maxmem);
    let t0 = std::time::Instant::now();
    let sum = match kind {
        "queens" => queens(&c, p),
        "adder-bad" => adder_bad(&c, p),
        "image" => image(&c, p, 1000),
        "zsetops" => zsetops(&c, 4242, p, 20000, 64),
        _ => unreachable!(),
    };
    let secs = t0.elapsed().as_secs_f64();
    let st = rust_stats(&mut c.manager());
    (sum, st, secs)
}
