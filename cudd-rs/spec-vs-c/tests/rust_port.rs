//! Conformance of the Rust port (`cudd` crate) to the spec, side by side with C.
//!
//! The port is meant to be faithful to the C source, so it should violate the spec exactly
//! where C does (shared C defects / doc issues) and nowhere else. `rust_vs_c_*` assert that
//! the set of failing spec items is the same for both implementations, except for the
//! documented differences below. Every category is run.
//!
//! History: `bdd_is_var` used to be a Rust-only failure (the port read the children of a
//! complemented handle where C relies on UB); fixed by corefix2 (67fdc4f), so it is no longer
//! listed and the gate now requires both sides to pass it. Likewise `zdd_vars_from_bdd_vars`
//! (port gap until G4b wired `Cudd_zddShuffleHeap` into the existing-ZDD-variables branch).

use std::collections::BTreeSet;

use spec_vs_c::harness::{run_checks, Check};
use spec_vs_c::{ops_add, ops_approx, ops_bdd, ops_bdd_util, ops_dddmp, ops_io, ops_mgr, ops_order, ops_zdd, CImpl, Cfg, RustImpl, Stats};

/// Spec items where C and Rust disagree, with the reason. `(item, failing side)`.
const DOCUMENTED_DIFFERENCES: &[(&str, &str, &str)] = &[
    (
        "cof_minterm",
        "c",
        "Cudd_CofMinterm on a constant with more than one variable reads values[size-1] of a 1-element array \
         in C (cuddSign.c:126-135, out-of-bounds read, garbage); the port allocates size+1 entries (fixed C bug).",
    ),
    (
        "zdd_divide",
        "c",
        "Cudd_zddDivide corrupts the ZDD dead-node counters in C (cuddZddGetCofactors2, cuddZddFuncs.c:1437-1454; \
         Cudd_DebugCheck fails); the port fixed the reference handling.",
    ),
    (
        "zdd_divide_f",
        "c",
        "Cudd_zddDivideF: same cuddZddGetCofactors2 dead-count defect in C, fixed in the port.",
    ),
    (
        "dump_blif",
        "rust",
        "PORT BUG: Cudd_DumpBlif names nodes by `address / sizeof(DdNode)` in hex; the port uses its small arena \
         index (cudd/export.rs, plain_id), so without inames a node is named like an input (the constant node \
         becomes `1`, the name of input 1) and the network read back computes another function.",
    ),
    ("dump_blif_body", "rust", "PORT BUG: same node-name collision as dump_blif (Cudd_DumpBlifBody)."),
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
    // Documented differences of this category must still occur (keeps the list current).
    for (op, side, _) in DOCUMENTED_DIFFERENCES {
        if c.ops.contains_key(*op) {
            let differs = if *side == "rust" { fr.contains(op) && !fc.contains(op) } else { fc.contains(op) && !fr.contains(op) };
            if !differs {
                bad.push(format!("{op}: documented as failing only on the {side} side, but that no longer holds; update DOCUMENTED_DIFFERENCES"));
            }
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

#[test]
fn rust_vs_c_approx() {
    let (c, r) = run(ops_approx::checks::<CImpl>(), ops_approx::checks::<RustImpl>());
    compare("approx", &c, &r);
}

/// Items checked for C but not for Rust must be exactly the declared unported ones.
#[test]
fn rust_unported_list_is_current() {
    use spec_vs_c::DdImpl;
    assert!(<RustImpl as DdImpl>::UNPORTED.is_empty(), "{:?}", <RustImpl as DdImpl>::UNPORTED);
}

#[test]
fn rust_vs_c_zdd() {
    let (c, r) = run(ops_zdd::checks::<CImpl>(), ops_zdd::checks::<RustImpl>());
    compare("zdd", &c, &r);
}

/// The ZDD checks that crash C (run for C only in a child process, `tests/zdd.rs`) run
/// in-process for the memory-safe port, and must pass: `zdd_diff_const_repeat` (C: SIGSEGV
/// from the cached DD_NON_CONSTANT) and `zdd_vars_from_bdd_vars` with 0 BDD variables and
/// m > 1 (C: undefined behaviour).
#[test]
fn rust_zdd_crashing_checks() {
    let st = run_checks(&Cfg::from_env(), &ops_zdd::crashing_checks::<RustImpl>());
    println!("{}", st.table());
    assert!(st.failing().is_empty(), "Rust fails: {:?}", st.failing());
}

/// Variable reordering and the order API. The check that exhausts memory on both sides
/// (`zdd_group_tree@symm_sift_conv`) is compared in `tests/order.rs`
/// (`rust_vs_c_order_crashing_checks`), in child processes with a memory limit.
#[test]
fn rust_vs_c_order() {
    let (c, r) = run(ops_order::checks::<CImpl>(), ops_order::checks::<RustImpl>());
    compare("order", &c, &r);
}

/// Manager API: limits, error codes, hooks, parameters, variable flags.
#[test]
fn rust_vs_c_mgr() {
    let (c, r) = run(ops_mgr::checks::<CImpl>(), ops_mgr::checks::<RustImpl>());
    compare("mgr", &c, &r);
}

/// dddmp: store/load, variable matching, header, CNF. The crashing CNF load of constants is
/// compared in `tests/dddmp.rs` (`rust_vs_c_dddmp_crashing_checks`).
#[test]
fn rust_vs_c_dddmp() {
    let (c, r) = run(ops_dddmp::checks::<CImpl>(), ops_dddmp::checks::<RustImpl>());
    compare("dddmp", &c, &r);
}

/// Printing and dumping, read back.
#[test]
fn rust_vs_c_io() {
    let (c, r) = run(ops_io::checks::<CImpl>(), ops_io::checks::<RustImpl>());
    compare("io", &c, &r);
}
