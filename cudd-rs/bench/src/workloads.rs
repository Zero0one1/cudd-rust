//! The benchmark workloads. Each one is generic over [`Mgr`], so C and Rust
//! execute exactly the same sequence of CUDD calls. Each returns a
//! "checksum" string (DAG sizes, minterm counts) that must agree between the
//! two implementations.

use crate::mgr::Mgr;

/// Manager configuration of a run.
#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub slots: u32,
    pub cache: u32,
    pub maxmem: usize,
}

/// `CUDD_UNIQUE_SLOTS`, `CUDD_CACHE_SLOTS` and a fixed 1 GiB memory budget
/// (fixed so that `Cudd_Init` does not depend on the machine).
pub const DEFAULT: Config = Config { slots: 256, cache: 262144, maxmem: 1 << 30 };
/// GC-heavy configuration: a small memory budget keeps `looseUpTo`, the
/// cache and the unique table small, so dead nodes are collected often.
pub const GC_HEAVY: Config = Config { slots: 256, cache: 4096, maxmem: 4 << 20 };

/// splitmix64: the deterministic generator for the random workloads.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// Folds `f` into a running conjunction (`acc := acc & f`), releasing both inputs.
fn and_into<M: Mgr>(m: &mut M, acc: M::N, f: M::N) -> M::N {
    let r = m.and(acc, f);
    m.d(acc);
    m.d(f);
    r
}

fn or_into<M: Mgr>(m: &mut M, acc: M::N, f: M::N) -> M::N {
    let r = m.or(acc, f);
    m.d(acc);
    m.d(f);
    r
}

/* ------------------------------------------------------------------------ */

/// N-queens on an n x n board (one variable per square, row-major order),
/// built with bddAnd/bddOr as in the classic BuDDy example.
pub fn queens<M: Mgr>(m: &mut M, n: usize) -> String {
    let x: Vec<Vec<M::N>> = (0..n).map(|i| (0..n).map(|j| m.var((i * n + j) as i32)).collect()).collect();
    let one = m.one();
    m.r(one);
    let mut queen = one;
    /* At least one queen per row. */
    for row in x.iter() {
        let zero = m.zero();
        m.r(zero);
        let mut e = zero;
        for &v in row.iter() {
            m.r(v);
            e = or_into(m, e, v);
        }
        queen = and_into(m, queen, e);
    }
    /* No two queens attack each other. */
    for i in 0..n {
        for j in 0..n {
            let mut a = m.one();
            m.r(a);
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
                let nv = m.not(x[a2][b2]);
                m.r(nv);
                a = and_into(m, a, nv);
            }
            /* x[i][j] -> a */
            let c = m.or(m.not(x[i][j]), a);
            m.d(a);
            queen = and_into(m, queen, c);
        }
    }
    let sols = m.minterm(queen, (n * n) as i32);
    let size = m.dag(queen);
    m.d(queen);
    format!("solutions={} dag={}", sols, size)
}

/* ------------------------------------------------------------------------ */

/// Variable index of bit `i` of operand `a` (0) or `b` (1) for `n`-bit
/// operands: interleaved (`good`) or all of `a` before all of `b`.
fn operand_var(i: usize, which: usize, n: usize, good: bool) -> i32 {
    if good {
        (2 * i + which) as i32
    } else {
        (which * n + i) as i32
    }
}

/// Ripple-carry addition of two bit vectors (LSB first) modulo 2^len.
/// Consumes (dereferences) neither input; returns referenced outputs.
fn add_vectors<M: Mgr>(m: &mut M, a: &[M::N], b: &[M::N], carry_out: bool) -> Vec<M::N> {
    let len = a.len();
    let zero = m.zero();
    m.r(zero);
    let mut carry = zero;
    let mut out = Vec::with_capacity(len + 1);
    for i in 0..len {
        let axb = m.xor(a[i], b[i]);
        let s = m.xor(axb, carry);
        out.push(s);
        if i + 1 < len || carry_out {
            /* carry' = a&b | carry&(a^b) */
            let ab = m.and(a[i], b[i]);
            let cx = m.and(carry, axb);
            let nc = m.or(ab, cx);
            m.d(ab);
            m.d(cx);
            m.d(carry);
            carry = nc;
        }
        m.d(axb);
    }
    if carry_out {
        out.push(carry);
    } else {
        m.d(carry);
    }
    out
}

