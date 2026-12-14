//! Workloads for the stress regimes, generic over [`Dd`] so that C and Rust
//! execute the same call sequence.
//!
//! A [`Vm`] owns every referenced function in a pool. Operations return
//! `Err(Fail)` on a `NULL` result (with the manager's error code); the
//! caller then releases the whole pool with [`Vm::release_all`], so a leak
//! after a failed operation shows up in `Cudd_CheckZeroRef`.

use cudd::CuddReorderingType;

use super::dd::{AddOp, Dd, Snap};

/// splitmix64.
#[derive(Clone, Debug)]
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// A failed (NULL) operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fail {
    pub step: u64,
    pub op: &'static str,
    pub code: i32,
}

/// Pool position of a referenced function.
pub type Id = usize;

pub struct Vm<D: Dd> {
    pub dd: D,
    pool: Vec<Option<D::N>>,
    free: Vec<Id>,
    pub steps: u64,
    /// When set, one line per operation: name, result size and counters.
    pub trace: Option<Vec<String>>,
    /// Record `Cudd_DagSize` of every result in the trace (slower).
    pub trace_dag: bool,
    /// After every operation set the next reordering threshold to
    /// `keys + storm`, so that automatic reordering fires inside almost
    /// every operation that creates that many nodes.
    pub storm: Option<u32>,
    /// Functions whose value depends on the variable order (see
    /// [`mixed`]); cleared when a function is freed.
    pub order_dep: std::collections::HashSet<Id>,
    /// With `trace`: computed-table look-ups and hits after every operation
    /// (kept apart from `trace`: they may differ between C and Rust).
    pub cache_trace: Vec<(f64, f64)>,
}

impl<D: Dd> Vm<D> {
    pub fn new(dd: D) -> Vm<D> {
        Vm { dd, pool: Vec::new(), free: Vec::new(), steps: 0, trace: None, trace_dag: false, storm: None, order_dep: Default::default(), cache_trace: Vec::new() }
    }

    pub fn get(&self, a: Id) -> D::N {
        self.pool[a].expect("live pool entry")
    }

    fn put(&mut self, n: D::N) -> Id {
        if let Some(i) = self.free.pop() {
            self.pool[i] = Some(n);
            i
        } else {
            self.pool.push(Some(n));
            self.pool.len() - 1
        }
    }

    /// Number of live pool entries.
    pub fn live(&self) -> usize {
        self.pool.iter().filter(|n| n.is_some()).count()
    }

    pub fn free(&mut self, a: Id) {
        if let Some(n) = self.pool[a].take() {
            self.dd.d(n);
            self.order_dep.remove(&a);
            self.free.push(a);
        }
    }

    pub fn release_all(&mut self) {
        for i in 0..self.pool.len() {
            self.free(i);
        }
    }

    /// Records the outcome of an operation; `Some(n)` is referenced.
    fn done(&mut self, op: &'static str, r: Option<D::N>) -> Result<Id, Fail> {
        self.steps += 1;
        let code = if r.is_none() { self.dd.err() } else { 0 };
        if let Some(d) = self.storm {
            let k = self.dd.snap().keys;
            self.dd.set_next_reordering(k + d);
        }
        if self.trace.is_some() {
            let s: Snap = self.dd.snap();
            let size = match r {
                Some(n) if self.trace_dag => self.dd.dag(n),
                Some(_) => 0,
                None => -1,
            };
            let line = format!(
                "{} {} {} k{} d{} g{} r{} e{}",
                self.steps, op, size, s.keys, s.dead, s.gcs, s.reorderings, code
            );
            self.trace.as_mut().unwrap().push(line);
            let cs = self.dd.cache_stats();
            self.cache_trace.push(cs);
        }
        match r {
            Some(n) => Ok(self.put(n)),
            None => Err(Fail { step: self.steps, op, code }),
        }
    }

    pub fn one(&mut self) -> Id {
        let o = self.dd.one();
        self.dd.r(o);
        self.put(o)
    }

    pub fn zero(&mut self) -> Id {
        let o = self.dd.one();
        let z = self.dd.not(o);
        self.dd.r(z);
        self.put(z)
    }

    pub fn var(&mut self, i: i32) -> Result<Id, Fail> {
        let v = self.dd.ith_var(i);
        if let Some(n) = v {
            self.dd.r(n);
        }
        self.done("var", v)
    }

