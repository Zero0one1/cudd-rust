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

/// `2^k` as an `f64` (exact for `-1074 <= k <= 1023`).
fn pow2(k: i64) -> f64 {
    if k > 1023 {
        f64::INFINITY
    } else if k >= -1022 {
        f64::from_bits(((k + 1023) as u64) << 52)
    } else if k >= -1074 {
        f64::from_bits(1u64 << (k + 1074))
    } else {
        0.0
    }
}

/// The hexadecimal form accepted by glibc `strtod` (without sign):
/// `0x` or `0X`, hex digits with an optional point (at least one digit), and
/// an optional binary exponent `p[sign]digits`. The value is rounded to
/// nearest, ties to even, including in the subnormal range. Returns `None`
/// if `b` does not start with such a number (then `strtod` converts just the
/// leading `0`).
fn hex_float(b: &[u8]) -> Option<f64> {
    if b.len() < 2 || b[0] != b'0' || (b[1] != b'x' && b[1] != b'X') {
        return None;
    }
    const LIMIT: u128 = 1 << 120;
    let mut j = 2;
    let mut mant: u128 = 0;
    let mut exp: i64 = 0;
    let mut ndigits = 0;
    let mut sticky = false;
    while j < b.len() && b[j].is_ascii_hexdigit() {
        let d = (b[j] as char).to_digit(16).unwrap_or(0) as u128;
        if mant < LIMIT {
            mant = mant * 16 + d;
        } else {
            sticky |= d != 0;
            exp += 4;
        }
        j += 1;
        ndigits += 1;
    }
    if j < b.len() && b[j] == b'.' {
        j += 1;
        while j < b.len() && b[j].is_ascii_hexdigit() {
            let d = (b[j] as char).to_digit(16).unwrap_or(0) as u128;
            if mant < LIMIT {
                mant = mant * 16 + d;
                exp -= 4;
            } else {
                sticky |= d != 0;
            }
            j += 1;
            ndigits += 1;
        }
    }
    if ndigits == 0 {
        return None;
    }
    if j < b.len() && (b[j] == b'p' || b[j] == b'P') {
        let mut k = j + 1;
        let mut eneg = false;
        if k < b.len() && (b[k] == b'+' || b[k] == b'-') {
            eneg = b[k] == b'-';
            k += 1;
        }
        let mut e: i64 = 0;
        let start = k;
        while k < b.len() && b[k].is_ascii_digit() {
            e = (e * 10 + i64::from(b[k] - b'0')).min(1 << 40);
            k += 1;
        }
        if k > start {
            exp += if eneg { -e } else { e };
        }
    }
    if mant == 0 {
        return Some(0.0);
    }
    if sticky {
        // More than 120 significant bits: the dropped digits only matter as
        // a sticky bit far below the 53 kept bits.
        mant = (mant << 1) | 1;
        exp -= 1;
    }
    // Round mant * 2^exp to the precision available at its exponent.
    let n = 128 - i64::from(mant.leading_zeros());
    let lead = exp + n - 1;
    let prec = if lead >= -1022 { 53 } else { 53 - (-1022 - lead) };
    let shift = n - prec;
    let q: u128 = if shift <= 0 {
        mant
    } else if shift > 127 {
        0
    } else {
        let q = mant >> shift;
        let rem = mant & ((1u128 << shift) - 1);
        let half = 1u128 << (shift - 1);
        if rem > half || (rem == half && q & 1 == 1) {
            q + 1
        } else {
            q
        }
    };
    let scale = exp + shift.max(0);
    let qf = q as f64; // q < 2^54: exact
    // Split the scaling so that every intermediate product is exact (or
    // overflows to infinity, as strtod does).
    Some(if scale < -1022 {
        qf * pow2(-1022) * pow2(scale + 1022)
    } else if scale > 1023 {
        qf * pow2(1023) * pow2((scale - 1023).min(1100))
    } else {
        qf * pow2(scale)
    })
}

/// C `atof` (`strtod(s, NULL)`): skips white space and converts the longest
/// prefix that forms a floating-point number (`[sign] digits [. digits]
/// [e [sign] digits]`, the hexadecimal form `[sign] 0x hexdigits [.
/// hexdigits] [p [sign] digits]`, or `inf`, `infinity`, `nan`). Returns 0.0
/// if there is no such prefix.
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
    if let Some(v) = hex_float(&b[i..]) {
        return if neg { -v } else { v };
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

    /// Hexadecimal floats, with the values glibc's atof gives (recorded with
    /// a C program printing `%a`).
    #[test]
    fn atof_hex_like_glibc() {
        let h = |s: &str| f64::from_bits(u64::from_str_radix(s, 16).unwrap());
        assert_eq!(atof("0x1.8p0"), 1.5);
        assert_eq!(atof("0x1p-2"), 0.25);
        assert_eq!(atof("0x"), 0.0);
        assert_eq!(atof("0xg"), 0.0);
        assert_eq!(atof("-0x10"), -16.0);
        assert_eq!(atof("0x1p"), 1.0);
        assert_eq!(atof(" 0X.8"), 0.5);
        assert_eq!(atof("0x1p-1074"), h("1"));
        assert_eq!(atof("0x1p-1075"), 0.0);
        assert_eq!(atof("0x3p-1076"), h("1"));
        assert_eq!(atof("0x1p1024"), f64::INFINITY);
        assert_eq!(atof("0x1.fffffffffffff8p0"), 2.0);
        assert_eq!(atof("0x1.fffffffffffff7p0"), h("3fffffffffffffff"));
        assert_eq!(atof("0x1.00000000000008p0"), 1.0);
        assert_eq!(atof("0x1.000000000000081p0"), h("3ff0000000000001"));
        assert_eq!(atof("0x0.00000000000000000000000000000000000000001p0"), 2f64.powi(-164));
        assert_eq!(atof("0x123456789abcdef0123456789abcdef0123p-100"), h("42323456789abcdf"));
        assert_eq!(atof("0x1.8p-1070"), h("18"));
        assert_eq!(atof("0x1.4p-1074"), h("1"));
        assert_eq!(atof("0x1.8000000000001p-1074"), h("2"));
        assert_eq!(atof("0xffp+"), 255.0);
        assert_eq!(atof("0x1P+3x"), 8.0);
        assert_eq!(atof("0x.p1"), 0.0);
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
