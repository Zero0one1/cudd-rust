//! Conformance of the C library to `spec::order` (variable reordering and the order API).

use spec_vs_c::harness::{assert_conforms, run_checks, Check};
use spec_vs_c::{ops_order, CImpl, Cfg, RustImpl};

/// Operations where C deviates from its documentation: (recorded name, reason).
/// Each has an `#[ignore]`d strict test below. See `spec/REPORT.md` for reproducers.
const KNOWN_DEVIATIONS: &[(&str, &str)] = &[
    (
        "reduce_heap@symm_return",
        "C deviates from its doc: Cudd_ReduceHeap(CUDD_REORDER_SYMM_SIFT[_CONV]) returns 1, not '1 plus the \
         number of symmetric variables' (cuddReorder.c:119-121); cuddTreeSifting discards the count returned by \
         cuddSymmSifting",
    ),
    (
        "zdd_reduce_heap@symm_return",
        "C deviates from its doc: Cudd_zddReduceHeap(CUDD_REORDER_SYMM_SIFT[_CONV]) returns 1, not 1 plus the \
         number of symmetric variables (cuddZddReord.c, same pattern as Cudd_ReduceHeap)",
    ),
    (
        "zdd_reduce_heap@linear",
        "C bug: Cudd_zddReduceHeap accepts CUDD_REORDER_LINEAR (not in its documented method list) and \
         cuddZddLinearSifting applies linear transformations that change the families: {{x0,x1}} becomes {{x0}}",
    ),
    (
        "zdd_reduce_heap@linear_converge",
        "C bug: same as zdd_reduce_heap@linear for CUDD_REORDER_LINEAR_CONVERGE",
    ),
    ("zdd_group_tree@linear", "C bug: ZDD linear sifting changes the families (see zdd_reduce_heap@linear)"),
    ("zdd_group_tree@linear_converge", "C bug: ZDD linear sifting changes the families (see zdd_reduce_heap@linear)"),
    (
        "zdd_realign@shuffle_heap",
        "doc ambiguity O-11: Cudd_zddRealignEnable says ZDDs are realigned 'after the BDDs have been reordered', \
         but Cudd_ShuffleHeap never realigns (only Cudd_ReduceHeap does, cuddReorder.c:245)",
    ),
    (
        "max_reorderings_zdd",
        "C deviates from its doc: Cudd_SetMaxReorderings bounds 'the number of times reordering may be invoked \
         in this manager', but the automatic ZDD trigger (cuddTable.c:1450) ignores maxReorderings",
    ),
    (
        "autodyn@small_threshold",
        "C bug: with automatic reordering enabled and a threshold reached while fewer than 10 nodes are live, \
         cuddUniqueInter[Zdd] calls Cudd_[zdd]ReduceHeap(…, 10), which returns 1 without reordering (cuddReorder.c:142); \
         reordered stays 0 so the caller returns NULL with error code CUDD_NO_ERROR (cuddTable.c:1188-1200, 1449-1460)",
    ),
];

#[test]
fn order_conforms() {
    let st = run_checks(&Cfg::from_env(), &ops_order::checks::<CImpl>());
    assert_conforms(&st, KNOWN_DEVIATIONS);
}

/// Runs all checks and asserts that `op` has no failures.
fn strict(op: &str) {
    let st = run_checks(&Cfg::from_env(), &ops_order::checks::<CImpl>());
    let s = st.ops.get(op).expect("operation was not checked");
    assert_eq!(s.fail, 0, "{op}: {} failures, e.g. {:#?}", s.fail, s.failures);
}

#[test]
#[ignore = "C deviation: Cudd_ReduceHeap(SYMM_SIFT) returns 1, not 1 + #symmetric variables"]
fn deviation_reduce_heap_symm_return() {
    strict("reduce_heap@symm_return");
}

#[test]
#[ignore = "C deviation: Cudd_zddReduceHeap(SYMM_SIFT) returns 1, not 1 + #symmetric variables"]
fn deviation_zdd_reduce_heap_symm_return() {
    strict("zdd_reduce_heap@symm_return");
}

#[test]
#[ignore = "C bug: Cudd_zddReduceHeap(LINEAR) changes the families"]
fn deviation_zdd_reduce_heap_linear() {
    strict("zdd_reduce_heap@linear");
}

#[test]
#[ignore = "C bug: Cudd_zddReduceHeap(LINEAR_CONVERGE) changes the families"]
fn deviation_zdd_reduce_heap_linear_converge() {
    strict("zdd_reduce_heap@linear_converge");
}

