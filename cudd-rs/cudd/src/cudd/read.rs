//! Functions to read in a matrix (port of `cuddRead.c`: `Cudd_addRead` and
//! `Cudd_bddRead`), plus a small emulation of C `fscanf` used by this file
//! and by `cuddHarwell.c`.

use std::io::BufRead;

use super::add_apply::DdAop;
use super::cudd_int::*;

/// `EOF`.
pub(crate) const EOF: i32 = -1;

/// A value converted by [`CFile::scanf`].
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ScanVal {
    /// `%d`.
    Int(i32),
    /// `%lf`.
    Float(f64),
    /// `%s` and `%c` (the bytes read, without a terminator).
    Str(Vec<u8>),
}

impl ScanVal {
    pub(crate) fn int(&self) -> i32 {
        match self {
            ScanVal::Int(i) => *i,
            _ => panic!("ScanVal: not an int"),
        }
    }
    pub(crate) fn float(&self) -> f64 {
        match self {
            ScanVal::Float(f) => *f,
            _ => panic!("ScanVal: not a float"),
        }
    }
    pub(crate) fn bytes(&self) -> &[u8] {
        match self {
            ScanVal::Str(s) => s,
            _ => panic!("ScanVal: not a string"),
        }
    }
}

/// A C `FILE *` opened for reading, with the subset of `fscanf` semantics
/// (glibc) used by the CUDD readers: directives `%d`, `%lf`, `%Ns`, `%Nc`,
/// assignment suppression `%*`, whitespace and ordinary characters.
pub struct CFile<'a> {
    r: &'a mut dyn BufRead,
    eof: bool,
}

/// `isspace` in the C locale.
fn c_isspace(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r')
}

