//! Real-valued functions of Boolean variables: the model of an ADD.

use std::collections::HashSet;
use std::fmt;

use crate::tt::{level_table, Tt, MAX_VARS};

/// A function `{0,1}^n -> f64` (the meaning of a CUDD ADD).
///
/// Minterm `m` assigns variable index `i` the value `(m >> i) & 1`.
#[derive(Clone, PartialEq)]
pub struct AddFn {
    n: usize,
    v: Vec<f64>,
}

impl AddFn {
    /// The constant function `c`.
    pub fn constant(n: usize, c: f64) -> AddFn {
        assert!(n <= MAX_VARS);
        AddFn { n, v: vec![c; 1 << n] }
    }
    /// The ADD projection function of `x_i` (1 where `x_i = 1`, 0 elsewhere).
    pub fn var(n: usize, i: usize) -> AddFn {
        assert!(i < n);
        AddFn::from_fn(n, |m| ((m >> i) & 1) as f64)
    }
    /// Builds `m -> f(m)`.
    pub fn from_fn(n: usize, f: impl FnMut(u32) -> f64) -> AddFn {
        assert!(n <= MAX_VARS);
        AddFn { n, v: (0..(1u32 << n)).map(f).collect() }
    }
    /// The 0-1 ADD of a Boolean function (what `Cudd_BddToAdd` computes).
    pub fn from_tt(t: &Tt) -> AddFn {
        AddFn::from_fn(t.n(), |m| if t.get(m) { 1.0 } else { 0.0 })
    }
    /// Number of variables.
    pub fn n(&self) -> usize {
        self.n
    }
    /// Value at minterm `m`.
    pub fn get(&self, m: u32) -> f64 {
        self.v[m as usize]
    }
    /// All values, indexed by minterm.
    pub fn values(&self) -> &[f64] {
        &self.v
    }
    /// Sets the value at minterm `m`.
    pub fn set(&mut self, m: u32, x: f64) {
        self.v[m as usize] = x;
    }
    /// Pointwise unary map.
    pub fn map(&self, f: impl Fn(f64) -> f64) -> AddFn {
        AddFn { n: self.n, v: self.v.iter().map(|&x| f(x)).collect() }
    }
    /// Pointwise binary map.
    pub fn zip(&self, o: &AddFn, f: impl Fn(f64, f64) -> f64) -> AddFn {
        assert_eq!(self.n, o.n);
        AddFn { n: self.n, v: self.v.iter().zip(&o.v).map(|(&a, &b)| f(a, b)).collect() }
    }
    /// Boolean function `m -> p(f(m))`.
    pub fn to_tt_by(&self, p: impl Fn(f64) -> bool) -> Tt {
        Tt::from_fn(self.n, |m| p(self.get(m)))
    }
    /// `Some(b)` iff this is a 0-1 ADD equal to the 0-1 image of a Boolean function.
    pub fn as_01(&self) -> Option<Tt> {
        if self.v.iter().all(|&x| x == 0.0 || x == 1.0) {
            Some(self.to_tt_by(|x| x == 1.0))
        } else {
            None
        }
    }
    /// `true` iff `self` is a 0-1 ADD.
    pub fn is_01(&self) -> bool {
        self.as_01().is_some()
    }
    /// Cofactor `x_i = b` (still over `n` variables).
    pub fn cofactor(&self, i: usize, b: bool) -> AddFn {
        let bit = 1u32 << i;
        AddFn::from_fn(self.n, |m| self.get(if b { m | bit } else { m & !bit }))
    }
    /// `true` iff the function depends on `x_i` (exact comparison of values).
    pub fn depends_on(&self, i: usize) -> bool {
        let (a, b) = (self.cofactor(i, false), self.cofactor(i, true));
        a.v.iter().zip(&b.v).any(|(x, y)| !same_value(*x, *y))
    }
    /// Support as a bitmask.
    pub fn support(&self) -> u32 {
        (0..self.n).filter(|&i| self.depends_on(i)).fold(0, |s, i| s | (1 << i))
    }
    /// `Some(c)` iff the function is constant.
    pub fn as_const(&self) -> Option<f64> {
        let c = self.v[0];
        if self.v.iter().all(|&x| same_value(x, c)) {
            Some(c)
        } else {
            None
        }
    }
    /// Pointwise equality up to absolute/relative tolerance `eps`
    /// (infinities and NaNs must match exactly).
    pub fn approx_eq(&self, o: &AddFn, eps: f64) -> bool {
        self.n == o.n && self.v.iter().zip(&o.v).all(|(&a, &b)| approx_eq_f64(a, b, eps))
    }
    /// Number of nodes of the reduced ordered ADD for this function under `order`,
    /// counting the distinct reachable constant nodes (what `Cudd_DagSize` returns).
    /// Constants are distinguished by exact value (with `-0.0 == 0.0`).
    pub fn dag_size(&self, order: &[usize]) -> usize {
        let levels = level_table(self.n, order, |m| key(self.get(m)));
        let n = self.n;
        let mut count = 0;
        for k in 0..n {
            let len = 1usize << (n - k);
            let mut seen: HashSet<&[u64]> = HashSet::new();
            for chunk in levels.chunks(len) {
                let (lo, hi) = chunk.split_at(len / 2);
                if lo != hi {
                    seen.insert(chunk);
                }
            }
            count += seen.len();
        }
        let leaves: HashSet<u64> = levels.iter().copied().collect();
        count + leaves.len()
    }
}

fn key(x: f64) -> u64 {
    if x == 0.0 {
        0
    } else {
        x.to_bits()
    }
}

/// Exact value identity used for constants (`-0.0 == 0.0`, NaN == NaN).
pub fn same_value(a: f64, b: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

/// Approximate equality of two reals: exact for infinities/NaN, otherwise
/// `|a-b| <= eps * max(1, |a|, |b|)`.
pub fn approx_eq_f64(a: f64, b: f64, eps: f64) -> bool {
    if a.is_nan() || b.is_nan() {
        return a.is_nan() && b.is_nan();
    }
    if a.is_infinite() || b.is_infinite() {
        return a == b;
    }
    (a - b).abs() <= eps * 1f64.max(a.abs()).max(b.abs())
}

impl fmt::Debug for AddFn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AddFn{{n={}, {:?}}}", self.n, self.v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes() {
        let id = crate::identity_order(2);
        assert_eq!(AddFn::constant(2, 3.0).dag_size(&id), 1);
        assert_eq!(AddFn::var(2, 1).dag_size(&id), 3);
        let f = AddFn::from_fn(2, |m| m as f64);
        assert_eq!(f.dag_size(&id), 3 + 4);
    }
}