#[test]
#[ignore = "C bug: ZDD linear sifting under a group tree changes the families"]
fn deviation_zdd_group_tree_linear() {
    strict("zdd_group_tree@linear");
}

#[test]
#[ignore = "C bug: ZDD linear-converge sifting under a group tree changes the families"]
fn deviation_zdd_group_tree_linear_converge() {
    strict("zdd_group_tree@linear_converge");
}

#[test]
#[ignore = "doc ambiguity O-11: Cudd_ShuffleHeap does not realign ZDDs"]
fn deviation_zdd_realign_shuffle_heap() {
    strict("zdd_realign@shuffle_heap");
}

#[test]
#[ignore = "C deviation: automatic ZDD reordering ignores Cudd_SetMaxReorderings"]
fn deviation_max_reorderings_zdd() {
    strict("max_reorderings_zdd");
}

#[test]
#[ignore = "C bug: automatic reordering with < 10 live nodes makes operations return NULL with CUDD_NO_ERROR"]
fn deviation_autodyn_small_threshold() {
    strict("autodyn@small_threshold");
}

const CHILD_ENV: &str = "SPEC_VS_C_ORDER_CRASH_CHILD";
/// Address-space limit of the child process (KiB) for the checks that allocate without bound.
const CHILD_MEM_KB: u64 = 3_000_000;
/// Time limit of the child process (seconds): for some seeds C neither fails nor allocates, it
/// loops forever (CD-085). The port returns 0 there, which is a failure of the check as well.
/// Without the hang the child takes well under a second.
const CHILD_SECS: u64 = 20;

/// Runs `ops_order::crashing_checks` for the implementation named by the environment
/// variable (`c` or `rust`); only does something inside the child process started by
/// [`crashing_checks_in_child`].
#[test]
#[ignore = "helper of the crash tests below (runs only in their child process)"]
fn order_crash_child() {
    let Ok(which) = std::env::var(CHILD_ENV) else { return };
    let checks: Vec<Check> =
        if which == "rust" { ops_order::crashing_checks::<RustImpl>() } else { ops_order::crashing_checks::<CImpl>() };
    let st = run_checks(&Cfg::from_env(), &checks);
    assert_conforms(&st, &[]);
}

/// Runs the crashing checks for `which` in a child process with address-space and time limits;
/// returns whether the child succeeded, with its stderr tail.
fn crashing_checks_in_child(which: &str) -> (bool, String) {
    let exe = std::env::current_exe().expect("current test binary");
    let out = std::process::Command::new("sh")
        .arg("-c")
        .arg(format!("ulimit -v {CHILD_MEM_KB}; exec timeout {CHILD_SECS} \"$0\" \"$@\""))
        .arg(exe)
        .args(["--ignored", "--exact", "order_crash_child", "--nocapture", "--test-threads=1"])
        .env(CHILD_ENV, which)
        .output()
        .expect("spawn child test process");
    let err = String::from_utf8_lossy(&out.stderr);
    let tail: String = err.chars().rev().take(800).collect::<Vec<_>>().into_iter().rev().collect();
    (out.status.success(), format!("{:?}\n{tail}", out.status))
}

/// `Cudd_zddReduceHeap(CUDD_REORDER_SYMM_SIFT_CONV)` under a ZDD group tree allocates
/// without bound in some cases (e.g. 5 ZDD variables, order [2,1,3,0,4], groups {4} and
/// {3,0} fixed, {2,1} default): "CUDD: out of memory". The doc promises 1 or 0.
#[test]
#[ignore = "C bug: Cudd_zddReduceHeap(SYMM_SIFT_CONV) with a ZDD group tree exhausts memory"]
fn deviation_zdd_group_tree_symm_sift_conv() {
    let (ok, msg) = crashing_checks_in_child("c");
    assert!(ok, "child process failed: {msg}");
}

/// The faithful port inherits the unbounded allocation: both sides must fail the same way
/// (the port aborts on allocation failure). This is the rust_port gate for the crashing
/// order check, kept here so it can use the child-process helper.
#[test]
fn rust_vs_c_order_crashing_checks() {
    let (c_ok, c_msg) = crashing_checks_in_child("c");
    let (r_ok, r_msg) = crashing_checks_in_child("rust");
    assert_eq!(c_ok, r_ok, "C and Rust differ on zdd_group_tree@symm_sift_conv:\nC: {c_msg}\nRust: {r_msg}");
}