impl<'a> CFile<'a> {
    /// Wraps a reader.
    pub fn new(r: &'a mut dyn BufRead) -> CFile<'a> {
        CFile { r, eof: false }
    }

    /// `feof(fp)`: true once a read attempt has hit the end of the input.
    pub fn feof(&self) -> bool {
        self.eof
    }

    fn peek(&mut self) -> Option<u8> {
        match self.r.fill_buf() {
            Ok(buf) if !buf.is_empty() => Some(buf[0]),
            _ => {
                self.eof = true;
                None
            }
        }
    }

    fn bump(&mut self) {
        self.r.consume(1);
    }

    /// Skips white space; returns false if the end of the input was hit.
    fn skip_ws(&mut self) -> bool {
        loop {
            match self.peek() {
                Some(c) if c_isspace(c) => self.bump(),
                Some(_) => return true,
                None => return false,
            }
        }
    }

    /// Reads the longest prefix accepted by `accept` (a state machine over
    /// the characters read so far), up to `width` characters.
    /// For `%lf` this follows glibc's scanner: a hexadecimal float
    /// (`0x1.8p1`) is accepted, and an exponent marker with no digits after
    /// it (`1e`, `1e+`, `0x1p`) is consumed (see `parse_c_double`).
    fn scan_number(&mut self, width: usize, float: bool) -> Vec<u8> {
        let mut s: Vec<u8> = Vec::new();
        let mut seen_digit = false;
        let mut seen_dot = false;
        let mut seen_exp = false;
        let mut hex = false;
        while s.len() < width {
            let c = match self.peek() {
                Some(c) => c,
                None => break,
            };
            let exp_marker: &[u8] = if hex { b"pP" } else { b"eE" };
            let ok = if (c == b'+' || c == b'-')
                && (s.is_empty() || (float && s.last().is_some_and(|l| exp_marker.contains(l))))
            {
                true
            } else if float && !hex && (c == b'x' || c == b'X') && matches!(&s[..], b"0" | b"+0" | b"-0") {
                hex = true;
                seen_digit = false;
                true
            } else if c.is_ascii_digit() || (hex && !seen_exp && c.is_ascii_hexdigit()) {
                seen_digit = true;
                true
            } else if float && c == b'.' && !seen_dot && !seen_exp {
                seen_dot = true;
                true
            } else if float && exp_marker.contains(&c) && seen_digit && !seen_exp {
                seen_exp = true;
                true
            } else {
                false
            };
            if !ok {
                break;
            }
            s.push(c);
            self.bump();
        }
        s
    }

    /// Reads "inf", "infinity" or "nan" (case-insensitive) after an optional
    /// sign, for `%lf`.
    fn scan_special(&mut self, mut s: Vec<u8>) -> Vec<u8> {
        for word in [&b"infinity"[..], &b"nan"[..]] {
            let first = self.peek().map(|c| c.to_ascii_lowercase());
            if first != Some(word[0]) {
                continue;
            }
            let mut k = 0;
            while k < word.len() {
                match self.peek() {
                    Some(c) if c.to_ascii_lowercase() == word[k] => {
                        s.push(c);
                        self.bump();
                        k += 1;
                    }
                    _ => break,
                }
            }
            return s;
        }
        s
    }

    /// `fscanf(fp, fmt, ...)`. Returns the C return value (number of
    /// assigned conversions, or [`EOF`] on input failure before any
    /// assignment) and the converted values in order.
    pub(crate) fn scanf(&mut self, fmt: &str) -> (i32, Vec<ScanVal>) {
        let f = fmt.as_bytes();
        let mut vals = Vec::new();
        let mut done: i32 = 0;
        let mut i = 0;
        macro_rules! input_error {
            () => {
                return (if done == 0 { EOF } else { done }, vals)
            };
        }
        macro_rules! matching_error {
            () => {
                return (done, vals)
            };
        }
        while i < f.len() {
            let fc = f[i];
            if c_isspace(fc) {
                self.skip_ws();
                i += 1;
                continue;
            }
            if fc != b'%' {
                match self.peek() {
                    None => input_error!(),
                    Some(c) if c == fc => {
                        self.bump();
                        i += 1;
                        continue;
                    }
                    Some(_) => matching_error!(),
                }
            }
            i += 1;
            let mut suppress = false;
            if f[i] == b'*' {
                suppress = true;
                i += 1;
            }
            let mut width: usize = 0;
            while f[i].is_ascii_digit() {
                width = width * 10 + (f[i] - b'0') as usize;
                i += 1;
            }
            let mut long = false;
            if f[i] == b'l' {
                long = true;
                i += 1;
            }
            let conv = f[i];
            i += 1;
            match conv {
                b'c' => {
                    let w = if width == 0 { 1 } else { width };
                    let mut s = Vec::with_capacity(w);
                    while s.len() < w {
                        match self.peek() {
                            Some(c) => {
                                s.push(c);
                                self.bump();
                            }
                            None => break,
                        }
                    }
                    if s.len() < w {
                        input_error!();
                    }
                    if !suppress {
                        vals.push(ScanVal::Str(s));
                        done += 1;
                    }
                }
                b's' => {
                    if !self.skip_ws() {
                        input_error!();
                    }
                    let w = if width == 0 { usize::MAX } else { width };
                    let mut s = Vec::new();
                    while s.len() < w {
                        match self.peek() {
                            Some(c) if !c_isspace(c) => {
                                s.push(c);
                                self.bump();
                            }
                            _ => break,
                        }
                    }
                    if !suppress {
                        vals.push(ScanVal::Str(s));
                        done += 1;
                    }
                }
                b'd' => {
                    if !self.skip_ws() {
                        input_error!();
                    }
                    let w = if width == 0 { usize::MAX } else { width };
                    let s = self.scan_number(w, false);
                    let text = String::from_utf8_lossy(&s).to_string();
                    let digits = text.trim_start_matches(['+', '-']);
                    if digits.is_empty() {
                        matching_error!();
                    }
                    /* glibc converts with strtol and stores the low bits. */
                    let v: i64 = match text.parse::<i64>() {
                        Ok(v) => v,
                        Err(_) => {
                            if text.starts_with('-') {
                                i64::MIN
                            } else {
                                i64::MAX
                            }
                        }
                    };
                    if !suppress {
                        vals.push(ScanVal::Int(v as i32));
                        done += 1;
                    }
                }
                b'f' | b'e' | b'g' => {
                    let _ = long;
                    if !self.skip_ws() {
                        input_error!();
                    }
                    let w = if width == 0 { usize::MAX } else { width };
                    let mut s = self.scan_number(w, true);
                    let body: Vec<u8> = s.iter().copied().filter(|c| *c != b'+' && *c != b'-').collect();
                    if body.is_empty() {
                        s = self.scan_special(s);
                    }
                    let text = String::from_utf8_lossy(&s).to_string();
                    let v = match parse_c_double(&text) {
                        Some(v) => v,
                        None => matching_error!(),
                    };
                    if !suppress {
                        vals.push(ScanVal::Float(v));
                        done += 1;
                    }
                }
                _ => panic!("CFile::scanf: unsupported conversion %{}", conv as char),
            }
        }
        (done, vals)
    }
}

/// Parses the text accepted by `%lf` (strtod syntax: decimal, hexadecimal,
/// inf, nan).
fn parse_c_double(text: &str) -> Option<f64> {
    let t = text.to_ascii_lowercase();
    let (neg, body) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, &t[..]),
    };
    let v = if body == "inf" || body == "infinity" {
        f64::INFINITY
    } else if body == "nan" {
        f64::NAN
    } else if let Some(h) = body.strip_prefix("0x") {
        /* glibc consumes a dangling "p", "p+", "p-" and converts the
        ** number before it. */
        let h = h.trim_end_matches(['+', '-']).trim_end_matches('p');
        parse_hex_double(h)?
    } else {
        /* A dangling exponent marker ("1e", "1e+", "1.5e-"): glibc's
        ** scanner has consumed it and converts the number before it
        ** (fscanf of "1e" stores 1.0 and returns 1). */
        let body = body.trim_end_matches(['+', '-']).trim_end_matches('e');
        if body == "." || body.is_empty() {
            return None;
        }
        body.parse::<f64>().ok()?
    };
    Some(if neg { -v } else { v })
}

