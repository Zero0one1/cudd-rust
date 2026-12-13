//! Truth tables: the model of a Boolean function (the meaning of a BDD).

use std::collections::HashSet;
use std::fmt;

/// Largest number of variables a [`Tt`] (or [`crate::AddFn`], [`crate::Family`]) may have.
pub const MAX_VARS: usize = 12;

/// A Boolean function of `n` variables, stored as a bitset of its `2^n` minterms.
///
/// Minterm `m` assigns variable index `i` the value `(m >> i) & 1`.
/// Two `Tt`s are equal iff they have the same `n` and the same values.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Tt {
    n: usize,
    w: Vec<u64>,
}

fn words(n: usize) -> usize {
    ((1usize << n) + 63) / 64
}

fn tail_mask(n: usize) -> u64 {
    if n >= 6 {
        u64::MAX
    } else {
        (1u64 << (1u32 << n)) - 1
    }
}

impl Tt {
    /// The constant-0 function of `n` variables.
    pub fn zero(n: usize) -> Tt {
        assert!(n <= MAX_VARS, "Tt: n = {n} > MAX_VARS");
        Tt { n, w: vec![0; words(n)] }
    }
    /// The constant-1 function of `n` variables.
    pub fn one(n: usize) -> Tt {
        Tt::zero(n).not()
    }
    /// The constant function with value `b`.
    pub fn constant(n: usize, b: bool) -> Tt {
        if b {
            Tt::one(n)
        } else {
            Tt::zero(n)
        }
    }
    /// The projection function `x_i`.
    pub fn var(n: usize, i: usize) -> Tt {
        assert!(i < n, "Tt::var: index {i} out of range (n = {n})");
        Tt::from_fn(n, |m| (m >> i) & 1 == 1)
    }
    /// The literal `x_i` (`phase == true`) or `x_i'` (`phase == false`).
    pub fn literal(n: usize, i: usize, phase: bool) -> Tt {
        let v = Tt::var(n, i);
        if phase {
            v
        } else {
            v.not()
        }
    }
    /// Builds the function `m -> f(m)`.
    pub fn from_fn(n: usize, mut f: impl FnMut(u32) -> bool) -> Tt {
        let mut t = Tt::zero(n);
        for m in 0..(1u32 << n) {
            if f(m) {
                t.set(m, true);
            }
        }
        t
    }
    /// The function whose on-set is exactly `ms`.
    pub fn from_minterms(n: usize, ms: impl IntoIterator<Item = u32>) -> Tt {
        let mut t = Tt::zero(n);
        for m in ms {
            t.set(m, true);
        }
        t
    }
    /// Number of variables.
    pub fn n(&self) -> usize {
        self.n
    }
    /// `2^n`.
    pub fn size(&self) -> u32 {
        1u32 << self.n
    }
    /// Value at minterm `m`.
    pub fn get(&self, m: u32) -> bool {
        let m = m as usize;
        (self.w[m / 64] >> (m % 64)) & 1 == 1
    }
    /// Sets the value at minterm `m`.
    pub fn set(&mut self, m: u32, b: bool) {
        let m = m as usize;
        assert!(m < (1usize << self.n));
        if b {
            self.w[m / 64] |= 1 << (m % 64);
        } else {
            self.w[m / 64] &= !(1 << (m % 64));
        }
    }
    /// The raw words (little-endian bit order: minterm `m` is bit `m % 64` of word `m / 64`).
    pub fn words(&self) -> &[u64] {
        &self.w
    }
    /// Number of minterms in the on-set.
    pub fn count(&self) -> u64 {
        self.w.iter().map(|x| x.count_ones() as u64).sum()
    }
    /// Iterator over the on-set minterms in increasing order.
    pub fn minterms(&self) -> impl Iterator<Item = u32> + '_ {
        (0..self.size()).filter(move |&m| self.get(m))
    }
    /// `true` iff the function is constant 0.
    pub fn is_zero(&self) -> bool {
        self.w.iter().all(|&x| x == 0)
    }
    /// `true` iff the function is constant 1.
    pub fn is_one(&self) -> bool {
        self.not().is_zero()
    }
    /// `Some(b)` iff the function is the constant `b`.
    pub fn as_const(&self) -> Option<bool> {
        if self.is_zero() {
            Some(false)
        } else if self.is_one() {
            Some(true)
        } else {
            None
        }
    }

    fn zip(&self, o: &Tt, f: impl Fn(u64, u64) -> u64) -> Tt {
        assert_eq!(self.n, o.n, "Tt: mismatched number of variables");
        let mut w: Vec<u64> = self.w.iter().zip(&o.w).map(|(&a, &b)| f(a, b)).collect();
        let last = w.len() - 1;
        w[last] &= tail_mask(self.n);
        Tt { n: self.n, w }
    }
    /// Complement.
    pub fn not(&self) -> Tt {
        let mut w: Vec<u64> = self.w.iter().map(|&a| !a).collect();
        let last = w.len() - 1;
        w[last] &= tail_mask(self.n);
        Tt { n: self.n, w }
    }
    /// Conjunction.
    pub fn and(&self, o: &Tt) -> Tt {
        self.zip(o, |a, b| a & b)
    }
    /// Disjunction.
    pub fn or(&self, o: &Tt) -> Tt {
        self.zip(o, |a, b| a | b)
    }
    /// Exclusive or.
    pub fn xor(&self, o: &Tt) -> Tt {
        self.zip(o, |a, b| a ^ b)
    }
    /// Equivalence (exclusive nor).
    pub fn xnor(&self, o: &Tt) -> Tt {
        self.xor(o).not()
    }
    /// `self & !o`.
    pub fn and_not(&self, o: &Tt) -> Tt {
        self.zip(o, |a, b| a & !b)
    }
    /// `if self then g else h`.
    pub fn ite(&self, g: &Tt, h: &Tt) -> Tt {
        self.and(g).or(&self.not().and(h))
    }
    /// `self <= o` pointwise (implication is a tautology).
    pub fn leq(&self, o: &Tt) -> bool {
        self.and_not(o).is_zero()
    }
    /// `true` iff `self & o` is not 0.
    pub fn intersects(&self, o: &Tt) -> bool {
        !self.and(o).is_zero()
    }
    /// Cofactor with respect to the literal `x_i = b` (still a function of `n` variables,
    /// independent of `x_i`).
    pub fn cofactor(&self, i: usize, b: bool) -> Tt {
        let bit = 1u32 << i;
        Tt::from_fn(self.n, |m| self.get(if b { m | bit } else { m & !bit }))
    }
    /// Cofactor with respect to a cube (conjunction of literals).
    pub fn cofactor_cube(&self, c: &Cube) -> Tt {
        let mut r = self.clone();
        for i in 0..self.n {
            if c.pos >> i & 1 == 1 {
                r = r.cofactor(i, true);
            } else if c.neg >> i & 1 == 1 {
                r = r.cofactor(i, false);
            }
        }
        r
    }
    /// `true` iff the function essentially depends on `x_i`.
    pub fn depends_on(&self, i: usize) -> bool {
        self.cofactor(i, true) != self.cofactor(i, false)
    }
    /// Support as a bitmask of variable indices.
    pub fn support(&self) -> u32 {
        (0..self.n).filter(|&i| self.depends_on(i)).fold(0, |s, i| s | (1 << i))
    }
    /// Existential abstraction of the variables in `vars` (bitmask).
    pub fn exists(&self, vars: u32) -> Tt {
        let mut r = self.clone();
        for i in 0..self.n {
            if vars >> i & 1 == 1 {
                r = r.cofactor(i, false).or(&r.cofactor(i, true));
            }
        }
        r
    }
    /// Universal abstraction of the variables in `vars` (bitmask).
    pub fn forall(&self, vars: u32) -> Tt {
        let mut r = self.clone();
        for i in 0..self.n {
            if vars >> i & 1 == 1 {
                r = r.cofactor(i, false).and(&r.cofactor(i, true));
            }
        }
        r
    }
    /// Substitution `self[x_i := g]`.
    pub fn compose(&self, i: usize, g: &Tt) -> Tt {
        g.ite(&self.cofactor(i, true), &self.cofactor(i, false))
    }
    /// The same function viewed as a function of `n2 >= n` variables.
    pub fn extend(&self, n2: usize) -> Tt {
        assert!(n2 >= self.n);
        let mask = (1u32 << self.n) - 1;
        Tt::from_fn(n2, |m| self.get(m & mask))
    }

    /// Number of nodes of the reduced, ordered BDD **with complement arcs** for this
    /// function under `order` (`order[level] = variable index`), counting the constant
    /// node: i.e. what `Cudd_DagSize` returns for a canonical CUDD BDD.
    ///
    /// A node exists for each class `{g, g'}` of subfunctions obtained by fixing the
    /// variables above some level `k` such that `g` depends on the variable at level `k`.
    pub fn dag_size(&self, order: &[usize]) -> usize {
        let levels = level_table(self.n, order, |m| self.get(m));
        let n = self.n;
        let mut count = 1; // the constant node is always reachable
        for k in 0..n {
            let len = 1usize << (n - k);
            let mut seen: HashSet<Vec<bool>> = HashSet::new();
            for chunk in levels.chunks(len) {
                let (lo, hi) = chunk.split_at(len / 2);
                // In `levels`, the variable at level k is the most significant remaining bit.
                if lo == hi {
                    continue;
                }
                let canon: Vec<bool> = if chunk[0] { chunk.iter().map(|b| !b).collect() } else { chunk.to_vec() };
                seen.insert(canon);
            }
            // only subfunctions reachable from the root: chunks at level k are exactly the
            // cofactors w.r.t. all assignments of the top k levels; a cofactor that does not
            // depend on level k is skipped (it is a node at a lower level or a constant).
            count += seen.len();
        }
        count
    }
}

