//! Emulation of the C standard I/O functions used by dddmp (glibc semantics).
//!
//! The loaders read with `fscanf("%s")`, `fscanf("%d")`, `fgets`, `fread` of
//! single bytes and test `feof`. [`DddmpFile`] reproduces these functions on
//! an in-memory copy of the input, including the end-of-file indicator
//! (which C sets whenever a read attempt hits the end of the input), so the
//! control flow of the C loaders (e.g. the `feof` checks between nodes) is
//! preserved. The stores write through `std::io::Write`; [`fputs_ret`]
//! returns what `fprintf` returns.

use std::io::{Read, Write};

use super::EOF;

/// An input file for the dddmp loaders (the C `FILE *` opened for reading).
///
/// The content is read into memory when the file is opened; the read
/// position and the end-of-file indicator then behave as with C stdio, so a
/// file can hold several DDs that are loaded one after the other.
#[derive(Clone, Debug)]
pub struct DddmpFile {
    buf: Vec<u8>,
    pos: usize,
    eof: bool,
}

/// A value produced by [`DddmpFile::fscanf`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ScanVal {
    Int(i32),
    Str(String),
}

impl ScanVal {
    pub(crate) fn int(&self) -> i32 {
        match self {
            ScanVal::Int(v) => *v,
            ScanVal::Str(_) => panic!("fscanf: %d expected"),
        }
    }
    pub(crate) fn into_string(self) -> String {
        match self {
            ScanVal::Str(s) => s,
            ScanVal::Int(_) => panic!("fscanf: %s expected"),
        }
    }
}

/// `isspace` in the C locale.
#[inline]
pub(crate) fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

impl DddmpFile {
    /// `fopen(name, "r")`: returns `None` if the file cannot be read.
    pub fn open(name: &str) -> Option<DddmpFile> {
        std::fs::read(name).ok().map(DddmpFile::from_bytes)
    }

    /// A file whose content is `bytes`, positioned at the start.
    pub fn from_bytes(bytes: Vec<u8>) -> DddmpFile {
        DddmpFile { buf: bytes, pos: 0, eof: false }
    }

    /// Reads everything from `r` and returns it as a file.
    pub fn from_reader(mut r: impl Read) -> std::io::Result<DddmpFile> {
        let mut v = Vec::new();
        r.read_to_end(&mut v)?;
        Ok(DddmpFile::from_bytes(v))
    }

    /// Current read position (`ftell`).
    pub fn position(&self) -> usize {
        self.pos
    }

    /// `feof`: true once a read attempt has hit the end of the input.
    pub fn feof(&self) -> bool {
        self.eof
    }

    /// `getc`.
    #[inline]
    fn getc(&mut self) -> Option<u8> {
        if self.pos < self.buf.len() {
            let c = self.buf[self.pos];
            self.pos += 1;
            Some(c)
        } else {
            self.eof = true;
            None
        }
    }

    /// `ungetc` of the character just read.
    #[inline]
    fn ungetc(&mut self) {
        self.pos -= 1;
    }

    /// Skips white space (a white-space directive of `fscanf`).
    fn skip_space(&mut self) {
        while let Some(c) = self.getc() {
            if !is_space(c) {
                self.ungetc();
                return;
            }
        }
    }

    /// `fread(&c, 1, 1, fp)`: one byte, or `None` at end of file.
    pub(crate) fn fread_byte(&mut self) -> Option<u8> {
        self.getc()
    }

    /// `fgets(buf, n, fp)`: reads at most `n - 1` bytes, stopping after a
    /// newline. Returns `None` (C `NULL`) if end of file occurs before any
    /// byte is read.
    pub(crate) fn fgets(&mut self, n: usize) -> Option<String> {
        let mut v = Vec::new();
        while v.len() + 1 < n {
            match self.getc() {
                Some(c) => {
                    v.push(c);
                    if c == b'\n' {
                        break;
                    }
                }
                None => break,
            }
        }
        if v.is_empty() && n > 1 {
            return None;
        }
        Some(String::from_utf8_lossy(&v).into_owned())
    }

