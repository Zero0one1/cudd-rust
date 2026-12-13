//! Families of subsets of `{0..nz-1}`: the model of a ZDD.

use std::collections::{BTreeSet, HashMap};
use std::fmt;

use crate::tt::{Tt, MAX_VARS};

/// A family of subsets of the ZDD variables `{0..nz-1}`; each set is a bitmask
/// (bit `i` set = ZDD variable `i` is in the set).
///
/// Viewed as a Boolean function of `nz` variables (the characteristic function),
/// a family is a truth table; [`Family::to_tt`] / [`Family::from_tt`] convert.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Family {
    nz: usize,
    sets: BTreeSet<u32>,
}

impl Family {
    /// The empty family (ZDD constant 0).
    pub fn empty(nz: usize) -> Family {
        assert!(nz <= MAX_VARS);
        Family { nz, sets: BTreeSet::new() }
    }
    /// The family `{∅}` (the ZDD constant 1, `DD_ONE`).
    pub fn base(nz: usize) -> Family {
        Family::from_sets(nz, [0])
    }
    /// The family of all subsets of `{lo..nz-1}` (what `Cudd_ReadZddOne(dd, lo)` denotes).
    pub fn powerset_from(nz: usize, lo: usize) -> Family {
        let mask = ((1u32 << nz) - 1) & !((1u32 << lo) - 1);
        Family::from_sets(nz, (0..(1u32 << nz)).filter(|s| s & !mask == 0))
    }
    /// The family of the given sets.
    pub fn from_sets(nz: usize, sets: impl IntoIterator<Item = u32>) -> Family {
        let sets: BTreeSet<u32> = sets.into_iter().collect();
        if let Some(&max) = sets.iter().next_back() {
            assert!(nz == 32 || max >> nz == 0, "set {max:#b} outside universe of {nz} variables");
        }
        Family { nz, sets }
    }
    /// The family whose characteristic function over `nz = t.n()` variables is `t`.
    pub fn from_tt(t: &Tt) -> Family {
        Family::from_sets(t.n(), t.minterms())
    }
    /// The characteristic function of the family.
    pub fn to_tt(&self) -> Tt {
        Tt::from_minterms(self.nz, self.sets.iter().copied())
    }
    /// Size of the universe (number of ZDD variables).
    pub fn nz(&self) -> usize {
        self.nz
    }
    /// The sets.
    pub fn sets(&self) -> &BTreeSet<u32> {
        &self.sets
    }
    /// Number of sets.
    pub fn len(&self) -> usize {
        self.sets.len()
    }
    /// `true` iff the family is empty.
    pub fn is_empty(&self) -> bool {
        self.sets.is_empty()
    }
    /// Membership.
    pub fn contains(&self, s: u32) -> bool {
        self.sets.contains(&s)
    }
    /// Inserts a set.
    pub fn insert(&mut self, s: u32) {
        assert!(s >> self.nz == 0);
        self.sets.insert(s);
    }
    /// Union of the elements of all sets.
    pub fn support(&self) -> u32 {
        self.sets.iter().fold(0, |a, &s| a | s)
    }
    /// `{ f(s) : s in self }`.
    pub fn map(&self, f: impl Fn(u32) -> u32) -> Family {
        Family::from_sets(self.nz, self.sets.iter().map(|&s| f(s)))
    }
    /// `{ s in self : p(s) }`.
    pub fn filter(&self, p: impl Fn(u32) -> bool) -> Family {
        Family::from_sets(self.nz, self.sets.iter().copied().filter(|&s| p(s)))
    }
    /// Set union of families.
    pub fn union(&self, o: &Family) -> Family {
        assert_eq!(self.nz, o.nz);
        Family { nz: self.nz, sets: self.sets.union(&o.sets).copied().collect() }
    }
    /// Set intersection of families.
    pub fn intersect(&self, o: &Family) -> Family {
        assert_eq!(self.nz, o.nz);
        Family { nz: self.nz, sets: self.sets.intersection(&o.sets).copied().collect() }
    }
    /// Set difference of families.
    pub fn diff(&self, o: &Family) -> Family {
        assert_eq!(self.nz, o.nz);
        Family { nz: self.nz, sets: self.sets.difference(&o.sets).copied().collect() }
    }

    /// Number of nodes of the ZDD of this family under `order` (`order[level] = ZDD index`),
    /// counting the reachable terminal nodes: what `Cudd_DagSize` returns for a ZDD.
    /// (`Cudd_zddDagSize` does not count terminals.)
    pub fn dag_size(&self, order: &[usize]) -> usize {
        assert_eq!(order.len(), self.nz);
        let mut memo: HashMap<(usize, Vec<u32>), ()> = HashMap::new();
        let mut terminals = [false; 2];
        fn rec(
            f: &BTreeSet<u32>,
            lvl: usize,
            order: &[usize],
            memo: &mut HashMap<(usize, Vec<u32>), ()>,
            terminals: &mut [bool; 2],
        ) {
            if f.is_empty() {
                terminals[0] = true;
                return;
            }
            // find the topmost level >= lvl whose variable occurs in some set
            let mut l = lvl;
            while l < order.len() && !f.iter().any(|s| s >> order[l] & 1 == 1) {
                l += 1;
            }
            if l == order.len() {
                // only the empty set remains
                terminals[1] = true;
                return;
            }
            let key = (l, f.iter().copied().collect::<Vec<u32>>());
            if memo.contains_key(&key) {
                return;
            }
            memo.insert(key, ());
            let v = order[l];
            let hi: BTreeSet<u32> = f.iter().filter(|s| *s >> v & 1 == 1).map(|s| s & !(1 << v)).collect();
            let lo: BTreeSet<u32> = f.iter().filter(|s| *s >> v & 1 == 0).copied().collect();
            rec(&hi, l + 1, order, memo, terminals);
            rec(&lo, l + 1, order, memo, terminals);
        }
        rec(&self.sets, 0, order, &mut memo, &mut terminals);
        // A node is identified by its family alone (the level is determined by the family).
        let distinct: BTreeSet<&Vec<u32>> = memo.keys().map(|(_, v)| v).collect();
        distinct.len() + terminals.iter().filter(|&&t| t).count()
    }
}

impl fmt::Debug for Family {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Family{{nz={}, [", self.nz)?;
        for (k, s) in self.sets.iter().enumerate() {
            if k > 0 {
                write!(f, ",")?;
            }
            write!(f, "{{")?;
            let mut first = true;
            for i in 0..self.nz {
                if s >> i & 1 == 1 {
                    if !first {
                        write!(f, " ")?;
                    }
                    write!(f, "{i}")?;
                    first = false;
                }
            }
            write!(f, "}}")?;
        }
        write!(f, "]}}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes() {
        let id = crate::identity_order(3);
        assert_eq!(Family::empty(3).dag_size(&id), 1);
        assert_eq!(Family::base(3).dag_size(&id), 1);
        // {{0}}: one node, both terminals
        assert_eq!(Family::from_sets(3, [1]).dag_size(&id), 3);
        // powerset of {0,1,2}: 3 nodes + terminal one
        assert_eq!(Family::powerset_from(3, 0).dag_size(&id), 4);
    }
}
