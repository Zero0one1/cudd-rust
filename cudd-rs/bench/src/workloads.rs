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
/* Pass 2: reordering, autodyn, ZDDs, dddmp                                 */
/* ------------------------------------------------------------------------ */

/// Reordering method name -> C `Cudd_ReorderingType` value.
pub fn method(name: &str) -> Option<i32> {
    Some(match name {
        "random" => 2,
        "sift" => 4,
        "sift-conv" => 5,
        "symm" => 6,
        "symm-conv" => 7,
        "win2" => 8,
        "win3" => 9,
        "win4" => 10,
        "win2-conv" => 11,
        "win3-conv" => 12,
        "win4-conv" => 13,
        "group" => 14,
        "group-conv" => 15,
        "anneal" => 16,
        "genetic" => 17,
        "linear" => 18,
        "linear-conv" => 19,
        "lazy" => 20,
        "exact" => 21,
        _ => return None,
    })
}

/// The n low output bits (mod 2^n) of an n x n multiplier, referenced.
fn mult_outputs<M: Mgr>(m: &mut M, n: usize, good: bool) -> Vec<M::N> {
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
    acc
}

/// The n+1 outputs of an n-bit adder, referenced.
fn adder_outputs<M: Mgr>(m: &mut M, n: usize, good: bool) -> Vec<M::N> {
    let a: Vec<M::N> = (0..n).map(|i| m.var(operand_var(i, 0, n, good))).collect();
    let b: Vec<M::N> = (0..n).map(|i| m.var(operand_var(i, 1, n, good))).collect();
    add_vectors(m, &a, &b, true)
}

fn order_string<M: Mgr>(m: &mut M, nvars: usize) -> String {
    let order: Vec<String> = (0..nvars as i32).map(|i| m.perm(i).to_string()).collect();
    order.join(",")
}

/// `Cudd_ReduceHeap(method)` on the outputs of a multiplier (`adder` false)
/// or adder (`adder` true) built in the bad order. Reports the shared size
/// before and after and the final order.
pub fn reorder<M: Mgr>(m: &mut M, n: usize, meth: i32, adder: bool) -> String {
    let outs = if adder { adder_outputs(m, n, false) } else { mult_outputs(m, n, false) };
    let before: i64 = outs.iter().map(|&f| m.dag(f) as i64).sum();
    let ok = m.reduce_heap(meth);
    let after: i64 = outs.iter().map(|&f| m.dag(f) as i64).sum();
    let order = order_string(m, 2 * n);
    let mut mt = 0.0;
    for &f in &outs {
        mt += m.minterm(f, (2 * n) as i32);
    }
    for f in outs {
        m.d(f);
    }
    format!("ok={} before={} after={} minterms={} perm={}", ok, before, after, mt, order)
}

/// Dynamic reordering (`Cudd_AutodynEnable(method)`) while the outputs of a
/// multiplier in the bad order are built.
pub fn autodyn<M: Mgr>(m: &mut M, n: usize, meth: i32) -> String {
    m.autodyn(meth);
    let outs = mult_outputs(m, n, false);
    let sizes: Vec<String> = outs.iter().map(|&f| m.dag(f).to_string()).collect();
    let mut mt = 0.0;
    for &f in &outs {
        mt += m.minterm(f, (2 * n) as i32);
    }
    let order = order_string(m, 2 * n);
    let reorderings = m.reorderings();
    for f in outs {
        m.d(f);
    }
    format!("reorderings={} minterms={} sizes={} perm={}", reorderings, mt, sizes.join(","), order)
}

/// ZDD covers (`Cudd_zddIsop(f, f)`) of the outputs of an n x n multiplier
/// (good order) and an n-bit adder (adder on the first variables). Returns
/// the referenced covers and a checksum.
fn isop_covers<M: Mgr>(m: &mut M, n: usize) -> (Vec<M::N>, String) {
    let mut outs = mult_outputs(m, n, true);
    outs.extend(adder_outputs(m, n, true));
    m.zdd_vars_from_bdd(2);
    let mut covers = Vec::new();
    let (mut cubes, mut zsize) = (0.0, 0i64);
    for f in outs {
        let (b, z) = m.zdd_isop(f, f);
        assert!(b == f, "ISOP(f, f) must be f");
        m.d(b);
        m.d(f);
        cubes += m.zcount(z);
        zsize += m.zdag(z) as i64;
        covers.push(z);
    }
    (covers, format!("cubes={} zdag={}", cubes, zsize))
}

