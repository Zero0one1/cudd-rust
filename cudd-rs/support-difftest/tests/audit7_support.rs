//! V-audit7: rare paths of the support libraries against C.
//!
//! * `Mtr_ReadGroups` with every C `isspace` separator (vertical tab, form
//!   feed, carriage return), a NUL inside the flag token, signed and
//!   overflowing numbers, and a number glued to its flags. Trees are
//!   serialised as in `diff_mtr.rs` and compared field by field.
//! * `Cudd_ApaPrintExponential` when rounding carries past the first digit
//!   (999..9 with a short precision): C's carry goes into `decimal[first-1]`
//!   without moving `first`, so the leading "1" is lost and "e+06" is printed
//!   for 9999999 (a C defect the port keeps; `diff_apa.rs` never generates
//!   a leading 9).

use std::collections::HashMap;
use std::os::raw::{c_char, c_int, c_void};

use cudd::cudd::apa::apa_print_exponential;
use cudd::mtr::{MtrArena, MtrNode};
use cudd::util::CStringStream;
use support_difftest::*;

/// A pointer field after serialisation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Id {
    Null,
    Node(usize),
    Outside,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Rec {
    flags: u32,
    low: u32,
    size: u32,
    index: u32,
    parent: Id,
    child: Id,
    elder: Id,
    younger: Id,
}

/// Serialisation of a C tree: records and DFS order of node pointers.
fn ser_c(root: *mut CMtrNode) -> (Vec<Rec>, Vec<*mut CMtrNode>) {
    let mut order: Vec<*mut CMtrNode> = Vec::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if n.is_null() {
            continue;
        }
        assert!(order.len() < 100_000, "cycle in C tree");
        order.push(n);
        unsafe {
            stack.push((*n).younger);
            stack.push((*n).child);
        }
    }
    let ids: HashMap<usize, usize> = order.iter().enumerate().map(|(i, p)| (*p as usize, i)).collect();
    let id = |p: *mut CMtrNode| {
        if p.is_null() {
            Id::Null
        } else {
            ids.get(&(p as usize)).map_or(Id::Outside, |&i| Id::Node(i))
        }
    };
    let recs = order
        .iter()
        .map(|&n| unsafe {
            Rec {
                flags: (*n).flags,
                low: (*n).low,
                size: (*n).size,
                index: (*n).index,
                parent: id((*n).parent),
                child: id((*n).child),
                elder: id((*n).elder),
                younger: id((*n).younger),
            }
        })
        .collect();
    (recs, order)
}

/// Serialisation of a Rust tree.
fn ser_r(a: &MtrArena, root: Option<MtrNode>) -> (Vec<Rec>, Vec<MtrNode>) {
    let mut order: Vec<MtrNode> = Vec::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        let Some(n) = n else { continue };
        assert!(order.len() < 100_000, "cycle in Rust tree");
        order.push(n);
        stack.push(a[n].younger);
        stack.push(a[n].child);
    }
    let ids: HashMap<MtrNode, usize> = order.iter().enumerate().map(|(i, p)| (*p, i)).collect();
    let id = |p: Option<MtrNode>| match p {
        None => Id::Null,
        Some(p) => ids.get(&p).map_or(Id::Outside, |&i| Id::Node(i)),
    };
    let recs = order
        .iter()
        .map(|&n| {
            let d = &a[n];
            Rec {
                flags: d.flags,
                low: d.low,
                size: d.size,
                index: d.index,
                parent: id(d.parent),
                child: id(d.child),
                elder: id(d.elder),
                younger: id(d.younger),
            }
        })
        .collect();
    (recs, order)
}


fn read_c(bytes: &[u8], nleaves: c_int) -> *mut CMtrNode {
    let mut b = bytes.to_vec();
    // SAFETY: fmemopen over a buffer that outlives fp.
    unsafe {
        let fp = fmemopen(b.as_mut_ptr() as *mut c_void, b.len(), c"r".as_ptr() as *const c_char);
        assert!(!fp.is_null());
        let root = Mtr_ReadGroups(fp, nleaves);
        fclose(fp);
        root
    }
}

fn compare_read(bytes: &[u8], nleaves: c_int) -> bool {
    let c = read_c(bytes, nleaves);
    let mut a = MtrArena::new();
    let mut input = bytes;
    let r = a.read_groups(&mut input, nleaves);
    assert_eq!(c.is_null(), r.is_none(), "{:?} (nleaves {nleaves})", String::from_utf8_lossy(bytes));
    if !c.is_null() {
        assert_eq!(ser_c(c).0, ser_r(&a, r).0, "{:?}", String::from_utf8_lossy(bytes));
        unsafe { Mtr_FreeTree(c) };
        return true;
    }
    false
}

