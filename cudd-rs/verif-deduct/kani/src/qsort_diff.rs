//! `util_qsort` tie order against C (`src_c/util/ucbqsort.c`): the Verus
//! proof (`../src/qsort.rs`) covers permutation and sortedness, not the order
//! of equal keys. This test prints the order the library leaves for (key,
//! index) records compared on key only. The inputs are every array of
//! length <= 9 over keys {0,1,2} plus 20000 LCG arrays (length < 200, 1..6
//! distinct keys). It compares the text with the output of the C driver
//! (`../qsort_diff_driver.c`, built against the unmodified ucbqsort.c), given
//! in `QSORT_C_OUT`.

#[cfg(test)]
mod tests {
    use cudd::util::util_qsort;

    fn run(keys: &[i32], out: &mut String) {
        let mut r: Vec<(i32, usize)> = keys.iter().copied().zip(0..).collect();
        util_qsort(&mut r, |a, b| if a.0 < b.0 { -1 } else if a.0 > b.0 { 1 } else { 0 });
        for x in &r {
            out.push_str(&x.1.to_string());
            out.push(' ');
        }
        out.push('\n');
    }

    pub fn rust_output() -> String {
        let mut out = String::new();
        for n in 0..=9u32 {
            for c in 0..3u64.pow(n) {
                let mut x = c;
                let keys: Vec<i32> = (0..n).map(|_| { let k = (x % 3) as i32; x /= 3; k }).collect();
                run(&keys, &mut out);
            }
        }
        let mut s: u64 = 12345;
        for _ in 0..20000 {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let n = ((s >> 33) % 200) as usize;
            let m = 1 + ((s >> 20) % 6);
            let mut keys = Vec::with_capacity(n);
            for _ in 0..n {
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                keys.push(((s >> 33) % m) as i32);
            }
            run(&keys, &mut out);
        }
        out
    }

    #[test]
    #[ignore = "needs QSORT_C_OUT (output of qsort_diff_driver.c)"]
    fn util_qsort_tie_order_equals_c() {
        let path = std::env::var("QSORT_C_OUT").expect("QSORT_C_OUT");
        let c = std::fs::read_to_string(path).unwrap();
        let r = rust_output();
        assert_eq!(c.lines().count(), 49524);
        for (k, (a, b)) in c.lines().zip(r.lines()).enumerate() {
            assert_eq!(a, b, "input #{k}");
        }
        assert_eq!(c, r);
    }
}
