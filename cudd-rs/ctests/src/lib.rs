//! Golden-output runner for the ported CUDD test programs.
//!
//! `src_c/cudd/test_cudd.test.in` runs `testcudd -p 2 r7x8.1.mat` and
//! `testextra 2`, filters both the produced output and the golden `.out`
//! file with
//!
//! ```text
//! sed -r -e 2,3d -e '/Cache used slots/d' -e '/Average distance/d' \
//!        -e '/modifiable/,$d' -e 's/[0-9][0-9]*\.?[0-9]* sec//' -e '/so far/d'
//! ```
//!
//! and compares them with `diff -b`. A run fails if the program exits with a
//! non-zero status or if the filtered outputs differ. This module emulates
//! the `sed` script ([`sed_filter`]) and `diff -b` ([`diff_b`]) exactly, so
//! the comparison can run inside `cargo test` (checked against the C
//! binaries in `tests/golden.rs`).

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

/// Path of `src_c/cudd` in this checkout.
pub fn src_c_cudd() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src_c/cudd")
}

/// `s/[0-9][0-9]*\.?[0-9]* sec//` (ERE, first match only).
fn sed_subst_sec(line: &str) -> String {
    let b = line.as_bytes();
    let digits = |mut i: usize| {
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        i
    };
    for start in 0..b.len() {
        if !b[start].is_ascii_digit() {
            continue;
        }
        /* [0-9][0-9]* is greedy; a shorter run would be followed by a digit,
        ** which can match neither "." nor " sec". */
        let mut i = digits(start);
        if i < b.len() && b[i] == b'.' {
            i = digits(i + 1);
        }
        if b[i..].starts_with(b" sec") {
            let end = i + 4;
            return format!("{}{}", &line[..start], &line[end..]);
        }
    }
    line.to_string()
}

/// Applies the `sed` script of `test_cudd.test.in` to `text`; returns the
/// output lines (without newlines).
pub fn sed_filter(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_range = false;
    for (n, line) in text.lines().enumerate() {
        let lineno = n + 1;
        /* 2,3d */
        if lineno == 2 || lineno == 3 {
            continue;
        }
        if line.contains("Cache used slots") || line.contains("Average distance") {
            continue;
        }
        /* /modifiable/,$d */
        if in_range || line.contains("modifiable") {
            in_range = true;
            continue;
        }
        let line = sed_subst_sec(line);
        if line.contains("so far") {
            continue;
        }
        out.push(line);
    }
    out
}

/// Line key under `diff -b`: runs of white space compare equal, and white
/// space at the end of the line is ignored.
fn diff_b_key(line: &str) -> String {
    let mut s = String::with_capacity(line.len());
    let mut in_ws = false;
    for c in line.chars() {
        if matches!(c, ' ' | '\t' | '\x0b' | '\x0c' | '\r') {
            in_ws = true;
        } else {
            if in_ws {
                s.push(' ');
                in_ws = false;
            }
            s.push(c);
        }
    }
    s
}

/// Result of a `diff -b` comparison.
#[derive(Debug, Clone, Default)]
pub struct DiffReport {
    /// Lines of the expected (golden) side.
    pub expected_lines: usize,
    /// Lines of the actual side.
    pub actual_lines: usize,
    /// Golden lines matched by the actual output (longest common subsequence).
    pub matched: usize,
    /// The difference in `diff`'s normal format (`<` actual, `>` golden, as
    /// `diff -b tst out` in `test_cudd.test`); empty if equal.
    pub text: String,
    /// Golden lines that are not matched (missing or different in the
    /// actual output), in order.
    pub missing: Vec<String>,
    /// Actual lines that do not match the golden output, in order.
    pub extra: Vec<String>,
}

impl DiffReport {
    /// True if the outputs are equal under `diff -b`.
    pub fn is_equal(&self) -> bool {
        self.missing.is_empty() && self.extra.is_empty()
    }
}

fn range(a: usize, b: usize) -> String {
    /* 1-based inclusive range a+1..=b, as diff prints it. */
    if b == a + 1 {
        format!("{}", b)
    } else {
        format!("{},{}", a + 1, b)
    }
}