#[test]
fn audit7_mtr_read_groups_separators_match_c() {
    let fixed: [&[u8]; 14] = [
        b"0 2\x0bD\n",
        b"\x0b0 2 D\n",
        b"0\x0c2\rD\r\n2 2 F\n",
        b"0 2 D\0F\n",
        b"0 2 F\0x\n",
        b"0 2 \0\n",
        b"+1 +2 D\n",
        b"4294967296 1 D\n",
        b"99999999999999999999 1 D\n",
        b"0 2D\n",
        b"0 2 D\x0b1 1 S",
        b"-0 1 N\n",
        b"0 4 D 0 4 D\n",
        b"1 2 F 1 2 F\n",
    ];
    let mut accepted = 0;
    for f in fixed {
        accepted += compare_read(f, 4) as usize;
    }
    let mut rng = Rng::seeded(0xa7);
    let seps: [&[u8]; 7] = [b" ", b"\n", b"\t", b"\x0b", b"\x0c", b"\r", b"\r\n"];
    let mut n = fixed.len();
    for _ in 0..scaled(3000) {
        let nleaves = rng.range(1, 12) as c_int;
        let mut t: Vec<u8> = Vec::new();
        for _ in 0..rng.range(0, 6) {
            let low = rng.range(0, nleaves as i64);
            let size = rng.range(1, nleaves as i64 + 1);
            t.extend_from_slice(format!("{low}").as_bytes());
            t.extend_from_slice(seps[rng.below(7) as usize]);
            t.extend_from_slice(format!("{size}").as_bytes());
            t.extend_from_slice(seps[rng.below(7) as usize]);
            for _ in 0..rng.range(1, 4) {
                t.push(b"DFNSTD\0"[rng.below(7) as usize]);
            }
            t.extend_from_slice(seps[rng.below(7) as usize]);
        }
        accepted += compare_read(&t, nleaves) as usize;
        n += 1;
    }
    eprintln!("mtr ReadGroups separators: {n} inputs, {accepted} accepted");
}

#[test]
fn audit7_apa_exponential_carry_past_first_digit_matches_c() {
    let mut n = 0;
    for d in 1..4 {
        for len in 1..(9 * d as usize) {
            // 99..9 (len digits), 99..95, 95..: values whose rounding carries.
            for tail in [9u8, 5, 6] {
                let mut digits = vec![9u8; len];
                if let Some(last) = digits.last_mut() {
                    *last = tail;
                }
                let mut num = vec![0u32; d as usize];
                let mut fits = true;
                for &dg in &digits {
                    let mut carry = dg as u64;
                    for x in num.iter_mut().rev() {
                        let v = *x as u64 * 10 + carry;
                        *x = v as u32;
                        carry = v >> 32;
                    }
                    fits &= carry == 0;
                }
                if !fits {
                    continue;
                }
                for precision in 1..(len as i32 + 2) {
                    let c = capture(|fp| unsafe { Cudd_ApaPrintExponential(fp, d, num.as_ptr(), precision) });
                    let mut v = Vec::new();
                    let r = apa_print_exponential(&mut v, d, &num, precision);
                    assert_eq!((r, String::from_utf8(v).unwrap()), c, "{digits:?} precision {precision}");
                    n += 1;
                }
            }
        }
    }
    eprintln!("apa exponential carry: {n} cases");
}

#[allow(non_camel_case_types)]
type cstringstream = *mut c_void;

extern "C" {
    fn newStringStream() -> cstringstream;
    fn deleteStringStream(ss: cstringstream);
    fn clearStringStream(ss: cstringstream) -> c_int;
    fn copyStringStream(ss: cstringstream) -> cstringstream;
    fn resizeStringStream(ss: cstringstream, n: usize) -> c_int;
    fn sizeStringStream(ss: cstringstream, n: *mut usize) -> c_int;
    fn getStringStream(ss: cstringstream, i: usize, c: *mut c_char) -> c_int;
    fn appendCharStringStream(ss: cstringstream, c: c_char) -> c_int;
    fn appendStringStringStream(ss: cstringstream, s: *const c_char) -> c_int;
    fn appendIntStringStream(ss: cstringstream, d: c_int) -> c_int;
    fn putStringStream(ss: cstringstream, i: usize, c: c_char) -> c_int;
    fn stringFromStringStream(ss: cstringstream) -> *mut c_char;
}

