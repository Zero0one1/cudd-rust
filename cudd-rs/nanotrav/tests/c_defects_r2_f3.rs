//! Pins the port's choice for the nanotrav defects of C_DEFECTS_R2.md (round 2):
//! CD-137 (short or empty sink file: defined, no uninitialised read), CD-138 (Bellman-Ford bound:
//! kept faithful, "Negative cycle"), CD-139 (dump with a latch input that is a primary output:
//! defined, no overflow), CD-141 (`-f` options file: the echoed `argv[0]` is the program).

use std::path::{Path, PathBuf};
use std::process::Command;

const CNT2: &str = ".model cnt_2\n.inputs i0\n.outputs o0 o1\n.latch n0 s0 0\n.latch n1 s1 0\n\
.names s0 s1 i0 n0\n000 1\n001 1\n010 1\n011 1\n.names s0 o0\n1 1\n\
.names s0 s1 i0 n1\n100 1\n101 1\n010 1\n011 1\n.names s1 o1\n1 1\n.end\n";

/// Per-test scratch directory: the tests run in parallel and must not share input files
/// (CARGO_TARGET_TMPDIR is shared by every test of the workspace).
fn dir(test: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("nanotrav_c_defects_r2_f3").join(test);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn write(test: &str, name: &str, text: &str) -> String {
    let p = dir(test).join(name);
    std::fs::write(&p, text).unwrap();
    p.to_string_lossy().into_owned()
}

fn nanotrav(test: &str, args: &[&str]) -> (Option<i32>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_nanotrav")).args(args).current_dir(dir(test)).output().unwrap();
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.code(), text)
}

/// CD-138: kept faithful. The 2-bit counter's longest shortest path has 2^vars - 1 arcs, so the
/// Bellman-Ford loop ends before its convergence round and reports a negative cycle, as in C.
#[test]
fn bellman_reports_the_spurious_negative_cycle_like_c() {
    const T: &str = "bellman";
    let f = write(T, "cnt_2.blif", CNT2);
    let (code, text) = nanotrav(T, &["-p", "1", "-shortpaths", "bellman", &f]);
    assert_eq!(code, Some(0));
    assert!(text.contains("Negative cycle"), "{text}");
    let (_, text) = nanotrav(T, &["-p", "1", "-shortpaths", "floyd", &f]);
    assert!(!text.contains("Negative cycle"), "{text}");
}

/// CD-137: an empty sink file gives a defined (empty) echo and the flow computation completes.
#[test]
fn empty_sink_file_is_defined() {
    const T: &str = "empty_sink";
    let f = write(T, "cnt_2.blif", CNT2);
    let s = write(T, "empty.txt", "");
    let (code, text) = nanotrav(T, &["-p", "1", "-maxflow", "-sink", &s, &f]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("Sink(s): "), "{text}");
}

/// CD-139: a latch input that is also a primary output is dumped without overflow.
#[test]
fn dump_with_latch_input_as_output() {
    const T: &str = "latch_output";
    let f = write(T, "po.blif", ".model po\n.inputs a\n.outputs n0\n.latch n0 s0 0\n.names a s0 n0\n11 1\n.end\n");
    let d = dir(T).join("po.dot").to_string_lossy().into_owned();
    let (code, text) = nanotrav(T, &["-p", "1", "-dumpfile", &d, &f]);
    assert_eq!(code, Some(0), "{text}");
    assert!(std::fs::read_to_string(&d).unwrap().starts_with("digraph"));
}

/// CD-141: with `-f`, the echoed command line starts with the program, not an uninitialised slot.
#[test]
fn options_file_echo_is_defined() {
    const T: &str = "options_file";
    write(T, "cnt_2.blif", CNT2);
    let o = write(T, "opts.txt", "-p 1 cnt_2.blif\n");
    let (code, text) = nanotrav(T, &["-f", &o]);
    assert_eq!(code, Some(0), "{text}");
    let echo = text.lines().find(|l| l.starts_with("# ") && l.contains("cnt_2.blif")).expect("echo line");
    assert!(echo.contains("nanotrav -p 1 cnt_2.blif"), "{echo}");
}