/// ISOP covers of multiplier and adder outputs.
pub fn zisop<M: Mgr>(m: &mut M, n: usize) -> String {
    let (covers, sum) = isop_covers(m, n);
    let zn = m.znode_count();
    for z in covers {
        m.zd(z);
    }
    format!("{} znodes={}", sum, zn)
}

/// `Cudd_zddReduceHeap(method)` on the ISOP covers of [`zisop`].
pub fn zreorder<M: Mgr>(m: &mut M, n: usize, meth: i32) -> String {
    let (covers, sum) = isop_covers(m, n);
    let before: i64 = covers.iter().map(|&z| m.zdag(z) as i64).sum();
    let ok = m.zreduce_heap(meth);
    let after: i64 = covers.iter().map(|&z| m.zdag(z) as i64).sum();
    let mut cubes = 0.0;
    for &z in &covers {
        cubes += m.zcount(z);
    }
    let order: Vec<String> = (0..4 * n as i32).map(|i| m.zperm(i).to_string()).collect();
    for z in covers {
        m.zd(z);
    }
    format!("{} ok={} before={} after={} cubes={} zperm={}", sum, ok, before, after, cubes, order.join(","))
}

/// A seeded stream of random ZDD set operations (union, intersection,
/// difference, change, ITE) on families over `nvars` ZDD variables. Results
/// above 5000 nodes are dropped.
pub fn zsetops<M: Mgr>(m: &mut M, seed: u64, nvars: usize, steps: usize, pool_max: usize) -> String {
    const CAP: i32 = 5000;
    let mut rng = Rng::new(seed);
    /* One ZDD variable per BDD variable (the manager has nvars BDD variables). */
    m.zdd_vars_from_bdd(1);
    let mut pool: Vec<M::N> = Vec::new();
    for i in 0..nvars {
        pool.push(m.zdd_var(i as i32));
    }
    let base = pool.len();
    /* Small families: single sets {i, j}. */
    for _ in 0..nvars {
        let i = rng.below(nvars as u64) as i32;
        let j = rng.below(nvars as u64) as i32;
        /* Cudd_ReadZddOne(nvars) is DD_ONE, the family {{}}. */
        let e = m.zdd_one(nvars as i32);
        let a = m.zchange(e, i);
        m.zd(e);
        let s = m.zchange(a, j);
        m.zd(a);
        pool.push(s);
    }
    let mut checksum: i64 = 0;
    let mut dropped = 0;
    for _ in 0..steps {
        let f = pool[rng.below(pool.len() as u64) as usize];
        let g = pool[rng.below(pool.len() as u64) as usize];
        let res = match rng.below(10) {
            0..=2 => m.zunion(f, g),
            3..=4 => m.zinter(f, g),
            5..=6 => m.zdiff(f, g),
            7..=8 => {
                let v = rng.below(nvars as u64) as i32;
                m.zchange(f, v)
            }
            _ => {
                let h = pool[rng.below(pool.len() as u64) as usize];
                m.zite(f, g, h)
            }
        };
        let size = m.zdag(res);
        checksum = checksum.wrapping_mul(31).wrapping_add(size as i64);
        if size > CAP {
            m.zd(res);
            dropped += 1;
            continue;
        }
        if pool.len() < pool_max {
            pool.push(res);
        } else {
            let k = base + rng.below((pool.len() - base) as u64) as usize;
            let old = std::mem::replace(&mut pool[k], res);
            m.zd(old);
        }
    }
    let mut total: i64 = 0;
    let mut count = 0.0;
    for &f in &pool {
        total += m.zdag(f) as i64;
        count += m.zcount(f);
    }
    for f in pool {
        m.zd(f);
    }
    format!("checksum={} pooldag={} count={} dropped={}", checksum, total, count, dropped)
}