    pub fn not(&mut self, a: Id) -> Id {
        let n = self.dd.not(self.get(a));
        self.dd.r(n);
        self.put(n)
    }

    pub fn and(&mut self, a: Id, b: Id) -> Result<Id, Fail> {
        let r = self.dd.and(self.get(a), self.get(b));
        self.done("and", r)
    }
    pub fn or(&mut self, a: Id, b: Id) -> Result<Id, Fail> {
        let r = self.dd.or(self.get(a), self.get(b));
        self.done("or", r)
    }
    pub fn xor(&mut self, a: Id, b: Id) -> Result<Id, Fail> {
        let r = self.dd.xor(self.get(a), self.get(b));
        self.done("xor", r)
    }
    pub fn ite(&mut self, a: Id, b: Id, c: Id) -> Result<Id, Fail> {
        let r = self.dd.ite(self.get(a), self.get(b), self.get(c));
        self.done("ite", r)
    }
    pub fn exist(&mut self, a: Id, cube: Id) -> Result<Id, Fail> {
        let r = self.dd.exist(self.get(a), self.get(cube));
        self.done("exist", r)
    }
    pub fn univ(&mut self, a: Id, cube: Id) -> Result<Id, Fail> {
        let r = self.dd.univ(self.get(a), self.get(cube));
        self.done("univ", r)
    }
    pub fn and_abs(&mut self, a: Id, b: Id, cube: Id) -> Result<Id, Fail> {
        let r = self.dd.and_abs(self.get(a), self.get(b), self.get(cube));
        self.done("andabs", r)
    }
    pub fn xor_exist(&mut self, a: Id, b: Id, cube: Id) -> Result<Id, Fail> {
        let r = self.dd.xor_exist(self.get(a), self.get(b), self.get(cube));
        self.done("xorexist", r)
    }
    pub fn and_limit(&mut self, a: Id, b: Id, limit: u32) -> Result<Id, Fail> {
        let r = self.dd.and_limit(self.get(a), self.get(b), limit);
        self.done("andlimit", r)
    }
    pub fn and_abs_limit(&mut self, a: Id, b: Id, cube: Id, limit: u32) -> Result<Id, Fail> {
        let r = self.dd.and_abs_limit(self.get(a), self.get(b), self.get(cube), limit);
        self.done("andabslimit", r)
    }
    pub fn exist_limit(&mut self, a: Id, cube: Id, limit: u32) -> Result<Id, Fail> {
        let r = self.dd.exist_limit(self.get(a), self.get(cube), limit);
        self.done("existlimit", r)
    }
    pub fn compose(&mut self, a: Id, b: Id, v: i32) -> Result<Id, Fail> {
        let r = self.dd.compose(self.get(a), self.get(b), v);
        self.done("compose", r)
    }
    pub fn permute(&mut self, a: Id, perm: &[i32]) -> Result<Id, Fail> {
        let r = self.dd.permute(self.get(a), perm);
        self.done("permute", r)
    }
    pub fn vector_compose(&mut self, a: Id, vector: &[Id]) -> Result<Id, Fail> {
        let v: Vec<D::N> = vector.iter().map(|&i| self.get(i)).collect();
        let r = self.dd.vector_compose(self.get(a), &v);
        self.done("veccompose", r)
    }
    pub fn constrain(&mut self, a: Id, c: Id) -> Result<Id, Fail> {
        let r = self.dd.constrain(self.get(a), self.get(c));
        self.done("constrain", r)
    }
    pub fn restrict(&mut self, a: Id, c: Id) -> Result<Id, Fail> {
        let r = self.dd.restrict(self.get(a), self.get(c));
        self.done("restrict", r)
    }
    pub fn boolean_diff(&mut self, a: Id, x: i32) -> Result<Id, Fail> {
        let r = self.dd.boolean_diff(self.get(a), x);
        self.done("booldiff", r)
    }
    pub fn cube(&mut self, idx: &[i32]) -> Result<Id, Fail> {
        let r = self.dd.cube(idx);
        self.done("cube", r)
    }
    pub fn bdd_to_add(&mut self, a: Id) -> Result<Id, Fail> {
        let r = self.dd.bdd_to_add(self.get(a));
        self.done("bdd2add", r)
    }
    pub fn add_pattern(&mut self, a: Id) -> Result<Id, Fail> {
        let r = self.dd.add_pattern(self.get(a));
        self.done("addpattern", r)
    }
    pub fn add_apply(&mut self, op: AddOp, a: Id, b: Id) -> Result<Id, Fail> {
        let r = self.dd.add_apply(op, self.get(a), self.get(b));
        self.done(
            match op {
                AddOp::Plus => "addplus",
                AddOp::Times => "addtimes",
                AddOp::Max => "addmax",
                AddOp::Minus => "addminus",
            },
            r,
        )
    }
    pub fn add_exist(&mut self, a: Id, cube: Id) -> Result<Id, Fail> {
        let r = self.dd.add_exist(self.get(a), self.get(cube));
        self.done("addexist", r)
    }
    pub fn add_threshold(&mut self, a: Id, v: f64) -> Result<Id, Fail> {
        let r = self.dd.add_threshold(self.get(a), v);
        self.done("addthreshold", r)
    }

