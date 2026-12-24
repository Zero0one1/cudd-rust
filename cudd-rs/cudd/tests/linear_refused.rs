//! After linear sifting, a node with index `i` may test a combination of variables and not `x_i` (CD-086). This test runs
//! the operations of the object layer whose arguments or answers name variables, in a manager with the original order
//! and in one after linear sifting, and compares the *meaning* of the answers. Every answer must be right or refused
//! (`Err`, or a panic for the few methods that don't return a `Result`).
//!
//! Functions are read with `minterm.leq(f)`, which doesn't depend on what an index means.

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};

use cudd::obj::{Add, Bdd, Cudd, LoadOptions, StoreOptions};
use cudd::CuddReorderingType;

const N: usize = 6;

struct M {
    mgr: Cudd,
    f: Vec<Bdd>,
    a: Vec<Add>,
    minterms: Vec<Bdd>,
}

fn rng(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s >> 11
}

impl M {
    fn new(seed: u64, method: Option<CuddReorderingType>) -> M {
        let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mgr = Cudd::with_vars(N, 0);
        let x: Vec<Bdd> = (0..N).map(|i| mgr.bdd_var(i).unwrap()).collect();
        let mut f = Vec::new();
        for _ in 0..3 {
            let mut g = mgr.bdd_zero();
            for _ in 0..4 {
                let mut p = || &x[rng(&mut s) as usize % N];
                let (a, b, c) = (p().clone(), p().clone(), p().clone());
                g = (&a ^ &b).ite(&(&g ^ &c), &g).unwrap();
            }
            f.push(g);
        }
        let two = mgr.constant(2.0).unwrap();
        let a = (0..3)
            .map(|i| {
                let (p, q) = (f[i].to_add().unwrap(), f[(i + 1) % 3].to_add().unwrap());
                p.plus(&q.times(&two).unwrap()).unwrap()
            })
            .collect();
        drop(x);
        if let Some(m) = method {
            mgr.reduce_heap(m, 0).unwrap();
        }
        let mut m = M { mgr, f, a, minterms: Vec::new() };
        m.minterms = (0..1 << N)
            .map(|k| (0..N).fold(m.mgr.bdd_one(), |c, i| &c & &if k >> i & 1 == 1 { m.x(i) } else { !m.x(i) }))
            .collect();
        m
    }
    fn x(&self, i: usize) -> Bdd {
        self.mgr.bdd_var(i).unwrap()
    }
    fn tt(&self, f: &Bdd) -> u64 {
        self.minterms.iter().enumerate().filter(|(_, m)| m.leq(f)).fold(0, |t, (k, _)| t | 1 << k)
    }
    /// The meaning of an ADD with small integer values.
    fn att(&self, a: &Add) -> Vec<(i32, u64)> {
        (-8..=16).map(|v| (v, self.tt(&a.bdd_interval(v as f64, v as f64).unwrap()))).filter(|p| p.1 != 0).collect()
    }
    fn xs(&self, r: std::ops::Range<usize>) -> Vec<Bdd> {
        r.map(|i| self.x(i)).collect()
    }
    fn cube(&self, r: std::ops::Range<usize>) -> Bdd {
        r.fold(self.mgr.bdd_one(), |c, i| &c & &self.x(i))
    }
    fn transformed(&self) -> bool {
        (0..N).any(|i| self.x(i).node_count() != 2 || self.x(i).node_read_index() != Some(i))
    }
}

