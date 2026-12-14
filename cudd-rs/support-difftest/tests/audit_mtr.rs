//! AUDITR: `Mtr_ReadGroups` reads its triples with `fscanf("%d %d %s")`,
//! which separates tokens with C `isspace` (including `'\v'`), and parses
//! the flag string up to its first NUL (`strlen`, `*c != 0`). Inputs that
//! the random test in diff_mtr.rs does not generate.

use std::os::raw::{c_char, c_int, c_void};

use cudd::mtr::MtrArena;
use support_difftest::*;

/// (NULL?, (low, size, flags) of the first child) from C.
fn c_read(text: &[u8], nleaves: c_int) -> (bool, Option<(u32, u32, u32)>) {
    let mut bytes = text.to_vec();
    unsafe {
        let fp = fmemopen(bytes.as_mut_ptr() as *mut c_void, bytes.len(), c"r".as_ptr() as *const c_char);
        assert!(!fp.is_null());
        let root = Mtr_ReadGroups(fp, nleaves);
        fclose(fp);
        if root.is_null() {
            return (true, None);
        }
        let ch = (*root).child;
        let first = if ch.is_null() { None } else { Some(((*ch).low, (*ch).size, (*ch).flags)) };
        Mtr_FreeTree(root);
        (false, first)
    }
}

fn r_read(text: &[u8], nleaves: c_int) -> (bool, Option<(u32, u32, u32)>) {
    let mut a = MtrArena::new();
    match a.read_groups(&mut &text[..], nleaves) {
        None => (true, None),
        Some(root) => {
            let first = a[root].child.map(|c| (a[c].low, a[c].size, a[c].flags));
            a.free_tree(Some(root));
            (false, first)
        }
    }
}

#[test]
fn read_groups_c_isspace_and_nul() {
    let cases: &[&[u8]] = &[
        b"0 2\x0bD\n",
        b"0\x0b2 F\n",
        b"\x0b1 2 S\x0b",
        b"0 2 D\x00X\n",
        b"0 2 F\x00\n1 1 D\n",
        b"0 2 \x00\n",
        b"0 2\x0cD\r\n",
        b"0 2 D\n\x0b",
    ];
    for &t in cases {
        assert_eq!(c_read(t, 4), r_read(t, 4), "input {:?}", String::from_utf8_lossy(t));
    }
}