    /// `acc := acc op f`, releasing both inputs.
    pub fn fold(&mut self, op: fn(&mut Self, Id, Id) -> Result<Id, Fail>, acc: Id, f: Id) -> Result<Id, Fail> {
        let r = op(self, acc, f)?;
        self.free(acc);
        self.free(f);
        Ok(r)
    }

    pub fn dag(&mut self, a: Id) -> i32 {
        let n = self.get(a);
        self.dd.dag(n)
    }
    pub fn minterm(&mut self, a: Id, n: i32) -> f64 {
        let f = self.get(a);
        self.dd.minterm(f, n)
    }
    pub fn eval(&mut self, a: Id, inputs: &[i32]) -> bool {
        let f = self.get(a);
        self.dd.eval(f, inputs)
    }
    /// Size and minterm count (as text, exact) of each id.
    pub fn summary(&mut self, ids: &[Id], nvars: i32) -> Vec<String> {
        ids.iter().map(|&a| format!("{}:{:e}", self.dag(a), self.minterm(a, nvars))).collect()
    }
}

/* ------------------------------------------------------------------------ */
/* Structured problems                                                      */
/* ------------------------------------------------------------------------ */

/// Variable index of bit `i` of operand `which` (0 = a, 1 = b) of an n-bit
/// operation: interleaved (`a0 b0 a1 b1 ..`) or separated (`a.. b..`).
pub fn operand_var(i: usize, which: usize, n: usize, interleaved: bool) -> i32 {
    if interleaved {
        (2 * i + which) as i32
    } else {
        (which * n + i) as i32
    }
}

/// Ripple-carry addition of two bit vectors (LSB first). Consumes the
/// inputs; returns `n` sum bits plus the carry out.
pub fn add_vectors<D: Dd>(vm: &mut Vm<D>, a: Vec<Id>, b: Vec<Id>) -> Result<Vec<Id>, Fail> {
    let mut carry = vm.zero();
    let mut out = Vec::new();
    for (x, y) in a.into_iter().zip(b) {
        let xy = vm.xor(x, y)?;
        let s = vm.xor(xy, carry)?;
        let g = vm.and(x, y)?;
        let p = vm.and(xy, carry)?;
        let c = vm.or(g, p)?;
        for t in [x, y, xy, g, p, carry] {
            vm.free(t);
        }
        carry = c;
        out.push(s);
    }
    out.push(carry);
    Ok(out)
}

/// n-bit adder: returns the n+1 output functions over 2n variables.
pub fn adder<D: Dd>(vm: &mut Vm<D>, n: usize, interleaved: bool) -> Result<Vec<Id>, Fail> {
    let mut a = Vec::new();
    let mut b = Vec::new();
    for i in 0..n {
        a.push(vm.var(operand_var(i, 0, n, interleaved))?);
        b.push(vm.var(operand_var(i, 1, n, interleaved))?);
    }
    add_vectors(vm, a, b)
}

