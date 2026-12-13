//! G3-add: `Cudd_addRead`, `Cudd_bddRead` and `Cudd_addHarwell` against the
//! C library on random inputs (C reads them through `fmemopen`). Compared:
//! return value, nx, ny, m, n, the value vector / truth table of E over all
//! assignments, `Cudd_DagSize`, and the manager counters.
//!
//! Env `CUDD_DIFFTEST_SALT` shifts the seeds, `CUDD_DIFFTEST_SCALE`
//! multiplies the number of cases.

use std::cell::RefCell;
use std::io::Write;
use std::os::raw::{c_char, c_double, c_int, c_void};
use std::rc::Rc;

use cudd::cudd::read::CFile;
use cudd::DdNode;
use difftest::ffi;
use difftest::{CSide, RSide, Rng};

type CMgr = *mut ffi::DdManager;
type CNode = *mut ffi::DdNode;

#[repr(C)]
struct CFileC {
    _private: [u8; 0],
}

extern "C" {
    fn fmemopen(buf: *mut c_void, size: usize, mode: *const c_char) -> *mut CFileC;
    fn fclose(fp: *mut CFileC) -> c_int;
    fn Cudd_addRead(
        fp: *mut CFileC,
        dd: CMgr,
        e: *mut CNode,
        x: *mut *mut CNode,
        y: *mut *mut CNode,
        xn: *mut *mut CNode,
        yn: *mut *mut CNode,
        nx: *mut c_int,
        ny: *mut c_int,
        m: *mut c_int,
        n: *mut c_int,
        bx: c_int,
        sx: c_int,
        by: c_int,
        sy: c_int,
    ) -> c_int;
    fn Cudd_bddRead(
        fp: *mut CFileC,
        dd: CMgr,
        e: *mut CNode,
        x: *mut *mut CNode,
        y: *mut *mut CNode,
        nx: *mut c_int,
        ny: *mut c_int,
        m: *mut c_int,
        n: *mut c_int,
        bx: c_int,
        sx: c_int,
        by: c_int,
        sy: c_int,
    ) -> c_int;
    fn Cudd_addHarwell(
        fp: *mut CFileC,
        dd: CMgr,
        e: *mut CNode,
        x: *mut *mut CNode,
        y: *mut *mut CNode,
        xn: *mut *mut CNode,
        yn: *mut *mut CNode,
        nx: *mut c_int,
        ny: *mut c_int,
        m: *mut c_int,
        n: *mut c_int,
        bx: c_int,
        sx: c_int,
        by: c_int,
        sy: c_int,
        pr: c_int,
    ) -> c_int;
    fn Cudd_V(node: CNode) -> c_double;
    fn free(p: *mut c_void);
    fn Cudd_SetStdout(dd: CMgr, fp: *mut CFileC);
    fn Cudd_SetStderr(dd: CMgr, fp: *mut CFileC);
    static stdout: *mut CFileC;
    static stderr: *mut CFileC;
    fn open_memstream(ptr: *mut *mut c_char, size: *mut usize) -> *mut CFileC;
}

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(default)
}

#[derive(Clone, Copy, PartialEq)]
enum Reader {
    Add,
    Bdd,
    Harwell,
}

/// A random matrix in `Cudd_addRead` / `Cudd_bddRead` format.
fn gen_sparse(rng: &mut Rng, with_values: bool) -> String {
    let m = 1 + rng.below(9);
    let n = 1 + rng.below(9);
    let mut s = format!("{} {}\n", m, n);
    for _ in 0..rng.below(12) {
        let (u, v) = (rng.below(m), rng.below(n));
        if with_values {
            let vals = ["1", "2.5", "-3", "0", "7", "1e1", "0.125"];
            s += &format!("{} {} {}\n", u, v, vals[rng.below(vals.len())]);
        } else {
            s += &format!("{} {}\n", u, v);
        }
    }
    if rng.below(10) == 0 {
        /* An out-of-range entry: both must fail. */
        s += &format!("{} 0 1\n", m);
    }
    if rng.below(3) == 0 {
        s.pop(); /* no final newline */
    }
    s
}

