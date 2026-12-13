//! Differential test of `cudd::cudd::apa` against `cudd/cuddApa.c`: the
//! arithmetic and printing functions on random numbers, and the
//! minterm-counting functions on random BDDs and ADDs built by the C library
//! (the Rust functions walk the C DAG through an `ApaDdView`).

use std::ffi::CStr;
use std::os::raw::{c_int, c_void};

use cudd::cudd::apa::*;
use support_difftest::*;

fn gen_number(rng: &mut Rng, digits: i32) -> Vec<u32> {
    let style = rng.below(5);
    (0..digits)
        .map(|i| match style {
            0 => 0,
            1 => {
                if i + 1 == digits {
                    rng.below(1000) as u32
                } else {
                    0
                }
            }
            _ => match rng.below(6) {
                0 => 0,
                1 => u32::MAX,
                2 => rng.below(10) as u32,
                _ => rng.next_u32(),
            },
        })
        .collect()
}

fn s<F: FnOnce(&mut Vec<u8>) -> i32>(f: F) -> (i32, String) {
    let mut v = Vec::new();
    let r = f(&mut v);
    (r, String::from_utf8(v).unwrap())
}

#[test]
fn apa_arithmetic_and_printing_match_c() {
    let mut rng = Rng::seeded(555);
    for b in -100..3000 {
        assert_eq!(apa_number_of_digits(b), unsafe { Cudd_ApaNumberOfDigits(b) });
    }
    let n_cases = scaled(60_000);
    for case in 0..n_cases {
        let d = rng.range(1, 8) as i32;
        let d2 = rng.range(1, 8) as i32;
        let a = gen_number(&mut rng, d);
        let b = gen_number(&mut rng, d);
        let b2 = gen_number(&mut rng, d2);
        let ctx = format!("case {} a {:x?} b {:x?}", case, a, b);
        let du = d as usize;
        unsafe {
            // Add / Subtract (plain and with the C aliasing patterns).
            let (mut rs, mut cs) = (vec![0u32; du], vec![0u32; du]);
            let rc = apa_add(d, &a, &b, &mut rs);
            let cc = Cudd_ApaAdd(d, a.as_ptr(), b.as_ptr(), cs.as_mut_ptr());
            assert_eq!((rc, &rs), (cc, &cs), "add {}", ctx);
            let mut rs = b.clone();
            let mut cs = b.clone();
            let rc = apa_add_in_place(d, &a, &mut rs);
            let cc = Cudd_ApaAdd(d, a.as_ptr(), cs.as_ptr(), cs.as_mut_ptr());
            assert_eq!((rc, &rs), (cc, &cs), "add in place {}", ctx);
            let (mut rs, mut cs) = (vec![0u32; du], vec![0u32; du]);
            let rc = apa_subtract(d, &a, &b, &mut rs);
            let cc = Cudd_ApaSubtract(d, a.as_ptr(), b.as_ptr(), cs.as_mut_ptr());
            assert_eq!((rc, &rs), (cc, &cs), "subtract {}", ctx);

            // Divisions.
            let divisor = match rng.below(4) {
                0 => 10,
                1 => 1,
                2 => u32::MAX,
                _ => rng.next_u32().max(1),
            };
            let (mut rq, mut cq) = (vec![0u32; du], vec![0u32; du]);
            let rr = apa_short_division(d, &a, divisor, &mut rq);
            let cr = Cudd_ApaShortDivision(d, a.as_ptr(), divisor, cq.as_mut_ptr());
            assert_eq!((rr, &rq), (cr, &cq), "short division by {} {}", divisor, ctx);
            let mut rq = a.clone();
            let mut cq = a.clone();
            let rr = apa_short_division_in_place(d, &mut rq, divisor);
            let cr = Cudd_ApaShortDivision(d, cq.as_ptr(), divisor, cq.as_mut_ptr());
            assert_eq!((rr, &rq), (cr, &cq), "short division in place {}", ctx);
            let idiv = match rng.below(5) {
                0 => 0,
                1 => 1,
                2 => 3,
                3 => u32::MAX,
                _ => rng.next_u32(),
            };
            let (mut rq, mut cq) = (vec![0u32; du], vec![0u32; du]);
            let rr = apa_int_division(d, &a, idiv, &mut rq);
            let cr = Cudd_ApaIntDivision(d, a.as_ptr(), idiv, cq.as_mut_ptr());
            assert_eq!((rr, &rq), (cr, &cq), "int division by {} {}", idiv, ctx);

            // Shift, literal, power of two.
            let inb = [0u32, 1, rng.next_u32()][rng.below(3) as usize];
            let (mut rs, mut cs) = (vec![0u32; du], vec![0u32; du]);
            apa_shift_right(d, inb, &a, &mut rs);
            Cudd_ApaShiftRight(d, inb, a.as_ptr(), cs.as_mut_ptr());
            assert_eq!(rs, cs, "shift right {}", ctx);
            let mut rs = a.clone();
            let mut cs = a.clone();
            apa_shift_right_in_place(d, inb, &mut rs);
            Cudd_ApaShiftRight(d, inb, cs.as_ptr(), cs.as_mut_ptr());
            assert_eq!(rs, cs, "shift right in place {}", ctx);
            let lit = rng.next_u32();
            let mut rs = a.clone();
            let mut cs = a.clone();
            apa_set_to_literal(d, &mut rs, lit);
            Cudd_ApaSetToLiteral(d, cs.as_mut_ptr(), lit);
            assert_eq!(rs, cs, "literal {}", ctx);
            // Powers below -31 make C index past the array (undefined behaviour).
            let power = rng.range(-31, 300) as i32;
            apa_power_of_two(d, &mut rs, power);
            Cudd_ApaPowerOfTwo(d, cs.as_mut_ptr(), power);
            assert_eq!(rs, cs, "power of two {} {}", power, ctx);

            // Comparisons.
            assert_eq!(
                apa_compare(d, &a, d2, &b2),
                Cudd_ApaCompare(d, a.as_ptr(), d2, b2.as_ptr()),
                "compare {}",
                ctx
            );
            assert_eq!(apa_compare(d, &a, d, &a), 0);
            let dens = [0u32, 1, 2, 7, u32::MAX, rng.next_u32()];
            let den1 = dens[rng.below(6) as usize];
            let den2 = if rng.chance(1, 3) { den1 } else { dens[rng.below(6) as usize] };
            let b3 = if rng.chance(1, 3) { a.clone() } else { b2.clone() };
            let d3 = if b3.len() == du { d } else { d2 };
            assert_eq!(
                apa_compare_ratios(d, &a, den1, d3, &b3, den2),
                Cudd_ApaCompareRatios(d, a.as_ptr(), den1, d3, b3.as_ptr(), den2),
                "compare ratios {}/{} {}",
                den1,
                den2,
                ctx
            );

            // Printing.
            let c = capture(|fp| Cudd_ApaPrintHex(fp, d, a.as_ptr()));
            assert_eq!(s(|f| apa_print_hex(f, d, &a)), c, "hex {}", ctx);
            let c = capture(|fp| Cudd_ApaPrintDecimal(fp, d, a.as_ptr()));
            assert_eq!(s(|f| apa_print_decimal(f, d, &a)), c, "decimal {}", ctx);
            let p = Cudd_ApaStringDecimal(d, a.as_ptr());
            let cstr = CStr::from_ptr(p).to_str().unwrap().to_string();
            free(p as *mut c_void);
            assert_eq!(apa_string_decimal(d, &a), cstr, "string decimal {}", ctx);
            let precision = rng.range(0, 35) as i32;
            let c = capture(|fp| Cudd_ApaPrintExponential(fp, d, a.as_ptr(), precision));
            assert_eq!(s(|f| apa_print_exponential(f, d, &a, precision)), c, "exponential {} {}", precision, ctx);
        }
    }
    eprintln!("apa arithmetic difftest: {} random cases", n_cases);
}