/// n x n array multiplier: returns the 2n product bits over 2n variables.
pub fn multiplier<D: Dd>(vm: &mut Vm<D>, n: usize, interleaved: bool) -> Result<Vec<Id>, Fail> {
    let mut a = Vec::new();
    let mut b = Vec::new();
    for i in 0..n {
        a.push(vm.var(operand_var(i, 0, n, interleaved))?);
        b.push(vm.var(operand_var(i, 1, n, interleaved))?);
    }
    // acc: running sum (2n bits), starts at zero.
    let mut acc: Vec<Id> = (0..2 * n).map(|_| vm.zero()).collect();
    for (j, &bj) in b.iter().enumerate() {
        // partial product a * b_j shifted by j, padded to 2n bits.
        let mut pp = Vec::new();
        for k in 0..2 * n {
            if k >= j && k - j < n {
                pp.push(vm.and(a[k - j], bj)?);
            } else {
                pp.push(vm.zero());
            }
        }
        let mut sum = add_vectors(vm, acc, pp)?;
        let carry = sum.pop().unwrap();
        vm.free(carry);
        acc = sum;
    }
    for x in a.into_iter().chain(b) {
        vm.free(x);
    }
    Ok(acc)
}

/// N-queens (one variable per square, row-major). Returns the single
/// solution function over n*n variables.
pub fn queens<D: Dd>(vm: &mut Vm<D>, n: usize) -> Result<Id, Fail> {
    let v = |r: usize, c: usize| (r * n + c) as i32;
    let mut total = vm.one();
    for r in 0..n {
        // at least one queen in row r
        let mut row = vm.zero();
        for c in 0..n {
            let x = vm.var(v(r, c))?;
            row = vm.fold(Vm::or, row, x)?;
        }
        total = vm.fold(Vm::and, total, row)?;
    }
    for r in 0..n {
        for c in 0..n {
            // queen at (r,c) excludes the attacked squares
            let mut excl = vm.one();
            for r2 in 0..n {
                for c2 in 0..n {
                    if (r2, c2) == (r, c) {
                        continue;
                    }
                    let attacked = r2 == r
                        || c2 == c
                        || (r2 as i64 - r as i64).abs() == (c2 as i64 - c as i64).abs();
                    if attacked {
                        let x = vm.var(v(r2, c2))?;
                        let nx = vm.not(x);
                        vm.free(x);
                        excl = vm.fold(Vm::and, excl, nx)?;
                    }
                }
            }
            let q = vm.var(v(r, c))?;
            let nq = vm.not(q);
            vm.free(q);
            let imp = vm.fold(Vm::or, nq, excl)?;
            total = vm.fold(Vm::and, total, imp)?;
        }
    }
    Ok(total)
}

/// Random k-CNF over `nvars` variables with `clauses` clauses, conjoined in
/// generation order. Clause variables are drawn from a window of width
/// `window` (local structure keeps the BDD moderate).
pub fn cnf<D: Dd>(vm: &mut Vm<D>, nvars: usize, clauses: usize, k: usize, window: usize, seed: u64) -> Result<Id, Fail> {
    let mut rng = Rng::new(seed);
    let mut f = vm.one();
    for _ in 0..clauses {
        let base = rng.below(nvars);
        let mut cl = vm.zero();
        for _ in 0..k {
            let x = ((base + rng.below(window.max(1))) % nvars) as i32;
            let mut lit = vm.var(x)?;
            if rng.below(2) == 0 {
                let nl = vm.not(lit);
                vm.free(lit);
                lit = nl;
            }
            cl = vm.fold(Vm::or, cl, lit)?;
        }
        f = vm.fold(Vm::and, f, cl)?;
    }
    Ok(f)
}

/// Random stream of `steps` operations over a pool, using every operation
/// of [`Dd`] (BDD, abstraction, composition, generalized cofactors, ADD).
/// Returns the summary of the final pool.
///
/// `Cudd_bddConstrain` and `Cudd_bddRestrict` results depend on the variable
/// order (generalized cofactors are not canonical), and so does every
/// function computed from one. Those results are recorded in
/// [`Vm::order_dep`], as is every result with a marked operand (with 6% of
/// the operations generalized cofactors, nearly the whole final pool). Every
/// other operation, including the limit ones (`Cudd_bddAndLimit`,
/// `Cudd_bddAndAbstractLimit`, `Cudd_bddExistAbstractLimit`), computes a
/// canonical function when it succeeds; whether a limit operation succeeds
/// depends on the order too, but a failure ends the workload (`Err`). The
/// marks depend only on the operation sequence, which depends only on
/// `seed`, not on the results.
pub fn mixed<D: Dd>(vm: &mut Vm<D>, nvars: usize, steps: usize, seed: u64, pool_max: usize) -> Result<Vec<Id>, Fail> {
    mixed_gen(vm, nvars, steps, seed, pool_max, false)
}