/// Hexadecimal float digits after "0x" (`h.hhhp[+-]d`), rounded to nearest
/// even like strtod. `None` if there is no hex digit.
fn parse_hex_double(h: &str) -> Option<f64> {
    let (mant, exp) = match h.split_once('p') {
        Some((m, e)) => (m, e),
        None => (h, ""),
    };
    let (int_part, frac_part) = mant.split_once('.').unwrap_or((mant, ""));
    if int_part.is_empty() && frac_part.is_empty() {
        /* glibc: "0x." converts to 0 (the leading "0" counts as a digit
        ** once a dot follows), "0x" alone is a matching failure. */
        return if mant.contains('.') { Some(0.0) } else { None };
    }
    // Significant bits in a u128 (the top 4 bits stay free), the bits that
    // do not fit folded into a sticky bit, and the binary exponent.
    let mut m: u128 = 0;
    let mut sticky = false;
    let mut e2: i64 = 0;
    for (k, c) in int_part.chars().chain(frac_part.chars()).enumerate() {
        let d = c.to_digit(16)? as u128;
        if m >> 120 == 0 {
            m = (m << 4) | d;
        } else {
            sticky |= d != 0;
            e2 += 4;
        }
        if k >= int_part.len() {
            e2 -= 4;
        }
    }
    if !exp.is_empty() {
        let e: i64 = exp.parse::<i64>().unwrap_or(if exp.starts_with('-') { -100_000 } else { 100_000 });
        e2 += e.clamp(-100_000, 100_000);
    }
    if m == 0 {
        return Some(0.0);
    }
    if sticky {
        m |= 1;
    }
    // Normalise to 64 significant bits (bit 63 set) with a sticky bit, then
    // round to the 53 bits of a double (fewer for subnormals) by hand.
    let lz = m.leading_zeros() as i64;
    let shift = 128 - 64 - lz; // > 0: drop bits
    let mut m64: u64;
    if shift > 0 {
        let dropped = m & ((1u128 << shift) - 1);
        m64 = (m >> shift) as u64;
        if dropped != 0 {
            m64 |= 1;
        }
        e2 += shift;
    } else {
        m64 = (m << (-shift)) as u64;
        e2 += shift;
    }
    // Value = m64 * 2^e2 with bit 63 of m64 set: unbiased exponent e2 + 63.
    let unbiased = e2 + 63;
    if unbiased > 1023 {
        return Some(f64::INFINITY);
    }
    // Number of mantissa bits kept: 53 for normals, fewer for subnormals.
    let keep = if unbiased >= -1022 { 53 } else { 53 - (-1022 - unbiased) };
    if keep <= 0 {
        // Below half the smallest subnormal (or exactly: rounds to even 0),
        // unless keep == 0 and above the halfway point.
        if keep == 0 && m64 > (1u64 << 63) {
            return Some(f64::from_bits(1));
        }
        return Some(0.0);
    }
    let drop = 64 - keep;
    let mut q = m64 >> drop;
    let rem = m64 & ((1u64 << drop) - 1);
    let half = 1u64 << (drop - 1);
    if rem > half || (rem == half && q & 1 == 1) {
        q += 1;
    }
    // q has `keep` bits (or keep + 1 after a carry); its value is
    // q * 2^(e2 + drop). Build it exactly: q fits in 54 bits.
    let scale = e2 + drop as i64;
    Some(ldexp(q as f64, scale))
}