/// Exponential printing of numbers whose digits force rounding ties and
/// carries (`...4999`, `...5000`, `...9999`, `...5001`).
#[test]
fn apa_exponential_rounding_match_c() {
    let mut n = 0;
    let mut rng = Rng::seeded(77);
    for _ in 0..scaled(4000) {
        let d = rng.range(1, 4) as i32;
        // Build a decimal string with a rounding-sensitive tail, then
        // convert it to an APA number by repeated multiply-add.
        let len = rng.range(2, (d * 9) as i64) as usize;
        let mut digits: Vec<u8> = (0..len).map(|_| rng.below(10) as u8).collect();
        digits[0] = rng.range(1, 9) as u8;
        let tails: [&[u8]; 5] = [&[4, 9, 9, 9], &[5, 0, 0, 0], &[9, 9, 9, 9], &[5, 0, 0, 1], &[5]];
        let tail = tails[rng.below(5) as usize];
        let cut = rng.range(1, len as i64) as usize;
        for (i, &t) in tail.iter().enumerate() {
            if cut + i < len {
                digits[cut + i] = t;
            }
        }
        let mut num = vec![0u32; d as usize];
        for &dg in &digits {
            // num = num * 10 + dg
            let mut carry = dg as u64;
            for x in num.iter_mut().rev() {
                let v = *x as u64 * 10 + carry;
                *x = v as u32;
                carry = v >> 32;
            }
        }
        for precision in 1..12 {
            let c = capture(|fp| unsafe { Cudd_ApaPrintExponential(fp, d, num.as_ptr(), precision) });
            assert_eq!(s(|f| apa_print_exponential(f, d, &num, precision)), c);
            n += 1;
        }
    }
    eprintln!("apa exponential rounding difftest: {} cases", n);
}

/// `ApaDdView` over a C manager: nodes are C pointer values.
struct CView {
    dd: *mut DdManager,
}

impl ApaDdView for CView {
    type Node = usize;

