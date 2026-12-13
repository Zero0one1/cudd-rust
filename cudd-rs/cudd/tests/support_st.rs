//! Port of `st/testst.c` (run by `st/test_st.test`): five TAP tests that must
//! all print `ok`.

use cudd::st::{st_numcmp, st_numhash, StRetval, StTable};

/// Just some struct type (`mys_t`).
#[derive(Clone, Copy)]
struct Mys {
    #[allow(dead_code)]
    a: f64,
    b: i32,
    c: i32,
}

/// Compares two items of type `mys_t`.
fn mys_cmp(m1: &Mys, m2: &Mys) -> i32 {
    (m1.b != m2.b || m1.c != m2.c) as i32
}

/// Hashes one item of type `mys_t`.
fn mys_hash(m: &Mys, size: i32) -> i32 {
    ((((m.b as u32) >> 4) ^ ((m.c as u32) >> 5)) % size as u32) as i32
}

/// Compares two arrays of ints; the length is in `arg`.
fn array_cmp(a1: &Vec<i32>, a2: &Vec<i32>, size: &usize) -> i32 {
    for i in 0..*size {
        if a1[i] != a2[i] {
            return 1;
        }
    }
    0
}

/// Hashes one array of ints; the length is in `arg`.
fn array_hash(a: &Vec<i32>, modulus: i32, size: &usize) -> i32 {
    let mut val: i32 = 0;
    for &x in a.iter().take(*size) {
        val = val.wrapping_mul(997).wrapping_add(x);
    }
    (if val < 0 { val.wrapping_neg() } else { val }) % modulus
}

/// Tests a table that stores C strings.
fn test_string() -> i32 {
    let mut error = 0;
    let mut tbl: StTable<String, ()> = StTable::new_str();
    if tbl.insert("foo".to_string(), ()) != 0 {
        error += 1;
    }
    if tbl.insert("bar".to_string(), ()) != 0 {
        error += 1;
    }
    if tbl.insert("foobar".to_string(), ()) != 0 {
        error += 1;
    }
    if !tbl.is_member(&"foo".to_string()) {
        error += 1;
    }
    if tbl.delete(&"foo".to_string()).is_none() {
        error += 1;
    }
    if tbl.count() != 2 {
        error += 1;
    }
    if tbl.insert("bar".to_string(), ()) != 1 {
        error += 1;
    }
    error
}

/// Tests a table that maps user-defined structs to uintptr_t.
fn test_struct() -> i32 {
    let mut error = 0;
    let m1 = Mys { a: 3.5, b: 4, c: 11 };
    let m2 = Mys { a: 6.7, b: 5, c: -2 };
    let mut tbl: StTable<Mys, usize> = StTable::init_table(mys_cmp, mys_hash);
    if tbl.insert(m1, 2) != 0 {
        error += 1;
    }
    if tbl.insert(m2, 5) != 0 {
        error += 1;
    }
    match tbl.lookup(&m1) {
        Some(&u) => {
            if u != 2 {
                error += 1;
            }
        }
        None => error += 1,
    }
    let mut u: usize = 0;
    if tbl.foreach(|_k, v| {
        u += *v;
        StRetval::Continue
    }) != 1
    {
        error += 1;
    }
    if u != 7 {
        error += 1;
    }
    error
}

/// Tests a table that maps values of type uintptr_t to strings.
fn test_uint_ptr() -> i32 {
    let mut error = 0;
    let mut tbl: StTable<usize, String> = StTable::new_num();
    if tbl.insert(2, "foo".to_string()) != 0 {
        error += 1;
    }
    match tbl.lookup(&2) {
        Some(cp) => {
            if cp != "foo" {
                error += 1;
            }
        }
        None => error += 1,
    }
    if tbl.is_member(&76) {
        error += 1;
    }
    error
}

/// Tests a table that maps ints to ints.
fn test_int() -> i32 {
    let mut error = 0;
    let n1: i32 = -2;
    let mut tbl: StTable<i32, i32> =
        StTable::init_table(|a: &i32, b: &i32| st_numcmp(a, b), |k: &i32, m| st_numhash(k, m));
    if tbl.insert(n1, 3) != 0 {
        error += 1;
    }
    match tbl.lookup(&n1) {
        Some(&n2) => {
            if n2 != 3 {
                error += 1;
            }
        }
        None => error += 1,
    }
    match tbl.delete(&n1) {
        Some((e, n2)) => {
            if e != n1 || n2 != 3 {
                error += 1;
            }
        }
        None => error += 1,
    }
    if tbl.count() != 0 {
        error += 1;
    }
    for i in 0..100000 {
        if tbl.insert(i, i) != 0 {
            error += 1;
        }
    }
    let mut gen = tbl.init_gen();
    while let Some((e, n1)) = gen.gen() {
        if e != n1 {
            error += 1;
        }
    }
    if tbl.iter().count() != 100000 {
        error += 1;
    }
    error
}