/// `cstringstream` (util/cstringstream.c) against the port on random
/// operation sequences: shrinking and growing again, clear, embedded NUL
/// bytes, copy and the C string. `resize` only grows up to `def`, the
/// number of bytes ever written (C leaves the others uninitialised).
#[test]
fn audit7_cstringstream_matches_c() {
    let mut rng = Rng::seeded(0xa7_55);
    let mut steps = 0;
    for _ in 0..scaled(300) {
        // SAFETY: the C stream is used only here and deleted at the end.
        unsafe {
            let mut c = newStringStream();
            let mut r = CStringStream::new();
            let mut def = 0usize;
            let mut log: Vec<u64> = Vec::new();
            for _ in 0..rng.range(1, 40) {
                let mut csize = 0usize;
                sizeStringStream(c, &mut csize);
                let k = rng.below(9);
                log.push(k);
                match k {
                    0 | 1 => {
                        let ch = b"ab\0z"[rng.below(4) as usize];
                        assert_eq!(appendCharStringStream(c, ch as c_char), r.append_char(ch));
                        def = def.max(csize + 1);
                    }
                    2 => {
                        let s = ["", "x", "hello", "-12"][rng.below(4) as usize];
                        let cs = std::ffi::CString::new(s).unwrap();
                        assert_eq!(appendStringStringStream(c, cs.as_ptr()), r.append_string(s));
                        def = def.max(csize + s.len());
                    }
                    3 => {
                        let d = [0, -7, 123456, i32::MIN][rng.below(4) as usize];
                        assert_eq!(appendIntStringStream(c, d), r.append_int(d));
                        def = def.max(csize + d.to_string().len());
                    }
                    4 => {
                        let n = rng.range(0, def as i64) as usize; // inclusive
                        assert_eq!(resizeStringStream(c, n), r.resize(n));
                    }
                    5 => assert_eq!(clearStringStream(c), r.clear()),
                    6 => {
                        let i = rng.range(0, csize as i64 + 2) as usize;
                        let ch = b"Q\0"[rng.below(2) as usize];
                        assert_eq!(putStringStream(c, i, ch as c_char), r.put(i, ch));
                    }
                    7 => {
                        let cc = copyStringStream(c);
                        deleteStringStream(c);
                        c = cc;
                        r = r.copy();
                        // strncpy defines exactly inUse bytes of the copy.
                        def = csize;
                    }
                    _ => {
                        let p = stringFromStringStream(c);
                        let cstr = std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned();
                        free(p as *mut c_void);
                        assert_eq!(cstr, r.string());
                    }
                }
                sizeStringStream(c, &mut csize);
                assert_eq!(csize, r.size());
                for i in 0..csize + 1 {
                    let mut ch: c_char = 0;
                    let ok = getStringStream(c, i, &mut ch);
                    let rr = r.get(i);
                    assert_eq!(ok == 0, rr.is_some());
                    if let Some(b) = rr {
                        assert_eq!(ch as u8, b, "byte {i} after ops {log:?} (def {def})");
                    }
                }
                steps += 1;
            }
            deleteStringStream(c);
        }
    }
    eprintln!("cstringstream: {steps} steps");
}

extern "C" {
    fn util_file_search(file: *const c_char, path: *mut c_char, mode: *const c_char) -> *mut c_char;
}

/// `util_file_search` with `fopen` modes other than r/w/x/a (C's non-UNIX
/// `check_file` opens the file with `mode`): on an existing file, a
/// read-only file and a missing file (fresh names per side, since "w"
/// creates it). Files live under `CARGO_TARGET_TMPDIR`.
#[test]
fn audit7_util_file_search_modes_match_c() {
    use std::os::unix::fs::PermissionsExt;
    let dir = format!("{}/audit7_fs_{}", env!("CARGO_TARGET_TMPDIR"), std::process::id());
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(format!("{dir}/plain"), "x").unwrap();
    std::fs::write(format!("{dir}/ro"), "x").unwrap();
    std::fs::set_permissions(format!("{dir}/ro"), std::fs::Permissions::from_mode(0o444)).unwrap();
    // Running as root makes every file writable: skip the read-only cases.
    let root = std::fs::OpenOptions::new().write(true).open(format!("{dir}/ro")).is_ok();
    let path = std::ffi::CString::new(format!("/nonexistent:{dir}")).unwrap();
    let mut n = 0;
    for (k, mode) in ["r", "rb", "r+", "w", "w+", "wb", "a", "a+", "x", "q", "", "rw", "wx", "r+b"].iter().enumerate() {
        for file in ["plain", "ro", "missing"] {
            if file == "ro" && root {
                continue;
            }
            let (cfile, rfile) = if file == "missing" {
                (format!("missing_c{k}"), format!("missing_r{k}"))
            } else {
                (file.to_string(), file.to_string())
            };
            let cf = std::ffi::CString::new(cfile.clone()).unwrap();
            let cm = std::ffi::CString::new(*mode).unwrap();
            // SAFETY: valid C strings; the result is malloc'ed or NULL.
            let c = unsafe {
                let p = util_file_search(cf.as_ptr(), path.as_ptr() as *mut c_char, cm.as_ptr());
                if p.is_null() {
                    None
                } else {
                    let s = std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned();
                    free(p as *mut c_void);
                    Some(s)
                }
            };
            let r = cudd::util::util_file_search(&rfile, Some(&format!("/nonexistent:{dir}")), mode);
            let norm = |s: Option<String>, f: &str| s.map(|s| s.replace(f, "FILE"));
            assert_eq!(norm(c, &cfile), norm(r, &rfile), "mode {mode:?} file {file}");
            let created = |f: &str| std::path::Path::new(&format!("{dir}/{f}")).exists();
            assert_eq!(created(&cfile), created(&rfile), "mode {mode:?} file {file}: created");
            n += 1;
        }
    }
    eprintln!("util_file_search modes: {n} cases");
}
