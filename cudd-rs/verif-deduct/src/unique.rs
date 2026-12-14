//! Verus-annotated copy of `find_insertion_point`
//! (`cudd/src/cudd/table.rs`): the two `while` loops of `cuddUniqueInter`
//! that walk a sorted collision list to the insertion point of `(T, E)`.
//!
//! The method only touches `self.nodes[..].{t, e, next}` and
//! `self.subtables[..].nodelist`; here it is a method of a reduced
//! `DdManager` with exactly those fields (same argument as in random.rs:
//! the textually identical body type-checks against it).
//!
//! The collision list is described by a ghost sequence `chain` (head first,
//! ending at the sentinel, slot 0, whose children are NULL). The function's
//! signature is unchanged: the chain is introduced by `exists` in the
//! precondition and picked with `choose` in the (erased) proof code.
use vstd::prelude::*;
use crate::handles::*;
use vstd::std_specs::cmp::{PartialEqSpec, PartialOrdSpec};

verus! {

/* `DdNode` comparisons. The port derives `PartialEq, Eq, PartialOrd, Ord`
** on the one-field tuple struct `DdNode(u32)`, i.e. `u32` comparisons.
** Verus gives derived comparison impls no semantics, so this copy states
** them explicitly (verified impls + specs). */
impl PartialEq for DdNode {
    fn eq(&self, other: &DdNode) -> (r: bool)
        ensures
            r == (self.bits() == other.bits()),
    {
        self.0 == other.0
    }
}

impl vstd::std_specs::cmp::PartialEqSpecImpl for DdNode {
    open spec fn obeys_eq_spec() -> bool {
        true
    }

    open spec fn eq_spec(&self, other: &DdNode) -> bool {
        self.bits() == other.bits()
    }
}

impl PartialOrd for DdNode {
    fn partial_cmp(&self, other: &DdNode) -> (r: Option<core::cmp::Ordering>)
        ensures
            r == self.partial_cmp_spec(other),
    {
        if self.0 < other.0 {
            Some(core::cmp::Ordering::Less)
        } else if self.0 == other.0 {
            Some(core::cmp::Ordering::Equal)
        } else {
            Some(core::cmp::Ordering::Greater)
        }
    }
}

impl vstd::std_specs::cmp::PartialOrdSpecImpl for DdNode {
    open spec fn obeys_partial_cmp_spec() -> bool {
        true
    }

    open spec fn partial_cmp_spec(&self, other: &DdNode) -> Option<core::cmp::Ordering> {
        if self.bits() < other.bits() {
            Some(core::cmp::Ordering::Less)
        } else if self.bits() == other.bits() {
            Some(core::cmp::Ordering::Equal)
        } else {
            Some(core::cmp::Ordering::Greater)
        }
    }
}

type PrevP = Option<DdNode>;

pub struct DdNodeData {
    pub next: DdNode,
    pub t: DdNode,
    pub e: DdNode,
}

pub struct DdSubtable {
    pub nodelist: Vec<DdNode>,
}

pub struct DdManager {
    pub nodes: Vec<DdNodeData>,
    pub subtables: Vec<DdSubtable>,
}

/// `(T, E)` of the node `n` points to.
pub open spec fn tkey(m: &DdManager, n: DdNode) -> u32 {
    m.nodes[index_of(n) as int].t.bits()
}

pub open spec fn ekey(m: &DdManager, n: DdNode) -> u32 {
    m.nodes[index_of(n) as int].e.bits()
}

/// Lexicographic `(T, E)` order of CUDD collision lists: `(a, b) > (t, e)`.
pub open spec fn key_gt(a: u32, b: u32, t: u32, e: u32) -> bool {
    a > t || (a == t && b > e)
}

/// `chain` is the collision list starting at `head`: every element links to
/// the next, all but the last are real nodes (handle != NULL) inside the
/// arena, and the last is the sentinel (slot 0, children NULL).
pub open spec fn wf_chain(m: &DdManager, head: DdNode, chain: Seq<DdNode>) -> bool {
    &&& chain.len() >= 1
    &&& chain[0] == head
    &&& chain.last().bits() == 0
    &&& m.nodes.len() > 0
    &&& m.nodes[0].t.bits() == 0
    &&& forall|k: int| 0 <= k < chain.len() ==> (index_of(#[trigger] chain[k]) as int) < m.nodes.len()
    &&& forall|k: int| 0 <= k < chain.len() - 1 ==> (#[trigger] chain[k]).bits() != 0
    &&& forall|k: int| 0 <= k < chain.len() - 1 ==> m.nodes[index_of(#[trigger] chain[k]) as int].next == chain[k + 1]
}

/// The list is strictly decreasing in `(T, E)` (CUDD's invariant).
pub open spec fn sorted_chain(m: &DdManager, chain: Seq<DdNode>) -> bool {
    forall|i: int, j: int| 0 <= i < j < chain.len() - 1
        ==> key_gt(tkey(m, #[trigger] chain[i]), ekey(m, chain[i]), tkey(m, #[trigger] chain[j]), ekey(m, chain[j]))
}

/// Sentinel handle 0 has index 0.
proof fn lemma_null_index(n: DdNode)
    requires
        n.bits() == 0,
    ensures
        index_of(n) == 0,
{
    let x = n.bits();
    assert(x == 0u32 ==> x >> 4u32 == 0u32) by (bit_vector);
}

/// The collision list from `head` (unique by `lemma_chain_unique`).
pub open spec fn the_chain(m: &DdManager, head: DdNode) -> Seq<DdNode> {
    choose|c: Seq<DdNode>| wf_chain(m, head, c)
}

/// Result `r` is the insertion point at position `k` of `chain`.
pub open spec fn at_k(m: &DdManager, chain: Seq<DdNode>, t: DdNode, e: DdNode, r: (Option<DdNode>, DdNode), k: int) -> bool {
    &&& 0 <= k < chain.len()
    &&& r.1 == chain[k]
    // previous is the element before `looking` (None at the head)
    &&& r.0 == (if k == 0 { None } else { Some(chain[k - 1]) })
    // every skipped node is strictly greater than (t, e) ...
    &&& (forall|j: int| 0 <= j < k ==> key_gt(tkey(m, #[trigger] chain[j]), ekey(m, chain[j]), t.bits(), e.bits()))
    // ... and the second loop stopped at `looking`
    &&& !(tkey(m, chain[k]) == t.bits() && ekey(m, chain[k]) > e.bits())
    // ... and if the first loop stopped there, its T is <= t
    &&& (forall|j: int| 0 <= j < k ==> tkey(m, #[trigger] chain[j]) >= t.bits())
    &&& (k == 0 || tkey(m, chain[k - 1]) > t.bits() ==> tkey(m, chain[k]) <= t.bits())
}

/// `(t, e)` occurs on a real node of the chain.
pub open spec fn present(m: &DdManager, chain: Seq<DdNode>, t: DdNode, e: DdNode) -> bool {
    exists|j: int| 0 <= j < chain.len() - 1 && tkey(m, #[trigger] chain[j]) == t.bits() && ekey(m, chain[j]) == e.bits()
}

/// Canonicity: in a sorted chain, the insertion point of a present key is
/// the node carrying it.
/// In a sorted chain ending at the NULL-T sentinel, the insertion point is
/// not greater than `(t, e)`: inserting `(t, e)` before it keeps the chain
/// sorted.
proof fn lemma_stop_le(m: &DdManager, chain: Seq<DdNode>, t: DdNode, e: DdNode, r: (Option<DdNode>, DdNode), k: int)
    requires
        at_k(m, chain, t, e, r, k),
        sorted_chain(m, chain),
        t.bits() != 0,
        tkey(m, chain.last()) == 0,
    ensures
        !key_gt(tkey(m, chain[k]), ekey(m, chain[k]), t.bits(), e.bits()),
{
    if k > 0 && !(tkey(m, chain[k - 1]) > t.bits()) && k < chain.len() - 1 {
        assert(key_gt(tkey(m, chain[k - 1]), ekey(m, chain[k - 1]), tkey(m, chain[k]), ekey(m, chain[k])));
    }
}

proof fn lemma_found_if_present(m: &DdManager, chain: Seq<DdNode>, t: DdNode, e: DdNode, r: (Option<DdNode>, DdNode), k: int)
    requires
        at_k(m, chain, t, e, r, k),
        !key_gt(tkey(m, chain[k]), ekey(m, chain[k]), t.bits(), e.bits()),
        sorted_chain(m, chain),
        present(m, chain, t, e),
        chain.last().bits() == 0,
        forall|q: int| 0 <= q < chain.len() - 1 ==> (#[trigger] chain[q]).bits() != 0,
    ensures
        tkey(m, r.1) == t.bits() && ekey(m, r.1) == e.bits(),
{
    let j = choose|j: int| 0 <= j < chain.len() - 1 && tkey(m, #[trigger] chain[j]) == t.bits() && ekey(m, chain[j]) == e.bits();
    if j < k {
        assert(key_gt(tkey(m, chain[j]), ekey(m, chain[j]), t.bits(), e.bits()));
    } else if j > k {
        assert(key_gt(tkey(m, chain[k]), ekey(m, chain[k]), tkey(m, chain[j]), ekey(m, chain[j])));
    }
}

impl DdManager {
    /// Walks a sorted (BDD/ADD) collision list to the insertion point for
    /// `(t, e)`: the two `while` loops of `cuddUniqueInter`.
    fn find_insertion_point(&self, level: usize, pos: usize, t: DdNode, e: DdNode) -> (r: (PrevP, DdNode))
        requires
            level < self.subtables.len(),
            pos < self.subtables[level as int].nodelist.len(),
            t.bits() != 0,
            exists|chain: Seq<DdNode>| wf_chain(self, self.subtables[level as int].nodelist[pos as int], chain),
        ensures
            exists|k: int| at_k(self, the_chain(self, self.subtables[level as int].nodelist[pos as int]), t, e, r, k),
            sorted_chain(self, the_chain(self, self.subtables[level as int].nodelist[pos as int]))
                ==> !key_gt(tkey(self, r.1), ekey(self, r.1), t.bits(), e.bits()),
            sorted_chain(self, the_chain(self, self.subtables[level as int].nodelist[pos as int]))
                && present(self, the_chain(self, self.subtables[level as int].nodelist[pos as int]), t, e)
                ==> tkey(self, r.1) == t.bits() && ekey(self, r.1) == e.bits(),
    {
        let ghost head = self.subtables[level as int].nodelist[pos as int];
        let ghost chain = the_chain(self, head);
        let ghost mut k: int = 0;
        let nodes = &self.nodes;
        let mut previous: PrevP = None;
        let mut looking = self.subtables[level].nodelist[pos];
        proof {
            lemma_null_index(chain.last());
        }
        while t < nodes[looking.idx()].t
            invariant
                nodes == &self.nodes,
                wf_chain(self, head, chain),
                0 <= k < chain.len(),
                looking == chain[k],
                previous == (if k == 0 { None } else { Some(chain[k - 1]) }),
                t.bits() != 0,
                index_of(chain.last()) == 0,
                forall|j: int| 0 <= j < k ==> tkey(self, #[trigger] chain[j]) > t.bits(),
            decreases chain.len() - k,
        {
            proof {
                // the sentinel's T is NULL, nothing is below it
                if k == chain.len() - 1 {
                    assert(false);
                }
            }
            previous = Some(looking);
            looking = nodes[looking.idx()].next;
            proof {
                k = k + 1;
            }
        }
        let ghost k1 = k;
        while t == nodes[looking.idx()].t && e < nodes[looking.idx()].e
            invariant
                nodes == &self.nodes,
                wf_chain(self, head, chain),
                0 <= k1 <= k < chain.len(),
                looking == chain[k],
                previous == (if k == 0 { None } else { Some(chain[k - 1]) }),
                t.bits() != 0,
                index_of(chain.last()) == 0,
                forall|j: int| 0 <= j < k1 ==> tkey(self, #[trigger] chain[j]) > t.bits(),
                forall|j: int| k1 <= j < k ==> tkey(self, #[trigger] chain[j]) == t.bits() && ekey(self, chain[j]) > e.bits(),
                !(tkey(self, chain[k1]) > t.bits()),
            decreases chain.len() - k,
        {
            proof {
                if k == chain.len() - 1 {
                    assert(false);
                }
            }
            previous = Some(looking);
            looking = nodes[looking.idx()].next;
            proof {
                k = k + 1;
            }
        }
        proof {
            let kk = k;
            assert forall|j: int| 0 <= j < kk implies key_gt(tkey(self, #[trigger] chain[j]), ekey(self, chain[j]), t.bits(), e.bits()) by {
                if j < k1 {
                    assert(tkey(self, chain[j]) > t.bits());
                } else {
                    assert(tkey(self, chain[j]) == t.bits() && ekey(self, chain[j]) > e.bits());
                }
            }
            if kk > k1 {
                assert(tkey(self, chain[kk - 1]) == t.bits());
            }
            assert forall|j: int| 0 <= j < kk implies tkey(self, #[trigger] chain[j]) >= t.bits() by {
                if j < k1 {
                    assert(tkey(self, chain[j]) > t.bits());
                } else {
                    assert(tkey(self, chain[j]) == t.bits());
                }
            }
            assert(at_k(self, chain, t, e, (previous, looking), kk));
            lemma_null_index(chain.last());
            assert(tkey(self, chain.last()) == 0);
            if sorted_chain(self, chain) {
                lemma_stop_le(self, chain, t, e, (previous, looking), kk);
                if present(self, chain, t, e) {
                    lemma_found_if_present(self, chain, t, e, (previous, looking), kk);
                }
            }
        }
        (previous, looking)
    }
}

/// A list is determined by its head (`next` is a function).
proof fn lemma_chain_unique(m: &DdManager, head: DdNode, a: Seq<DdNode>, b: Seq<DdNode>)
    requires
        wf_chain(m, head, a),
        wf_chain(m, head, b),
    ensures
        a == b,
{
    assert forall|k: int| 0 <= k < a.len() && k < b.len() implies a[k] == b[k] by {
        lemma_chain_prefix(m, head, a, b, k);
    }
    if a.len() < b.len() {
        let n = a.len() - 1;
        lemma_chain_prefix(m, head, a, b, n);
        // a[n] is the sentinel (bits 0) but b[n] must be a real node
        assert(b[n].bits() != 0);
    } else if b.len() < a.len() {
        let n = b.len() - 1;
        lemma_chain_prefix(m, head, a, b, n);
        assert(a[n].bits() != 0);
    }
    assert(a =~= b);
}

proof fn lemma_chain_prefix(m: &DdManager, head: DdNode, a: Seq<DdNode>, b: Seq<DdNode>, k: int)
    requires
        wf_chain(m, head, a),
        wf_chain(m, head, b),
        0 <= k < a.len(),
        k < b.len(),
    ensures
        a[k] == b[k],
    decreases k,
{
    if k > 0 {
        lemma_chain_prefix(m, head, a, b, k - 1);
        assert(a[k - 1].bits() != 0);
        assert(b[k - 1].bits() != 0);
    }
}

} // verus!
