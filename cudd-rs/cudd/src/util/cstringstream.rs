//! Port of `util/cstringstream.c`: a simple extensible string buffer (used by
//! `cuddExport.c` for `Cudd_FactoredFormString`).
//!
//! C passes a possibly-NULL handle and returns `-1` on errors. Here the handle
//! is a value, so only the index checks remain; out-parameters become return
//! values.

use super::cfmt;

/// Simple extensible string buffer (`cstringstream`).
#[doc(alias = "cstringstream", alias = "_cstringstream")]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CStringStream {
    data: Vec<u8>,
}

impl CStringStream {
    /// Returns a new, empty string stream.
    #[doc(alias = "newStringStream")]
    pub fn new() -> Self {
        CStringStream { data: Vec::with_capacity(1) }
    }

    /// Clears the contents of a string stream (returns 0).
    #[doc(alias = "clearStringStream")]
    pub fn clear(&mut self) -> i32 {
        self.data.clear();
        0
    }

    /// Copies a string stream.
    #[doc(alias = "copyStringStream")]
    pub fn copy(&self) -> Self {
        self.clone()
    }

    /// Changes the size of a string stream. New bytes are 0 (C leaves them
    /// uninitialised).
    #[doc(alias = "resizeStringStream")]
    pub fn resize(&mut self, new_size: usize) -> i32 {
        self.data.resize(new_size, 0);
        0
    }

    /// Returns the number of characters in the stream.
    #[doc(alias = "sizeStringStream")]
    pub fn size(&self) -> usize {
        self.data.len()
    }

    /// Returns the character at `index`, or `None` if out of range.
    #[doc(alias = "getStringStream")]
    pub fn get(&self, index: usize) -> Option<u8> {
        self.data.get(index).copied()
    }

    /// Appends a character (returns 0).
    #[doc(alias = "appendCharStringStream")]
    pub fn append_char(&mut self, c: u8) -> i32 {
        self.data.push(c);
        0
    }

    /// Appends a string (returns 0).
    #[doc(alias = "appendStringStringStream")]
    pub fn append_string(&mut self, s: &str) -> i32 {
        self.data.extend_from_slice(s.as_bytes());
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
        match self.data.get_mut(index) {
            Some(slot) => {
                *slot = c;
                0
            }
            None => -1,
        }
    }

    /// Returns the contents as a string.
    #[doc(alias = "stringFromStringStream")]
    pub fn string(&self) -> String {
        String::from_utf8_lossy(&self.data).into_owned()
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
    }
}
