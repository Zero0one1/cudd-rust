//! Lockstep differential runs of the G1a operations against the C library.
//!
//! Seeds and lengths can be changed without editing the test:
//! `CUDD_DIFFTEST_SALT` (added to every seed, default 0) and
//! `CUDD_DIFFTEST_SCALE` (multiplies the number of steps, default 1).

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn salt() -> u64 {
    env_u64("CUDD_DIFFTEST_SALT", 0)
}

fn scale() -> usize {
    env_u64("CUDD_DIFFTEST_SCALE", 1) as usize
}

#[test]
fn lockstep_g1a_10_vars() {
    let (salt, scale) = (salt(), scale());
    for seed in 1..=30u64 {
        let cfg = difftest::RunConfig::new(seed + salt * 1000, 1500 * scale);
        if let Err(m) = difftest::ops_g1a::run_g1a(&cfg, 40) {
            panic!("{}", m);
        }
    }
}

#[test]
fn lockstep_g1a_16_vars_sampled() {
    let (salt, scale) = (salt(), scale());
    for seed in 500..506u64 {
        let mut cfg = difftest::RunConfig::new(seed + salt * 1000, 2000 * scale);
        cfg.max_vars = 16;
        cfg.pool_max = 120;
        if let Err(m) = difftest::ops_g1a::run_g1a(&cfg, 35) {
            panic!("{}", m);
        }
    }
}

#[test]
fn lockstep_g1a_small_tables() {
    // Small unique table and cache: frequent GC, rehashing, cache collisions.
    let (salt, scale) = (salt(), scale());
    for seed in 900..910u64 {
        let mut cfg = difftest::RunConfig::new(seed + salt * 1000, 1500 * scale);
        cfg.unique_slots = 16;
        cfg.cache_size = 64;
        cfg.pool_max = 24;
        if let Err(m) = difftest::ops_g1a::run_g1a(&cfg, 50) {
            panic!("{}", m);
        }
    }
}

#[test]
fn lockstep_g1a_coverage() {
    // Every G1a operation must actually be exercised, with node results.
    let mut total = difftest::ops_g1a::G1aStats::default();
    for seed in 7000..7010u64 {
        let cfg = difftest::RunConfig::new(seed + salt() * 1000, 1000);
        match difftest::ops_g1a::run_g1a_stats(&cfg, 60) {
            Ok((_, s)) => total.merge(&s),
            Err(m) => panic!("{}", m),
        }
    }
    for (name, v) in &total.per_op {
        eprintln!("{:16} runs {:5} nodes {:5} null {:4} scalars {:5} components {:5}", name, v[0], v[1], v[2], v[3], v[4]);
    }
    assert_eq!(total.per_op.len(), 28, "some G1a operation never ran");
    for (name, v) in &total.per_op {
        assert!(v[1] + v[3] + v[4] > 0, "{} produced nothing to compare", name);
    }
}

#[test]
fn lockstep_g1a_limits_hit() {
    // Large operands so that the Limit variants actually run out of nodes;
    // NULL results, error codes and all counters must agree with C.
    use difftest::ops_g1a::{G1aOp, G1aResult};
    use difftest::{CSide, Op, RSide, Rng};
    let mut nulls = 0;
    let mut checks = 0;
    for k in 0..8u64 {
        let mut c = CSide::new(0);
        let mut r = RSide::new(0);
        let mut rng = Rng::new(99 + k + 100 * salt());
        for _ in 0..14 {
            c.apply(&Op::NewVar);
            r.apply(&Op::NewVar);
        }
        for step in 0..1500 {
            let (a, b, d) = (rng.below(1 << 16), rng.below(1 << 16), rng.below(1 << 16));
            let op = match rng.below(4) {
                0 => Op::Xor(a, b),
                1 => Op::Or(a, b),
                2 => Op::Ite(a, b, d),
                _ => Op::And(a, b),
            };
            c.apply(&op);
            r.apply(&op);
            if step >= 300 && step % 3 == 0 {
                let lim = rng.below(4) as u32;
                let g = if rng.below(2) == 0 {
                    G1aOp::AndAbsLimit(a, b, rng.below(1 << 16), lim)
                } else {
                    G1aOp::ExistLimit(a, b, lim)
                };
                let co = c.apply_g1a(&g);
                let ro = r.apply_g1a(&g);
                checks += 1;
                match (&co, &ro) {
                    (G1aResult::Scalar(x), G1aResult::Scalar(y)) => {
                        assert_eq!(x, y, "k {} step {} {:?}", k, step, g);
                        nulls += 1;
                    }
                    (G1aResult::Node(Some(cn)), G1aResult::Node(Some(rn))) => {
                        assert_eq!(c.dag_size(*cn), r.dd.dag_size(*rn), "k {} step {} {:?}", k, step, g);
                    }
                    _ => panic!("k {} step {} {:?}: C {:?} Rust {:?}", k, step, g, co, ro),
                }
            }
            assert_eq!(c.counters(), r.counters(), "counters at k {} step {}", k, step);
        }
        assert_eq!(c.debug_check(), 0);
        assert_eq!(r.debug_check(), 0);
    }
    eprintln!("limit calls {}, NULL results {}", checks, nulls);
    assert!(nulls > 0, "the node limit was never hit");
}