    /// `fscanf(fp, fmt, ...)` for formats made of white space, ordinary
    /// characters and the conversions `%d`, `%s`, `%*d`, `%*s`.
    ///
    /// Returns the C return value (number of assignments, or `EOF` if an
    /// input failure occurs before the first assignment) and the assigned
    /// values in order.
    pub(crate) fn fscanf(&mut self, fmt: &str) -> (i32, Vec<ScanVal>) {
        let f = fmt.as_bytes();
        let mut out = Vec::new();
        let mut done: i32 = 0;
        let input_error = |done: i32| if done == 0 { EOF } else { done };
        let mut i = 0;
        while i < f.len() {
            let fc = f[i];
            if is_space(fc) {
                self.skip_space();
                i += 1;
                continue;
            }
            if fc != b'%' {
                match self.getc() {
                    Some(c) if c == fc => {
                        i += 1;
                        continue;
                    }
                    Some(_) => {
                        self.ungetc();
                        return (done, out);
                    }
                    None => return (input_error(done), out),
                }
            }
            i += 1;
            let suppress = f[i] == b'*';
            if suppress {
                i += 1;
            }
            let conv = f[i];
            i += 1;
            /* %d and %s skip leading white space. */
            self.skip_space();
            let mut c = match self.getc() {
                Some(c) => c,
                None => return (input_error(done), out),
            };
            match conv {
                b'd' => {
                    let mut neg = false;
                    let mut have_sign = false;
                    let mut cur = Some(c);
                    if c == b'-' || c == b'+' {
                        neg = c == b'-';
                        have_sign = true;
                        cur = self.getc();
                    }
                    let _ = have_sign;
                    let mut ndig = 0;
                    let mut val: i128 = 0;
                    while let Some(d) = cur {
                        if d.is_ascii_digit() {
                            ndig += 1;
                            if val <= i64::MAX as i128 + 1 {
                                val = val * 10 + (d - b'0') as i128;
                            }
                            cur = self.getc();
                        } else {
                            break;
                        }
                    }
                    if cur.is_some() {
                        self.ungetc();
                    }
                    if ndig == 0 {
                        /* Matching failure. */
                        return (done, out);
                    }
                    /* strtol saturates to a long, which is then stored in an int. */
                    let v = if neg { -val } else { val };
                    let l = v.clamp(i64::MIN as i128, i64::MAX as i128) as i64;
                    if !suppress {
                        out.push(ScanVal::Int(l as i32));
                        done += 1;
                    }
                }
                b's' => {
                    let mut v = Vec::new();
                    loop {
                        if is_space(c) {
                            self.ungetc();
                            break;
                        }
                        v.push(c);
                        match self.getc() {
                            Some(n) => c = n,
                            None => break,
                        }
                    }
                    if !suppress {
                        out.push(ScanVal::Str(String::from_utf8_lossy(&v).into_owned()));
                        done += 1;
                    }
                }
                _ => panic!("fscanf: unsupported conversion"),
            }
        }
        (done, out)
    }

    /// `fscanf(fp, "%s", buf)`: the token, or `None` for `EOF`.
    pub(crate) fn scan_str(&mut self) -> Option<String> {
        let (r, mut v) = self.fscanf("%s");
        if r == EOF {
            None
        } else {
            Some(v.remove(0).into_string())
        }
    }

    /// `fscanf(fp, "%d", &x)`: returns the C return value and the value
    /// (`None` unless the return value is 1).
    pub(crate) fn scan_int(&mut self) -> (i32, Option<i32>) {
        let (r, v) = self.fscanf("%d");
        (r, v.first().map(|x| x.int()))
    }
}

/// Writes `s` and returns what `fprintf` returns: the number of bytes
/// written, or `EOF` on error.
pub(crate) fn fputs_ret(fp: &mut dyn Write, s: &str) -> i32 {
    match fp.write_all(s.as_bytes()) {
        Ok(()) => s.len() as i32,
        Err(_) => EOF,
    }
}

/// `fopen(fname, "w")`: `None` if `fname` is `NULL` or cannot be created.
pub(crate) fn fopen_w(fname: Option<&str>) -> Option<std::io::BufWriter<std::fs::File>> {
    let name = fname?;
    std::fs::File::create(name).ok().map(std::io::BufWriter::new)
}

/// `fclose` of a file opened with [`fopen_w`].
pub(crate) fn fclose_w(mut fp: std::io::BufWriter<std::fs::File>) {
    let _ = fp.flush();
}

/// C `atoi` (glibc: `(int) strtol(s, NULL, 10)`).
pub(crate) fn c_atoi(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && is_space(b[i]) {
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        neg = b[i] == b'-';
        i += 1;
    }
    let mut val: i128 = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        if val <= i64::MAX as i128 + 1 {
            val = val * 10 + (b[i] - b'0') as i128;
        }
        i += 1;
    }
    let v = if neg { -val } else { val };
    v.clamp(i64::MIN as i128, i64::MAX as i128) as i64 as i32
}