/// Re-indexes a function so that bit `n-1-l` of the position holds the value of the
/// variable at level `l` (so level 0 is the most significant bit).
pub(crate) fn level_table<T>(n: usize, order: &[usize], f: impl Fn(u32) -> T) -> Vec<T> {
    assert_eq!(order.len(), n, "order must list every variable exactly once");
    (0..(1u32 << n))
        .map(|p| {
            let mut m = 0u32;
            for (l, &idx) in order.iter().enumerate() {
                if (p >> (n - 1 - l)) & 1 == 1 {
                    m |= 1 << idx;
                }
            }
            f(m)
        })
        .collect()
}

impl fmt::Debug for Tt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.n <= 6 {
            let s: String = (0..self.size()).rev().map(|m| if self.get(m) { '1' } else { '0' }).collect();
            write!(f, "Tt{{n={}, {}}}", self.n, s)
        } else {
            write!(f, "Tt{{n={}, ", self.n)?;
            for w in self.w.iter().rev() {
                write!(f, "{w:016x}")?;
            }
            write!(f, "}}")
        }
    }
}

/// A cube: a conjunction of literals. `pos` holds the variables appearing positively,
/// `neg` those appearing negatively; they must be disjoint. The empty cube is the
/// constant 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Cube {
    /// Variables appearing as positive literals.
    pub pos: u32,
    /// Variables appearing as negative literals.
    pub neg: u32,
}

