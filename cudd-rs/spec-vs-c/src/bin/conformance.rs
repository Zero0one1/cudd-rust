//! Runs the conformance checks against the C library and the Rust port and prints
//! per-operation pass/fail counts side by side. Configure with `SPEC_SEED`, `SPEC_CASES`,
//! `SPEC_NMAX`, `SPEC_NMAX_SLOW`; restrict to categories with arguments
//! (`bdd bdd_util add zdd approx order mgr dddmp io extra`); `--c-only` / `--rust-only` select one implementation.
//!
//! Verdict column: `both-fail` = C and Rust both violate the spec (a documentation/spec
//! issue or a C bug the faithful port reproduces); `C-only` / `RUST-only` = the two
//! implementations disagree on whether the spec holds (for `RUST-only`: a port bug).

use spec_vs_c::harness::{run_checks, Check};
use spec_vs_c::{ops_add, ops_approx, ops_bdd, ops_bdd_util, ops_dddmp, ops_extra, ops_io, ops_mgr, ops_order, ops_zdd, CImpl, Cfg, DdImpl, RustImpl, Stats};

type Cat = (&'static str, Vec<Check>, Option<Vec<Check>>);

fn main() {
    let cfg = Cfg::from_env();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let c_only = args.iter().any(|a| a == "--c-only");
    let rust_only = args.iter().any(|a| a == "--rust-only");
    let cats_sel: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    let cats: Vec<Cat> = vec![
        ("bdd", ops_bdd::checks::<CImpl>(), Some(ops_bdd::checks::<RustImpl>())),
        ("bdd_util", ops_bdd_util::checks::<CImpl>(), Some(ops_bdd_util::checks::<RustImpl>())),
        ("add", ops_add::checks::<CImpl>(), Some(ops_add::checks::<RustImpl>())),
        ("zdd", ops_zdd::checks::<CImpl>(), Some(ops_zdd::checks::<RustImpl>())),
        ("approx", ops_approx::checks::<CImpl>(), Some(ops_approx::checks::<RustImpl>())),
        ("order", ops_order::checks::<CImpl>(), Some(ops_order::checks::<RustImpl>())),
        ("mgr", ops_mgr::checks::<CImpl>(), Some(ops_mgr::checks::<RustImpl>())),
        ("dddmp", ops_dddmp::checks::<CImpl>(), Some(ops_dddmp::checks::<RustImpl>())),
        ("io", ops_io::checks::<CImpl>(), Some(ops_io::checks::<RustImpl>())),
        ("extra", ops_extra::checks::<CImpl>(), Some(ops_extra::checks::<RustImpl>())),
    ];
    println!("implementations: {} | {}   config: {cfg:?}", CImpl::NAME, RustImpl::NAME);
    let (mut tc, mut tr) = (Stats::default(), Stats::default());
    for (name, cc, rc) in cats {
        if !cats_sel.is_empty() && !cats_sel.iter().any(|a| *a == name) {
            continue;
        }
        let sc = if rust_only { Stats::default() } else { run_checks(&cfg, &cc) };
        let sr = match (&rc, c_only) {
            (Some(rc), false) => Some(run_checks(&cfg, rc)),
            _ => None,
        };
        println!("== {name}");
        print!("{}", side_by_side(&sc, sr.as_ref()));
        tc.merge(sc);
        if let Some(sr) = sr {
            tr.merge(sr);
        }
    }
    let cases = |s: &Stats| -> u64 { s.ops.values().map(|o| o.pass + o.fail).sum() };
    println!(
        "== TOTAL C:    {} operations, {} cases, {} failing: {:?}",
        tc.ops.len(),
        cases(&tc),
        tc.failing().len(),
        tc.failing()
    );
    println!(
        "== TOTAL Rust: {} operations, {} cases, {} failing: {:?}",
        tr.ops.len(),
        cases(&tr),
        tr.failing().len(),
        tr.failing()
    );
}

fn side_by_side(c: &Stats, r: Option<&Stats>) -> String {
    let mut out = format!("{:<52} {:>7} {:>6} | {:>7} {:>6}  verdict\n", "operation", "C pass", "fail", "R pass", "fail");
    let mut names: Vec<&String> = c.ops.keys().collect();
    if let Some(r) = r {
        names.extend(r.ops.keys().filter(|k| !c.ops.contains_key(*k)));
        names.sort();
    }
    for k in names {
        let co = c.ops.get(k);
        let ro = r.and_then(|r| r.ops.get(k));
        let cell = |o: Option<&spec_vs_c::harness::OpStat>| match o {
            Some(o) => format!("{:>7} {:>6}", o.pass, o.fail),
            None => format!("{:>7} {:>6}", "-", "-"),
        };
        let cf = co.map_or(false, |o| o.fail > 0);
        let rf = ro.map_or(false, |o| o.fail > 0);
        let verdict = match (co.is_some(), ro.is_some(), cf, rf) {
            (_, _, true, true) => "both-fail",
            (true, true, true, false) => "C-only",
            (true, true, false, true) => "RUST-only",
            (_, _, false, true) => "RUST-fail",
            (_, _, true, false) => "C-fail",
            _ => "",
        };
        out.push_str(&format!("{:<52} {} | {}  {}\n", k, cell(co), cell(ro), verdict));
        for f in co.map(|o| &o.failures[..]).unwrap_or(&[]).iter().take(2) {
            let short: String = f.chars().take(400).collect();
            out.push_str(&format!("    C! {short}\n"));
        }
        for f in ro.map(|o| &o.failures[..]).unwrap_or(&[]).iter().take(2) {
            let short: String = f.chars().take(400).collect();
            out.push_str(&format!("    R! {short}\n"));
        }
    }
    out
}