/// Tests a table of arrays of ints.
fn test_arg() -> i32 {
    let n: usize = 5;
    let mut error = 0;
    let a1 = vec![0, 1, 2, 3, 4];
    let a2 = vec![4, 3, 2, 1, 0];
    let mut tbl: StTable<Vec<i32>, isize> = StTable::init_table_with_arg(array_cmp, array_hash, n);
    if tbl.insert(a1.clone(), 1) != 0 {
        error += 1;
    }
    if tbl.insert(a2.clone(), 2) != 0 {
        error += 1;
    }
    if !tbl.is_member(&a1) {
        error += 1;
    }
    match tbl.delete(&a1) {
        Some((a3, val)) => {
            if a3[0] != a1[0] || val != 1 {
                error += 1;
            }
        }
        None => error += 1,
    }
    if tbl.is_member(&a1) {
        error += 1;
    }
    if !tbl.is_member(&a2) {
        error += 1;
    }
    error
}

/// Main program of testst.c: returns the TAP output and the number of
/// failed tests.
fn testst_main() -> (String, i32) {
    let mut out = String::from("TAP version 13\n1..5\n");
    let mut ret = 0;
    let tests: [(fn() -> i32, &str); 5] = [
        (test_string, "ok 1 string table"),
        (test_struct, "ok 2 struct-to-uintptr_t map"),
        (test_uint_ptr, "ok 3 uintptr_t-to-string map"),
        (test_int, "ok 4 int-to-int map"),
        (test_arg, "ok 5 table with arg"),
    ];
    for (t, msg) in tests {
        if t() != 0 {
            ret += 1;
            out.push_str("not ");
        }
        out.push_str(msg);
        out.push('\n');
    }
    (out, ret)
}

#[test]
fn testst() {
    let (out, ret) = testst_main();
    assert_eq!(
        out,
        "TAP version 13\n1..5\nok 1 string table\nok 2 struct-to-uintptr_t map\n\
         ok 3 uintptr_t-to-string map\nok 4 int-to-int map\nok 5 table with arg\n"
    );
    assert_eq!(ret, 0);
}

/// Iteration order follows the C chains: insertion pushes at the head of a
/// bin, rehash walks old bins in order and pushes again, `copy` reverses
/// each chain. Checked here on a small numeric table by hand.
#[test]
fn chain_order() {
    let mut t: StTable<usize, usize> = StTable::new_num();
    // 11 bins: 0, 11, 22 share bin 0; pushed at the head.
    for k in [0usize, 11, 22, 1] {
        t.insert(k, k * 10);
    }
    let order: Vec<usize> = t.iter().map(|(k, _)| *k).collect();
    assert_eq!(order, vec![22, 11, 0, 1]);
    let c = t.copy();
    let order: Vec<usize> = c.iter().map(|(k, _)| *k).collect();
    assert_eq!(order, vec![0, 11, 22, 1]);
    // Fill until the first rehash (density 5 per bin on average).
    let mut t: StTable<usize, ()> = StTable::new_num();
    for k in 0..56usize {
        t.add_direct(k, ());
    }
    assert_eq!(t.num_bins(), 23);
    // foreach with delete and stop.
    let mut seen = 0;
    assert_eq!(
        t.foreach(|k, _| {
            seen += 1;
            if k % 2 == 0 {
                StRetval::Delete
            } else {
                StRetval::Continue
            }
        }),
        1
    );
    assert_eq!(seen, 56);
    assert_eq!(t.count(), 28);
    assert_eq!(t.foreach(|_, _| StRetval::Stop), 0);
    // find_or_add / find
    let mut t: StTable<i32, i32> = StTable::new_num();
    let (r, slot) = t.find_or_add(7);
    assert_eq!(r, 0);
    *slot = 70;
    let (r, slot) = t.find_or_add(7);
    assert_eq!((r, *slot), (1, 70));
    *t.find(&7).unwrap() += 1;
    assert_eq!(t.lookup(&7), Some(&71));
    assert!(t.find(&8).is_none());
}

/// Move-to-front tables (non-zero reorder flag).
#[test]
fn reorder_flag() {
    let mut t: StTable<usize, ()> = StTable::init_table_with_params(
        |a: &usize, b: &usize| st_numcmp(a, b),
        |k: &usize, m| st_numhash(k, m),
        3,
        100,
        2.0,
        1,
    );
    for k in [0usize, 3, 6, 9] {
        t.insert(k, ());
    }
    assert_eq!(t.iter().map(|(k, _)| *k).collect::<Vec<_>>(), vec![9, 6, 3, 0]);
    assert!(t.is_member(&3));
    assert_eq!(t.iter().map(|(k, _)| *k).collect::<Vec<_>>(), vec![3, 9, 6, 0]);
    assert_eq!(t.delete(&6), Some((6, ())));
    assert_eq!(t.iter().map(|(k, _)| *k).collect::<Vec<_>>(), vec![3, 9, 0]);
    assert_eq!(t.count(), 3);
}
