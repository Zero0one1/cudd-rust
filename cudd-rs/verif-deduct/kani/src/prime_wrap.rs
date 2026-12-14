//! `Cudd_Prime` above the proved range (`../src/prime.rs` proves
//! `p <= 4294836197`). Exhaustive test of the library function on every
//! `p` in `[65535^2, 2^32)`, where `i * i` wraps in the trial-division loop.

#[cfg(test)]
mod tests {
    use cudd::cudd::table::cudd_prime;

    fn is_prime(n: u64) -> bool {
        if n < 2 {
            return false;
        }
        if n % 2 == 0 {
            return n == 2;
        }
        let mut i = 3u64;
        while i * i <= n {
            if n % i == 0 {
                return false;
            }
            i += 2;
        }
        true
    }

    /// Result: `cudd_prime(p)` is the next prime for all p up to 4294967279
    /// (the second-largest u32 prime). The largest u32 prime, 4294967291, is
    /// rejected: `i` runs on with wrapped squares until `i == p` divides `p`.
    /// So every `p > 4294967279` gives 1 (the candidate wraps to 0, then 1).
    /// Release build: about 3 min, mostly the 13 calls with 4294967280 <= p <= 4294967291 (about 7 s each).
    #[test]
    #[ignore = "exhaustive; run with --release -- --ignored"]
    fn cudd_prime_wrap_range_exhaustive() {
        let lo: u64 = 65535 * 65535;
        let mut next: u64 = u64::MAX; // smallest prime >= c that C accepts
        let mut c: u64 = (1u64 << 32) - 1;
        while c >= lo {
            if is_prime(c) && c != 4294967291 {
                next = c;
            }
            let r = cudd_prime(c as u32) as u64;
            if next == u64::MAX {
                assert_eq!(r, 1, "p = {c}");
            } else {
                assert_eq!(r, next, "p = {c}");
            }
            c -= 1;
        }
        assert_eq!(cudd_prime(4294967279), 4294967279);
        assert_eq!(cudd_prime(4294967280), 1);
    }
}
