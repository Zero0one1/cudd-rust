//! V-audit7: the `%lf` conversion of the port's `fscanf` emulation
//! (`cudd::cudd::read::CFile`) against glibc, through `Cudd_addRead`.
//!
//! Each case is a 1x2 matrix file whose entries are random number tokens:
//! decimal and hexadecimal floats, exponents with and without digits
//! (glibc consumes a dangling `e`, `e+`, `p-` and converts the number before
//! it), inf/nan spellings, lone signs and dots, followed by random
//! separators or junk. Compared: return value, dimensions and the values of
//! the ADD (bit for bit).

use std::os::raw::{c_char, c_double, c_int, c_void};

use cudd::cudd::read::CFile;
use cudd::DdNode;
use difftest::ffi;
use difftest::{CSide, RSide, Rng};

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
        dd: *mut ffi::DdManager,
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
    fn Cudd_V(node: CNode) -> c_double;
    fn free(p: *mut c_void);
}

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(default)
}

/// Return value, (nx, ny, m, n) and the values on the 2 assignments of y0.
type Outcome = (i32, (i32, i32, i32, i32), Vec<String>);

fn fmt_val(v: f64) -> String {
    format!("{v:?}/{:x}", v.to_bits())
}

fn run_c(c: &mut CSide, text: &str) -> Outcome {
    let dd = c.dd;
    let mut bytes = text.as_bytes().to_vec();
    // SAFETY: fmemopen over a buffer that outlives fp; all nodes belong to dd.
    unsafe {
        let fp = fmemopen(bytes.as_mut_ptr() as *mut c_void, bytes.len(), c"r".as_ptr());
        assert!(!fp.is_null());
        let mut e: CNode = std::ptr::null_mut();
        let (mut x, mut y, mut xn, mut yn): (*mut CNode, *mut CNode, *mut CNode, *mut CNode) =
            (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        let (mut nx, mut ny, mut m, mut n) = (0, 0, 0, 0);
        let ok = Cudd_addRead(fp, dd, &mut e, &mut x, &mut y, &mut xn, &mut yn, &mut nx, &mut ny, &mut m, &mut n, 0, 2, 1, 2);
        fclose(fp);
        let mut values = Vec::new();
        if ok == 1 {
            let mut inputs = vec![0 as c_int; (ffi::Cudd_ReadSize(dd) as usize).max(2)];
            for a in 0..2 {
                inputs[1] = a;
                values.push(fmt_val(Cudd_V(ffi::Cudd_Eval(dd, e, inputs.as_mut_ptr()))));
            }
            ffi::Cudd_RecursiveDeref(dd, e);
            for i in 0..nx as usize {
                ffi::Cudd_RecursiveDeref(dd, *x.add(i));
                ffi::Cudd_RecursiveDeref(dd, *xn.add(i));
            }
            for i in 0..ny as usize {
                ffi::Cudd_RecursiveDeref(dd, *y.add(i));
                ffi::Cudd_RecursiveDeref(dd, *yn.add(i));
            }
        }
        for p in [x, y, xn, yn] {
            if !p.is_null() {
                free(p as *mut c_void);
            }
        }
        (ok, (nx, ny, m, n), values)
    }
}

fn run_r(r: &mut RSide, text: &str) -> Outcome {
    let dd = &mut r.dd;
    let mut reader = text.as_bytes();
    let mut fp = CFile::new(&mut reader);
    let mut e = DdNode::default();
    let (mut x, mut y, mut xn, mut yn) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut nx, mut ny, mut m, mut n) = (0, 0, 0, 0);
    let ok = dd.add_read(&mut fp, &mut e, &mut x, &mut y, &mut xn, &mut yn, &mut nx, &mut ny, &mut m, &mut n, 0, 2, 1, 2);
    let mut values = Vec::new();
    if ok == 1 {
        let mut inputs = vec![0i32; (dd.read_size() as usize).max(2)];
        for a in 0..2 {
            inputs[1] = a;
            let res = dd.eval(e, &inputs);
            values.push(fmt_val(dd.v(res)));
        }
        dd.recursive_deref(e);
        for i in 0..nx as usize {
            dd.recursive_deref(x[i]);
            dd.recursive_deref(xn[i]);
        }
        for i in 0..ny as usize {
            dd.recursive_deref(y[i]);
            dd.recursive_deref(yn[i]);
        }
    }
    (ok, (nx, ny, m, n), values)
}