/// An n-bit adder; returns the DAG sizes of all n+1 outputs and the shared size.
pub fn adder<M: Mgr>(m: &mut M, n: usize, good: bool) -> String {
    let a: Vec<M::N> = (0..n).map(|i| m.var(operand_var(i, 0, n, good))).collect();
    let b: Vec<M::N> = (0..n).map(|i| m.var(operand_var(i, 1, n, good))).collect();
    let s = add_vectors(m, &a, &b, true);
    let mut sizes = Vec::new();
    for &f in &s {
        sizes.push(m.dag(f));
    }
    let total: i64 = sizes.iter().map(|&x| x as i64).sum();
    let top = m.dag(s[n - 1]);
    for f in s {
        m.d(f);
    }
    format!("bit{}={} sum={}", n - 1, top, total)
}

/// Middle output bit (bit n-1) of an n x n array multiplier, computed modulo
/// 2^n (bits above n-1 do not influence it).
pub fn multiplier<M: Mgr>(m: &mut M, n: usize, good: bool) -> String {
    let a: Vec<M::N> = (0..n).map(|i| m.var(operand_var(i, 0, n, good))).collect();
    let b: Vec<M::N> = (0..n).map(|i| m.var(operand_var(i, 1, n, good))).collect();
    let zero = m.zero();
    let mut acc: Vec<M::N> = (0..n)
        .map(|_| {
            m.r(zero);
            zero
        })
        .collect();
    for i in 0..n {
        /* Row i: a_j & b_i at position i + j. */
        let row: Vec<M::N> = (0..n)
            .map(|p| {
                if p >= i {
                    m.and(a[p - i], b[i])
                } else {
                    m.r(zero);
                    zero
                }
            })
            .collect();
        let sum = add_vectors(m, &acc, &row, false);
        for f in acc.into_iter().chain(row) {
            m.d(f);
        }
        acc = sum;
    }
    let mut sizes = String::new();
    for (k, &f) in acc.iter().enumerate() {
        sizes.push_str(&format!(" b{}={}", k, m.dag(f)));
    }
    let mid = acc[n - 1];
    let mt = m.minterm(mid, (2 * n) as i32);
    for f in acc {
        m.d(f);
    }
    format!("minterms={}{}", mt, sizes)
}

/* ------------------------------------------------------------------------ */

