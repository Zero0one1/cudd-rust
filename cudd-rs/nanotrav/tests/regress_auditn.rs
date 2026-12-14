//! Regression tests (golden pairs) for divergences from C nanotrav found by
//! the AUDITN side-by-side audit. Each case runs the port with the given
//! options and compares its filtered output with the output of the C
//! reference nanotrav (`tests/data/<case>.out`, recorded from
//! `/utils/trans_proj/.temp/cbuild/nanotrav/nanotrav` and filtered like
//! `test_ntrv.test.in`: line 2 deleted, everything from the first line
//! containing "modifiable" deleted, CPU times and recursive-call counts
//! stripped). Comparison ignores changes in the amount of white space, as
//! `diff -b` does.

use std::path::{Path, PathBuf};
use std::process::Command;

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn src_c_nanotrav(name: &str) -> String {
    manifest().join("../../src_c/nanotrav").join(name).to_string_lossy().into_owned()
}

fn data(name: &str) -> String {
    manifest().join("tests/data").join(name).to_string_lossy().into_owned()
}

/// Strips the first match of `[0-9][0-9]*\.?[0-9]* <word>` (sed `s///`).
fn strip_number_before(line: &str, word: &str) -> String {
    let b = line.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let mut j = i;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            if word == "sec" && j < b.len() && b[j] == b'.' {
                j += 1;
                while j < b.len() && b[j].is_ascii_digit() {
                    j += 1;
                }
            }
            let tail = format!(" {}", word);
            if line[j..].starts_with(&tail) {
                return format!("{}{}", &line[..i], &line[j + tail.len()..]);
            }
        }
        i += 1;
    }
    line.to_string()
}

/// `diff -b` normalisation of one line: trailing white space removed, runs
/// of blanks collapsed to one space.
fn norm_b(line: &str) -> String {
    let mut norm = String::new();
    let mut in_ws = false;
    for ch in line.trim_end_matches([' ', '\t', '\r']).chars() {
        if ch == ' ' || ch == '\t' {
            if !in_ws {
                norm.push(' ');
            }
            in_ws = true;
        } else {
            norm.push(ch);
            in_ws = false;
        }
    }
    norm
}

/// Normalised lines of `text`, without trailing empty lines.
fn lines_b(text: &str) -> Vec<String> {
    let mut out: Vec<String> = text.split('\n').map(norm_b).collect();
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    out
}

/// The `sed` filter of `test_ntrv.test.in`.
fn sed_filter(text: &str) -> String {
    let mut out = Vec::new();
    for (n, line) in text.split('\n').enumerate() {
        if n == 1 {
            continue;
        }
        if line.contains("modifiable") {
            break;
        }
        out.push(strip_number_before(&strip_number_before(line, "sec"), "recursive"));
    }
    out.join("\n")
}

fn run_case(case: &str, args: &[String]) {
    let exe = Path::new(env!("CARGO_BIN_EXE_nanotrav"));
    let output = Command::new(exe).args(args).output().expect("cannot run nanotrav");
    let actual = lines_b(&sed_filter(&String::from_utf8_lossy(&output.stdout)));
    // The golden files are stored already filtered.
    let expected = std::fs::read_to_string(data(&format!("{}.out", case))).expect("missing golden output");
    let expected = lines_b(&expected);
    assert_eq!(actual, expected, "{}: port output differs from C", case);
}

/// `Ntr_getStateCube` reads the sink state with `fscanf("%1s")`, which skips
/// every C `isspace` character, including the vertical tab. The port used to
/// skip only `u8::is_ascii_whitespace` (no `'\v'`) and read "01\v" instead of
/// "011" from `0 1\v1`.
#[test]
fn sink_state_file_vertical_tab_is_white_space() {
    let args = ["-p", "1", "-sink"].iter().map(|s| s.to_string());
    let args: Vec<String> = args.chain([data("sink_vt"), src_c_nanotrav("s27.blif")]).collect();
    run_case("sink_vt", &args);
}

/// C checks each sink-state character with `strchr("012xX-", c)`, which also
/// finds the string terminator: a NUL byte is accepted (as a don't care).
/// The port used to reject it ("Maxflow computation failed.").
#[test]
fn sink_state_file_nul_byte_is_accepted() {
    let args = ["-p", "1", "-sink"].iter().map(|s| s.to_string());
    let args: Vec<String> = args.chain([data("sink_nul"), src_c_nanotrav("s27.blif")]).collect();
    run_case("sink_nul", &args);
}

/// `-sink <directory>`: C's `fopen` succeeds and `fscanf` returns `EOF` (the
/// read fails with `EISDIR`), so the state is all don't cares (C reads an
/// uninitialised character here; the reference binary agrees with the port).
/// The port used to fail with "Unable to open" and "Maxflow computation
/// failed.". Found independently by the AUDITN mflow sub-audit.
#[test]
fn sink_state_file_directory_reads_as_eof() {
    let args = ["-p", "0", "-sink"].iter().map(|s| s.to_string());
    let args: Vec<String> = args.chain([data(""), src_c_nanotrav("s27.blif")]).collect();
    run_case("sink_dir", &args);
}

/// Option values go through C `atof`, i.e. `strtod`, which also accepts
/// hexadecimal floats: `-clip 0x1p-2` is 0.25. The port's `atof` used to
/// convert only the leading `0`, which disables the clipping test.
#[test]
fn option_values_accept_hex_floats_like_strtod() {
    let c17 = src_c_nanotrav("C17.blif");
    let args: Vec<String> = ["-p", "1", "-clip", "0x1p-2", &c17, &c17].iter().map(|s| s.to_string()).collect();
    run_case("clip_hex", &args);
}
