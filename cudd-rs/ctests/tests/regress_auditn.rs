//! Regressions found by the AUDITN side-by-side audit of testcudd.c and
//! testextra.c (expected outputs are those of the C binaries of the reference
//! build).

use std::process::Command;

fn run(exe: &str, args: &[&str]) -> (Option<i32>, String, String) {
    let o = Command::new(exe).args(args).output().expect("run");
    (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

/// glibc `sscanf("%d")` truncates the `long` value to `int`: verbosity
/// "4294967296" is 0, so testextra prints nothing (C: empty output).
#[test]
fn testextra_verbosity_truncates_like_glibc() {
    let (code, out, err) = run(env!("CARGO_BIN_EXE_testextra"), &["4294967296"]);
    assert_eq!(code, Some(0));
    assert_eq!(out, "");
    assert_eq!(err, "");
    let (_, out, _) = run(env!("CARGO_BIN_EXE_testextra"), &["4294967297"]);
    assert!(out.starts_with("Started CUDD version"), "{}", out);
}

/// `perror(filename)`: no " (os error N)" suffix; `perror("")` prints the
/// message alone.
#[test]
fn testcudd_open_error_is_perror() {
    let (code, out, err) = run(env!("CARGO_BIN_EXE_testcudd"), &["/nonexistent/auditn.mat"]);
    assert_eq!((code, out.as_str()), (Some(1), ""));
    assert_eq!(err, "/nonexistent/auditn.mat: No such file or directory\n");
    let (code, _, err) = run(env!("CARGO_BIN_EXE_testcudd"), &[]);
    assert_eq!(code, Some(1));
    assert_eq!(err, "No such file or directory\n");
}

/// `-g` values outside `Cudd_AggregationType` are accepted as in C; group
/// sifting then fails with "Unknown group ckecking method" and exit code 3.
#[test]
fn testcudd_unknown_groupcheck_like_c() {
    let mat = ctests::src_c_cudd().join("r7x8.1.mat");
    let (code, _, err) = run(env!("CARGO_BIN_EXE_testcudd"), &["-p", "1", "-g", "12", "-a", "14", mat.to_str().unwrap()]);
    assert_eq!(code, Some(3));
    assert_eq!(err, "Unknown group ckecking method\nError reported by Cudd_ReduceHeap\n");
}

/// glibc `atoi` saturates at the `long` range before truncating to `int`:
/// `-p 99999999999999999999` is -1 (C prints only the Cudd_CheckKeys line).
#[test]
fn testcudd_atoi_saturates_like_glibc() {
    let mat = ctests::src_c_cudd().join("r7x8.1.mat");
    let (code, out, _) = run(env!("CARGO_BIN_EXE_testcudd"), &["-p", "99999999999999999999", mat.to_str().unwrap()]);
    assert_eq!(code, Some(0));
    assert_eq!(out, "Average length of non-empty lists = 1\n");
}