/// [`mixed`] with `xor` and `or` in place of constrain and restrict: every
/// output is independent of the variable order
/// (workload `mixed-canon`). Same random stream otherwise.
pub fn mixed_canon<D: Dd>(vm: &mut Vm<D>, nvars: usize, steps: usize, seed: u64, pool_max: usize) -> Result<Vec<Id>, Fail> {
    mixed_gen(vm, nvars, steps, seed, pool_max, true)
}

fn mixed_gen<D: Dd>(vm: &mut Vm<D>, nvars: usize, steps: usize, seed: u64, pool_max: usize, canon: bool) -> Result<Vec<Id>, Fail> {
    let mut rng = Rng::new(seed);
    let mut pool: Vec<Id> = Vec::new();
    let mut adds: Vec<Id> = Vec::new();
    // Create all variables first (operations below index up to nvars-1).
    let top = vm.var(nvars as i32 - 1)?;
    vm.free(top);
    for i in 0..nvars.min(4) {
        pool.push(vm.var(i as i32)?);
    }
    let nv = nvars as i32;
    for _ in 0..steps {
        let pick = |rng: &mut Rng, p: &Vec<Id>| p[rng.below(p.len())];
        let (a, b, c) = (pick(&mut rng, &pool), pick(&mut rng, &pool), pick(&mut rng, &pool));
        let mut cube_vars: Vec<i32> = (0..nv).filter(|_| rng.below(4) == 0).collect();
        if cube_vars.is_empty() {
            cube_vars.push(rng.below(nvars) as i32);
        }
        let x = rng.below(nvars) as i32;
        let roll = rng.below(100);
        let marked = |vm: &Vm<D>, ids: &[Id]| ids.iter().any(|i| vm.order_dep.contains(i));
        // The pool operands each operation below reads.
        let used: &[Id] = match roll {
            0..=7 => &[],
            8..=35 | 52..=64 | 68..=71 | 84..=86 => &[a, b],
            36..=43 => &[a, b, c],
            44..=51 | 65..=67 | 72..=75 | 82..=83 => &[a],
            _ => &[],
        };
        let mut dep = marked(vm, used);
        let r = match roll {
            0..=7 => vm.var(x),
            8..=19 => vm.and(a, b),
            20..=27 => vm.or(a, b),
            28..=35 => vm.xor(a, b),
            36..=43 => vm.ite(a, b, c),
            44..=67 => {
                let cube = vm.cube(&cube_vars)?;
                let r = match roll {
                    44..=48 => vm.exist(a, cube),
                    49..=51 => vm.univ(a, cube),
                    52..=58 => vm.and_abs(a, b, cube),
                    59..=61 => vm.xor_exist(a, b, cube),
                    62..=64 => vm.and_abs_limit(a, b, cube, (rng.below(400) + 5) as u32),
                    _ => vm.exist_limit(a, cube, (rng.below(400) + 5) as u32),
                };
                vm.free(cube);
                r
            }
            68..=71 => vm.compose(a, b, x),
            72..=73 => {
                let mut perm: Vec<i32> = (0..nv).collect();
                for i in (1..perm.len()).rev() {
                    perm.swap(i, rng.below(i + 1));
                }
                vm.permute(a, &perm)
            }
            74..=75 => {
                let vec: Vec<Id> = (0..nvars).map(|_| pick(&mut rng, &pool)).collect();
                dep |= marked(vm, &vec);
                vm.vector_compose(a, &vec)
            }
            76..=78 if canon => {
                dep = marked(vm, &[a, b]);
                vm.xor(a, b)
            }
            79..=81 if canon => {
                dep = marked(vm, &[a, b]);
                vm.or(a, b)
            }
            76..=78 => {
                dep = true;
                vm.constrain(a, b)
            }
            79..=81 => {
                dep = true;
                vm.restrict(a, b)
            }
            82..=83 => vm.boolean_diff(a, x),
            84..=86 => vm.and_limit(a, b, (rng.below(300) + 3) as u32),
            _ => {
                // ADD part: convert, combine, abstract, threshold back.
                if adds.len() < 2 || roll < 90 {
                    dep = marked(vm, &[a]);
                    vm.bdd_to_add(a).map(|n| {
                        adds.push(n);
                        usize::MAX
                    })
                } else {
                    let fa = adds[rng.below(adds.len())];
                    let fb = adds[rng.below(adds.len())];
                    dep = marked(vm, &[fa, fb]);
                    match roll {
                        90..=93 => {
                            let op = [AddOp::Plus, AddOp::Times, AddOp::Max][rng.below(3)];
                            vm.add_apply(op, fa, fb).map(|n| {
                                adds.push(n);
                                usize::MAX
                            })
                        }
                        94..=96 => {
                            let cube = vm.cube(&cube_vars)?;
                            let ac = vm.bdd_to_add(cube);
                            vm.free(cube);
                            let ac = ac?;
                            let r = vm.add_exist(fa, ac);
                            vm.free(ac);
                            r.map(|n| {
                                adds.push(n);
                                usize::MAX
                            })
                        }
                        97 => vm.add_pattern(fa),
                        _ => vm.add_threshold(fa, (rng.below(4)) as f64 + 0.5),
                    }
                }
            }
        };
        match r {
            Ok(usize::MAX) => {
                if dep {
                    vm.order_dep.insert(*adds.last().expect("ADD pushed"));
                }
            }
            Ok(id) => {
                if dep {
                    vm.order_dep.insert(id);
                }
                pool.push(id)
            }
            Err(e) => return Err(e),
        }
        while pool.len() > pool_max {
            let k = rng.below(pool.len());
            let id = pool.swap_remove(k);
            vm.free(id);
        }
        while adds.len() > pool_max / 4 {
            let k = rng.below(adds.len());
            let id = adds.swap_remove(k);
            vm.free(id);
        }
    }
    for id in adds {
        vm.free(id);
    }
    Ok(pool)
}