/* ADD part: cuddCompose.c ADD functions and Cudd_addConstrain on top of the
** G3 ADD operations, with variables at random levels. */

fn run_add(seeds: std::ops::Range<u64>, steps: usize, nvars: usize) -> difftest::ops_g1a::AddStats {
    run_add_mode(seeds, steps, nvars, true)
}

fn run_add_mode(seeds: std::ops::Range<u64>, steps: usize, nvars: usize, exact: bool) -> difftest::ops_g1a::AddStats {
    let (salt, scale) = (salt(), scale());
    let mut total = difftest::ops_g1a::AddStats::default();
    for seed in seeds {
        let mut cfg = difftest::ops_g1a::AddConfig::new(seed + salt * 1000, steps * scale);
        cfg.nvars = nvars;
        cfg.exact = exact;
        match difftest::ops_g1a::run_g1a_add(&cfg) {
            Ok(s) => {
                total.steps += s.steps;
                total.non_sim_substitutions += s.non_sim_substitutions;
                total.restrict_proper += s.restrict_proper;
                total.counter_divergences += s.counter_divergences;
                for (k, v) in s.per_op {
                    let e = total.per_op.entry(k).or_default();
                    e.0 += v.0;
                    e.1 += v.1;
                    e.2 += v.2;
                }
            }
            Err(m) => panic!("{}", m),
        }
    }
    total
}

#[test]
fn lockstep_g1a_add_7_vars() {
    let s = run_add(1..21, 1500, 7);
    eprintln!("{:?}", s);
    for name in difftest::ops_g1a::ADD_OP_NAMES {
        let (calls, nodes, _) = s.per_op.get(name).copied().unwrap_or_default();
        assert!(calls > 50 && nodes > 0, "{} not exercised: {} calls, {} results", name, calls, nodes);
    }
    assert!(s.non_sim_substitutions > 0);
    assert!(s.restrict_proper > 100, "Cudd_addRestrict rarely restricts: {}", s.restrict_proper);
}

#[test]
fn lockstep_g1a_add_10_vars() {
    run_add(100..106, 2000, 10);
}

#[test]
fn lockstep_g1a_add_live_counters() {
    // Cudd_addRestrict without clearing the computed table: values and
    // DagSize exact, live counters compared (see AddConfig::exact).
    let s = run_add_mode(400..410, 2000, 8, false);
    eprintln!("steps {} restrict {:?} divergent steps {}", s.steps, s.per_op.get("Restrict"), s.counter_divergences);
}

#[test]
fn lockstep_g1a_add_3_vars() {
    run_add(200..230, 800, 3);
}

#[test]
fn lockstep_g1a_add_non_sim_interacting() {
    // Cudd_addNonSimCompose with substituted functions that depend on
    // substituted variables, one call per fresh manager. Where the result
    // is cache-independent (decided by a model of the C recursion), C, Rust
    // and the model must agree exactly; elsewhere it depends on cache slot
    // collisions in C (see run_non_sim_interacting) and is only counted.
    let salt = salt();
    let mut total = difftest::ops_g1a::NonSimStats::default();
    let seeds = 600 * scale() as u64;
    for seed in 300..300 + seeds {
        let nvars = 3 + (seed % 5) as usize;
        match difftest::ops_g1a::run_non_sim_interacting(seed + salt * 100_000, nvars, 1, 1 << 20) {
            Ok(s) => {
                total.interacting += s.interacting;
                total.deterministic += s.deterministic;
                total.conflicts += s.conflicts;
                total.conflict_mismatches += s.conflict_mismatches;
            }
            Err(m) => panic!("{}", m),
        }
    }
    eprintln!("{:?}", total);
    assert!(total.interacting as u64 > seeds / 2);
    assert!(total.deterministic as u64 > seeds / 2);
    assert!(total.conflicts > 0);
}
