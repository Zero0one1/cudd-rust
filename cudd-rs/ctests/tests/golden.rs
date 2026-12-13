//! Golden-output tests of `src_c/cudd/test_cudd.test.in`: run `testcudd -p 2
//! r7x8.1.mat` and `testextra 2`, filter with the same `sed` script and
//! compare with `r7x8.1.out` / `extra.out` under `diff -b`.
//!
//! The runner itself is first checked on the C binaries of the reference
//! build (`$CUDD_C_BUILD`, default `/utils/trans_proj/.temp/cbuild`), which
//! must pass exactly as in `make check`.

use std::path::{Path, PathBuf};

use ctests::{run_golden, src_c_cudd, GoldenRun};

fn c_build() -> PathBuf {
    PathBuf::from(std::env::var("CUDD_C_BUILD").unwrap_or_else(|_| "/utils/trans_proj/.temp/cbuild".into()))
}

fn mat() -> String {
    src_c_cudd().join("r7x8.1.mat").to_string_lossy().into_owned()
}

fn report(name: &str, run: &GoldenRun) {
    eprintln!(
        "{}: exit status {:?}; golden lines matched {}/{} (output has {} lines after filtering)",
        name, run.status, run.diff.matched, run.diff.expected_lines, run.diff.actual_lines
    );
    if !run.diff.is_equal() {
        eprintln!("{}: diff -b (< port, > golden):\n{}", name, run.diff.text);
    }
}

/// The runner reproduces `make check` on the C binaries.
#[test]
fn runner_passes_on_c_binaries() {
    let testcudd = c_build().join("cudd/testcudd");
    let testextra = c_build().join("cudd/testextra");
    if !testcudd.exists() || !testextra.exists() {
        eprintln!("C binaries not found under {}; set CUDD_C_BUILD", c_build().display());
        return;
    }
    let run = run_golden(&testcudd, &["-p", "2", &mat()], "r7x8.1.out");
    report("C testcudd", &run);
    assert!(run.passed(), "C testcudd does not pass the golden comparison");
    let run = run_golden(&testextra, &["2"], "extra.out");
    report("C testextra", &run);
    assert!(run.passed(), "C testextra does not pass the golden comparison");
}

/// The runner detects a difference (a corrupted golden line).
#[test]
fn runner_detects_differences() {
    let golden = std::fs::read_to_string(src_c_cudd().join("r7x8.1.out")).unwrap();
    let bad = golden.replacen("Minimum Hamming distance = 1", "Minimum Hamming distance = 2", 1);
    let d = ctests::diff_b(&ctests::sed_filter(&bad), &ctests::sed_filter(&golden));
    assert!(!d.is_equal());
    assert_eq!(d.missing, vec!["Minimum Hamming distance = 1".to_string()]);
    assert_eq!(d.extra, vec!["Minimum Hamming distance = 2".to_string()]);
}

/// `testcudd -p 2 r7x8.1.mat` against `r7x8.1.out`: ok 1 cudd basic.
#[test]
fn testcudd_matches_golden() {
    let run = run_golden(Path::new(env!("CARGO_BIN_EXE_testcudd")), &["-p", "2", &mat()], "r7x8.1.out");
    report("testcudd", &run);
    assert!(run.passed(), "testcudd differs from r7x8.1.out");
}

/// Golden lines that `testextra` cannot produce until the package that
/// provides them is merged, and the lines it prints instead. Each entry:
/// (blocker, golden lines missing, lines printed instead). The comparison
/// below is exact: any other difference, or a blocked difference that has
/// disappeared, fails the test.
const TESTEXTRA_BLOCKED: &[(&str, &[&str], &[&str])] = &[(
    "G4-zdd: Cudd_zddIntersect, Cudd_zddDiff, Cudd_zddPrintMinterm (testZdd)",
    &["1110 1", "110- 1", "10-- 1", "0--- 1", ""],
    &["testextra: testZdd skipped: Cudd_zddIntersect, Cudd_zddDiff, Cudd_zddPrintMinterm not ported yet (G4-zdd)"],
)];

/// `testextra 2` against `extra.out`: ok 2 cudd extra (modulo the blocked
/// lines listed in `TESTEXTRA_BLOCKED`).
#[test]
fn testextra_matches_golden() {
    let run = run_golden(Path::new(env!("CARGO_BIN_EXE_testextra")), &["2"], "extra.out");
    report("testextra", &run);
    assert_eq!(run.status, Some(0), "testextra failed");
    let missing: Vec<String> =
        TESTEXTRA_BLOCKED.iter().flat_map(|b| b.1.iter().map(|s| s.to_string())).collect();
    let extra: Vec<String> = TESTEXTRA_BLOCKED.iter().flat_map(|b| b.2.iter().map(|s| s.to_string())).collect();
    for b in TESTEXTRA_BLOCKED {
        eprintln!("testextra: {} golden lines blocked on {}", b.1.len(), b.0);
    }
    assert_eq!(run.diff.missing, missing, "testextra: golden lines missing beyond the known blockers");
    assert_eq!(run.diff.extra, extra, "testextra: unexpected output lines");
}