impl Cube {
    /// The positive cube of the variables in `vars` (what CUDD calls a "cube of variables").
    pub fn positive(vars: u32) -> Cube {
        Cube { pos: vars, neg: 0 }
    }
    /// Variables appearing in the cube.
    pub fn vars(&self) -> u32 {
        self.pos | self.neg
    }
    /// Number of literals.
    pub fn len(&self) -> u32 {
        self.vars().count_ones()
    }
    /// `true` for the empty cube (the constant 1).
    pub fn is_empty(&self) -> bool {
        self.vars() == 0
    }
    /// `true` iff the minterm `m` satisfies every literal.
    pub fn contains(&self, m: u32) -> bool {
        m & self.pos == self.pos && m & self.neg == 0
    }
    /// The function of the cube over `n` variables.
    pub fn to_tt(&self, n: usize) -> Tt {
        assert_eq!(self.pos & self.neg, 0, "cube with complementary literals");
        Tt::from_fn(n, |m| self.contains(m))
    }
    /// Recognises the function of a cube. The constant 1 is the empty cube; the
    /// constant 0 is not a cube.
    pub fn from_tt(f: &Tt) -> Option<Cube> {
        if f.is_zero() {
            return None;
        }
        let ms: Vec<u32> = f.minterms().collect();
        let and = ms.iter().fold(u32::MAX, |a, &m| a & m) & ((1u32 << f.n()) - 1);
        let or = ms.iter().fold(0, |a, &m| a | m);
        let c = Cube { pos: and, neg: !or & ((1u32 << f.n()) - 1) };
        if c.to_tt(f.n()) == *f {
            Some(c)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basics() {
        let x0 = Tt::var(3, 0);
        let x1 = Tt::var(3, 1);
        assert_eq!(x0.and(&x1).count(), 2);
        assert!(x0.and(&x1).leq(&x0));
        assert_eq!(x0.or(&x1).support(), 0b11);
        assert_eq!(x0.exists(1), Tt::one(3));
        assert_eq!(x0.forall(1), Tt::zero(3));
        assert_eq!(Tt::one(0).count(), 1);
        assert_eq!(Tt::one(2).not(), Tt::zero(2));
        assert_eq!(Cube::from_tt(&x0.and(&x1.not())), Some(Cube { pos: 1, neg: 2 }));
        assert_eq!(Cube::from_tt(&x0.or(&x1)), None);
        assert_eq!(Cube::from_tt(&Tt::one(3)), Some(Cube::default()));
    }

    #[test]
    fn dag_sizes() {
        let id = |n| crate::identity_order(n);
        assert_eq!(Tt::one(3).dag_size(&id(3)), 1);
        assert_eq!(Tt::var(3, 1).dag_size(&id(3)), 2);
        // x0 xor x1 xor x2 with complement arcs: 3 internal nodes + constant
        let p = Tt::var(3, 0).xor(&Tt::var(3, 1)).xor(&Tt::var(3, 2));
        assert_eq!(p.dag_size(&id(3)), 4);
        // x0 & x1 | x2 under order (0,1,2): 3 nodes + 1
        let f = Tt::var(3, 0).and(&Tt::var(3, 1)).or(&Tt::var(3, 2));
        assert_eq!(f.dag_size(&id(3)), 4);
    }
}