/// Cover algebra on the ISOP covers of [`zisop`] (two ZDD variables per BDD
/// variable, as `Cudd_zddProduct`/`Cudd_zddWeakDiv` expect): a seeded stream
/// of products, unate products, weak divisions, unions and differences.
/// Results above 5000 nodes are dropped.
pub fn zcover<M: Mgr>(m: &mut M, n: usize, seed: u64, steps: usize) -> String {
    const CAP: i32 = 5000;
    let (mut pool, sum) = isop_covers(m, n);
    let base = pool.len();
    let pool_max = 2 * base + 16;
    let mut rng = Rng::new(seed);
    let mut checksum: i64 = 0;
    let mut dropped = 0;
    for _ in 0..steps {
        let f = pool[rng.below(pool.len() as u64) as usize];
        let g = pool[rng.below(pool.len() as u64) as usize];
        let res = match rng.below(8) {
            0..=1 => m.zproduct(f, g),
            2 => m.zunate(f, g),
            /* C's cuddZddWeakDiv reads permZ[CUDD_MAXINDEX] when g is the
             * empty family (zero); the port faithfully panics. Avoid it. */
            3..=4 if g != m.add_zero() => m.zweakdiv(f, g),
            3..=4 => m.zunion(f, g),
            5..=6 => m.zunion(f, g),
            _ => m.zdiff(f, g),
        };
        let size = m.zdag(res);
        checksum = checksum.wrapping_mul(31).wrapping_add(size as i64);
        if size > CAP {
            m.zd(res);
            dropped += 1;
            continue;
        }
        if pool.len() < pool_max {
            pool.push(res);
        } else {
            let k = base + rng.below((pool.len() - base) as u64) as usize;
            let old = std::mem::replace(&mut pool[k], res);
            m.zd(old);
        }
    }
    let mut total: i64 = 0;
    for &f in &pool {
        total += m.zdag(f) as i64;
    }
    for f in pool {
        m.zd(f);
    }
    format!("{} checksum={} pooldag={} dropped={}", sum, checksum, total, dropped)
}

/// FNV-1a of a byte string.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

/// dddmp: the outputs of an n x n multiplier (good order) are built in a
/// separate manager, the largest one is stored (text or binary, in memory)
/// `reps` times, loaded into the measured manager and stored again from it.
pub fn dddmp<M: Mgr>(m: &mut M, n: usize, binary: bool, reps: usize) -> String {
    let nvars = (2 * n) as u32;
    let mut src = M::new(nvars, DEFAULT.slots, DEFAULT.cache, DEFAULT.maxmem);
    let outs = mult_outputs(&mut src, n, true);
    let f = outs[n - 1];
    let size = src.dag(f);
    let mut dump = Vec::new();
    for _ in 0..reps {
        dump = src.dddmp_store(f, binary);
    }
    for g in outs {
        src.d(g);
    }
    drop(src);
    let mut loaded = Vec::new();
    for _ in 0..reps {
        loaded.push(m.dddmp_load(&dump, binary));
    }
    let g = loaded[0];
    assert!(loaded.iter().all(|&h| h == g));
    let lsize = m.dag(g);
    let again = m.dddmp_store(g, binary);
    for h in loaded {
        m.d(h);
    }
    format!(
        "dag={} loaded={} bytes={} hash={:016x} restore_same={}",
        size,
        lsize,
        dump.len(),
        fnv(&dump),
        again == dump
    )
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
        "zisop" | "zcover" => (2 * p) as u32,
        "zsetops" => p as u32,
        "dddmp-text" | "dddmp-bin" => 0,
        k if k.starts_with("reord-")
            || k.starts_with("reordadd-")
            || k.starts_with("autodyn-")
            || k.starts_with("zreord-") =>
        {
            (2 * p) as u32
        }
        _ => panic!("unknown workload {}", kind),
    };
    let meth = |prefix: &str| method(&kind[prefix.len()..]).unwrap_or_else(|| panic!("unknown method in {}", kind));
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
        "zisop" => zisop(&mut m, p),
        "zsetops" => zsetops(&mut m, 4242, p, 20000, 64),
        "zcover" => zcover(&mut m, p, 4243, 500),
        "dddmp-text" => dddmp(&mut m, p, false, 3),
        "dddmp-bin" => dddmp(&mut m, p, true, 3),
        k if k.starts_with("reord-") => reorder(&mut m, p, meth("reord-"), false),
        k if k.starts_with("reordadd-") => reorder(&mut m, p, meth("reordadd-"), true),
        k if k.starts_with("autodyn-") => autodyn(&mut m, p, meth("autodyn-")),
        k if k.starts_with("zreord-") => zreorder(&mut m, p, meth("zreord-")),
        _ => unreachable!(),
    };
    let secs = t0.elapsed().as_secs_f64();
    let st = m.stats();
    drop(m);
    (sum, st, secs)
}