/// A seeded stream of random ITE/And/Xor/Exist/AndAbstract operations on a
/// pool of BDDs over `nvars` variables. Results that exceed `cap` nodes are
/// dropped (identically on both sides).
pub fn random_ops<M: Mgr>(m: &mut M, seed: u64, nvars: usize, steps: usize, pool_max: usize) -> String {
    const CAP: i32 = 5000;
    let mut rng = Rng::new(seed);
    let mut pool: Vec<M::N> = Vec::new();
    for i in 0..nvars {
        let v = m.var(i as i32);
        m.r(v);
        pool.push(v);
    }
    /* Seed the pool with some small random functions. */
    for _ in 0..nvars {
        let a = pool[rng.below(pool.len() as u64) as usize];
        let b = pool[rng.below(pool.len() as u64) as usize];
        let c = pool[rng.below(pool.len() as u64) as usize];
        let f = m.ite(a, b, m.not(c));
        pool.push(f);
    }
    let mut checksum: i64 = 0;
    let mut dropped = 0;
    for _ in 0..steps {
        let pick = |m: &M, rng: &mut Rng, pool: &[M::N]| {
            let f = pool[rng.below(pool.len() as u64) as usize];
            if rng.below(2) == 1 {
                m.not(f)
            } else {
                f
            }
        };
        let op = rng.below(10);
        let f = pick(m, &mut rng, &pool);
        let g = pick(m, &mut rng, &pool);
        let res = match op {
            0..=2 => {
                let h = pick(m, &mut rng, &pool);
                m.ite(f, g, h)
            }
            3..=4 => m.and(f, g),
            5..=6 => m.xor(f, g),
            7 => {
                let k = 1 + rng.below(4) as usize;
                let idx: Vec<i32> = (0..k).map(|_| rng.below(nvars as u64) as i32).collect();
                let cube = m.cube(&idx);
                let r = m.exist(f, cube);
                m.d(cube);
                r
            }
            _ => {
                let k = 1 + rng.below(6) as usize;
                let idx: Vec<i32> = (0..k).map(|_| rng.below(nvars as u64) as i32).collect();
                let cube = m.cube(&idx);
                let r = m.and_abs(f, g, cube);
                m.d(cube);
                r
            }
        };
        let size = m.dag(res);
        checksum = checksum.wrapping_mul(31).wrapping_add(size as i64);
        if size > CAP {
            m.d(res);
            dropped += 1;
            continue;
        }
        if pool.len() < pool_max {
            pool.push(res);
        } else {
            /* Never replace the projection functions. */
            let k = nvars + rng.below((pool.len() - nvars) as u64) as usize;
            let old = std::mem::replace(&mut pool[k], res);
            m.d(old);
        }
    }
    let mut total: i64 = 0;
    for &f in &pool {
        total += m.dag(f) as i64;
    }
    for f in pool {
        m.d(f);
    }
    format!("checksum={} pooldag={} dropped={}", checksum, total, dropped)
}

/* ------------------------------------------------------------------------ */

/// Reachability of an asynchronous cellular automaton on a ring of `n` cells
/// (one cell changes per step, rule 110), by repeated image computation
/// `Img(y) = Exists x. T(x,y) & S(x)` with a monolithic transition relation,
/// followed by renaming y -> x. Current and next state bits are interleaved.
pub fn image<M: Mgr>(m: &mut M, n: usize, max_iter: usize) -> String {
    let x: Vec<M::N> = (0..n).map(|i| m.var(2 * i as i32)).collect();
    let y: Vec<M::N> = (0..n).map(|i| m.var(2 * i as i32 + 1)).collect();
    /* Rule 110: new = (c & !(l & r)) | (!c & r), i.e. (c ^ r) | (c & r & !l). */
    let rule = |m: &mut M, l: M::N, c: M::N, r: M::N| -> M::N {
        let cxr = m.xor(c, r);
        let cr = m.and(c, r);
        let crl = m.and(cr, m.not(l));
        m.d(cr);
        let f = m.or(cxr, crl);
        m.d(cxr);
        m.d(crl);
        f
    };
    /* eq[i] = y_i <-> x_i */
    let eq: Vec<M::N> = (0..n)
        .map(|i| {
            let t = m.xor(y[i], x[i]);
            let r = m.not(t);
            r
        })
        .collect();
    let zero = m.zero();
    m.r(zero);
    let mut t = zero;
    for i in 0..n {
        let f = rule(m, x[(i + n - 1) % n], x[i], x[(i + 1) % n]);
        let yi = m.xor(y[i], f);
        let mut move_i = m.not(yi);
        m.d(f);
        for (j, &e) in eq.iter().enumerate() {
            if j != i {
                m.r(e);
                move_i = and_into(m, move_i, e);
            }
        }
        t = or_into(m, t, move_i);
    }
    for e in eq {
        m.d(e);
    }
    let tsize = m.dag(t);
    let xidx: Vec<i32> = (0..n).map(|i| 2 * i as i32).collect();
    let xcube = m.cube(&xidx);
    /* Initial states: cells 0 and n/2 set, all others clear. */
    let one = m.one();
    m.r(one);
    let mut init = one;
    for i in 0..n {
        let lit = if i == 0 || i == n / 2 { x[i] } else { m.not(x[i]) };
        m.r(lit);
        init = and_into(m, init, lit);
    }
    let mut reached = init;
    m.r(reached);
    let mut frontier = init;
    let mut iters = 0;
    let mut sizes = Vec::new();
    while iters < max_iter {
        iters += 1;
        let img_y = m.and_abs(t, frontier, xcube);
        let img = m.swap(img_y, &x, &y);
        m.d(img_y);
        let new = m.and(img, m.not(reached));
        m.d(img);
        m.d(frontier);
        if new == m.zero() {
            frontier = new;
            break;
        }
        let r2 = m.or(reached, new);
        m.d(reached);
        reached = r2;
        frontier = new;
        sizes.push(m.dag(reached));
    }
    m.d(frontier);
    let states = m.minterm(reached, n as i32);
    let rsize = m.dag(reached);
    m.d(reached);
    m.d(xcube);
    m.d(t);
    let maxr = sizes.iter().copied().max().unwrap_or(0);
    format!("T={} iters={} states={} reached={} maxreached={}", tsize, iters, states, rsize, maxr)
}

