//! Runs every conformance check against the C library and prints per-operation
//! pass/fail counts. Configure with `SPEC_SEED`, `SPEC_CASES`, `SPEC_NMAX`,
//! `SPEC_NMAX_SLOW`; restrict to categories with arguments (`bdd bdd_util add zdd approx`).

use spec_vs_c::harness::{run_checks, Check};
use spec_vs_c::{ops_add, ops_approx, ops_bdd, ops_bdd_util, ops_zdd, CImpl, Cfg, DdImpl, Stats};

fn main() {
    let cfg = Cfg::from_env();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cats: Vec<(&str, Vec<Check>)> = vec![
        ("bdd", ops_bdd::checks::<CImpl>()),
        ("bdd_util", ops_bdd_util::checks::<CImpl>()),
        ("add", ops_add::checks::<CImpl>()),
        ("zdd", ops_zdd::checks::<CImpl>()),
        ("approx", ops_approx::checks::<CImpl>()),
    ];
    println!("implementation: {}   config: {cfg:?}", CImpl::NAME);
    let mut total = Stats::default();
    for (name, checks) in cats {
        if !args.is_empty() && !args.iter().any(|a| a == name) {
            continue;
        }
        let st = run_checks(&cfg, &checks);
        println!("== {name}: {} operations, {} failing", st.ops.len(), st.failing().len());
        print!("{}", st.table());
        total.merge(st);
    }
    let cases: u64 = total.ops.values().map(|s| s.pass + s.fail).sum();
    println!(
        "== TOTAL: {} operations, {} cases, {} operations failing: {:?}",
        total.ops.len(),
        cases,
        total.failing().len(),
        total.failing()
    );
}
