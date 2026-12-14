//! Small C library helpers that nanotrav relies on: `printf` to standard
//! output, `atoi`, `atof`, and the `fscanf("%s")` word reader.
//!
//! These are not part of nanotrav's C sources, but their exact C behaviour
//! (prefix parsing, overflow wrapping, return values) is observable in
//! nanotrav's output, so they are reproduced here.

use std::io::{BufRead, Write};

/// `printf(...)` to standard output. Evaluates to `true` on success and
/// `false` where C's `printf` would return `EOF` (write error). Unlike
/// `print!`, it never panics (for example on a closed pipe).
#[macro_export]
macro_rules! printf {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let ok: bool = std::io::stdout().write_fmt(format_args!($($arg)*)).is_ok();
        ok
    }};
}

/// `fprintf(stderr, ...)`. Never panics.
#[macro_export]
macro_rules! eprintf {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let ok: bool = std::io::stderr().write_fmt(format_args!($($arg)*)).is_ok();
        ok
    }};
}

/// `fflush(stdout)`.
pub fn fflush_stdout() {
    let _ = std::io::stdout().flush();
}

/// C `isspace` in the "C" locale (includes `'\v'`, unlike
/// `u8::is_ascii_whitespace`).
pub fn is_c_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r')
}

/// C `atoi` as implemented by glibc: `(int) strtol(s, NULL, 10)`.
///
/// Leading white space is skipped, an optional sign is accepted, and the
/// longest run of decimal digits is converted. `strtol` saturates at the
/// `long` range and the cast to `int` keeps the low 32 bits.
pub fn atoi(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && is_c_space(b[i]) {
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        neg = b[i] == b'-';
        i += 1;
    }
    let mut acc: i64 = 0;
    let mut overflow = false;
    while i < b.len() && b[i].is_ascii_digit() {
        let d = i64::from(b[i] - b'0');
        match acc.checked_mul(10).and_then(|v| v.checked_add(d)) {
            Some(v) => acc = v,
            None => overflow = true,
        }
        i += 1;
    }
    let val: i64 = if overflow {
        if neg {
            i64::MIN
        } else {
            i64::MAX
        }
    } else if neg {
        -acc
    } else {
        acc
    };
    val as i32
}

/// C `atof` (`strtod(s, NULL)`) for decimal input: skips white space and
/// converts the longest prefix that forms a floating-point number
/// (`[sign] digits [. digits] [e [sign] digits]`, or `inf`, `infinity`,
/// `nan`). Returns 0.0 if there is no such prefix. Hexadecimal floats are
/// converted as their leading `0`, which is what a decimal-only parser gives.
pub fn atof(s: &str) -> f64 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && is_c_space(b[i]) {
        i += 1;
    }
    let start = i;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let rest = &s[i..];
    let lower: String = rest.chars().take(8).collect::<String>().to_ascii_lowercase();
    let neg = start < b.len() && b[start] == b'-';
    if lower.starts_with("inf") {
        return if neg { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    if lower.starts_with("nan") {
        return if neg { -f64::NAN } else { f64::NAN };
    }
    let mut ndigits = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
        ndigits += 1;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
            ndigits += 1;
        }
    }
    if ndigits == 0 {
        return 0.0;
    }
    let mantissa_end = i;
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        let exp_digits_start = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j > exp_digits_start {
            i = j;
        }
    }
    let text = &s[start..i];
    text.parse::<f64>()
        .or_else(|_| s[start..mantissa_end].parse::<f64>())
        .unwrap_or(0.0)
}

/// Result of [`fscanf_word`], mirroring the return value of
/// `fscanf(fp, "%s", buf)`.
pub enum ScanResult {
    /// One word was read (return value 1).
    Word(String),
    /// End of input before any word (return value `EOF`).
    Eof,
}

/// `fscanf(fp, "%s", name)`: skips white space and reads one
/// white-space-delimited word. The delimiter after the word is left
/// unread, as `fscanf` pushes it back.
pub fn fscanf_word(fp: &mut dyn BufRead) -> ScanResult {
    let mut word: Vec<u8> = Vec::new();
    loop {
        let (consumed, done) = {
            let buf = match fp.fill_buf() {
                Ok(buf) => buf,
                Err(_) => break,
            };
            if buf.is_empty() {
                break;
            }
            let mut consumed = 0;
            let mut done = false;
            for &c in buf {
                if is_c_space(c) {
                    if word.is_empty() {
                        consumed += 1;
                        continue;
                    }
                    done = true;
                    break;
                }
                word.push(c);
                consumed += 1;
            }
            (consumed, done)
        };
        fp.consume(consumed);
        if done {
            break;
        }
    }
    if word.is_empty() {
        ScanResult::Eof
    } else {
        ScanResult::Word(String::from_utf8_lossy(&word).into_owned())
    }
}

/// glibc prints a NULL `char *` passed to `%s` as `(null)`.
pub fn null_str(s: &Option<String>) -> &str {
    match s {
        Some(s) => s.as_str(),
        None => "(null)",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atoi_like_c() {
        assert_eq!(atoi("12"), 12);
        assert_eq!(atoi("  -7x"), -7);
        assert_eq!(atoi("+3"), 3);
        assert_eq!(atoi("abc"), 0);
        assert_eq!(atoi(""), 0);
        assert_eq!(atoi("4294967297"), 1);
        assert_eq!(atoi("99999999999999999999"), -1);
    }

    #[test]
    fn atof_like_c() {
        assert_eq!(atof("1.5"), 1.5);
        assert_eq!(atof(" -2e3x"), -2000.0);
        assert_eq!(atof("3e"), 3.0);
        assert_eq!(atof(".5"), 0.5);
        assert_eq!(atof("x"), 0.0);
        assert_eq!(atof("inf"), f64::INFINITY);
        assert_eq!(atof("1e+"), 1.0);
    }

    #[test]
    fn scan_words() {
        let mut input: &[u8] = b"  a bb\n\tccc ";
        let mut words = Vec::new();
        while let ScanResult::Word(w) = fscanf_word(&mut input) {
            words.push(w);
        }
        assert_eq!(words, vec!["a", "bb", "ccc"]);
    }
}
