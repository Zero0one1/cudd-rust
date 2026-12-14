//! Running checks and collecting per-operation pass/fail counts.

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};

use crate::gen::Rng;
use crate::imp::DdImpl;

/// Run configuration (overridable through the environment).
#[derive(Clone, Debug)]
pub struct Cfg {
    /// Base seed (`SPEC_SEED`, default 2026).
    pub seed: u64,
    /// Random cases per variable count (`SPEC_CASES`, default 40).
    pub cases: usize,
    /// Largest variable count for ordinary operations (`SPEC_NMAX`, default 8).
    pub nmax: usize,
    /// Largest variable count for expensive operations (`SPEC_NMAX_SLOW`, default 6).
    pub nmax_slow: usize,
}

impl Default for Cfg {
    fn default() -> Self {
        Cfg { seed: 2026, cases: 40, nmax: 8, nmax_slow: 6 }
    }
}

impl Cfg {
    /// Defaults overridden by `SPEC_SEED`, `SPEC_CASES`, `SPEC_NMAX`, `SPEC_NMAX_SLOW`.
    pub fn from_env() -> Cfg {
        let mut c = Cfg::default();
        let get = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u64>().ok());
        if let Some(v) = get("SPEC_SEED") {
            c.seed = v;
        }
        if let Some(v) = get("SPEC_CASES") {
            c.cases = v as usize;
        }
        if let Some(v) = get("SPEC_NMAX") {
            c.nmax = v as usize;
        }
        if let Some(v) = get("SPEC_NMAX_SLOW") {
            c.nmax_slow = v as usize;
        }
        c
    }
}

/// Pass/fail counts for one operation.
#[derive(Clone, Debug, Default)]
pub struct OpStat {
    /// Number of passing cases.
    pub pass: u64,
    /// Number of failing cases.
    pub fail: u64,
    /// The first few failure descriptions.
    pub failures: Vec<String>,
}

/// Per-operation statistics.
#[derive(Clone, Debug, Default)]
pub struct Stats {
    /// Keyed by spec item name (e.g. `bdd_and`).
    pub ops: BTreeMap<String, OpStat>,
}

/// How many failure messages are kept per operation.
pub const KEEP_FAILURES: usize = 4;

impl Stats {
    /// Records one case of `op`. `msg` is only evaluated on failure.
    pub fn record(&mut self, op: &str, ok: bool, msg: impl FnOnce() -> String) {
        let s = self.ops.entry(op.to_string()).or_default();
        if ok {
            s.pass += 1;
        } else {
            s.fail += 1;
            if s.failures.len() < KEEP_FAILURES {
                s.failures.push(msg());
            }
        }
    }
    /// Merges another set of statistics into this one.
    pub fn merge(&mut self, o: Stats) {
        for (k, v) in o.ops {
            let s = self.ops.entry(k).or_default();
            s.pass += v.pass;
            s.fail += v.fail;
            for f in v.failures {
                if s.failures.len() < KEEP_FAILURES {
                    s.failures.push(f);
                }
            }
        }
    }
    /// Operations with at least one failure.
    pub fn failing(&self) -> Vec<&str> {
        self.ops.iter().filter(|(_, s)| s.fail > 0).map(|(k, _)| k.as_str()).collect()
    }
    /// Human-readable table.
    pub fn table(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("{:<40} {:>8} {:>8}\n", "operation", "pass", "fail"));
        for (k, s) in &self.ops {
            out.push_str(&format!("{:<40} {:>8} {:>8}\n", k, s.pass, s.fail));
            for f in &s.failures {
                let short: String = f.chars().take(600).collect();
                out.push_str(&format!("    ! {short}\n"));
            }
        }
        out
    }
}

/// A check: runs all cases of one or more operations, recording into `Stats`.
pub type CheckFn = fn(&Cfg, &mut Stats);

/// A named check (the name is used when the check panics).
pub type Check = (&'static str, CheckFn);

/// Runs checks, isolating panics (a panic counts as one failure of the check's name).
/// With `SPEC_TRACE` set, the name of each check is printed to stderr before it runs.
pub fn run_checks(cfg: &Cfg, checks: &[Check]) -> Stats {
    let mut all = Stats::default();
    let trace = std::env::var_os("SPEC_TRACE").is_some();
    for &(name, f) in checks {
        if trace {
            eprintln!("[spec] running {name}");
        }
        let mut st = Stats::default();
        let r = catch_unwind(AssertUnwindSafe(|| f(cfg, &mut st)));
        if let Err(e) = r {
            let msg = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_else(|| "non-string panic".into());
            st.record(name, false, || format!("PANIC: {msg}"));
        }
        all.merge(st);
    }
    all
}

/// Runs `body` on `cfg.cases` random cases for every `n` in `nmin..=nmax`, with a fresh
/// manager per `n` (`nz(n)` ZDD variables). The case RNG is derived from
/// `(cfg.seed, op, n, case)`, so failures are reproducible from the message prefix
/// `[op n=.. case=..]`. After the cases of each `n`, the implementation's invariants are
/// checked and recorded under `op`.
pub fn for_cases<I: DdImpl>(
    cfg: &Cfg,
    st: &mut Stats,
    op: &str,
    nmin: usize,
    nmax: usize,
    nz: impl Fn(usize) -> usize,
    mut body: impl FnMut(&mut I, &mut Rng, &mut Stats, &str),
) {
    for n in nmin..=nmax {
        let mut d = I::new(n, nz(n));
        for case in 0..cfg.cases {
            let mut r = Rng::derive(cfg.seed, op, n as u64, case as u64);
            let tag = format!("[{op} n={n} case={case}]");
            if std::env::var("SPEC_TRACE").is_ok_and(|v| v == "2") {
                eprintln!("[spec] {tag}");
            }
            body(&mut d, &mut r, st, &tag);
        }
        let inv = d.check_invariants();
        st.record(op, inv.is_ok(), || format!("[{op} n={n}] invariants: {}", inv.unwrap_err()));
    }
}

/// Asserts that every operation passed except those listed in `known` (name, reason).
/// Prints the table first.
pub fn assert_conforms(st: &Stats, known: &[(&str, &str)]) {
    println!("{}", st.table());
    let bad: Vec<&str> = st.failing().into_iter().filter(|op| !known.iter().any(|(k, _)| k == op)).collect();
    assert!(bad.is_empty(), "operations failing their spec: {bad:?}\n(see table above)");
}
