//! The executable form of `CORE_SPEC.md`, for tests only.
//!
//! [`meaning`] and [`check`] say in a few lines of Rust what the text says in words; the numbers of the promises (P1..P5)
//! and of the clauses (S1..S9) are the same. The code is written to be read next to the text, not to be fast. Nothing here is taken from
//! `Cudd_DebugCheck` (`check.rs`), so the two are independent.
//!
//! The tests below check small managers after every step. [`DdManager::fault_spec_point`] makes the same check available
//! to all the other tests of the workspace; it does nothing unless the environment variable `CORE_SPEC_LOG` is set.

use super::cache::CacheOp;
#[cfg(test)]
use super::cudd_h::*;
use super::cudd_int::*;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::OnceLock;

/// The meaning of an edge: the Boolean function it stands for, evaluated at one assignment (bit `i` of `a` is the
/// value of variable `i`).
fn meaning(dd: &DdManager, f: DdNode, a: u32) -> bool {
    if f.is_complement() {
        return !meaning(dd, f.not(), a);
    }
    if f == dd.one {
        return true;
    }
    let n = dd.node(f);
    if a >> n.index & 1 == 1 {
        meaning(dd, n.t, a)
    } else {
        meaning(dd, n.e, a)
    }
}

/// `meaning` at all assignments of `VARS` variables, as a truth table.
const VARS: usize = 6;
#[cfg(test)]
fn table(dd: &DdManager, f: DdNode) -> u64 {
    (0..1u32 << VARS).fold(0, |tt, a| tt | (meaning(dd, f, a) as u64) << a)
}