/// Compares `actual` (the `.tst` side) with `expected` (the `.out` side)
/// like `diff -b`.
pub fn diff_b(actual: &[String], expected: &[String]) -> DiffReport {
    let a: Vec<String> = actual.iter().map(|l| diff_b_key(l)).collect();
    let e: Vec<String> = expected.iter().map(|l| diff_b_key(l)).collect();
    let (n, m) = (a.len(), e.len());
    /* LCS table from the end. */
    let mut t = vec![0u32; (n + 1) * (m + 1)];
    let idx = |i: usize, j: usize| i * (m + 1) + j;
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            t[idx(i, j)] = if a[i] == e[j] {
                t[idx(i + 1, j + 1)] + 1
            } else {
                t[idx(i + 1, j)].max(t[idx(i, j + 1)])
            };
        }
    }
    let mut rep = DiffReport {
        expected_lines: m,
        actual_lines: n,
        matched: t[idx(0, 0)] as usize,
        ..Default::default()
    };
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && a[i] == e[j] {
            i += 1;
            j += 1;
            continue;
        }
        /* A hunk: collect deletions and insertions until the next match. */
        let (i0, j0) = (i, j);
        while (i < n || j < m) && !(i < n && j < m && a[i] == e[j]) {
            if j == m || (i < n && t[idx(i + 1, j)] >= t[idx(i, j + 1)]) {
                i += 1;
            } else {
                j += 1;
            }
        }
        let head = if i == i0 {
            format!("{}a{}\n", i0, range(j0, j))
        } else if j == j0 {
            format!("{}d{}\n", range(i0, i), j0)
        } else {
            format!("{}c{}\n", range(i0, i), range(j0, j))
        };
        rep.text.push_str(&head);
        for l in &actual[i0..i] {
            rep.text.push_str(&format!("< {}\n", l));
            rep.extra.push(l.clone());
        }
        if i > i0 && j > j0 {
            rep.text.push_str("---\n");
        }
        for l in &expected[j0..j] {
            rep.text.push_str(&format!("> {}\n", l));
            rep.missing.push(l.clone());
        }
    }
    rep
}

/// Outcome of running one test program like `test_cudd.test`.
#[derive(Debug)]
pub struct GoldenRun {
    /// Exit status of the program (`None` if killed by a signal).
    pub status: Option<i32>,
    /// Raw combined output (`> file 2>&1`).
    pub output: String,
    /// Comparison of the filtered outputs.
    pub diff: DiffReport,
}

impl GoldenRun {
    /// `ok` in `test_cudd.test`: exit status 0 and no difference.
    pub fn passed(&self) -> bool {
        self.status == Some(0) && self.diff.is_equal()
    }
}

/// Runs `program args...` with stdout and stderr redirected to the same
/// pipe (`> tst 2>&1`), then filters and compares with the golden file
/// `src_c/cudd/<golden>`.
pub fn run_golden(program: &Path, args: &[&str], golden: &str) -> GoldenRun {
    /* `> file 2>&1`: one pipe for both streams, so the interleaving is the
    ** one the program produces. */
    let (reader, writer) = std::io::pipe().expect("pipe");
    let writer2 = writer.try_clone().expect("dup");
    let mut child = Command::new(program)
        .args(args)
        .current_dir(src_c_cudd().join(".."))
        .stdout(writer)
        .stderr(writer2)
        .spawn()
        .unwrap_or_else(|e| panic!("cannot run {}: {}", program.display(), e));
    let mut output = Vec::new();
    {
        use std::io::Read;
        let mut reader = reader;
        reader.read_to_end(&mut output).expect("read output");
    }
    let status = child.wait().expect("wait").code();
    let output = String::from_utf8_lossy(&output).into_owned();
    let golden_text = std::fs::read_to_string(src_c_cudd().join(golden)).expect("golden file");
    let diff = diff_b(&sed_filter(&output), &sed_filter(&golden_text));
    GoldenRun { status, output, diff }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sec_substitution() {
        assert_eq!(sed_subst_sec(":2: time to read the matrix = 0.00 sec"), ":2: time to read the matrix = ");
        assert_eq!(sed_subst_sec("Time for reordering: 12 sec x 3 sec"), "Time for reordering:  x 3 sec");
        assert_eq!(sed_subst_sec("1.2.3 sec"), "1.");
        assert_eq!(sed_subst_sec("no time 5 secs"), "no time s");
        assert_eq!(sed_subst_sec("5 se"), "5 se");
    }

    #[test]
    fn filter_and_diff() {
        let t = "a\nb\nc\nd  x \nCache used slots = 1\ne 1.5 sec\nso far\n**** modifiable\nz\n";
        let f = sed_filter(t);
        assert_eq!(f, vec!["a", "d  x ", "e "]);
        let g: Vec<String> = vec!["a".into(), "d x".into(), "e".into()];
        assert!(diff_b(&f, &g).is_equal());
        let h: Vec<String> = vec![" a".into(), "d x".into(), "f".into(), "e".into()];
        let r = diff_b(&f, &h);
        assert_eq!(r.matched, 2);
        assert_eq!(r.text, "1c1\n< a\n---\n>  a\n2a3\n> f\n");
    }
}
