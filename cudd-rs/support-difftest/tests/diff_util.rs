//! Differential test of `cudd::util` against `util/`: `util_qsort` (final
//! order with many ties), the C printf float conversions used by the port,
//! and `util_print_time`.

use std::ffi::CStr;
use std::os::raw::{c_int, c_void};

use cudd::util::{cfmt, util_print_time, util_qsort, CStringStream};
use support_difftest::{c_format_prec, scaled, Rng};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Item {
    key: i32,
    id: i32,
}

unsafe extern "C" fn item_cmp(a: *const c_void, b: *const c_void) -> c_int {
    let (a, b) = (&*(a as *const Item), &*(b as *const Item));
    a.key - b.key
}

#[test]
fn util_qsort_order_matches_c() {
    let mut rng = Rng::seeded(123);
    let mut cases = 0;
    for _ in 0..scaled(20_000) {
        let n = match rng.below(4) {
            0 => rng.below(8) as usize,
            1 => rng.below(40) as usize,
            _ => rng.below(400) as usize,
        };
        let range = [1u64, 2, 3, 10, 100, 1 << 20][rng.below(6) as usize];
        let mut v: Vec<Item> = (0..n)
            .map(|i| Item {
                key: rng.below(range) as i32 - (range / 2) as i32,
                id: i as i32,
            })
            .collect();
        match rng.below(4) {
            0 => v.sort_by_key(|x| x.key),
            1 => v.sort_by_key(|x| -x.key),
            _ => {}
        }
        let mut c = v.clone();
        unsafe {
            support_difftest::util_qsort(
                c.as_mut_ptr() as *mut c_void,
                n as c_int,
                std::mem::size_of::<Item>() as c_int,
                item_cmp,
            )
        };
        util_qsort(&mut v, |a, b| a.key - b.key);
        assert_eq!(v, c);
        cases += 1;
    }
    eprintln!("util_qsort difftest: {} arrays", cases);
}

fn gen_double(rng: &mut Rng) -> f64 {
    match rng.below(8) {
        0 => [0.0, -0.0, f64::INFINITY, f64::NEG_INFINITY, f64::NAN, -f64::NAN, 0.5, 2.5, 1e-5, 1e22, 5e-324]
            [rng.below(11) as usize],
        1 => f64::from_bits(rng.next_u64()),
        2 => rng.range(-100_000, 100_000) as f64 / [1.0, 8.0, 1000.0][rng.below(3) as usize],
        3 => (rng.range(1, 99999) as f64 + 0.5) * 10f64.powi(rng.range(-8, 8) as i32),
        _ => {
            let m = (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
            m * 10f64.powi(rng.range(-30, 30) as i32) * if rng.chance(1, 2) { -1.0 } else { 1.0 }
        }
    }
}

#[test]
fn printf_float_conversions_match_c() {
    let mut rng = Rng::seeded(321);
    let n = scaled(200_000);
    for _ in 0..n {
        let v = gen_double(&mut rng);
        let p = rng.range(0, 17) as i32;
        assert_eq!(cfmt::fmt_e(v, p as usize, false), c_format_prec("%.*e", p, v), "%.{}e of {:e}", p, v);
        assert_eq!(cfmt::fmt_e(v, p as usize, true), c_format_prec("%.*E", p, v), "%.{}E of {:e}", p, v);
        assert_eq!(cfmt::fmt_g(v, p as usize, false, false), c_format_prec("%.*g", p, v), "%.{}g of {:e}", p, v);
        assert_eq!(cfmt::fmt_g(v, p as usize, true, false), c_format_prec("%#.*g", p, v), "%#.{}g of {:e}", p, v);
        assert_eq!(cfmt::fmt_g(v, p as usize, false, true), c_format_prec("%.*G", p, v), "%.{}G of {:e}", p, v);
        if v.abs() < 1e60 || !v.is_finite() {
            assert_eq!(cfmt::fmt_f(v, p as usize), c_format_prec("%.*f", p, v), "%.{}f of {:e}", p, v);
        }
        let mut ss = CStringStream::new();
        ss.append_double(v);
        assert_eq!(ss.string(), c_format_prec("%.*g", 6, v));
    }
    eprintln!("printf difftest: {} values x 6 conversions", n);
}

#[test]
fn print_time_matches_c() {
    let mut rng = Rng::seeded(5);
    for _ in 0..scaled(20_000) {
        let t = match rng.below(3) {
            0 => rng.below(100_000),
            1 => rng.next_u64() >> 20,
            _ => rng.next_u64(),
        };
        let c = unsafe { CStr::from_ptr(support_difftest::util_print_time(t as _)) }.to_str().unwrap().to_string();
        assert_eq!(util_print_time(t), c);
    }
}
