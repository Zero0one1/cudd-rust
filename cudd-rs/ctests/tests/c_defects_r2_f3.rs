//! Pins the port's choice for the testcudd defects of C_DEFECTS_R2.md CD-142 (round 2):
//! (a) `-d -` keeps standard output open (C closes stdout and loses the rest of the output);
//! (b) a failed matrix read prints defined dimensions (C prints uninitialised `m`/`n`);
//! (c) a full-pattern matrix makes `testHamming` panic with a message (C calls `Cudd_Ref(NULL)`).

use ctests::src_c_cudd;
use std::path::{Path, PathBuf};
use std::process::Command;

fn testcudd() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_testcudd"))
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ctests_c_defects_r2_f3");
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn run(args: &[&str]) -> (Option<i32>, String) {
    let out = Command::new(testcudd()).args(args).output().unwrap();
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.code(), text)
}

/// CD-142a: C loses everything printed after `fclose(dfp)` when the dump file is `-`.
#[test]
fn dump_to_stdout_keeps_the_rest_of_the_output() {
    let mat = src_c_cudd().join("r7x8.1.mat");
    let mat = mat.to_str().unwrap();
    let (code, plain) = run(&["-p", "1", mat]);
    assert_eq!(code, Some(0));
    let (code, dash) = run(&["-p", "1", "-d", "-", mat]);
    assert_eq!(code, Some(0));
    for text in [&plain, &dash] {
        assert!(text.contains("Context switch (involuntary)"), "final statistics missing");
    }
}

/// CD-142b: an empty matrix file prints 0 rows and 0 columns (C: uninitialised `m`, `n`).
#[test]
fn failed_read_prints_defined_dimensions() {
    let empty = scratch("empty.mat");
    std::fs::write(&empty, "").unwrap();
    let (_, text) = run(&["-p", "1", empty.to_str().unwrap()]);
    assert!(text.contains(":name: ") && text.contains(": 0 rows 0 columns"), "{text}");
}

/// CD-142c: a matrix whose pattern is the constant 1 (C: `Cudd_Ref(NULL)`, SIGSEGV) panics with a
/// message naming `Cudd_bddPickOneMinterm`.
#[test]
fn full_pattern_matrix_fails_with_a_message() {
    let full = scratch("full.mat");
    std::fs::write(&full, "2 2\n0 0 1\n0 1 1\n1 0 1\n1 1 1\n").unwrap();
    let (code, text) = run(&["-p", "1", full.to_str().unwrap()]);
    assert_eq!(code, Some(101), "{text}");
    assert!(text.contains("Cudd_bddPickOneMinterm"), "{text}");
}