/// A random matrix in Harwell-Boeing RUA format (optionally with dense
/// right-hand sides).
fn gen_harwell(rng: &mut Rng) -> String {
    let nrow = 1 + rng.below(6);
    let ncol = 1 + rng.below(6);
    let mut colptr = vec![1usize];
    let mut rowind = Vec::new();
    for _ in 0..ncol {
        let mut rows: Vec<usize> = (0..nrow).filter(|_| rng.below(3) == 0).collect();
        rows.sort();
        for r in rows {
            rowind.push(r + 1);
        }
        colptr.push(rowind.len() + 1);
    }
    let nnz = rowind.len();
    let nrhs = if rng.below(2) == 0 { 0 } else { 1 + rng.below(2) };
    let rhscrd = if nrhs > 0 { 1 } else { 0 };
    let mut s = format!("{:<72}{:<8}\n", "Random matrix", "RND");
    s += &format!("{:>14}{:>14}{:>14}{:>14}{:>14}\n", 5, 1, 1, 1, rhscrd);
    let mxtype = if rng.below(12) == 0 { "RSA" } else { "RUA" };
    s += &format!("{}{:>25}{:>14}{:>14}{:>14}\n", mxtype, nrow, ncol, nnz, 0);
    if nrhs > 0 {
        s += "(10I8)          (10I8)          (3E26.16)           (3E26.16)\n";
        s += &format!("F{:>27}{:>14}\n", nrhs, 0);
    } else {
        s += "(10I8)          (10I8)          (3E26.16)\n";
    }
    let join = |v: &[usize]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ");
    s += &join(&colptr);
    s += "\n";
    s += &join(&rowind);
    s += "\n";
    let vals = ["1.0", "-2.0", "3.5", "0.0", "1.0E+01"];
    let mut line = Vec::new();
    for _ in 0..nnz {
        line.push(vals[rng.below(vals.len())]);
    }
    s += &line.join(" ");
    s += "\n";
    for _ in 0..nrhs {
        let mut line = Vec::new();
        for _ in 0..nrow {
            line.push(vals[rng.below(vals.len())]);
        }
        s += &line.join(" ");
        s += "\n";
    }
    s
}

/// Shared byte buffer used as the Rust manager's stdout/stderr.
#[derive(Clone, Default)]
struct Buf(Rc<RefCell<Vec<u8>>>);

impl Write for Buf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct Outcome {
    ok: i32,
    printed: String,
    dims: (i32, i32, i32, i32),
    values: Vec<String>,
    dag: i32,
}

fn fmt_val(v: f64) -> String {
    format!("{:?}", v)
}