/// `q * 2^e` for an integer-valued `q` below 2^54, exact whenever the result
/// is representable (scaled in steps so no intermediate overflows).
fn ldexp(q: f64, e: i64) -> f64 {
    let mut v = q;
    let mut e = e;
    while e > 1000 {
        v *= 2f64.powi(1000);
        e -= 1000;
    }
    while e < -1000 {
        // q has at most 54 significant bits and the final result was already
        // rounded to the subnormal grid, so these steps stay exact.
        v *= 2f64.powi(-1000);
        e += 1000;
    }
    v * 2f64.powi(e as i32)
}

impl DdManager {
    /// Port of `Cudd_addRead`: reads in a sparse matrix.
    ///
    /// Reads in a sparse matrix specified in a simple format. The first line
    /// of the input contains the numbers of rows and columns. The remaining
    /// lines contain the elements of the matrix, one per line. Given a
    /// background value (specified by the background field of the manager),
    /// only the values different from it are explicitly listed. Each
    /// foreground element is described by two integers, i.e., the row and
    /// column number, and a real number, i.e., the value.
    ///
    /// `Cudd_addRead` produces an ADD that depends on two sets of variables:
    /// x and y. The x variables (x\[0\] ... x\[nx-1\]) encode the row index
    /// and the y variables (y\[0\] ... y\[ny-1\]) encode the column index.
    /// x\[0\] and y\[0\] are the most significant bits in the indices. The
    /// index of x\[i\] is bx+i*sx, and the index of y\[i\] is by+i*sy.
    ///
    /// On input, nx and ny hold the numbers of row and column variables
    /// already in existence (the first `nx` entries of `x` and `xn`, and the
    /// first `ny` of `y` and `yn_`). On output, they hold the numbers of row
    /// and column variables actually used by the matrix; the vectors are
    /// extended as needed (C reallocates the arrays). m and n are set to the
    /// numbers of rows and columns of the matrix. The ADD for the sparse
    /// matrix is returned in `e`, and its reference count is > 0.
    ///
    /// Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "Cudd_addRead")]
    #[allow(clippy::too_many_arguments)]
    pub fn add_read(
        &mut self,
        fp: &mut CFile<'_>,
        e: &mut DdNode,
        x: &mut Vec<DdNode>,
        y: &mut Vec<DdNode>,
        xn: &mut Vec<DdNode>,
        yn_: &mut Vec<DdNode>,
        nx: &mut i32,
        ny: &mut i32,
        m: &mut i32,
        n: &mut i32,
        bx: i32,
        sx: i32,
        by: i32,
        sy: i32,
    ) -> i32 {
        let one = self.dd_one();
        let zero = self.dd_zero();

        let (err, vals) = fp.scanf("%d %d");
        if err == EOF {
            return 0;
        } else if err != 2 {
            return 0;
        }
        let mut u = vals[0].int();
        let mut v = vals[1].int();

        *m = u;
        /* Compute the number of x variables. */
        u = u.wrapping_sub(1); /* row and column numbers start from 0 (C wraps for INT_MIN) */
        let mut lnx = 0;
        while u > 0 {
            u >>= 1;
            lnx += 1;
        }
        /* Here we rely on the fact that REALLOC of a null pointer is
        ** translates to an ALLOC.
        */
        if lnx > *nx {
            x.resize(lnx as usize, DdNode::NULL);
            xn.resize(lnx as usize, DdNode::NULL);
        }

        *n = v;
        /* Compute the number of y variables. */
        v = v.wrapping_sub(1); /* row and column numbers start from 0 (C wraps for INT_MIN) */
        let mut lny = 0;
        while v > 0 {
            v >>= 1;
            lny += 1;
        }
        if lny > *ny {
            y.resize(lny as usize, DdNode::NULL);
            yn_.resize(lny as usize, DdNode::NULL);
        }

        /* Create all new variables. */
        let mut i = *nx;
        let mut nv = bx + (*nx) * sx;
        while i < lnx {
            if !self.read_make_var(nv, one, zero, &mut x[i as usize]) {
                return 0;
            }
            if !self.read_make_var(nv, zero, one, &mut xn[i as usize]) {
                return 0;
            }
            i += 1;
            nv += sx;
        }
        let mut i = *ny;
        let mut nv = by + (*ny) * sy;
        while i < lny {
            if !self.read_make_var(nv, one, zero, &mut y[i as usize]) {
                return 0;
            }
            if !self.read_make_var(nv, zero, one, &mut yn_[i as usize]) {
                return 0;
            }
            i += 1;
            nv += sy;
        }

        *nx = lnx;
        *ny = lny;

        *e = self.background; /* this call will never cause reordering */
        self.cudd_ref(*e);

        while !fp.feof() {
            let (err, vals) = fp.scanf("%d %d %lf");
            if err == EOF {
                break;
            } else if err != 3 {
                return 0;
            }
            let mut u = vals[0].int();
            let mut v = vals[1].int();
            let val = vals[2].float();
            if u >= *m || v >= *n || u < 0 || v < 0 {
                return 0;
            }

            let mut minterm1 = one;
            self.cudd_ref(minterm1);

            /* Build minterm1 corresponding to this arc */
            let mut i = lnx - 1;
            while i >= 0 {
                let w = if u & 1 != 0 {
                    self.add_apply(DdAop::Times, minterm1, x[i as usize])
                } else {
                    self.add_apply(DdAop::Times, minterm1, xn[i as usize])
                };
                let w = match w {
                    Some(w) => w,
                    None => {
                        self.recursive_deref(minterm1);
                        return 0;
                    }
                };
                self.cudd_ref(w);
                self.recursive_deref(minterm1);
                minterm1 = w;
                u >>= 1;
                i -= 1;
            }
            let mut i = lny - 1;
            while i >= 0 {
                let w = if v & 1 != 0 {
                    self.add_apply(DdAop::Times, minterm1, y[i as usize])
                } else {
                    self.add_apply(DdAop::Times, minterm1, yn_[i as usize])
                };
                let w = match w {
                    Some(w) => w,
                    None => {
                        self.recursive_deref(minterm1);
                        return 0;
                    }
                };
                self.cudd_ref(w);
                self.recursive_deref(minterm1);
                minterm1 = w;
                v >>= 1;
                i -= 1;
            }
            /* Create new constant node if necessary.
            ** This call will never cause reordering.
            */
            let ne_w = match self.cudd_unique_const(val) {
                Some(c) => c,
                None => {
                    self.recursive_deref(minterm1);
                    return 0;
                }
            };
            self.cudd_ref(ne_w);

            let w = match self.add_ite(minterm1, ne_w, *e) {
                Some(w) => w,
                None => {
                    self.recursive_deref(minterm1);
                    self.recursive_deref(ne_w);
                    return 0;
                }
            };
            self.cudd_ref(w);
            self.recursive_deref(minterm1);
            self.recursive_deref(ne_w);
            let old = *e;
            self.recursive_deref(old);
            *e = w;
        }
        1
    }

