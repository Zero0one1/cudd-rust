//! Port of `dddmpUtil.c`: string and integer array utilities.

use std::cmp::Ordering;
use std::io::Write;

use super::cstdio::DddmpFile;
use super::{fprintf, EOF};

/// Port of `QsortStrcmp`: string compare for sorting (`strcmp`).
#[doc(alias = "QsortStrcmp")]
pub(crate) fn qsort_strcmp(ps1: &str, ps2: &str) -> Ordering {
    ps1.as_bytes().cmp(ps2.as_bytes())
}

/// Port of `FindVarname`: performs binary search of a name within a sorted
/// array of strings. Returns the position, or -1 if not found.
#[doc(alias = "FindVarname")]
pub(crate) fn find_varname(name: &str, array: &[String], n: i32) -> i32 {
    let mut d: i32 = 0;
    let mut u: i32 = n - 1;
    while u >= d {
        let m = (u + d) / 2;
        let t = qsort_strcmp(name, &array[m as usize]);
        if t == Ordering::Equal {
            return m;
        }
        if t == Ordering::Less {
            u = m - 1;
        } else {
            d = m + 1;
        }
    }
    -1
}

/// Port of `DddmpStrDup`: duplicates a string.
#[doc(alias = "DddmpStrDup")]
pub(crate) fn dddmp_str_dup(s: &str) -> String {
    s.to_string()
}

/// Port of `DddmpStrArrayDup`: duplicates an array of strings (`NULL`
/// entries stay `NULL`).
#[doc(alias = "DddmpStrArrayDup")]
pub fn dddmp_str_array_dup(array: &[Option<String>], n: i32) -> Vec<Option<String>> {
    (0..n as usize).map(|i| array[i].as_deref().map(dddmp_str_dup)).collect()
}

/// Port of `DddmpStrArrayRead`: inputs an array of `n` strings (each read
/// with `fscanf("%s")`). Returns `None` (C `NULL`) at end of file.
#[doc(alias = "DddmpStrArrayRead")]
pub(crate) fn dddmp_str_array_read(fp: &mut DddmpFile, n: i32) -> Option<Vec<String>> {
    let mut array = Vec::new();
    if array.try_reserve_exact(n.max(0) as usize).is_err() {
        crate::cudd::api::mm_alloc_failed((n as usize).saturating_mul(8));
        eprintln!("DddmpStrArrayRead: Error allocating memory");
        return None;
    }
    for _ in 0..n {
        match fp.scan_str() {
            Some(buf) => array.push(dddmp_str_dup(&buf)),
            None => {
                eprintln!("DddmpStrArrayRead: Error reading file - EOF found");
                return None;
            }
        }
    }
    Some(array)
}

/// Port of `DddmpStrArrayWrite`: outputs an array of strings, each
/// preceded by a blank. Returns `n`, or `EOF` on error.
#[doc(alias = "DddmpStrArrayWrite")]
pub fn dddmp_str_array_write(fp: &mut dyn Write, array: &[Option<String>], n: i32) -> i32 {
    for a in array.iter().take(n.max(0) as usize) {
        if fprintf!(fp, " {}", a.as_deref().unwrap_or("(null)")) == EOF {
            eprintln!("DddmpStrArrayWrite: Error writing to file");
            return EOF;
        }
    }
    n
}

/// Port of `DddmpStrArrayFree`: frees an array of strings (a no-op in
/// Rust, kept for the structure of the callers).
#[doc(alias = "DddmpStrArrayFree")]
pub fn dddmp_str_array_free<T>(array: Option<Vec<T>>, _n: i32) {
    drop(array);
}

/// Port of `DddmpIntArrayDup`: duplicates an array of ints.
#[doc(alias = "DddmpIntArrayDup")]
pub fn dddmp_int_array_dup(array: &[i32], n: i32) -> Vec<i32> {
    array[..n.max(0) as usize].to_vec()
}

/// Port of `DddmpIntArrayRead`: inputs an array of `n` ints (each read with
/// `fscanf("%d")`). Returns `None` (C `NULL`) at end of file.
///
/// When `fscanf` fails without reaching end of file the C array element is
/// left uninitialized; it is 0 here.
#[doc(alias = "DddmpIntArrayRead")]
pub(crate) fn dddmp_int_array_read(fp: &mut DddmpFile, n: i32) -> Option<Vec<i32>> {
    let mut array = Vec::new();
    if array.try_reserve_exact(n.max(0) as usize).is_err() {
        crate::cudd::api::mm_alloc_failed((n as usize).saturating_mul(4));
        eprintln!("DddmpIntArrayRead: Error allocating memory");
        return None;
    }
    array.resize(n.max(0) as usize, 0i32);
    for a in array.iter_mut() {
        let (r, v) = fp.scan_int();
        if r == EOF {
            eprintln!("DddmpIntArrayRead: Error reading file - EOF found");
            return None;
        }
        if let Some(v) = v {
            *a = v;
        }
    }
    Some(array)
}

/// Port of `DddmpIntArrayWrite`: outputs an array of ints, each preceded by
/// a blank. Returns `n`, or `EOF` on error.
#[doc(alias = "DddmpIntArrayWrite")]
pub fn dddmp_int_array_write(fp: &mut dyn Write, array: &[i32], n: i32) -> i32 {
    for a in array.iter().take(n.max(0) as usize) {
        if fprintf!(fp, " {}", a) == EOF {
            eprintln!("DddmpIntArrayWrite: Error writing to file");
            return EOF;
        }
    }
    n
}