/// Named workload: returns (outputs, number of variables).
pub fn run_named<D: Dd>(vm: &mut Vm<D>, name: &str) -> Result<(Vec<Id>, i32), Fail> {
    let parts: Vec<&str> = name.split(':').collect();
    let p = |i: usize| parts.get(i).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
    match parts[0] {
        "adder" => Ok((adder(vm, p(1), true)?, 2 * p(1) as i32)),
        "adder-bad" => Ok((adder(vm, p(1), false)?, 2 * p(1) as i32)),
        "mult" => Ok((multiplier(vm, p(1), true)?, 2 * p(1) as i32)),
        "mult-bad" => Ok((multiplier(vm, p(1), false)?, 2 * p(1) as i32)),
        "queens" => Ok((vec![queens(vm, p(1))?], (p(1) * p(1)) as i32)),
        // cnf:nvars:clauses:k:window:seed
        "cnf" => Ok((vec![cnf(vm, p(1), p(2), p(3), p(4), p(5) as u64)?], p(1) as i32)),
        // mixed:nvars:steps:seed
        "mixed" => Ok((mixed(vm, p(1), p(2), p(3) as u64, 24)?, p(1) as i32)),
        // mixed-canon:nvars:steps:seed (order-independent outputs only)
        "mixed-canon" => Ok((mixed_canon(vm, p(1), p(2), p(3) as u64, 24)?, p(1) as i32)),
        _ => panic!("unknown workload {}", name),
    }
}

/// Reordering method by short name.
pub fn method(name: &str) -> CuddReorderingType {
    use CuddReorderingType as R;
    match name {
        "sift" => R::Sift,
        "siftconv" => R::SiftConverge,
        "symm" => R::SymmSift,
        "symmconv" => R::SymmSiftConv,
        "group" => R::GroupSift,
        "groupconv" => R::GroupSiftConv,
        "win2" => R::Window2,
        "win3" => R::Window3,
        "win4" => R::Window4,
        "win2conv" => R::Window2Conv,
        "win3conv" => R::Window3Conv,
        "win4conv" => R::Window4Conv,
        "random" => R::Random,
        "randompivot" => R::RandomPivot,
        "anneal" => R::Annealing,
        "genetic" => R::Genetic,
        "linear" => R::Linear,
        "linearconv" => R::LinearConverge,
        "lazy" => R::LazySift,
        "exact" => R::Exact,
        _ => panic!("unknown method {}", name),
    }
}