/// C `atof` (`strtod(s, NULL)`) for decimal numbers, `inf`, `infinity` and
/// `nan` (case-insensitive). Hexadecimal floating constants are not
/// recognized (dddmp never writes them).
pub(crate) fn c_atof(s: &str) -> f64 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && is_space(b[i]) {
        i += 1;
    }
    let start = i;
    let mut neg = false;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        neg = b[i] == b'-';
        i += 1;
    }
    let rest = &s[i..];
    let lower = rest.to_ascii_lowercase();
    if lower.starts_with("inf") {
        return if neg { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    if lower.starts_with("nan") {
        return if neg { -f64::NAN } else { f64::NAN };
    }
    let mut j = i;
    let mut ndig = 0;
    while j < b.len() && b[j].is_ascii_digit() {
        j += 1;
        ndig += 1;
    }
    if j < b.len() && b[j] == b'.' {
        j += 1;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
            ndig += 1;
        }
    }
    if ndig == 0 {
        return 0.0;
    }
    if j < b.len() && (b[j] == b'e' || b[j] == b'E') {
        let mut k = j + 1;
        if k < b.len() && (b[k] == b'-' || b[k] == b'+') {
            k += 1;
        }
        if k < b.len() && b[k].is_ascii_digit() {
            while k < b.len() && b[k].is_ascii_digit() {
                k += 1;
            }
            j = k;
        }
    }
    s[start..j].parse::<f64>().unwrap_or(0.0)
}

/// C `printf("%g", v)` (precision 6, glibc output for infinities and NaN).
pub(crate) fn c_fmt_g(v: f64) -> String {
    if v.is_nan() {
        return if v.is_sign_negative() { "-nan".to_string() } else { "nan".to_string() };
    }
    if v.is_infinite() {
        return if v < 0.0 { "-inf".to_string() } else { "inf".to_string() };
    }
    const P: i32 = 6;
    /* Exponent X of the %e conversion with precision P - 1. */
    let e = format!("{:.*e}", (P - 1) as usize, v);
    let epos = e.find('e').unwrap();
    let x: i32 = e[epos + 1..].parse().unwrap();
    let mut s;
    if P > x && x >= -4 {
        s = format!("{:.*}", (P - 1 - x) as usize, v);
        if s.contains('.') {
            while s.ends_with('0') {
                s.pop();
            }
            if s.ends_with('.') {
                s.pop();
            }
        }
    } else {
        let mut m = e[..epos].to_string();
        if m.contains('.') {
            while m.ends_with('0') {
                m.pop();
            }
            if m.ends_with('.') {
                m.pop();
            }
        }
        let sign = if x < 0 { '-' } else { '+' };
        s = format!("{}e{}{:02}", m, sign, x.abs());
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fmt_g_matches_c() {
        assert_eq!(c_fmt_g(0.0), "0");
        assert_eq!(c_fmt_g(-0.0), "-0");
        assert_eq!(c_fmt_g(1.0), "1");
        assert_eq!(c_fmt_g(0.5), "0.5");
        assert_eq!(c_fmt_g(100000.0), "100000");
        assert_eq!(c_fmt_g(1000000.0), "1e+06");
        assert_eq!(c_fmt_g(1234567.0), "1.23457e+06");
        assert_eq!(c_fmt_g(0.0001), "0.0001");
        assert_eq!(c_fmt_g(0.00001), "1e-05");
        assert_eq!(c_fmt_g(3.14159265), "3.14159");
        assert_eq!(c_fmt_g(1e100), "1e+100");
        assert_eq!(c_fmt_g(f64::INFINITY), "inf");
        assert_eq!(c_fmt_g(f64::NEG_INFINITY), "-inf");
        assert_eq!(c_fmt_g(999999.5), "1e+06");
    }

    #[test]
    fn fscanf_semantics() {
        let mut f = DddmpFile::from_bytes(b"  12 abc -7\n.x".to_vec());
        assert_eq!(f.scan_int(), (1, Some(12)));
        assert_eq!(f.scan_str().as_deref(), Some("abc"));
        assert_eq!(f.scan_int(), (1, Some(-7)));
        assert_eq!(f.scan_int(), (0, None));
        assert!(!f.feof());
        assert_eq!(f.scan_str().as_deref(), Some(".x"));
        assert!(f.feof());
        assert_eq!(f.scan_str(), None);
        let mut g = DddmpFile::from_bytes(b"1 T 1 0 0\n2 x".to_vec());
        let (r, v) = g.fscanf("%d %*s %s %d %d\n");
        assert_eq!(r, 4);
        assert_eq!(v, vec![ScanVal::Int(1), ScanVal::Str("1".into()), ScanVal::Int(0), ScanVal::Int(0)]);
        let (r, _) = g.fscanf("%d %*s %s %d %d\n");
        assert_eq!(r, 1);
        assert!(g.feof());
        assert_eq!(c_atoi(" -12x"), -12);
        assert_eq!(c_atof("2.5e3z"), 2500.0);
        assert_eq!(c_atof("-inf"), f64::NEG_INFINITY);
    }
}
