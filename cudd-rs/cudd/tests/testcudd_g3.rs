//! Port of the ADD parts of `testcudd.c` (G3-add), compared with the golden
//! output `src_c/cudd/r7x8.1.out` of `testcudd -p 2 r7x8.1.mat` (see
//! `src_c/cudd/test_cudd.test.in`).
//!
//! Reproduced, in the order of `testcudd.c`:
//! * reading the matrix with `Cudd_addRead` and printing `M` (`:name:`,
//!   `:1: M`);
//! * `Cudd_addBddPattern` (`:3: C`) and the cube iterator over `M`
//!   ("Testing iterator on cubes");
//! * the cube of negated y variables (`ycube`);
//! * `Cudd_BddToAdd`, `Cudd_addEvalConst` and `Cudd_addIteConstant` on the
//!   shortest path of `M` ("The value of M along the chosen shortest path");
//! * `testWalsh`: `Cudd_addWalsh` and `Cudd_addMatrixMultiply` (`walsh1`,
//!   `wtw`).
//!
//! Not reproduced here: the prime/XOR/Hamming/selection/inequality/
//! essential/support tests. The complete program is ported in
//! `ctests/src/bin/testcudd.rs` and compared with the whole golden file by
//! `ctests/tests/golden.rs` (G7-tests); this test only keeps the ADD
//! sections inside the `cudd` crate's own test suite.

mod common;

use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

use common::assert_invariants;
use cudd::cudd::read::CFile;
use cudd::{DdManager, DdNode, DD_NON_CONSTANT};

/// A `Write` sink shared with the test (stands for stdout).
#[derive(Clone)]
struct SharedBuf(Rc<RefCell<Vec<u8>>>);

impl Write for SharedBuf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn src_c() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src_c/cudd")
}

/// `%g` for the integer values printed by `testIterators`.
fn g_int(v: f64) -> String {
    assert_eq!(v, v.trunc(), "only integer values are expected here");
    format!("{}", v as i64)
}

/// Lines of the golden output from the first line starting with `from` up
/// to (excluding) the first later line starting with `to`.
fn golden_section(golden: &[&str], from: &str, to: &str) -> String {
    let start = golden.iter().position(|l| l.starts_with(from)).unwrap_or_else(|| panic!("no {:?}", from));
    let len = golden[start + 1..].iter().position(|l| l.starts_with(to)).unwrap_or_else(|| panic!("no {:?}", to));
    let mut s = golden[start..start + 1 + len].join("\n");
    s.push('\n');
    s
}