/* ------------------------------------------------------------------------ */

/// ADD workload: random sparse matrices built with addApply Plus/Times,
/// an arithmetic matrix, and products with Cudd_addMatrixMultiply.
///
/// Matrices are 2^k x 2^k: rows `r` (vars 3i), columns/summation `c`
/// (vars 3i+1), and a third index `s` (vars 3i+2).
pub fn add_mm<M: Mgr>(m: &mut M, k: usize, entries: usize, seed: u64) -> String {
    let mut rng = Rng::new(seed);
    let rv: Vec<i32> = (0..k).map(|i| 3 * i as i32).collect();
    let cv: Vec<i32> = (0..k).map(|i| 3 * i as i32 + 1).collect();
    let sv: Vec<i32> = (0..k).map(|i| 3 * i as i32 + 2).collect();
    for i in 0..3 * k {
        let _ = m.var(i as i32);
    }
    /* Random sparse matrix over (row vars, col vars). */
    let sparse = |m: &mut M, rng: &mut Rng, a: &[i32], b: &[i32]| -> M::N {
        let z = m.add_zero();
        m.r(z);
        let mut acc = z;
        for _ in 0..entries {
            let ri = rng.below(1 << k);
            let ci = rng.below(1 << k);
            /* Minterm cube as a BDD, then as a 0-1 ADD. */
            let mut cube = m.one();
            m.r(cube);
            for bit in 0..k {
                for (vars, val) in [(a, ri), (b, ci)] {
                    let v = m.var(vars[bit]);
                    let lit = if (val >> bit) & 1 == 1 { v } else { m.not(v) };
                    m.r(lit);
                    cube = and_into(m, cube, lit);
                }
            }
            let c01 = m.bdd_to_add(cube);
            m.d(cube);
            let val = m.add_const((1 + rng.below(9)) as f64);
            let term = m.add_times(c01, val);
            m.d(c01);
            m.d(val);
            let s = m.add_plus(acc, term);
            m.d(acc);
            m.d(term);
            acc = s;
        }
        acc
    };
    /* Arithmetic matrix: value(row) + 2 * value(col) over the given vars. */
    let arith = |m: &mut M, a: &[i32], b: &[i32]| -> M::N {
        let z = m.add_zero();
        m.r(z);
        let mut acc = z;
        for bit in 0..k {
            for (vars, w) in [(a, 1.0), (b, 2.0)] {
                let v = m.add_var(vars[bit]);
                let c = m.add_const(w * (1u64 << bit) as f64);
                let t = m.add_times(v, c);
                m.d(v);
                m.d(c);
                let s = m.add_plus(acc, t);
                m.d(acc);
                m.d(t);
                acc = s;
            }
        }
        acc
    };
    let a = sparse(m, &mut rng, &rv, &cv);
    let b = sparse(m, &mut rng, &cv, &sv);
    let c = arith(m, &cv, &sv);
    let zvars: Vec<M::N> = cv.iter().map(|&i| m.add_var(i)).collect();
    let ab = m.add_mm(a, b, &zvars);
    let ac = m.add_mm(a, c, &zvars);
    let sum = m.add_plus(ab, ac);
    let prod = m.add_times(ab, ac);
    let out = format!(
        "A={} B={} C={} AB={} AC={} sum={} prod={}",
        m.dag(a),
        m.dag(b),
        m.dag(c),
        m.dag(ab),
        m.dag(ac),
        m.dag(sum),
        m.dag(prod)
    );
    for f in [a, b, c, ab, ac, sum, prod] {
        m.d(f);
    }
    for z in zvars {
        m.d(z);
    }
    out
}