fn run_c(c: &mut CSide, which: Reader, text: &str, nvars_eval: usize) -> Outcome {
    let dd = c.dd;
    let mut bytes = text.as_bytes().to_vec();
    // SAFETY: fmemopen over a buffer that outlives fp; all nodes belong to dd.
    unsafe {
        let mut obuf: *mut c_char = std::ptr::null_mut();
        let mut osize: usize = 0;
        let ofp = open_memstream(&mut obuf, &mut osize);
        assert!(!ofp.is_null());
        Cudd_SetStdout(dd, ofp);
        Cudd_SetStderr(dd, ofp);
        let fp = fmemopen(bytes.as_mut_ptr() as *mut c_void, bytes.len(), c"r".as_ptr());
        assert!(!fp.is_null());
        let mut e: CNode = std::ptr::null_mut();
        let (mut x, mut y, mut xn, mut yn): (*mut CNode, *mut CNode, *mut CNode, *mut CNode) =
            (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        let (mut nx, mut ny, mut m, mut n) = (0, 0, 0, 0);
        let ok = match which {
            Reader::Add => Cudd_addRead(fp, dd, &mut e, &mut x, &mut y, &mut xn, &mut yn, &mut nx, &mut ny, &mut m, &mut n, 0, 2, 1, 2),
            Reader::Bdd => Cudd_bddRead(fp, dd, &mut e, &mut x, &mut y, &mut nx, &mut ny, &mut m, &mut n, 0, 2, 1, 2),
            Reader::Harwell => {
                Cudd_addHarwell(fp, dd, &mut e, &mut x, &mut y, &mut xn, &mut yn, &mut nx, &mut ny, &mut m, &mut n, 0, 2, 1, 2, 2)
            }
        };
        fclose(fp);
        fclose(ofp);
        let printed =
            String::from_utf8_lossy(std::slice::from_raw_parts(obuf as *const u8, osize)).into_owned();
        free(obuf as *mut c_void);
        Cudd_SetStdout(dd, stdout);
        Cudd_SetStderr(dd, stderr);
        let mut out = Outcome { ok, printed, dims: (nx, ny, m, n), values: Vec::new(), dag: 0 };
        if ok == 1 {
            let size = (ffi::Cudd_ReadSize(dd) as usize).max(nvars_eval);
            let mut inputs = vec![0 as c_int; size];
            let one = ffi::Cudd_ReadOne(dd);
            for a in 0..1usize << nvars_eval {
                for (i, v) in inputs.iter_mut().enumerate().take(nvars_eval) {
                    *v = ((a >> i) & 1) as c_int;
                }
                let r = ffi::Cudd_Eval(dd, e, inputs.as_mut_ptr());
                out.values.push(if which == Reader::Bdd { (r == one).to_string() } else { fmt_val(Cudd_V(r)) });
            }
            out.dag = ffi::Cudd_DagSize(e);
            ffi::Cudd_RecursiveDeref(dd, e);
            for i in 0..nx as usize {
                ffi::Cudd_RecursiveDeref(dd, *x.add(i));
                if which != Reader::Bdd {
                    ffi::Cudd_RecursiveDeref(dd, *xn.add(i));
                }
            }
            for i in 0..ny as usize {
                ffi::Cudd_RecursiveDeref(dd, *y.add(i));
                if which != Reader::Bdd {
                    ffi::Cudd_RecursiveDeref(dd, *yn.add(i));
                }
            }
        }
        for p in [x, y, xn, yn] {
            if !p.is_null() {
                free(p as *mut c_void);
            }
        }
        out
    }
}

fn run_r(r: &mut RSide, which: Reader, text: &str, nvars_eval: usize) -> Outcome {
    let dd = &mut r.dd;
    let buf = Buf::default();
    let old = dd.set_stdout(Box::new(buf.clone()));
    let old_err = dd.set_stderr(Box::new(buf.clone()));
    let mut reader = text.as_bytes();
    let mut fp = CFile::new(&mut reader);
    let mut e = DdNode::default();
    let (mut x, mut y, mut xn, mut yn) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut nx, mut ny, mut m, mut n) = (0, 0, 0, 0);
    let ok = match which {
        Reader::Add => dd.add_read(&mut fp, &mut e, &mut x, &mut y, &mut xn, &mut yn, &mut nx, &mut ny, &mut m, &mut n, 0, 2, 1, 2),
        Reader::Bdd => dd.bdd_read(&mut fp, &mut e, &mut x, &mut y, &mut nx, &mut ny, &mut m, &mut n, 0, 2, 1, 2),
        Reader::Harwell => {
            dd.add_harwell(&mut fp, &mut e, &mut x, &mut y, &mut xn, &mut yn, &mut nx, &mut ny, &mut m, &mut n, 0, 2, 1, 2, 2)
        }
    };
    dd.set_stdout(old);
    dd.set_stderr(old_err);
    let printed = String::from_utf8_lossy(&buf.0.borrow()).into_owned();
    let mut out = Outcome { ok, printed, dims: (nx, ny, m, n), values: Vec::new(), dag: 0 };
    if ok == 1 {
        let size = (dd.read_size() as usize).max(nvars_eval);
        let mut inputs = vec![0i32; size];
        let one = dd.read_one();
        for a in 0..1usize << nvars_eval {
            for (i, v) in inputs.iter_mut().enumerate().take(nvars_eval) {
                *v = ((a >> i) & 1) as i32;
            }
            let res = dd.eval(e, &inputs);
            out.values.push(if which == Reader::Bdd { (res == one).to_string() } else { fmt_val(dd.v(res)) });
        }
        out.dag = dd.dag_size(e);
        dd.recursive_deref(e);
        for i in 0..nx as usize {
            dd.recursive_deref(x[i]);
            if which != Reader::Bdd {
                dd.recursive_deref(xn[i]);
            }
        }
        for i in 0..ny as usize {
            dd.recursive_deref(y[i]);
            if which != Reader::Bdd {
                dd.recursive_deref(yn[i]);
            }
        }
    }
    out
}

#[test]
fn readers_against_c() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1);
    let mut rng = Rng::new(0x5EAD ^ salt);
    let (mut cases, mut oks) = (0, 0);
    for case in 0..(300 * scale) {
        let which = [Reader::Add, Reader::Bdd, Reader::Harwell][(case % 3) as usize];
        let text = match which {
            Reader::Add => gen_sparse(&mut rng, true),
            Reader::Bdd => gen_sparse(&mut rng, false),
            Reader::Harwell => gen_harwell(&mut rng),
        };
        /* Half the cases start from a manager that already has variables. */
        let pre = if case % 2 == 0 { 0 } else { 3 };
        let mut c = CSide::new(pre);
        let mut r = RSide::new(pre);
        let nvars_eval = 8;
        let co = run_c(&mut c, which, &text, nvars_eval);
        let ro = run_r(&mut r, which, &text, nvars_eval);
        let tag = format!("case {} ({:?}):\n{}", case, which as u8, text);
        assert_eq!(co.ok, ro.ok, "return value, {}", tag);
        assert_eq!(co.printed, ro.printed, "printed output, {}", tag);
        assert_eq!(co.dims, ro.dims, "nx ny m n, {}", tag);
        assert_eq!(co.values, ro.values, "values, {}", tag);
        assert_eq!(co.dag, ro.dag, "DagSize, {}", tag);
        assert_eq!(c.counters(), r.counters(), "counters, {}", tag);
        assert_eq!(c.debug_check(), 0);
        assert_eq!(r.debug_check(), 0);
        cases += 1;
        oks += co.ok as usize;
    }
    eprintln!("readers_g3: {} cases ({} successful reads) agree with C", cases, oks);
}