/// A random token for `%lf`.
fn token(rng: &mut Rng) -> String {
    let pick = |rng: &mut Rng, v: &[&str]| v[rng.below(v.len())].to_string();
    let mut s = pick(rng, &["", "", "", "+", "-"]);
    match rng.below(12) {
        0 => s += &pick(rng, &["inf", "INF", "infinity", "Infinity", "nan", "NaN", "nan(12)", "in", "infin", "na"]),
        1 => s += &pick(rng, &[".", "", "e5", ".e1", "x1"]),
        k => {
            let hex = k < 6;
            if hex {
                s += &pick(rng, &["0x", "0X"]);
            }
            let digits: &[u8] = if hex { b"0123456789abcdefABCDEF" } else { b"0123456789" };
            let digs = |rng: &mut Rng, max: usize| -> String {
                (0..rng.below(max)).map(|_| digits[rng.below(digits.len())] as char).collect()
            };
            // Long mantissas exercise rounding (hex: beyond 128 bits).
            let long = rng.below(8) == 0;
            s += &digs(rng, if long { 40 } else { 5 });
            if rng.below(2) == 0 {
                s.push('.');
                s += &digs(rng, if long { 40 } else { 5 });
            }
            if rng.below(2) == 0 {
                s += &pick(rng, if hex { &["p", "P"] } else { &["e", "E"] });
                s += &pick(rng, &["", "+", "-"]);
                let ed = pick(rng, &["", "", "0", "3", "17", "308", "1022", "1074", "1080", "99999", "x"]);
                s += &ed;
            }
        }
    }
    s
}

#[test]
fn audit7_add_read_number_syntax_matches_glibc() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1).max(1);
    let mut rng = Rng::new(0xa7_5ead ^ salt);
    let fixed = [
        "1 2\n0 0 1e\n",
        "1 2\n0 0 1e+ 0 1 2\n",
        "1 2\n0 0 1.5e-x\n",
        "1 2\n0 0 0x1p3\n",
        "1 2\n0 0 0x10 0 1 0X1.8P1\n",
        "1 2\n0 0 0x\n",
        "1 2\n0 0 0x.8\n",
        "1 2\n0 0 0x1p\n",
        "1 2\n0 0 -0x1.fffffffffffff8p1023\n",
        "1 2\n0 0 0x1.00000000000000001p0\n",
        "1 2\n0 0 0x1.000000000000080000000000000000001p0\n",
        "1 2\n0 0 0x0.0000000000001p-1022\n",
        "1 2\n0 0 0x1p-1075\n",
        "1 2\n0 0 0x1.0000001p-1075\n",
        "1 2\n0 0 0x1.8p-1074\n",
        "1 2\n0 0 .e1\n",
        "1 2\n0 0 0xg\n",
        "1 2\n0 0 1e5\n",
        "1 2\n0 0 -0X. \n",
        "1 2\n0 0 0x.p1\n",
        "1 2\n0 0 0xp1\n",
        "1 2\n0 0 0x1ep2\n",
        "1 2\n0 0 0.x1\n",
    ];
    let mut c = CSide::new(2);
    let mut r = RSide::new(2);
    let mut oks = 0;
    let total = 3000 * scale as usize;
    for case in 0..fixed.len() + total {
        let text = if case < fixed.len() {
            fixed[case].to_string()
        } else {
            let sep = |rng: &mut Rng| [" ", "\n", "\t", "  ", "\x0b"][rng.below(5)].to_string();
            let mut t = format!("1 2\n0 0 {}", token(&mut rng));
            if rng.below(2) == 0 {
                t += &format!("{}0 1{}{}", sep(&mut rng), sep(&mut rng), token(&mut rng));
            }
            t += &[" ", "\n", "", "x", "\n0"][rng.below(5)];
            t
        };
        let co = run_c(&mut c, &text);
        let ro = run_r(&mut r, &text);
        assert_eq!(co, ro, "case {case}: {text:?}");
        oks += (co.0 == 1) as usize;
    }
    println!("addRead number syntax: {} cases, {oks} accepted", fixed.len() + total);
}