/// The value of variable `v` at 64 assignments. For the first six variables these are all assignments, in the order of
/// `table`. Managers with more variables get 64 random assignments instead.
fn sample(dd: &DdManager, v: u32) -> u64 {
    if dd.size as usize <= VARS {
        return (0..64).filter(|a| a >> v & 1 == 1).fold(0, |tt, a| tt | 1u64 << a);
    }
    let mut z = (v as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z = (z ^ z >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ z >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ z >> 31
}

/// `meaning` of every stored node at the 64 assignments of [`sample`], from the bottom up: no recursion, because a BDD can be
/// very deep. `None` if a constant other than 1 is below the node (an ADD).
fn values(dd: &DdManager, level_of: &HashMap<DdNode, usize>) -> HashMap<DdNode, Option<u64>> {
    let mut nodes: Vec<(usize, DdNode)> = level_of.iter().map(|(&n, &level)| (level, n)).collect();
    nodes.sort_unstable_by(|a, b| b.cmp(a));
    let mut known = HashMap::new();
    for (level, n) in nodes {
        let value = if level == usize::MAX {
            (n == dd.one).then_some(!0)
        } else {
            let d = dd.node(n);
            let x = sample(dd, d.index);
            let (t, e): (Option<u64>, Option<u64>) = (known[&d.t], known[&d.e.regular()]);
            t.zip(e).map(|(t, e)| x & t | !x & if d.e.is_complement() { !e } else { e })
        };
        known.insert(n, value);
    }
    known
}

/// Walks one collision chain; an error if it does not end.
fn chain(dd: &DdManager, mut n: DdNode) -> Result<Vec<DdNode>, String> {
    let mut v = Vec::new();
    while !n.is_null() {
        v.push(n);
        if v.len() > dd.nodes.len() {
            return Err("S2: a chain is circular".into());
        }
        n = dd.node(n).next;
    }
    Ok(v)
}

/// What [`check`] can't judge, because only the user knows it.
pub(super) struct Found {
    /// For every stored node the number of references that do not come from a live parent: those must be held by
    /// somebody outside the diagram (S5).
    outside: HashMap<DdNode, i64>,
    /// Nodes with count 0 that are not counted as dead: they must be results that nobody has referenced yet (S6).
    fresh: u32,
}

/// Checks the invariant of the BDD part of a manager.
pub(super) fn check(dd: &DdManager) -> Result<Found, String> {
    let size = dd.size as usize;

    // S1: perm and invperm are inverse to each other.
    for i in 0..size {
        let level = dd.perm[i];
        if !(0..dd.size).contains(&level) || dd.invperm[level as usize] != i as i32 {
            return Err(format!("S1: variable {i} has level {level}"));
        }
    }

    // S2: every node is in one chain only: that of its level and its hash value. Chains are sorted.
    let mut level_of: HashMap<DdNode, usize> = HashMap::new();
    for (level, st) in dd.subtables[..size].iter().enumerate() {
        for (slot, &head) in st.nodelist.iter().enumerate() {
            let nodes = chain(dd, head)?;
            for &n in &nodes {
                let d = dd.node(n);
                if n.is_complement() || level_of.insert(n, level).is_some() {
                    return Err(format!("S2: {n:?} is stored twice, or with a complement mark"));
                }
                if d.index as i32 != dd.invperm[level] {
                    return Err(format!("S2: {n:?} of variable {} is at level {level}", d.index));
                }
                if dd_hash(uptr(d.t.ptr()), uptr(d.e.ptr()), st.shift) as usize != slot {
                    return Err(format!("S2: {n:?} is in the wrong slot"));
                }
            }
            for w in nodes.windows(2) {
                let (a, b) = (dd.node(w[0]), dd.node(w[1]));
                if (a.t, a.e) < (b.t, b.e) {
                    return Err(format!("S2: {:?} and {:?} are in the wrong order", w[0], w[1]));
                }
            }
        }
    }
    let internal: Vec<DdNode> = level_of.keys().copied().collect();
    for &head in &dd.constants.nodelist {
        for n in chain(dd, head)? {
            if dd.node(n).index != CUDD_CONST_INDEX || level_of.insert(n, usize::MAX).is_some() {
                return Err(format!("S2: constant {n:?}"));
            }
        }
    }
    if level_of.get(&dd.one) != Some(&usize::MAX) || dd.node(dd.one).value() != 1.0 {
        return Err("S2: the constant 1".into());
    }

    let mut seen = HashSet::new();
    let mut parents: HashMap<DdNode, i64> = HashMap::new();
    for &n in &internal {
        let d = dd.node(n);
        // S3: the shape of a node.
        if d.t.is_complement() || d.t == d.e {
            return Err(format!("S3: {n:?} has children {:?}, {:?}", d.t, d.e));
        }
        for c in [d.t, d.e.regular()] {
            if level_of.get(&c).is_none_or(|&l| l <= level_of[&n]) {
                return Err(format!("S3: child {c:?} of {n:?} is not stored below it"));
            }
            if d.ref_ > 0 {
                *parents.entry(c).or_default() += 1;
            }
        }
        // S4: no duplicates.
        if !seen.insert((d.index, d.t, d.e)) {
            return Err(format!("S4: {n:?} is a duplicate"));
        }
    }

    // S5: reference counts.
    let mut outside = HashMap::new();
    for &n in level_of.keys() {
        let extra = dd.node(n).ref_ as i64 - parents.get(&n).copied().unwrap_or(0);
        if extra < 0 {
            return Err(format!("S5: the count of {n:?} is {} too low", -extra));
        }
        outside.insert(n, extra);
    }

    // S6: the counters.
    let mut counts: HashMap<usize, (u32, u32)> = HashMap::new();
    for (&n, &level) in &level_of {
        let c = counts.entry(level).or_default();
        *c = (c.0 + 1, c.1 + (dd.node(n).ref_ == 0) as u32);
    }
    let mut total = (0, 0);
    let mut fresh = 0;
    for (level, st) in
        dd.subtables[..size].iter().enumerate().chain(std::iter::once((usize::MAX, &dd.constants)))
    {
        let c = counts.get(&level).copied().unwrap_or_default();
        if c.0 != st.keys || c.1 < st.dead {
            return Err(format!("S6: level {level} has {c:?} nodes, counters {:?}", (st.keys, st.dead)));
        }
        fresh += c.1 - st.dead;
        total = (total.0 + c.0, total.1 + st.dead);
    }
    if total != (dd.keys, dd.dead) {
        return Err(format!("S6: {total:?} nodes in total, counters {:?}", (dd.keys, dd.dead)));
    }

    // S7: every entry of the computed table is about stored nodes, and is true. The table is shared with the ZDDs.
    let mut stored: HashSet<DdNode> = level_of.keys().copied().collect();
    for &head in dd.subtable_z.iter().flat_map(|st| &st.nodelist) {
        stored.extend(chain(dd, head)?);
    }
    // The test computes both sides at all assignments (up to six variables) or at 64 random ones.
    let small = dd.size as usize <= VARS;
    let known = values(dd, &level_of);
    for c in dd.cache.iter().filter(|c| !c.data.is_null() && c.data != DD_NON_CONSTANT) {
        let three = c.f & 2 != 0;
        let edge = |x: u32| DdNode(x & !0xe);
        let (f, g, r) = (edge(c.f), edge(c.g), c.data);
        let mut used = vec![f, g, r];
        if three {
            used.push(edge(c.h));
        }
        if let Some(x) = used.iter().find(|x| !stored.contains(&x.regular())) {
            return Err(format!("S7: an entry names {x:?}, which is not stored"));
        }
        let core = three && (c.f & 0xe) as u64 | ((c.g & 0xe) as u64) << 4 == DD_BDD_ITE_TAG
            || !three && [CacheOp::BddAnd, CacheOp::BddXor, CacheOp::BddExistAbstract].iter().any(|op| c.h == uptr(op.h()));
        if !core {
            continue; // an operation outside the core
        }
        let t = |x: DdNode| match known.get(&x.regular()) {
            Some(Some(v)) => Ok(if x.is_complement() { !v } else { *v }),
            _ => Err(format!("S7: {x:?} in a BDD entry is not a BDD")),
        };
        let expected = if three {
            t(f)? & t(g)? | !t(f)? & t(edge(c.h))?
        } else if c.h == uptr(CacheOp::BddAnd.h()) {
            t(f)? & t(g)?
        } else if c.h == uptr(CacheOp::BddXor.h()) {
            t(f)? ^ t(g)?
        } else if small {
            exists(t(f)?, support(dd, g))
        } else {
            t(r)? | t(f)? // not all of the clause: `f` implies the result
        };
        if t(r)? != expected {
            return Err(format!("S7: wrong entry {c:?}"));
        }
    }

    // S8: a free slot is not stored, and no slot is lost.
    let free = chain(dd, dd.next_free)?;
    if let Some(n) = free.iter().find(|n| stored.contains(n) || dd.node(**n).ref_ != 0) {
        return Err(format!("S8: {n:?} is free and in use"));
    }
    let (slots, all) = (free.len() + stored.len(), dd.memory_list.len() * DD_MEM_CHUNK);
    // The fault injection of the tests cuts the free list on purpose.
    if slots > all || slots < all && !dd.fault_cut {
        return Err(format!("S8: {} free + {} stored slots", free.len(), stored.len()));
    }

    // S9: the variables. Not after linear sifting: see "What is not covered" in the text.
    for i in 0..if dd.linear.is_empty() { size } else { 0 } {
        let d = dd.node(dd.vars[i]);
        if (d.index, d.t, d.e) != (i as u32, dd.one, dd.one.not()) || outside.get(&dd.vars[i]).is_none_or(|&count| count < 1) {
            return Err(format!("S9: variable {i}"));
        }
    }
    Ok(Found { outside, fresh })
}

/// The variables of a cube, as a bit mask.
fn support(dd: &DdManager, mut cube: DdNode) -> u32 {
    let mut vars = 0;
    while cube != dd.one {
        vars |= 1 << dd.node(cube).index;
        cube = dd.node(cube).t;
    }
    vars
}

/// There is a value of the variables in `vars` for which `tt` is true.
fn exists(tt: u64, vars: u32) -> u64 {
    let bit = |a: u32| tt >> a & 1;
    (0..64u32).fold(0, |r, a| r | (0..64).filter(|b| (a ^ b) & !vars == 0).map(bit).max().unwrap() << a)
}

/// Counts of [`DdManager::fault_spec_point`], for the log.
static CHECKED: AtomicU64 = AtomicU64::new(0);
static LEFT_OUT: AtomicU64 = AtomicU64::new(0);
/// The value of `fault_spec_calls` for a manager that is not checked any more.
const BROKEN: u64 = u64::MAX;

impl DdManager {
    /// Checks the BDD part of the manager against the specification (`CORE_SPEC.md`). Tests call this between two
    /// operations; some functions of the library call it too, if the feature `fault-injection` is on.
    ///
    /// It does nothing unless `CORE_SPEC_LOG` names a file. The first broken rule of a manager goes to that file, with the
    /// name of the test, and the test goes on: `verif/harness/spec_everywhere.py` compares the file with the list
    /// of the cases that are known. Large managers are checked at some of the calls only (`CORE_SPEC_EVERY=1`: at all).
    #[track_caller]
    pub fn fault_spec_point(&self) {
        self.spec_point(true);
    }

    /// Stops the checks of this manager: a test is about to do something that breaks the rules on purpose.
    pub fn fault_spec_off(&self) {
        self.fault_spec_calls.set(BROKEN);
    }

    /// The same inside `cuddGarbageCollect`. It can run while `ddResizeTable` creates variables one by one, so the variables
    /// (S9) are not looked at.
    #[track_caller]
    pub(super) fn fault_spec_point_inside(&self) {
        self.spec_point(false);
    }

    #[track_caller]
    fn spec_point(&self, variables: bool) {
        static LOG: OnceLock<bool> = OnceLock::new();
        static EVERY: OnceLock<Option<u64>> = OnceLock::new();
        let calls = self.fault_spec_calls.get();
        if !LOG.get_or_init(|| std::env::var_os("CORE_SPEC_LOG").is_some()) || calls == BROKEN || std::thread::panicking() {
            return;
        }
        self.fault_spec_calls.set(calls + 1);
        let cost = (self.nodes.len() + self.cache.len()) as u64;
        let every = EVERY.get_or_init(|| std::env::var("CORE_SPEC_EVERY").ok()?.parse().ok());
        // Fewer checks for a large manager, for one with many calls behind it, and late in a long test program.
        let thin = (1 + cost / 1500) * (1 + calls / 1000) * (1 + CHECKED.load(Relaxed) / 5000);
        if calls % every.unwrap_or(thin) != 0 {
            LEFT_OUT.fetch_add(1, Relaxed);
            return;
        }
        CHECKED.fetch_add(1, Relaxed);
        let Err(e) = check(self) else { return };
        if e.starts_with("S9") && !variables {
            return;
        }
        self.fault_spec_calls.set(BROKEN);
        let thread = std::thread::current();
        let test = thread.name().unwrap_or("?");
        let at = std::panic::Location::caller();
        spec_log(&format!("BROKEN\t{test}\t{e}\t{} variables, call {calls}, {}:{}\n", self.size, at.file(), at.line()));
        if std::env::var_os("CORE_SPEC_PANIC").is_some() {
            panic!("core specification: {e}");
        }
    }

    /// Appends the counts of this process to the log.
    pub(super) fn fault_spec_log(&self) {
        if self.fault_spec_calls.get() != 0 {
            spec_log(&format!("COUNT\t{}\t{}\t{}\n", std::process::id(), CHECKED.load(Relaxed), LEFT_OUT.load(Relaxed)));
        }
    }
}

fn spec_log(line: &str) {
    use std::io::Write;
    if let Some(path) = std::env::var_os("CORE_SPEC_LOG") {
        // One write call, so that lines of different processes do not mix.
        let file = std::fs::OpenOptions::new().append(true).create(true).open(path);
        file.and_then(|mut f| f.write_all(line.as_bytes())).expect("CORE_SPEC_LOG");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use CuddReorderingType::{
        Annealing, Exact, Genetic, GroupSift, GroupSiftConv, Random, RandomPivot, Sift, SiftConverge, SymmSift,
        SymmSiftConv, Window2, Window2Conv, Window3, Window3Conv, Window4, Window4Conv,
    };

    struct Rng(u64);
    impl Rng {
        fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 20) as usize % n
        }
    }

    /// A manager together with what its user knows: the edges held (one reference each) and the function that each of
    /// them must stand for.
    struct World {
        dd: DdManager,
        held: Vec<(DdNode, u64)>,
        own: HashMap<DdNode, i64>,
    }

    impl World {
        fn new(slots: u32, cache: u32) -> World {
            let dd = DdManager::init(VARS as u32, 0, slots, cache, 0).unwrap();
            let own = check(&dd).unwrap().outside;
            let mut w = World { dd, held: Vec::new(), own };
            for i in 0..VARS {
                let x = w.dd.bdd_ith_var(i as i32).unwrap();
                let tt = (0..64).filter(|a| a >> i & 1 == 1).fold(0, |tt, a| tt | 1u64 << a);
                w.keep(x, tt);
            }
            w
        }
        fn keep(&mut self, f: DdNode, tt: u64) {
            self.dd.ref_(f);
            self.held.push((f, tt));
        }
        /// Builds the function with truth table `tt` (of variables `v..`) by ITEs, as a user would.
        fn build(&mut self, tt: u64, v: usize) -> Option<DdNode> {
            if tt == 0 || tt == !0 {
                let f = if tt == 0 { self.dd.one.not() } else { self.dd.one };
                self.dd.ref_(f);
                return Some(f);
            }
            let x = self.held[v].1; // the first held edges are the variables
            let shift = 1 << v;
            let t = self.build(tt & x | (tt & x) >> shift, v + 1)?;
            let Some(e) = self.build(tt & !x | (tt & !x) << shift, v + 1) else {
                self.dd.recursive_deref(t);
                return None;
            };
            let f = self.dd.bdd_ite(self.held[v].0, t, e);
            if let Some(f) = f {
                self.dd.ref_(f);
            }
            self.dd.recursive_deref(t);
            self.dd.recursive_deref(e);
            f
        }
        /// The invariant, and the promises made to the user.
        fn verify(&self) -> Result<(), String> {
            let Found { outside, fresh } = check(&self.dd)?;
            // S6, exactly: every result has been referenced.
            if fresh != 0 {
                return Err(format!("S6: {fresh} nodes have count 0 and are not counted as dead"));
            }
            // S5, exactly: the outside references are those of the manager itself, of the user, and of the queue of
            // delayed releases.
            let mut expected = self.own.clone();
            for f in self.held.iter().map(|h| h.0).chain(self.dd.death_row.iter().copied().filter(|d| !d.is_null())) {
                *expected.entry(f.regular()).or_default() += 1;
            }
            if let Some((n, x)) = outside.iter().find(|(n, &x)| x != expected.get(n).copied().unwrap_or(0)) {
                return Err(format!("S5: {n:?} has {x} outside references, expected {:?}", expected.get(n)));
            }
            // P2: an edge that the user holds keeps its meaning.
            for &(f, tt) in &self.held {
                if table(&self.dd, f) != tt {
                    return Err(format!("P2: {f:?} changed its meaning"));
                }
            }
            // P3: the same function is the same edge.
            let mut edge = HashMap::new();
            for &(f, tt) in &self.held {
                for (g, u) in [(f, tt), (f.not(), !tt)] {
                    if *edge.entry(u).or_insert(g) != g {
                        return Err(format!("P3: {g:?} and {:?} are the same function", edge[&u]));
                    }
                }
            }
            Ok(())
        }
    }

    fn seed() -> u64 {
        std::env::var("SPEC_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(20261224)
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Mode {
        /// Collections and reorderings between the calls.
        Plain,
        /// Reorderings also start inside the calls.
        Autodyn,
        /// Garbage piles up until the first chunk of nodes is full. A collection then runs in the middle of
        /// `cuddUniqueInter`, when the memory reserve (`stash`) is already gone.
        Quiet,
        /// The same, with a limit on the live nodes, so that operations fail.
        Limited,
    }

    /// One random run: `steps` calls, with the whole specification checked after each of them.
    fn run(seed: u64, steps: usize, slots: u32, cache: u32, mode: Mode) -> [usize; 4] {
        let (autodyn, limited) = (mode == Mode::Autodyn, mode == Mode::Limited);
        let quiet = limited || mode == Mode::Quiet;
        let mut r = Rng(seed | 1);
        r.below(2);
        let mut w = World::new(slots, cache);
        if autodyn {
            w.dd.autodyn_enable([Sift, SymmSift, GroupSift, Window3][r.below(4)]);
        }
        let (mut failed, mut reordered, mut most) = (0, 0, 0);
        let mut last = None;
        if quiet {
            w.dd.gc_enabled = 0;
            w.dd.tables.stash = false;
        }
        const LIMIT: u32 = 30;
        for step in 0..steps {
            let pick = |r: &mut Rng, w: &World| {
                let (f, tt) = w.held[r.below(w.held.len())];
                if r.below(2) == 0 { (f, tt) } else { (f.not(), !tt) }
            };
            let ((mut f, mut a), (mut g, mut b), (h, c)) = (pick(&mut r, &w), pick(&mut r, &w), pick(&mut r, &w));
            // Often change only one operand: nearly equal calls are what can confuse the computed table.
            if let Some(l) = last.filter(|_| r.below(3) > 0) {
                ((f, a), (g, b)) = l;
            }
            last = Some(((f, a), (g, b)));
            let before = w.dd.reorderings;
            w.dd.max_live = if limited { LIMIT } else { u32::MAX };
            if autodyn && r.below(4) == 0 {
                w.dd.set_next_reordering(w.dd.keys - w.dd.dead + r.below(6) as u32);
            }
            let call = if quiet && r.below(2) == 0 { 12 } else { r.below(13) };
            let result = match call {
                0 | 1 => Some((w.dd.bdd_and(f, g), a & b)),
                2 => Some((w.dd.bdd_or(f, g), a | b)),
                3 => Some((w.dd.bdd_xor(f, g), a ^ b)),
                4 | 5 => Some((w.dd.bdd_ite(f, g, h), a & b | !a & c)),
                6 => {
                    let vars = r.below(64) as u32;
                    let mut cube = w.dd.one;
                    w.dd.ref_(cube);
                    for i in (0..VARS).filter(|i| vars >> i & 1 == 1) {
                        let x = w.dd.bdd_ith_var(i as i32).unwrap();
                        // The cube itself is not the subject: no reordering and no limit for it.
                        let old = (std::mem::replace(&mut w.dd.auto_dyn, 0), w.dd.max_live);
                        w.dd.max_live = u32::MAX;
                        let next = w.dd.bdd_and(cube, x).unwrap();
                        (w.dd.auto_dyn, w.dd.max_live) = old;
                        w.dd.ref_(next);
                        w.dd.recursive_deref(cube);
                        cube = next;
                    }
                    let both = r.below(2) == 0;
                    let res = if both { w.dd.bdd_and_abstract(f, g, cube) } else { w.dd.bdd_exist_abstract(f, cube) };
                    if let Some(e) = res {
                        w.dd.ref_(e);
                    }
                    w.dd.recursive_deref(cube);
                    if let Some(e) = res {
                        w.dd.deref(e);
                    }
                    Some((res, exists(if both { a & b } else { a }, vars)))
                }
                7..=9 if w.held.len() > VARS => {
                    let (f, _) = w.held.swap_remove(VARS + r.below(w.held.len() - VARS));
                    last = None; // f may be one of the last operands
                    match r.below(3) {
                        0 => w.dd.iter_deref_bdd(f),
                        1 => w.dd.delayed_deref_bdd(f),
                        _ => w.dd.recursive_deref(f),
                    }
                    None
                }
                12 => {
                    let tt = r.0;
                    let res = w.build(tt, 0);
                    if let Some(e) = res {
                        w.dd.deref(e);
                    }
                    Some((res, tt))
                }
                10 if !quiet && r.below(4) == 0 => {
                    w.dd.cudd_garbage_collect(1);
                    None
                }
                11 if !quiet && r.below(8) == 0 => {
                    let methods = [
                        Random, RandomPivot, Sift, SiftConverge, SymmSift, SymmSiftConv, Window2, Window3, Window4,
                        Window2Conv, Window3Conv, Window4Conv, GroupSift, GroupSiftConv, Annealing, Genetic, Exact,
                    ];
                    let m = methods[r.below(methods.len())];
                    assert_ne!(w.dd.reduce_heap(m, 0), 0);
                    None
                }
                _ => None,
            };
            if let Some((res, tt)) = result {
                match res {
                    Some(e) => {
                        assert_eq!(table(&w.dd, e), tt, "P1: wrong result, seed {seed}, step {step}");
                        w.keep(e, tt);
                        if quiet && r.below(8) > 0 {
                            w.held.pop(); // garbage at once
                            w.dd.recursive_deref(e);
                        }
                    }
                    // P4: a failure has a reason, and `verify` below finds everything else as it was.
                    None => {
                        assert!(limited, "P4: failure without a reason, seed {seed}, step {step}");
                        assert_eq!(w.dd.error_code, CuddErrorType::TooManyNodes);
                        w.dd.error_code = CuddErrorType::NoError;
                        failed += 1;
                        if r.below(10) == 0 {
                            w.dd.cudd_garbage_collect(1);
                        }
                    }
                }
            }
            reordered += (w.dd.reorderings - before) as usize;
            most = most.max(w.dd.keys as usize);
            if let Err(e) = w.verify() {
                panic!("{e}\nseed {seed}, step {step}, slots {slots}, {mode:?}");
            }
        }
        // P5: when the user has released everything, only the variables and the constants are left.
        let collections = w.dd.garbage_collections as usize;
        for (f, _) in std::mem::take(&mut w.held) {
            w.dd.recursive_deref(f);
        }
        w.dd.cudd_garbage_collect(1);
        w.verify().unwrap();
        assert_eq!(w.dd.keys, VARS as u32 + w.dd.constants.keys, "P5: nodes are left");
        [failed, reordered, collections, most]
    }

    #[test]
    fn random_runs_meet_the_specification() {
        // Six threads: about 15 s in a debug build.
        let totals = std::sync::Mutex::new([0, 0, 0]);
        std::thread::scope(|scope| {
            for t in 0..6 {
                let totals = &totals;
                scope.spawn(move || {
                    for k in (t..24).step_by(6) {
                        let (slots, cache) = ([8, 64, 256][k % 3], [1, 64, 256, 512][k / 4 % 4]);
                        let mode = [Mode::Plain, Mode::Autodyn, Mode::Quiet, Mode::Limited][k % 4];
                        let seed = seed().wrapping_mul(0x9e3779b97f4a7c15) ^ (k as u64) << 32;
                        let [failed, reorderings, collections, nodes] = run(seed, 400, slots, cache, mode);
                        println!("run {k} {mode:?}: failed {failed}, reorderings {reorderings}, collections {collections}, nodes {nodes}");
                        let mut sum = totals.lock().unwrap();
                        sum[0] += reorderings;
                        sum[1] += collections;
                        sum[2] += failed;
                    }
                });
            }
        });
        // The runs must really have reordered, collected and failed.
        let totals = totals.into_inner().unwrap();
        assert!(totals[0] > 100 && totals[1] > 100 && totals[2] > 4, "reorderings, collections, failures: {totals:?}");
    }

    /// Each clause must reject a manager that breaks it.
    #[test]
    fn each_clause_detects_its_violation() {
        type Break = fn(&mut World);
        fn node(w: &World) -> usize {
            // a node of the first held function that is neither a variable nor a constant
            w.held.last().unwrap().0.idx()
        }
        let cases: [(&str, Break); 15] = [
            ("S1", |w| w.dd.tables.perm.swap(0, 1)),
            ("S2", |w| { let n = node(w); w.dd.tables.nodes[n].index ^= 1 }),
            ("S2", |w| { let n = node(w); w.dd.tables.nodes[n].next = DdNode::from_idx(n) }),
            ("S3", |w| { // T and E complemented: the same function up to a mark, but not the canonical form
                let n = node(w);
                w.dd.tables.nodes[n].t = w.dd.nodes[n].t.not();
                w.dd.tables.nodes[n].e = w.dd.nodes[n].e.not();
                rehang(w, n);
            }),
            ("S3", |w| { let n = node(w); w.dd.tables.nodes[n].e = w.dd.nodes[n].t; rehang(w, n) }),
            ("S4", |w| {
                let n = node(w);
                let copy = w.dd.cudd_alloc_node().unwrap();
                w.dd.tables.nodes[copy.idx()] = w.dd.nodes[n];
                w.dd.tables.nodes[n].next = copy;
            }),
            ("S5", |w| { let n = node(w); w.dd.tables.nodes[n].ref_ += 1 }),
            ("S5", |w| { let t = w.dd.nodes[node(w)].t; w.dd.tables.nodes[t.idx()].ref_ = 0 }),
            ("S6", |w| w.dd.tables.keys += 1),
            ("S6", |w| w.dd.tables.subtables[2].dead += 1),
            ("S7", |w| { let c = w.dd.tables.cache.iter_mut().find(|c| !c.data.is_null()).unwrap(); c.data = c.data.not() }),
            ("S8", |w| w.dd.tables.next_free = w.dd.nodes[w.dd.next_free.idx()].next), // a slot is lost
            ("S8", |w| { let n = node(w); let f = w.dd.next_free; w.dd.tables.nodes[f.idx()].next = DdNode::from_idx(n) }),
            ("S9", |w| w.dd.tables.vars.swap(0, 1)),
            ("P2", |w| w.held[0].1 ^= 1),
        ];
        fn rehang(w: &mut World, n: usize) {
            // Move the changed node to the slot that its new children hash to, so that only its shape is wrong.
            let level = w.dd.perm[w.dd.nodes[n].index as usize] as usize;
            let me = DdNode::from_idx(n);
            let Tables { nodes, subtables, .. } = &mut w.dd.tables;
            let st = &mut subtables[level];
            for s in 0..st.nodelist.len() {
                if st.nodelist[s] == me {
                    st.nodelist[s] = nodes[n].next;
                }
            }
            let slot = dd_hash(uptr(nodes[n].t.ptr()), uptr(nodes[n].e.ptr()), st.shift) as usize;
            assert!(st.nodelist[slot].is_null(), "choose another slot");
            nodes[n].next = DdNode::NULL;
            st.nodelist[slot] = me;
        }
        for (i, (clause, damage)) in cases.iter().enumerate() {
            let mut w = World::new(256, 256);
            let (x, y) = (w.held[0], w.held[1]);
            let z = w.held[3];
            let f = w.dd.bdd_and(y.0, z.0).unwrap();
            w.keep(f, y.1 & z.1);
            let g = w.dd.bdd_xor(x.0, f).unwrap();
            w.keep(g, x.1 ^ (y.1 & z.1));
            w.verify().unwrap();
            damage(&mut w);
            let e = w.verify().expect_err(clause);
            println!("{i}: {e}");
            assert!(e.starts_with(clause), "case {i} for {clause} gave: {e}");
        }
    }
}
