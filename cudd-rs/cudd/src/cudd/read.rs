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
    fn scan_number(&mut self, width: usize, float: bool) -> Vec<u8> {
        let mut s: Vec<u8> = Vec::new();
        let mut seen_digit = false;
        let mut seen_dot = false;
        let mut seen_exp = false;
        while s.len() < width {
            let c = match self.peek() {
                Some(c) => c,
                None => break,
            };
            let ok = if (c == b'+' || c == b'-') && (s.is_empty() || (float && matches!(s.last(), Some(b'e' | b'E'))))
            {
                true
            } else if c.is_ascii_digit() {
                seen_digit = true;
                true
            } else if float && c == b'.' && !seen_dot && !seen_exp {
                seen_dot = true;
                true
            } else if float && (c == b'e' || c == b'E') && seen_digit && !seen_exp {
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

/// Parses the text accepted by `%lf` (strtod syntax, decimal subset).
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
    } else {
        /* Drop a dangling exponent marker ("1e", "1e+"): glibc fails the
        ** conversion in that case. */
        if body.ends_with('e') || body.ends_with("e+") || body.ends_with("e-") {
            return None;
        }
        if body == "." || body.is_empty() {
            return None;
        }
        body.parse::<f64>().ok()?
    };
    Some(if neg { -v } else { v })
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