    /// The variable-creation loop body shared by `Cudd_addRead`,
    /// `Cudd_bddRead` and `Cudd_addHarwell`:
    /// `do { reordered = 0; v = cuddUniqueInter(dd, nv, t, e); } while
    /// (reordered == 1)`, the NULL check with the timeout handler, and
    /// `cuddRef`. Returns false on failure.
    pub(crate) fn read_make_var(&mut self, nv: i32, t: DdNode, e: DdNode, slot: &mut DdNode) -> bool {
        let mut r;
        loop {
            self.reordered = 0;
            r = self.cudd_unique_inter(nv, t, e);
            if self.reordered != 1 {
                break;
            }
        }
        match r {
            Some(v) => {
                *slot = v;
                self.cudd_ref(v);
                true
            }
            None => {
                *slot = DdNode::NULL;
                self.timeout_handler_check();
                false
            }
        }
    }

    /// Port of `Cudd_bddRead`: reads in a graph (without labels) given as
    /// a list of arcs.
    ///
    /// Reads in a graph (without labels) given as an adjacency matrix. The
    /// first line of the input contains the numbers of rows and columns of
    /// the adjacency matrix. The remaining lines contain the arcs of the
    /// graph, one per line. Each arc is described by two integers, i.e., the
    /// row and column number, or the indices of the two endpoints.
    /// `Cudd_bddRead` produces a BDD that depends on two sets of variables:
    /// x and y; see [`DdManager::add_read`] for their conventions. The BDD
    /// for the graph is returned in `e`, and its reference count is > 0.
    ///
    /// Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "Cudd_bddRead")]
    #[allow(clippy::too_many_arguments)]
    pub fn bdd_read(
        &mut self,
        fp: &mut CFile<'_>,
        e: &mut DdNode,
        x: &mut Vec<DdNode>,
        y: &mut Vec<DdNode>,
        nx: &mut i32,
        ny: &mut i32,
        m: &mut i32,
        n: &mut i32,
        bx: i32,
        sx: i32,
        by: i32,
        sy: i32,
    ) -> i32 {
        let one = self.dd_one();
        let zero = one.not();

        let (err, vals) = fp.scanf("%d %d");
        if err == EOF {
            return 0;
        } else if err != 2 {
            return 0;
        }
        let mut u = vals[0].int();
        let mut v = vals[1].int();

        *m = u;
        /* Compute the number of x variables. */
        u = u.wrapping_sub(1); /* row and column numbers start from 0 (C wraps for INT_MIN) */
        let mut lnx = 0;
        while u > 0 {
            u >>= 1;
            lnx += 1;
        }
        if lnx > *nx {
            x.resize(lnx as usize, DdNode::NULL);
        }

        *n = v;
        /* Compute the number of y variables. */
        v = v.wrapping_sub(1); /* row and column numbers start from 0 (C wraps for INT_MIN) */
        let mut lny = 0;
        while v > 0 {
            v >>= 1;
            lny += 1;
        }
        if lny > *ny {
            y.resize(lny as usize, DdNode::NULL);
        }

        /* Create all new variables. */
        let mut i = *nx;
        let mut nv = bx + (*nx) * sx;
        while i < lnx {
            if !self.read_make_var(nv, one, zero, &mut x[i as usize]) {
                return 0;
            }
            i += 1;
            nv += sx;
        }
        let mut i = *ny;
        let mut nv = by + (*ny) * sy;
        while i < lny {
            if !self.read_make_var(nv, one, zero, &mut y[i as usize]) {
                return 0;
            }
            i += 1;
            nv += sy;
        }

        *nx = lnx;
        *ny = lny;

        *e = zero; /* this call will never cause reordering */
        self.cudd_ref(*e);

        while !fp.feof() {
            let (err, vals) = fp.scanf("%d %d");
            if err == EOF {
                break;
            } else if err != 2 {
                return 0;
            }
            let mut u = vals[0].int();
            let mut v = vals[1].int();
            if u >= *m || v >= *n || u < 0 || v < 0 {
                return 0;
            }

            let mut minterm1 = one;
            self.cudd_ref(minterm1);

            /* Build minterm1 corresponding to this arc. */
            let mut i = lnx - 1;
            while i >= 0 {
                let xi = x[i as usize];
                let w = if u & 1 != 0 { self.bdd_and(minterm1, xi) } else { self.bdd_and(minterm1, xi.not()) };
                let w = match w {
                    Some(w) => w,
                    None => {
                        self.recursive_deref(minterm1);
                        return 0;
                    }
                };
                self.cudd_ref(w);
                self.recursive_deref(minterm1);
                minterm1 = w;
                u >>= 1;
                i -= 1;
            }
            let mut i = lny - 1;
            while i >= 0 {
                let yi = y[i as usize];
                let w = if v & 1 != 0 { self.bdd_and(minterm1, yi) } else { self.bdd_and(minterm1, yi.not()) };
                let w = match w {
                    Some(w) => w,
                    None => {
                        self.recursive_deref(minterm1);
                        return 0;
                    }
                };
                self.cudd_ref(w);
                self.recursive_deref(minterm1);
                minterm1 = w;
                v >>= 1;
                i -= 1;
            }

            let w = match self.bdd_and(minterm1.not(), e.not()) {
                Some(w) => w,
                None => {
                    self.recursive_deref(minterm1);
                    return 0;
                }
            };
            let w = w.not();
            self.cudd_ref(w);
            self.recursive_deref(minterm1);
            let old = *e;
            self.recursive_deref(old);
            *e = w;
        }
        1
    }
}
