//! Port of `util/cstringstream.c`: a simple extensible string buffer (used by
//! `cuddExport.c` for `Cudd_FactoredFormString`).
//!
//! C passes a possibly-NULL handle and returns `-1` on errors. Here the handle
//! is a value, so only the index checks remain; out-parameters become return
//! values.

use super::cfmt;

/// Simple extensible string buffer (`cstringstream`).
///
/// As in C the buffer keeps its allocated bytes (`capacity`) apart from the
/// bytes in use: shrinking (or `clear`) and growing again within the
/// capacity brings the old bytes back. Bytes beyond the old capacity are 0
/// here (uninitialised in C).
#[doc(alias = "cstringstream", alias = "_cstringstream")]
#[derive(Clone, Debug, Default)]
pub struct CStringStream {
    /// The allocated bytes (`capacity` = `data.len()`).
    data: Vec<u8>,
    /// Bytes in use (`inUse`).
    in_use: usize,
}

impl PartialEq for CStringStream {
    /// Equal contents (the bytes in use).
    fn eq(&self, other: &Self) -> bool {
        self.data[..self.in_use] == other.data[..other.in_use]
    }
}

impl Eq for CStringStream {}

impl CStringStream {
    /// Returns a new, empty string stream.
    #[doc(alias = "newStringStream")]
    pub fn new() -> Self {
        /* capacity = 1: parsimonious */
        CStringStream { data: vec![0; 1], in_use: 0 }
    }

    /// Clears the contents of a string stream (returns 0). The allocated
    /// bytes are kept.
    #[doc(alias = "clearStringStream")]
    pub fn clear(&mut self) -> i32 {
        self.in_use = 0;
        0
    }

    /// Copies a string stream. As C's `strncpy`, the copy stops at the first
    /// NUL byte and fills the rest of the bytes in use with 0.
    #[doc(alias = "copyStringStream")]
    pub fn copy(&self) -> Self {
        let mut dest = CStringStream::new();
        dest.resize(self.in_use);
        let src = &self.data[..self.in_use];
        let n = src.iter().position(|&c| c == 0).unwrap_or(src.len());
        dest.data[..n].copy_from_slice(&src[..n]);
        dest.data[n..self.in_use].fill(0);
        dest
    }

    /// Changes the size of a string stream (returns 0). Growing beyond the
    /// capacity at least doubles it.
    #[doc(alias = "resizeStringStream")]
    pub fn resize(&mut self, new_size: usize) -> i32 {
        if new_size > self.data.len() {
            /* To avoid too many calls to realloc, we choose the larger of
             * twice the current size and the new requested size. */
            let new_capacity = std::cmp::max(2 * self.data.len(), new_size);
            self.data.resize(new_capacity, 0);
        }
        self.in_use = new_size;
        0
    }

    /// Returns the number of characters in the stream.
    #[doc(alias = "sizeStringStream")]
    pub fn size(&self) -> usize {
        self.in_use
    }

    /// Returns the character at `index`, or `None` if out of range.
    #[doc(alias = "getStringStream")]
    pub fn get(&self, index: usize) -> Option<u8> {
        self.data[..self.in_use].get(index).copied()
    }

    /// Appends a character (returns 0).
    #[doc(alias = "appendCharStringStream")]
    pub fn append_char(&mut self, c: u8) -> i32 {
        self.resize(self.in_use + 1);
        self.data[self.in_use - 1] = c;
        0
    }

    /// Appends a string (returns 0). As in C (`strlen`), only the bytes
    /// before the first NUL are appended.
    #[doc(alias = "appendStringStringStream")]
    pub fn append_string(&mut self, s: &str) -> i32 {
        let b = s.as_bytes();
        let b = &b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())];
        let start = self.in_use;
        self.resize(start + b.len());
        self.data[start..start + b.len()].copy_from_slice(b);
        0
    }

    /// Appends an `int` (`%d`).
    #[doc(alias = "appendIntStringStream")]
    pub fn append_int(&mut self, d: i32) -> i32 {
        self.append_string(&d.to_string())
    }

    /// Appends an `unsigned` (`%u`).
    #[doc(alias = "appendUnsignedStringStream")]
    pub fn append_unsigned(&mut self, u: u32) -> i32 {
        self.append_string(&u.to_string())
    }

    /// Appends a `long` (`%ld`).
    #[doc(alias = "appendLongStringStream")]
    pub fn append_long(&mut self, ld: i64) -> i32 {
        self.append_string(&ld.to_string())
    }

    /// Appends an `unsigned long` (`%lu`).
    #[doc(alias = "appendUnsignedLongStringStream")]
    pub fn append_unsigned_long(&mut self, lu: u64) -> i32 {
        self.append_string(&lu.to_string())
    }

    /// Appends a `double` (`%g`).
    #[doc(alias = "appendDoubleStringStream")]
    pub fn append_double(&mut self, g: f64) -> i32 {
        self.append_string(&cfmt::fmt_g6(g))
    }

    /// Sets the character at `index`; returns -1 if out of range.
    #[doc(alias = "putStringStream")]
    pub fn put(&mut self, index: usize, c: u8) -> i32 {
        if index >= self.in_use {
            return -1;
        }
        self.data[index] = c;
        0
    }

    /// Returns the contents as a string. As C's result is a C string, it
    /// ends at the first NUL byte; bytes that are not UTF-8 are replaced
    /// (C returns them unchanged).
    #[doc(alias = "stringFromStringStream")]
    pub fn string(&self) -> String {
        let b = &self.data[..self.in_use];
        let b = &b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())];
        String::from_utf8_lossy(b).into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream() {
        let mut ss = CStringStream::new();
        ss.append_string("x");
        ss.append_int(-3);
        ss.append_char(b'+');
        ss.append_double(0.5);
        ss.append_unsigned_long(7);
        assert_eq!(ss.string(), "x-3+0.57");
        assert_eq!(ss.put(0, b'y'), 0);
        assert_eq!(ss.put(100, b'y'), -1);
        assert_eq!(ss.get(0), Some(b'y'));
        assert_eq!(ss.size(), 8);
        let c = ss.copy();
        ss.clear();
        assert_eq!(ss.size(), 0);
        assert_eq!(c.string(), "y-3+0.57");
        // C keeps the allocated bytes: shrink, then grow within capacity.
        let mut t = CStringStream::new();
        t.append_string("abc");
        t.resize(1);
        t.resize(3);
        assert_eq!((t.get(1), t.get(2)), (Some(b'b'), Some(b'c')));
        t.clear();
        t.resize(2);
        assert_eq!(t.get(1), Some(b'b'));
        // strncpy in copy and the C string in string().
        let mut u = CStringStream::new();
        u.append_string("ab");
        u.append_char(0);
        u.append_string("cd");
        assert_eq!(u.size(), 5);
        assert_eq!(u.string(), "ab");
        let v = u.copy();
        assert_eq!((v.size(), v.get(3)), (5, Some(0)));
    }
}
