//! Conformance of the Rust port (`cudd` crate) to the spec, side by side with C.
//!
//! The port is meant to be faithful to the C source, so it should violate the spec exactly
//! where C does (shared C defects / doc issues) and nowhere else. `rust_vs_c_*` assert that
//! the set of failing spec items is the same for both implementations, except for the
//! documented differences below. Categories without a port yet (ZDD, approximation) are
//! not run.

use std::collections::BTreeSet;

use spec_vs_c::harness::{run_checks, Check};
use spec_vs_c::{ops_add, ops_bdd, ops_bdd_util, CImpl, Cfg, RustImpl, Stats};

/// Spec items where C and Rust disagree, with the reason. `(item, failing side)`.
const DOCUMENTED_DIFFERENCES: &[(&str, &str, &str)] = &[
    (
        "bdd_is_var",
        "rust",
        "Cudd_bddIsVar(dd, Not(x)): C evaluates cuddT/cuddE on the complemented (misaligned) pointer \
         (cuddAPI.c:241, undefined behaviour) and in practice returns 0; the port's cudd_t/cudd_e ignore the \
         complement bit, so it returns 1 for the complement of a projection function. Spec (B-21): only \
         positive projection functions are variables.",
    ),
    (
        "cof_minterm",
        "c",
        "Cudd_CofMinterm on a constant with more than one variable reads values[size-1] of a 1-element array \
         in C (cuddSign.c:126-135, out-of-bounds read, garbage); the port allocates size+1 entries (fixed C bug).",
    ),
];

fn run(c: Vec<Check>, r: Vec<Check>) -> (Stats, Stats) {
    let cfg = Cfg::from_env();
    (run_checks(&cfg, &c), run_checks(&cfg, &r))
}

fn compare(cat: &str, c: &Stats, r: &Stats) {
    let fc: BTreeSet<&str> = c.failing().into_iter().collect();
    let fr: BTreeSet<&str> = r.failing().into_iter().collect();
    let mut bad = Vec::new();
    for op in fc.symmetric_difference(&fr) {
        let side = if fr.contains(op) { "rust" } else { "c" };
        if !DOCUMENTED_DIFFERENCES.iter().any(|(k, s, _)| k == op && *s == side) {
            let f = if side == "rust" { &r.ops[*op].failures } else { &c.ops[*op].failures };
            bad.push(format!("{op}: only {side} fails, e.g. {:?}", f.first()));
        }
    }
    // Items checked for C but not for Rust must be the unported ones.
    for op in c.ops.keys() {
        if !r.ops.contains_key(op) {
            println!("{cat}: {op} not checked for Rust (not ported)");
        }
    }
    println!("{cat}: C fails {fc:?}\n{cat}: Rust fails {fr:?}");
    assert!(bad.is_empty(), "{cat}: undocumented C/Rust differences:\n{}", bad.join("\n"));
}

#[test]
fn rust_vs_c_bdd() {
    let (c, r) = run(ops_bdd::checks::<CImpl>(), ops_bdd::checks::<RustImpl>());
    compare("bdd", &c, &r);
}

#[test]
fn rust_vs_c_bdd_util() {
    let (c, r) = run(ops_bdd_util::checks::<CImpl>(), ops_bdd_util::checks::<RustImpl>());
    compare("bdd_util", &c, &r);
}

#[test]
fn rust_vs_c_add() {
    let (c, r) = run(ops_add::checks::<CImpl>(), ops_add::checks::<RustImpl>());
    compare("add", &c, &r);
}