    fn regular(&self, n: usize) -> usize {
        n & !1
    }
    fn is_complement(&self, n: usize) -> bool {
        n & 1 != 0
    }
    fn not(&self, n: usize) -> usize {
        n ^ 1
    }
    fn is_constant(&self, n: usize) -> bool {
        unsafe { Cudd_IsConstant(n as *mut CDdNode) != 0 }
    }
    fn then_child(&self, n: usize) -> usize {
        unsafe { (*(n as *mut CDdNode)).t as usize }
    }
    fn else_child(&self, n: usize) -> usize {
        unsafe { (*(n as *mut CDdNode)).e as usize }
    }
    fn ref_count(&self, n: usize) -> u32 {
        unsafe { (*(n as *mut CDdNode)).ref_ }
    }
    fn background(&self) -> usize {
        unsafe { Cudd_ReadBackground(self.dd) as usize }
    }
    fn one(&self) -> usize {
        unsafe { Cudd_ReadOne(self.dd) as usize }
    }
    fn dag_size(&self, n: usize) -> i32 {
        unsafe { Cudd_DagSize(n as *mut CDdNode) }
    }
}

#[test]
fn apa_minterm_counts_match_c() {
    let mut rng = Rng::seeded(9001);
    let mut n_funcs = 0;
    for round in 0..scaled(40) {
        let nv = rng.range(1, 14) as i32;
        unsafe {
            let dd = Cudd_Init(nv as u32, 0, 256, 262144, 0);
            assert!(!dd.is_null());
            let view = CView { dd };
            let mut funcs: Vec<*mut CDdNode> = Vec::new();
            for i in 0..nv {
                let v = Cudd_bddIthVar(dd, i);
                Cudd_Ref(v);
                funcs.push(v);
            }
            let one = Cudd_ReadOne(dd);
            Cudd_Ref(one);
            funcs.push(one);
            for _ in 0..60 {
                let pick = |rng: &mut Rng, f: &Vec<*mut CDdNode>| {
                    let p = f[rng.below(f.len() as u64) as usize];
                    if rng.chance(1, 2) {
                        (p as usize ^ 1) as *mut CDdNode
                    } else {
                        p
                    }
                };
                let f = pick(&mut rng, &funcs);
                let g = pick(&mut rng, &funcs);
                let h = pick(&mut rng, &funcs);
                let r = match rng.below(4) {
                    0 => Cudd_bddAnd(dd, f, g),
                    1 => Cudd_bddOr(dd, f, g),
                    2 => Cudd_bddXor(dd, f, g),
                    _ => Cudd_bddIte(dd, f, g, h),
                };
                assert!(!r.is_null());
                Cudd_Ref(r);
                funcs.push(r);
            }
            // Some ADDs (background = zero).
            let mut adds = Vec::new();
            for k in 0..10 {
                let a = Cudd_BddToAdd(dd, funcs[funcs.len() - 1 - k]);
                Cudd_Ref(a);
                adds.push(a);
            }
            for (i, &f) in funcs.iter().chain(adds.iter()).enumerate() {
                for &node in &[f, (f as usize ^ (i < funcs.len()) as usize) as *mut CDdNode] {
                    let nvars = [nv, nv + 1, rng.range(0, 40) as i32, rng.range(60, 300) as i32][rng.below(4) as usize];
                    let ctx = format!("round {} func {} nvars {}", round, i, nvars);
                    let mut cdigits: c_int = 0;
                    let cnum = Cudd_ApaCountMinterm(dd, node, nvars, &mut cdigits);
                    assert!(!cnum.is_null());
                    let cvec = std::slice::from_raw_parts(cnum, cdigits as usize).to_vec();
                    free(cnum as *mut c_void);
                    let (rvec, rdigits) = apa_count_minterm(&view, node as usize, nvars).unwrap();
                    assert_eq!((rdigits, rvec), (cdigits, cvec), "count {}", ctx);
                    let c = capture(|fp| Cudd_ApaPrintMinterm(fp, dd, node, nvars));
                    assert_eq!(s(|fp| apa_print_minterm(fp, &view, node as usize, nvars)), c, "print {}", ctx);
                    let precision = rng.range(1, 20) as i32;
                    let c = capture(|fp| Cudd_ApaPrintMintermExp(fp, dd, node, nvars, precision));
                    assert_eq!(
                        s(|fp| apa_print_minterm_exp(fp, &view, node as usize, nvars, precision)),
                        c,
                        "print exp {}",
                        ctx
                    );
                    let c = capture(|fp| Cudd_ApaPrintDensity(fp, dd, node, nvars));
                    assert_eq!(s(|fp| apa_print_density(fp, &view, node as usize, nvars)), c, "density {}", ctx);
                    n_funcs += 1;
                }
            }
            for f in funcs.into_iter().chain(adds) {
                Cudd_RecursiveDeref(dd, f);
            }
            assert_eq!(Cudd_CheckZeroRef(dd), 0);
            Cudd_Quit(dd);
        }
    }
    eprintln!("apa minterm difftest: {} (function, nvars) pairs", n_funcs);
}
