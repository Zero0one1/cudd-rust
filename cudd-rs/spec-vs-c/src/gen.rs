//! Deterministic random generators for spec inputs (no external crates).

use spec::{AddFn, Cube, Family, Tt};

/// SplitMix64 pseudo-random generator.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    /// A generator from a seed.
    pub fn new(seed: u64) -> Rng {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15)
    }
    /// A generator derived from a seed and a list of discriminators (op name, n, case...).
    pub fn derive(seed: u64, tag: &str, a: u64, b: u64) -> Rng {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in tag.bytes() {
            h = (h ^ byte as u64).wrapping_mul(0x100_0000_01b3);
        }
        let mut r = Rng::new(seed ^ h ^ a.wrapping_mul(0xA24B_AED4_963E_E407) ^ b.wrapping_mul(0x9FB2_1C65_1E98_DF25));
        r.next_u64();
        r
    }
    /// Next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in `0..n` (`n > 0`).
    pub fn below(&mut self, n: u64) -> u64 {
        assert!(n > 0);
        self.next_u64() % n
    }
    /// Uniform in `lo..=hi`.
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below((hi - lo + 1) as u64) as i64
    }
    /// Uniform in `[0,1)`.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    /// `true` with probability `p`.
    pub fn chance(&mut self, p: f64) -> bool {
        self.unit() < p
    }
    /// A random element of a non-empty slice.
    pub fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len() as u64) as usize]
    }
    /// A uniformly random permutation of `0..n`.
    pub fn perm(&mut self, n: usize) -> Vec<usize> {
        let mut p: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            let j = self.below(i as u64 + 1) as usize;
            p.swap(i, j);
        }
        p
    }
    /// A random bitmask over `n` bits where each bit is set with probability `p`.
    pub fn mask(&mut self, n: usize, p: f64) -> u32 {
        (0..n).filter(|_| self.chance(p)).fold(0, |m, i| m | (1 << i))
    }
}

/// A random Boolean function of `n` variables, mixing structured shapes and edge cases:
/// constants, literals, cubes, small sums of products, parities, and random tables of
/// varied density.
pub fn tt(r: &mut Rng, n: usize) -> Tt {
    match r.below(10) {
        0 => Tt::constant(n, r.chance(0.5)),
        1 if n > 0 => Tt::literal(n, r.below(n as u64) as usize, r.chance(0.5)),
        2 => cube(r, n).to_tt(n),
        3 | 4 => {
            let k = r.range(1, 4);
            (0..k).fold(Tt::zero(n), |acc, _| acc.or(&cube(r, n).to_tt(n)))
        }
        5 if n > 0 => {
            let vs = r.mask(n, 0.5);
            let p = Tt::from_fn(n, |m| (m & vs).count_ones() % 2 == 1);
            if r.chance(0.5) {
                p.not()
            } else {
                p
            }
        }
        _ => {
            let d = *r.pick(&[0.05, 0.2, 0.5, 0.8, 0.95]);
            Tt::from_fn(n, |_| r.chance(d))
        }
    }
}

/// A random function that is different from the constants whenever `n > 0`.
pub fn tt_nonconst(r: &mut Rng, n: usize) -> Tt {
    for _ in 0..32 {
        let t = tt(r, n);
        if t.as_const().is_none() || n == 0 {
            return t;
        }
    }
    if n == 0 {
        Tt::one(0)
    } else {
        Tt::var(n, 0)
    }
}

/// A random non-zero function.
pub fn tt_nonzero(r: &mut Rng, n: usize) -> Tt {
    let t = tt(r, n);
    if t.is_zero() {
        Tt::one(n)
    } else {
        t
    }
}

/// A random cube (possibly empty = constant 1, possibly a full minterm).
pub fn cube(r: &mut Rng, n: usize) -> Cube {
    let p = *r.pick(&[0.0, 0.2, 0.5, 1.0]);
    let vars = r.mask(n, p);
    let pos = vars & r.mask(n, 0.5);
    Cube { pos, neg: vars & !pos }
}

/// A random set of variables (bitmask), including the empty and full sets.
pub fn var_set(r: &mut Rng, n: usize) -> u32 {
    match r.below(8) {
        0 => 0,
        1 => (1u32 << n) - 1,
        _ => r.mask(n, 0.4),
    }
}

/// A random ADD: 0-1 ADDs, small integers, few distinct values, fractional values,
/// and constants.
pub fn add(r: &mut Rng, n: usize) -> AddFn {
    match r.below(8) {
        0 => AddFn::constant(n, small_value(r)),
        1 | 2 => AddFn::from_tt(&tt(r, n)),
        3 => {
            let a = small_value(r);
            let b = small_value(r);
            let t = tt(r, n);
            AddFn::from_fn(n, |m| if t.get(m) { a } else { b })
        }
        4 => AddFn::from_fn(n, |_| r.range(-3, 3) as f64 * 0.5),
        _ => AddFn::from_fn(n, |_| r.range(0, 5) as f64),
    }
}

/// A random small real constant (integers and halves in `[-4, 4]`).
pub fn small_value(r: &mut Rng) -> f64 {
    *r.pick(&[0.0, 1.0, 2.0, 3.0, -1.0, -2.0, 0.5, 4.0, -0.5])
}

/// A random family of subsets of `{0..nz-1}`, including the empty family and `{∅}`.
pub fn family(r: &mut Rng, nz: usize) -> Family {
    match r.below(10) {
        0 => Family::empty(nz),
        1 => Family::base(nz),
        2 => Family::from_sets(nz, [r.mask(nz, 0.5)]),
        3 | 4 => {
            let k = r.range(1, 6);
            Family::from_sets(nz, (0..k).map(|_| r.mask(nz, 0.4)))
        }
        _ => {
            let d = *r.pick(&[0.05, 0.2, 0.5, 0.8]);
            Family::from_sets(nz, (0..(1u32 << nz)).filter(|_| r.chance(d)))
        }
    }
}