/* ------------------------------------------------------------------------ */

/// Sifting (`Cudd_ReduceHeap(CUDD_REORDER_SIFT)`) of the n low output bits
/// of an n x n multiplier built in the bad order (all of a before all of
/// b). Reports the shared size before and after and the final order.
pub fn sift<M: Mgr>(m: &mut M, n: usize) -> String {
    let a: Vec<M::N> = (0..n).map(|i| m.var(operand_var(i, 0, n, false))).collect();
    let b: Vec<M::N> = (0..n).map(|i| m.var(operand_var(i, 1, n, false))).collect();
    let zero = m.zero();
    let mut acc: Vec<M::N> = (0..n)
        .map(|_| {
            m.r(zero);
            zero
        })
        .collect();
    for i in 0..n {
        let row: Vec<M::N> = (0..n)
            .map(|p| {
                if p >= i {
                    m.and(a[p - i], b[i])
                } else {
                    m.r(zero);
                    zero
                }
            })
            .collect();
        let sum = add_vectors(m, &acc, &row, false);
        for f in acc.into_iter().chain(row) {
            m.d(f);
        }
        acc = sum;
    }
    let before: i64 = acc.iter().map(|&f| m.dag(f) as i64).sum();
    let ok = m.sift();
    let after: i64 = acc.iter().map(|&f| m.dag(f) as i64).sum();
    let order: Vec<String> = (0..2 * n as i32).map(|i| m.perm(i).to_string()).collect();
    for f in acc {
        m.d(f);
    }
    format!("ok={} before={} after={} perm={}", ok, before, after, order.join(","))
}

/* ------------------------------------------------------------------------ */

/// Runs the workload `kind:param[:gc]` on manager `M` (`:gc` selects the
/// GC-heavy configuration). Returns (checksum, counters, seconds); the time
/// covers the workload only, not `Cudd_Init`/`Cudd_Quit`.
pub fn dispatch<M: Mgr>(name: &str) -> (String, crate::mgr::Stats, f64) {
    let parts: Vec<&str> = name.split(':').collect();
    let kind = parts[0];
    let p: usize = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let gc = parts.get(2) == Some(&"gc");
    let cfg = if gc { GC_HEAVY } else { DEFAULT };
    let nvars: u32 = match kind {
        "queens" => (p * p) as u32,
        "adder-good" | "adder-bad" | "mult-good" | "mult-bad" => (2 * p) as u32,
        "random" => p as u32,
        "image" => (2 * p) as u32,
        "addmm" => (3 * p) as u32,
        "sift" => (2 * p) as u32,
        _ => panic!("unknown workload {}", kind),
    };
    let mut m = M::new(nvars, cfg.slots, cfg.cache, cfg.maxmem);
    let t0 = std::time::Instant::now();
    let sum = match kind {
        "queens" => queens(&mut m, p),
        "adder-good" => adder(&mut m, p, true),
        "adder-bad" => adder(&mut m, p, false),
        "mult-good" => multiplier(&mut m, p, true),
        "mult-bad" => multiplier(&mut m, p, false),
        "random" => random_ops(&mut m, 12345, p, 3000, 64),
        "image" => image(&mut m, p, 1000),
        "addmm" => add_mm(&mut m, p, 400, 777),
        "sift" => sift(&mut m, p),
        _ => unreachable!(),
    };
    let secs = t0.elapsed().as_secs_f64();
    let st = m.stats();
    drop(m);
    (sum, st, secs)
}