type Op = (&'static str, Box<dyn Fn(&M) -> Option<String>>);

macro_rules! ops {
    ($($name:literal => |$m:ident| $e:expr;)*) => { vec![$(($name, Box::new(|$m: &M| $e) as Box<dyn Fn(&M) -> Option<String>>)),*] };
}

/// The meaning of the answer, or `None` if the operation was refused.
fn operations() -> Vec<Op> {
    fn b(m: &M, r: cudd::obj::Result<Bdd>) -> Option<String> {
        r.ok().map(|g| format!("{:x}", m.tt(&g)))
    }
    fn a(m: &M, r: cudd::obj::Result<Add>) -> Option<String> {
        r.ok().map(|g| format!("{:x?}", m.att(&g)))
    }
    /// For operations with several right answers: does the answer have the promised property?
    fn law(r: cudd::obj::Result<Bdd>, holds: impl Fn(&Bdd) -> bool) -> Option<String> {
        r.ok().map(|g| holds(&g).to_string())
    }
    ops! {
        // Controls: these don't name a variable.
        "and" => |m| b(m, m.f[0].and(&m.f[1]));
        "ite" => |m| b(m, m.f[0].ite(&m.f[1], &m.f[2]));
        "count_minterm" => |m| m.f[0].count_minterm(N).ok().map(|c| c.to_string());
        "constrain" => |m| law(m.f[0].constrain(&m.f[1]), |g| g & &m.f[1] == &m.f[0] & &m.f[1]);
        "li_compaction" => |m| law(m.f[0].li_compaction(&m.f[1]), |g| g & &m.f[1] == &m.f[0] & &m.f[1]);
        "minimize" => |m| law(m.f[0].minimize(&m.f[1]), |g| g & &m.f[1] == &m.f[0] & &m.f[1]);
        "squeeze" => |m| law((&m.f[0] & &m.f[1]).squeeze(&m.f[0]), |g| (&m.f[0] & &m.f[1]).leq(g) && g.leq(&m.f[0]));
        "interpolate" => |m| law((&m.f[0] & &m.f[1]).interpolate(&m.f[0]), |g| (&m.f[0] & &m.f[1]).leq(g) && g.leq(&m.f[0]));
        "np_and" => |m| law(m.f[0].np_and(&m.f[1]), |g| g & &m.f[1] == &m.f[0] & &m.f[1]);
        "intersect" => |m| law(m.f[0].intersect(&m.f[1]), |g| g.leq(&(&m.f[0] & &m.f[1])));
        "under_approx" => |m| law(m.f[0].under_approx(N, 2, false, 1.0), |g| g.leq(&m.f[0]));
        "remap_under_approx" => |m| law(m.f[0].remap_under_approx(N, 2, 1.0), |g| g.leq(&m.f[0]));
        "biased_under_approx" => |m| law(m.f[0].biased_under_approx(&m.f[1], N, 2, 1.0, 1.0), |g| g.leq(&m.f[0]));
        "clipping_and" => |m| law(m.f[0].clipping_and(&m.f[1], 2, false), |g| g.leq(&(&m.f[0] & &m.f[1])));
        "approx_conj_decomp" => |m| m.f[0].approx_conj_decomp().ok().map(|(g, h)| (&g & &h == m.f[0]).to_string());
        "iter_conj_decomp" => |m| m.f[0].iter_conj_decomp().ok().map(|(g, h)| (&g & &h == m.f[0]).to_string());
        "var_conj_decomp" => |m| m.f[0].var_conj_decomp().ok().map(|(g, h)| (&g & &h == m.f[0]).to_string());
        "gen_conj_decomp" => |m| m.f[0].gen_conj_decomp().ok().map(|(g, h)| (&g & &h == m.f[0]).to_string());
        "constrain_decomp" => |m| m.f[0].constrain_decomp().ok().map(|v| (v.iter().fold(m.mgr.bdd_one(), |c, g| &c & g) == m.f[0]).to_string());
        "subset_heavy_branch" => |m| law(m.f[0].subset_heavy_branch(N, 2), |g| g.leq(&m.f[0]));
        "subset_short_paths" => |m| law(m.f[0].subset_short_paths(N, 2, false), |g| g.leq(&m.f[0]));
        "to_add" => |m| a(m, m.f[0].to_add());
        "add plus" => |m| a(m, m.a[0].plus(&m.a[1]));
        "add bdd_pattern" => |m| b(m, m.a[0].bdd_pattern());
        "bdd_compute_cube" => |m| b(m, m.mgr.bdd_compute_cube(&m.xs(1..4), Some(&[true, false, true])));
        "indices_to_cube" => |m| b(m, m.mgr.indices_to_cube(&[1, 3, 4]));
        "isop" => |m| law((&m.f[0] & &m.f[1]).isop(&m.f[0]), |g| (&m.f[0] & &m.f[1]).leq(g) && g.leq(&m.f[0]));
        // Quantification, composition, cofactors.
        "exist_abstract" => |m| b(m, m.f[0].exist_abstract(&m.x(1)));
        "exist_abstract 2" => |m| b(m, m.f[0].exist_abstract(&m.cube(1..3)));
        "univ_abstract" => |m| b(m, m.f[0].univ_abstract(&m.x(1)));
        "and_abstract" => |m| b(m, m.f[0].and_abstract(&m.f[1], &m.x(2)));
        "xor_exist_abstract" => |m| b(m, m.f[0].xor_exist_abstract(&m.f[1], &m.x(2)));
        "clipping_and_abstract" => |m| law(m.f[0].clipping_and_abstract(&m.f[1], &m.x(2), 3, false), |g| {
            let p = &m.f[0] & &m.f[1];
            let e = m.tt(&p);
            let half: u64 = (0..64).filter(|k| k >> 2 & 1 == 0 && (e >> k & 1 == 1 || e >> (k | 4) & 1 == 1)).fold(0, |t, k| t | 1 << k | 1 << (k | 4));
            m.tt(g) & !half == 0
        });
        "boolean_diff" => |m| b(m, m.f[0].boolean_diff(1));
        "cofactor" => |m| b(m, m.f[0].cofactor(&m.x(1)));
        "cofactor cube" => |m| b(m, m.f[0].cofactor(&(&m.x(1) & &!m.x(4))));
        "compose" => |m| b(m, m.f[0].compose(&m.f[1], 2));
        "vector_compose" => |m| b(m, m.f[0].vector_compose(&(0..N).map(|i| if i == 2 { m.f[1].clone() } else { m.x(i) }).collect::<Vec<_>>()));
        "permute" => |m| b(m, m.f[0].permute(&[1, 2, 0, 4, 5, 3]));
        "swap_variables" => |m| b(m, m.f[0].swap_variables(&m.xs(0..2), &m.xs(3..5)));
        "adj_permute_x" => |m| b(m, m.f[0].adj_permute_x(&m.xs(0..2)));
        "restrict" => |m| law(m.f[0].restrict(&m.f[1]), |g| g & &m.f[1] == &m.f[0] & &m.f[1]);
        // Questions about variables.
        "var_is_dependent" => |m| Some(m.f[0].var_is_dependent(&m.x(1)).to_string());
        "var_are_symmetric" => |m| Some(format!("{:?}", (0..N - 1).map(|i| m.f[0].var_are_symmetric(i, i + 1)).collect::<Vec<_>>()));
        "is_var_essential" => |m| Some(format!("{:?}", (0..N).map(|i| (&m.f[0] & &m.x(3)).is_var_essential(i, true)).collect::<Vec<_>>()));
        "decreasing" => |m| m.f[0].decreasing(2).ok().map(|g| g.is_one().to_string());
        "increasing" => |m| m.f[0].increasing(2).ok().map(|g| g.is_one().to_string());
        "find_essential" => |m| b(m, (&m.f[0] & &m.x(3)).find_essential());
        "support" => |m| b(m, m.f[0].support());
        "support_size" => |m| m.f[0].support_size().ok().map(|n| n.to_string());
        "support_indices" => |m| Some(format!("{:?}", { let mut v = m.f[0].support_indices(); v.sort(); v }));
        "classify_support" => |m| m.f[0].classify_support(&m.f[1]).ok().map(|(p, q, r)| format!("{:x} {:x} {:x}", m.tt(&p), m.tt(&q), m.tt(&r)));
        "vector_support" => |m| b(m, m.mgr.vector_support(&m.f));
        "correlation" => |m| Some(format!("{:.6}", m.f[0].correlation(&m.f[1])));
        "correlation_weights" => |m| Some(format!("{:.6}", m.f[0].correlation_weights(&m.f[1], &[0.1, 0.2, 0.3, 0.4, 0.5, 0.6])));
        "is_cube" => |m| Some(m.cube(1..4).is_cube().to_string());
        "cof_minterm" => |m| m.f[0].cof_minterm().ok().map(|v| format!("{v:?}"));
        // Assignments and cubes.
        "eval" => |m| { let mut t = 0u64; for k in 0..64 { let i: Vec<bool> = (0..N).map(|j| k >> j & 1 == 1).collect(); if m.f[0].eval(&i).ok()?.is_one() { t |= 1 << k; } } Some(format!("{t:x}")) };
        "min_hamming_dist" => |m| m.f[0].min_hamming_dist(&[false; N], N).map(|d| d.to_string());
        "pick_one_cube" => |m| m.f[0].pick_one_cube().ok().map(|c| c.iter().enumerate().fold(m.mgr.bdd_one(), |p, (i, v)| match v { None => p, Some(v) => &p & &if *v { m.x(i) } else { !m.x(i) } }).leq(&m.f[0]).to_string());
        "pick_one_minterm" => |m| law(m.f[0].pick_one_minterm(&m.xs(0..N)), |g| g.leq(&m.f[0]) && m.tt(g).count_ones() == 1);
        "largest_cube" => |m| m.f[0].largest_cube().ok().map(|(g, _)| g.leq(&m.f[0]).to_string());
        "shortest_path" => |m| m.f[0].shortest_path(None, None).ok().map(|r| format!("{}", r.0.leq(&m.f[0])));
        "make_prime" => |m| { let k = m.tt(&m.f[0]).trailing_zeros() as usize % 64; law(m.minterms[k].make_prime(&m.f[0]), |g| g.leq(&m.f[0]) && m.minterms[k].leq(g)) };
        "maximally_expand" => |m| { let k = m.tt(&m.f[0]).trailing_zeros() as usize % 64; law(m.minterms[k].maximally_expand(&m.mgr.bdd_one(), &m.f[0]), |g| g.leq(&m.f[0])) };
        "largest_prime_unate" => |m| law(m.f[0].largest_prime_unate(&m.cube(0..N)), |_| true);
        "literal_set_intersection" => |m| b(m, m.cube(0..4).literal_set_intersection(&m.cube(2..6)));
        // The image of the vector is f.
        "char_to_vect" => |m| m.f[0].char_to_vect().ok().map(|v| {
            let t: Vec<u64> = v.iter().map(|g| m.tt(g)).collect();
            let image = (0..64).fold(0u64, |im, k| im | 1 << (0..N).fold(0, |o, i| o | (t[i] >> k & 1) << i));
            (image == m.tt(&m.f[0])).to_string()
        });
        // One y for each x that has one (y = variables 3..6). Which one depends on the order.
        "c_projection" => |m| law(m.f[0].c_projection(&m.cube(3..6)), |g| {
            let ys = |t: u64, x: u32| (0..8).filter(|y| t >> (y << 3 | x) & 1 == 1).count();
            let (t, u) = (m.tt(&m.f[0]), m.tt(g));
            u & !t == 0 && (0..8).all(|x| ys(u, x) == ys(t, x).min(1))
        });
        "solve_eqn" => |m| m.f[0].solve_eqn(&m.cube(4..6), 2).ok().map(|(c, g, y)| { let r = m.f[0].verify_sol(&g, &y); format!("{:x} {}", m.tt(&c), r.is_ok_and(|r| r == c)) });
        "split_set" => |m| law(m.f[0].split_set(&m.xs(0..N), 4.0), |g| g.leq(&m.f[0]) && m.tt(g).count_ones() == m.tt(&m.f[0]).count_ones().min(4));
        "estimate_cofactor" => |m| m.f[0].estimate_cofactor(1, true).ok().map(|_| "true".into());
        // Other representations.
        "transfer" => |m| { let t = M::new(1, None); m.f[0].transfer(&t.mgr).ok().map(|g| format!("{:x}", t.tt(&g))) };
        "port_to_zdd" => |m| { m.mgr.zdd_vars_from_bdd_vars(1).ok()?; let z = m.f[0].port_to_zdd().ok()?; b(m, z.port_to_bdd()) };
        "port_to_zdd count" => |m| { m.mgr.zdd_vars_from_bdd_vars(1).ok()?; m.f[0].port_to_zdd().ok()?.count().ok().map(|c| c.to_string()) };
        "dddmp store, load elsewhere" => |m| {
            let mut file = Vec::new();
            m.f[0].store_to(&mut file, &StoreOptions::default()).ok()?;
            let t = M::new(1, None);
            t.mgr.bdd_load_from(&mut file.as_slice(), &LoadOptions::default()).ok().map(|g| format!("{:x}", t.tt(&g)))
        };
        "dddmp load" => |m| {
            let (mut file, t) = (Vec::new(), M::new(1, None));
            t.f[0].store_to(&mut file, &StoreOptions::default()).unwrap();
            b(m, m.mgr.bdd_load_from(&mut file.as_slice(), &LoadOptions::default()).map_err(|_| cudd::obj::CuddError::InvalidArg))
        };
        "dddmp add load" => |m| {
            let (mut file, t) = (Vec::new(), M::new(1, None));
            t.a[0].store_to(&mut file, &StoreOptions::default()).unwrap();
            a(m, m.mgr.add_load_from(&mut file.as_slice(), &LoadOptions::default()).map_err(|_| cudd::obj::CuddError::InvalidArg))
        };
        // Manager: functions built from variables.
        "xeqy" => |m| b(m, m.mgr.xeqy(&m.xs(0..3), &m.xs(3..6)));
        "xgty" => |m| b(m, m.mgr.xgty(&[], &m.xs(0..3), &m.xs(3..6)));
        "dxygtdxz" => |m| b(m, m.mgr.dxygtdxz(&m.xs(0..2), &m.xs(2..4), &m.xs(4..6)));
        "inequality" => |m| b(m, m.mgr.inequality(1, &m.xs(0..3), &m.xs(3..6)));
        "disequality" => |m| b(m, m.mgr.disequality(1, &m.xs(0..3), &m.xs(3..6)));
        "interval" => |m| b(m, m.mgr.interval(&m.xs(0..4), 3, 9));
        "priority_select" => |m| b(m, m.f[0].priority_select(&m.xs(0..2), &m.xs(2..4), Some(&m.xs(4..6)), Some(&m.mgr.dxygtdxz(&m.xs(0..2), &m.xs(2..4), &m.xs(4..6)).ok()?), None));
        // ADDs.
        "add_var" => |m| a(m, m.mgr.add_var(1));
        "add exist_abstract" => |m| a(m, m.a[0].exist_abstract(&m.mgr.add_var(1).ok()?));
        "add exist_abstract (cube from a BDD)" => |m| a(m, m.a[0].exist_abstract(&m.x(1).to_add().ok()?));
        "add univ_abstract" => |m| a(m, m.a[0].univ_abstract(&m.x(1).to_add().ok()?));
        "add or_abstract" => |m| a(m, m.f[0].to_add().ok()?.or_abstract(&m.x(1).to_add().ok()?));
        "add cofactor" => |m| a(m, m.a[0].cofactor(&m.x(1).to_add().ok()?));
        "add compose" => |m| a(m, m.a[0].compose(&m.f[1].to_add().ok()?, 2));
        "add permute" => |m| a(m, m.a[0].permute(&[1, 2, 0, 4, 5, 3]));
        "add vector_compose" => |m| a(m, m.a[0].vector_compose(&(0..N).map(|i| m.x((i + 1) % N).to_add()).collect::<Result<Vec<_>, _>>().ok()?));
        "add non_sim_compose" => |m| a(m, m.a[0].non_sim_compose(&(0..N).map(|i| if i == 1 { m.f[1].cofactor(&m.x(1)).and_then(|f| f.to_add()) } else { m.x(i).to_add() }).collect::<Result<Vec<_>, _>>().ok()?));
        "add swap_variables" => |m| { let v = |r: std::ops::Range<usize>| r.map(|i| m.x(i).to_add()).collect::<Result<Vec<_>, _>>(); a(m, m.a[0].swap_variables(&v(0..2).ok()?, &v(3..5).ok()?)) };
        "add matrix_multiply" => |m| { let z = vec![m.x(2).to_add().ok()?]; a(m, m.a[0].matrix_multiply(&m.a[1], &z)) };
        "add times_plus" => |m| { let z = vec![m.x(2).to_add().ok()?]; a(m, m.a[0].times_plus(&m.a[1], &z)) };
        "add triangle" => |m| { let z = vec![m.x(2).to_add().ok()?]; a(m, m.a[0].triangle(&m.a[1], &z)) };
        "add eval" => |m| (0..64).map(|k| m.a[0].eval(&(0..N).map(|j| k >> j & 1 == 1).collect::<Vec<_>>()).ok()?.value().map(|v| format!("{v} "))).collect();
        "add_compute_cube" => |m| a(m, m.mgr.add_compute_cube(&(1..4).map(|i| m.x(i).to_add()).collect::<Result<Vec<_>, _>>().ok()?, None));
        "walsh" => |m| { let v = |r: std::ops::Range<usize>| r.map(|i| m.x(i).to_add()).collect::<Result<Vec<_>, _>>(); a(m, m.mgr.walsh(&v(0..2).ok()?, &v(2..4).ok()?)) };
        "add_xeqy" => |m| { let v = |r: std::ops::Range<usize>| r.map(|i| m.x(i).to_add()).collect::<Result<Vec<_>, _>>(); a(m, m.mgr.add_xeqy(&v(0..2).ok()?, &v(2..4).ok()?)) };
        "hamming" => |m| { let v = |r: std::ops::Range<usize>| r.map(|i| m.x(i).to_add()).collect::<Result<Vec<_>, _>>(); a(m, m.mgr.hamming(&v(0..3).ok()?, &v(3..6).ok()?)) };
        "add_residue" => |m| a(m, m.mgr.add_residue(4, 3, 0, 0));
        "add_from_fn" => |m| a(m, m.mgr.add_from_fn(&(0..3).map(|i| m.x(i).to_add()).collect::<Result<Vec<_>, _>>().ok()?, |b| b.iter().filter(|b| **b).count() as f64));
    }
}

/// Runs all operations; returns per operation (right, wrong, refused, panicked) and how many managers were inconsistent afterwards.
fn sweep(method: Option<CuddReorderingType>, seeds: std::ops::Range<u64>) -> (BTreeMap<&'static str, [u32; 5]>, u32) {
    let ops = operations();
    let (mut table, mut transformed) = (BTreeMap::<&'static str, [u32; 5]>::new(), 0);
    for seed in seeds {
        transformed += M::new(seed, method).transformed() as u32;
        for (name, op) in &ops {
            // A fresh pair of managers for each operation, so that a panic or an error can't influence the next one.
            let (plain, lin) = (M::new(seed, None), M::new(seed, method));
            lin.mgr.set_stderr(Box::new(std::io::sink()));
            plain.mgr.set_stderr(Box::new(std::io::sink()));
            let expected = op(&plain);
            let got = catch_unwind(AssertUnwindSafe(|| op(&lin)));
            let k = match got {
                Err(_) => 3,
                Ok(None) if expected.is_some() => 2,
                Ok(g) if g == expected => 0,
                Ok(_) => 1,
            };
            // C loses nodes in some operations after linear sifting; its next garbage collection then aborts.
            let counts = table.entry(name).or_default();
            counts[k] += 1;
            counts[4] += lin.mgr.debug_check().is_err() as u32;
        }
    }
    (table, transformed)
}

/// These describe the nodes and not the function (documented at `Bdd`), so they are not refused.
const ABOUT_THE_NODES: [&str; 5] = ["classify_support", "is_cube", "support", "support_indices", "support_size"];

/// These don't use the meaning of an index, so they must keep working.
const NEVER_REFUSED: [&str; 22] = [
    "and", "ite", "count_minterm", "constrain", "li_compaction", "minimize", "squeeze", "interpolate", "np_and", "intersect",
    "under_approx", "remap_under_approx", "biased_under_approx", "clipping_and", "isop", "to_add", "add plus", "add bdd_pattern",
    "xeqy", "xgty", "interval", "dddmp load",
];

#[test]
fn after_linear_sifting_every_answer_is_right_or_refused() {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let seeds = std::env::var("LINEAR_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(10);
    let (sift, _) = sweep(Some(CuddReorderingType::SiftConverge), 1..5);
    let (linear, transformed) = sweep(Some(CuddReorderingType::LinearConverge), 1..seeds + 1);
    std::panic::set_hook(hook);
    println!("{transformed} of {seeds} managers transformed");
    println!("{:38} {:>5} {:>5} {:>7} {:>5} {:>8}", "after linear sifting", "right", "wrong", "refused", "panic", "damaged");
    for (name, [r, w, e, p, d]) in &linear {
        println!("{name:38} {r:5} {w:5} {e:7} {p:5} {d:8}");
    }
    let bad = |t: &BTreeMap<&'static str, [u32; 5]>, k: std::ops::Range<usize>| -> Vec<&'static str> {
        t.iter().filter(|(_, c)| c[k.clone()].iter().sum::<u32>() > 0).map(|(n, _)| *n).collect()
    };
    assert!(2 * transformed as u64 > seeds);
    assert_eq!(bad(&sift, 1..5), Vec::<&str>::new(), "after ordinary sifting");
    assert_eq!(bad(&linear, 4..5), Vec::<&str>::new(), "inconsistent manager after linear sifting");
    let wrong: Vec<&str> = bad(&linear, 1..2).into_iter().filter(|n| !ABOUT_THE_NODES.contains(n)).collect();
    assert_eq!(wrong, Vec::<&str>::new(), "wrong after linear sifting");
    for name in NEVER_REFUSED {
        assert_eq!(linear[name][2..4], [0, 0], "{name} refused");
    }
}

/// An automatic linear sifting could also start inside the operation, after the arguments were checked. C then returns
/// wrong results or loses nodes, so the object layer doesn't let it start there. Other operations may start it.
#[test]
fn automatic_linear_sifting_never_starts_inside() {
    let linear = CuddReorderingType::LinearConverge;
    let (mut right, mut transformed) = (0, 0);
    for seed in 1..200 {
        let (plain, lin) = (M::new(seed, None), M::new(seed, None));
        lin.mgr.autodyn_enable(linear);
        for i in 0..N {
            let x = lin.x(i);
            lin.mgr.set_next_reordering(1);
            let before = lin.mgr.read_reorderings();
            let g = lin.f[0].exist_abstract(&x).unwrap();
            assert_eq!(lin.mgr.read_reorderings(), before, "seed {seed}, x{i}");
            assert!(lin.mgr.reordering_status() == (true, linear), "not switched on again");
            lin.mgr.autodyn_disable();
            assert_eq!(lin.tt(&g), plain.tt(&plain.f[0].exist_abstract(&plain.x(i)).unwrap()), "seed {seed}, x{i}");
            lin.mgr.autodyn_enable(linear);
            right += 1;
        }
        // An operation that doesn't name a variable reorders, and is right.
        let and = plain.tt(&(&plain.f[0] & &plain.f[1]));
        lin.mgr.set_next_reordering(1);
        let g = &lin.f[0] & &lin.f[1];
        lin.mgr.autodyn_disable();
        assert_eq!(lin.tt(&g), and, "seed {seed}");
        if lin.transformed() {
            transformed += 1;
            assert!(lin.f[0].exist_abstract(&lin.mgr.bdd_var(0).unwrap()).is_err());
        }
        lin.mgr.debug_check().unwrap();
    }
    println!("{right} right; {transformed} managers transformed by another operation");
    assert!(transformed > 50);
}

#[test]
fn a_refused_store_keeps_the_file() {
    let m = (1..).map(|s| M::new(s, Some(CuddReorderingType::LinearConverge))).find(|m| m.transformed()).unwrap();
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("linear_refused.dddmp");
    std::fs::write(&path, "old").unwrap();
    assert!(m.f[0].store(&path, &StoreOptions::default()).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "old");
}
