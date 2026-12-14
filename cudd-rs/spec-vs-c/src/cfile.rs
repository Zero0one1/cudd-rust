//! In-memory C `FILE *` streams (glibc `fopencookie`), so that C functions that write to or
//! read from a `FILE *` can be checked without touching the file system. Unlike
//! `open_memstream`, the stream supports seeking back and overwriting (dddmp's CNF store
//! rewrites its header that way) without truncating what follows.

use std::io::{Cursor, Read, Seek, SeekFrom, Write};
use std::os::raw::{c_char, c_int, c_void};

type ReadFn = unsafe extern "C" fn(*mut c_void, *mut c_char, usize) -> isize;
type WriteFn = unsafe extern "C" fn(*mut c_void, *const c_char, usize) -> isize;
type SeekFn = unsafe extern "C" fn(*mut c_void, *mut i64, c_int) -> c_int;
type CloseFn = unsafe extern "C" fn(*mut c_void) -> c_int;

/// `cookie_io_functions_t` (glibc).
#[repr(C)]
struct CookieIoFunctions {
    read: Option<ReadFn>,
    write: Option<WriteFn>,
    seek: Option<SeekFn>,
    close: Option<CloseFn>,
}

extern "C" {
    fn fopencookie(cookie: *mut c_void, mode: *const c_char, funcs: CookieIoFunctions) -> *mut c_void;
    fn fflush(f: *mut c_void) -> c_int;
    fn fclose(f: *mut c_void) -> c_int;
}

unsafe extern "C" fn cookie_read(c: *mut c_void, buf: *mut c_char, size: usize) -> isize {
    // SAFETY: `c` is the cursor owned by the `MemFile`; `buf` has `size` bytes.
    let cur = unsafe { &mut *(c as *mut Cursor<Vec<u8>>) };
    let out = unsafe { std::slice::from_raw_parts_mut(buf as *mut u8, size) };
    cur.read(out).map(|k| k as isize).unwrap_or(-1)
}

unsafe extern "C" fn cookie_write(c: *mut c_void, buf: *const c_char, size: usize) -> isize {
    // SAFETY: as above.
    let cur = unsafe { &mut *(c as *mut Cursor<Vec<u8>>) };
    let inp = unsafe { std::slice::from_raw_parts(buf as *const u8, size) };
    cur.write(inp).map(|k| k as isize).unwrap_or(-1)
}

unsafe extern "C" fn cookie_seek(c: *mut c_void, off: *mut i64, whence: c_int) -> c_int {
    // SAFETY: as above; `off` is a valid pointer supplied by glibc.
    let cur = unsafe { &mut *(c as *mut Cursor<Vec<u8>>) };
    let o = unsafe { *off };
    let pos = match whence {
        0 => SeekFrom::Start(o.max(0) as u64),
        1 => SeekFrom::Current(o),
        _ => SeekFrom::End(o),
    };
    match cur.seek(pos) {
        Ok(p) => {
            // SAFETY: as above.
            unsafe { *off = p as i64 };
            0
        }
        Err(_) => -1,
    }
}

unsafe extern "C" fn cookie_close(_c: *mut c_void) -> c_int {
    0
}

/// A C `FILE *` backed by a growable byte buffer.
pub struct MemFile {
    /// The `FILE *` (opaque).
    pub fp: *mut c_void,
    cur: *mut Cursor<Vec<u8>>,
}

impl MemFile {
    fn open(data: Vec<u8>, mode: &std::ffi::CStr) -> MemFile {
        let cur = Box::into_raw(Box::new(Cursor::new(data)));
        let funcs = CookieIoFunctions {
            read: Some(cookie_read),
            write: Some(cookie_write),
            seek: Some(cookie_seek),
            close: Some(cookie_close),
        };
        // SAFETY: `cur` stays valid until Drop, after fclose.
        let fp = unsafe { fopencookie(cur as *mut c_void, mode.as_ptr(), funcs) };
        assert!(!fp.is_null(), "fopencookie failed");
        MemFile { fp, cur }
    }
    /// An empty stream open for writing (and reading back).
    pub fn writer() -> MemFile {
        MemFile::open(Vec::new(), c"w+")
    }
    /// A stream that reads `data`.
    pub fn reader(data: &[u8]) -> MemFile {
        MemFile::open(data.to_vec(), c"r")
    }
    /// Everything written so far.
    pub fn contents(&self) -> Vec<u8> {
        // SAFETY: valid stream; the cursor is only touched by the stream's callbacks, which
        // do not run concurrently with this read.
        unsafe {
            fflush(self.fp);
            (*self.cur).get_ref().clone()
        }
    }
    /// Everything written so far, as text (lossy).
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.contents()).into_owned()
    }
}

impl Drop for MemFile {
    fn drop(&mut self) {
        // SAFETY: the stream is closed once, then its cursor is freed.
        unsafe {
            fclose(self.fp);
            drop(Box::from_raw(self.cur));
        }
    }
}