#[test]
fn testcudd_add_parts_match_golden() {
    let golden_text = std::fs::read_to_string(src_c().join("r7x8.1.out")).unwrap();
    let golden: Vec<&str> = golden_text.lines().collect();
    let mat = std::fs::read(src_c().join("r7x8.1.mat")).unwrap();

    let pr = 2;
    let (nvars, cache_size) = (4, 2048);
    let mut dd = DdManager::init(nvars, 0, cudd::CUDD_UNIQUE_SLOTS, cache_size, 0).unwrap();
    let buf = Rc::new(RefCell::new(Vec::new()));
    let mut out = SharedBuf(buf.clone());
    let old_out = dd.set_stdout(Box::new(out.clone()));

    /* Read the matrix (Cudd_addRead, bx = 0, sx = 2, by = 1, sy = 2). */
    let (mut x, mut y, mut xn, mut yn) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut nx, mut ny, mut m, mut n) = (0, 0, 0, 0);
    let mut mm = DdNode::default();
    let mut reader: &[u8] = &mat;
    let mut fp = CFile::new(&mut reader);
    let ok = dd.add_read(&mut fp, &mut mm, &mut x, &mut y, &mut xn, &mut yn, &mut nx, &mut ny, &mut m, &mut n, 0, 2, 1, 2);
    assert_eq!(ok, 1, "Error reading matrix");
    writeln!(out, ":name: ./cudd/r7x8.1.mat: {} rows {} columns", m, n).unwrap();
    let (maxnx, maxny) = (nx, ny);

    /* Build cube of negated y's. */
    let mut ycube = dd.read_one();
    dd.ref_(ycube);
    for i in (0..maxny as usize).rev() {
        let v = dd.read_vars(dd.node_read_index(y[i]) as i32).unwrap();
        let tmpp = dd.bdd_and(v.not(), ycube).unwrap();
        dd.ref_(tmpp);
        dd.recursive_deref(ycube);
        ycube = tmpp;
    }

    /* Clean up */
    for i in 0..maxnx as usize {
        dd.recursive_deref(x[i]);
        dd.recursive_deref(xn[i]);
    }
    for i in 0..maxny as usize {
        dd.recursive_deref(y[i]);
        dd.recursive_deref(yn[i]);
    }

    write!(out, ":1: M").unwrap();
    dd.print_debug(Some(mm), nx + ny, pr);

    let c = dd.add_bdd_pattern(mm).unwrap();
    dd.ref_(c);
    write!(out, ":3: C").unwrap();
    dd.print_debug(Some(c), nx + ny, pr);

    /* testIterators: the cube iterator on M. */
    writeln!(out, "Testing iterator on cubes:").unwrap();
    let mut gen = dd.first_cube(mm).unwrap();
    while gen.is_gen_empty() == 0 {
        let line: String = (0..dd.read_size() as usize)
            .map(|q| match gen.cube()[q] {
                0 => '0',
                1 => '1',
                2 => '-',
                _ => '?',
            })
            .collect();
        writeln!(out, "{} {}", line, g_int(gen.value())).unwrap();
        dd.next_cube(&mut gen);
    }
    writeln!(out).unwrap();
    dd.gen_free(gen);
    let part1 = std::mem::take(&mut *buf.borrow_mut());

    /* Selection functions: only the ycube printout. */
    write!(out, "ycube").unwrap();
    dd.print_debug(Some(ycube), nx + ny, pr);
    let part2 = std::mem::take(&mut *buf.borrow_mut());

    /* Test Cudd_addEvalConst and Cudd_addIteConstant on the shortest path
    ** of M (Cudd_ShortestPath; the golden ":5: shortP" cube is 000000--). */
    let (short_p, _length) = dd.shortest_path(mm, None, None);
    let short_p = short_p.unwrap();
    dd.ref_(short_p);
    let path_vars: Vec<DdNode> = (0..6).map(|i| dd.read_vars(i).unwrap()).collect();
    let expect_p = dd.bdd_compute_cube(&path_vars, Some(&[0; 6]), 6).unwrap();
    assert_eq!(short_p, expect_p, "Cudd_ShortestPath(M) is not the golden cube 000000--");
    let short_a = dd.bdd_to_add(short_p).unwrap();
    dd.ref_(short_a);
    dd.recursive_deref(short_p);
    let const_n = dd.add_eval_const(short_a, mm);
    assert!(const_n != DD_NON_CONSTANT);
    assert_eq!(dd.add_ite_constant(short_a, mm, const_n), const_n);
    writeln!(out, "The value of M along the chosen shortest path is {}", g_int(dd.v(const_n))).unwrap();
    dd.recursive_deref(short_a);
    dd.recursive_deref(ycube);
    dd.recursive_deref(c);
    dd.recursive_deref(mm);
    let part3 = std::mem::take(&mut *buf.borrow_mut());

    /* testWalsh(dd, N = 4, cmu = 0, approach = NONE, pr). */
    let nn = 4;
    let one = dd.read_one();
    let zero = dd.read_zero();
    let mut xw = vec![DdNode::default(); nn];
    let mut vw = vec![DdNode::default(); nn];
    let mut zw = vec![DdNode::default(); nn];
    let (pi, pz) = (one, zero);
    for i in (0..nn).rev() {
        /* Cudd_Ref(x[i] = cuddUniqueInter(dd, 3*i, one, zero)): the
        ** projection functions, via Cudd_addIthVar (same node). */
        xw[i] = dd.add_ith_var(3 * i as i32).unwrap();
        dd.ref_(xw[i]);
        vw[i] = dd.add_ith_var(3 * i as i32 + 1).unwrap();
        dd.ref_(vw[i]);
        zw[i] = dd.add_ith_var(3 * i as i32 + 2).unwrap();
        dd.ref_(zw[i]);
        assert_eq!((dd.t(xw[i]), dd.e(xw[i])), (pi, pz));
    }
    let walsh1 = dd.add_walsh(&vw, &zw, nn as i32).unwrap();
    dd.ref_(walsh1);
    write!(out, "walsh1").unwrap();
    dd.print_debug(Some(walsh1), 2 * nn as i32, pr);
    let walsh2 = dd.add_walsh(&xw, &vw, nn as i32).unwrap();
    dd.ref_(walsh2);
    let wtw = dd.add_matrix_multiply(walsh2, walsh1, &vw, nn as i32).unwrap();
    dd.ref_(wtw);
    write!(out, "wtw").unwrap();
    dd.print_debug(Some(wtw), 2 * nn as i32, pr);
    /* The CMU algorithm (testcudd -C) gives the same matrix. */
    let wtw2 = dd.add_times_plus(walsh2, walsh1, &vw, nn as i32).unwrap();
    assert_eq!(wtw2, wtw, "Cudd_addTimesPlus and Cudd_addMatrixMultiply differ");
    dd.recursive_deref(wtw);
    dd.recursive_deref(walsh1);
    dd.recursive_deref(walsh2);
    for i in 0..nn {
        dd.recursive_deref(xw[i]);
        dd.recursive_deref(vw[i]);
        dd.recursive_deref(zw[i]);
    }
    let part4 = std::mem::take(&mut *buf.borrow_mut());

    dd.set_stdout(old_out);
    assert_invariants(&mut dd);
    assert_eq!(dd.check_zero_ref(), 0, "non-zero DD reference counts after dereferencing");

    let s = |v: Vec<u8>| String::from_utf8(v).unwrap();
    let lines = [&part1, &part2, &part3, &part4].iter().map(|p| p.iter().filter(|&&b| b == b'\n').count()).sum::<usize>();
    eprintln!("testcudd_g3: comparing {} output lines with the golden r7x8.1.out", lines);
    let expect1 = golden_section(&golden, ":name:", ":2:")
        + &golden_section(&golden, ":3: C", "Testing prime expansion");
    assert_eq!(s(part1), expect1, "M, C and the cube iterator");
    assert_eq!(s(part2), golden_section(&golden, "ycube", "CP"), "ycube");
    assert_eq!(s(part3), golden_section(&golden, "The value of M", ":6:"), "EvalConst");
    assert_eq!(s(part4), golden_section(&golden, "walsh1", "Average length"), "walsh1, wtw");
}
