//! Round 3: semantic correctness of the BDD ITE normalisation and of the
//! terminal cases of cuddBddIteRecur / cuddBddAndRecur / cuddBddXorRecur
//! (`cudd/src/cudd/bdd_ite.rs`, token-identical copies / prefixes).
//!
//! Model (TCB): a handle denotes a Boolean function of an assignment
//! `env: Seq<bool>`. The regular part (bits with bit 0 cleared) denotes an
//! uninterpreted function `rsem`; the complement bit negates it. `DD_ONE`
//! is regular and denotes `true` (precondition `one_ok`). Nothing else is
//! assumed about `rsem`: the results hold for every interpretation, hence
//! for the one the unique table induces, as long as the handles in a call
//! keep their meaning during the call (no slot reuse of live nodes).
use vstd::prelude::*;
use crate::handles::*;

verus! {

pub uninterp spec fn rsem(bits: u32, env: Seq<bool>) -> bool;

pub open spec fn sem(n: DdNode, env: Seq<bool>) -> bool {
    if comp_of(n) {
        !rsem(n.bits() & !1u32, env)
    } else {
        rsem(n.bits() & !1u32, env)
    }
}

pub open spec fn ite_sem(f: DdNode, g: DdNode, h: DdNode, env: Seq<bool>) -> bool {
    if sem(f, env) {
        sem(g, env)
    } else {
        sem(h, env)
    }
}

pub broadcast proof fn lemma_xor1(x: u32)
    ensures
        #![trigger x ^ 1u32]
        ((x ^ 1u32) & !1u32) == x & !1u32,
        ((x ^ 1u32) & 1u32 == 1u32) == !(x & 1u32 == 1u32),
        (x ^ 1u32) ^ 1u32 == x,
        (x ^ 1u32) >> 4u32 == x >> 4u32,
{
    assert((x ^ 1u32) >> 4u32 == x >> 4u32) by (bit_vector);
    assert(((x ^ 1u32) & !1u32) == x & !1u32) by (bit_vector);
    assert(((x ^ 1u32) & 1u32 == 1u32) == !(x & 1u32 == 1u32)) by (bit_vector);
    assert((x ^ 1u32) ^ 1u32 == x) by (bit_vector);
}

pub broadcast proof fn lemma_reg(x: u32)
    ensures
        #![trigger x & !1u32]
        (x & !1u32) & 1u32 == 0u32,
        (x & !1u32) & !1u32 == x & !1u32,
        (x & !1u32) >> 4u32 == x >> 4u32,
        (x ^ 1u32) >> 4u32 == x >> 4u32,
        x & 1u32 == 0u32 ==> x & !1u32 == x,
{
    assert((x & !1u32) & 1u32 == 0u32) by (bit_vector);
    assert((x & !1u32) & !1u32 == x & !1u32) by (bit_vector);
    assert((x & !1u32) >> 4u32 == x >> 4u32) by (bit_vector);
    assert((x ^ 1u32) >> 4u32 == x >> 4u32) by (bit_vector);
    assert(x & 1u32 == 0u32 ==> x & !1u32 == x) by (bit_vector);
}

/// Same regular part: equal or complementary.
pub broadcast proof fn lemma_same_reg(x: u32, y: u32)
    ensures
        #![trigger x & !1u32, y & !1u32]
        x & !1u32 == y & !1u32 ==> x == y || x == y ^ 1u32,
{
    assert(x & !1u32 == y & !1u32 ==> x == y || x == y ^ 1u32) by (bit_vector);
}

pub broadcast group group_bits {
    lemma_xor1,
    lemma_reg,
    lemma_same_reg,
}

pub const CUDD_MAXINDEX: u32 = u32::MAX >> 1;

pub const CUDD_CONST_INDEX: u32 = CUDD_MAXINDEX;

/// Reduced node record: only the field the copied code reads.
pub struct DdNodeData {
    pub index: u32,
}

/// Reduced manager: only the fields the copied code reads.
pub struct DdManager {
    pub one: DdNode,
    pub nodes: Vec<DdNodeData>,
    pub perm: Vec<i32>,
}

/// Model assumption on `DD_ONE`: regular, denotes `true`.
pub open spec fn one_ok(m: &DdManager) -> bool {
    !comp_of(m.one) && forall|env: Seq<bool>| #[trigger] rsem(m.one.bits() & !1u32, env)
}

/// Handle points into the arena; its index is a variable or the constant index.
pub open spec fn hok(m: &DdManager, n: DdNode) -> bool {
    index_of(n) < m.nodes@.len() && (m.nodes@[index_of(n) as int].index == CUDD_CONST_INDEX
        || m.nodes@[index_of(n) as int].index < m.perm@.len())
}

/// As `hok`, and the node is not a constant.
pub open spec fn hok_var(m: &DdManager, n: DdNode) -> bool {
    index_of(n) < m.nodes@.len() && m.nodes@[index_of(n) as int].index < m.perm@.len()
}

impl DdManager {
    pub(crate) fn index_of(&self, n: DdNode) -> (r: u32)
        requires
            index_of(n) < self.nodes@.len(),
        ensures
            r == self.nodes@[index_of(n) as int].index,
    {
        self.nodes[n.idx()].index
    }

    pub(crate) fn cudd_i(&self, index: u32) -> i32
        requires
            index == CUDD_CONST_INDEX || index < self.perm@.len(),
    {
        if index == CUDD_CONST_INDEX {
            index as i32
        } else {
            self.perm[index as usize]
        }
    }

    pub(crate) fn dd_one(&self) -> (r: DdNode)
        ensures
            r == self.one,
    {
        self.one
    }

    fn bdd_var_to_canonical(
        &self,
        fp: &mut DdNode,
        gp: &mut DdNode,
        hp: &mut DdNode,
    ) -> (r: (bool, i32, i32, i32))
        requires
            one_ok(self),
            hok(self, *old(fp)),
            hok(self, *old(gp)),
            hok(self, *old(hp)),
        ensures
            !comp_of(*final(fp)),
            !comp_of(*final(gp)),
            forall|env: Seq<bool>| #[trigger] ite_sem(*final(fp), *final(gp), *final(hp), env)
                == (ite_sem(*old(fp), *old(gp), *old(hp), env) != r.0),
    {
        proof {
            broadcast use group_bits;
        }
        let one = self.one;
        let mut f = *fp;
        let mut g = *gp;
        let mut h = *hp;
        let ff = f.regular();
        let gg = g.regular();
        let hh = h.regular();
        let topf = self.cudd_i(self.index_of(ff));
        let topg = self.cudd_i(self.index_of(gg));
        let toph = self.cudd_i(self.index_of(hh));

        let mut change = false;

        if gg == one {
            /* ITE(F,c,H) */
            if (topf > toph) || (topf == toph && f > h) {
                let r = h;
                h = f;
                f = r; /* ITE(F,1,H) = ITE(H,1,F) */
                if g != one {
                    /* g == zero */
                    f = f.not(); /* ITE(F,0,H) = ITE(!H,0,!F) */
                    h = h.not();
                }
                change = true;
            }
        } else if hh == one {
            /* ITE(F,G,c) */
            if (topf > topg) || (topf == topg && f > g) {
                let r = g;
                g = f;
                f = r; /* ITE(F,G,0) = ITE(G,F,0) */
                if h == one {
                    f = f.not(); /* ITE(F,G,1) = ITE(!G,!F,1) */
                    g = g.not();
                }
                change = true;
            }
        } else if g == h.not() {
            /* ITE(F,G,!G) = ITE(G,F,!F) */
            if (topf > topg) || (topf == topg && f > g) {
                let r = f;
                f = g;
                g = r;
                h = r.not();
                change = true;
            }
        }
        /* adjust pointers so that the first 2 arguments to ITE are regular */
        if f.is_complement() {
            /* ITE(!F,G,H) = ITE(F,H,G) */
            f = f.not();
            std::mem::swap(&mut g, &mut h);
            change = true;
        }
        let mut comple = false;
        if g.is_complement() {
            /* ITE(F,!G,H) = !ITE(F,G,!H) */
            g = g.not();
            h = h.not();
            change = true;
            comple = true;
        }
        if change {
            *fp = f;
            *gp = g;
            *hp = h;
        }
        let topf = self.cudd_i(self.index_of(f));
        let topg = self.cudd_i(self.index_of(g));
        let toph = self.cudd_i(self.index_of(h.regular()));

        (comple, topf, topg, toph)
    }

    fn bdd_var_to_canonical_simple(
        &self,
        fp: &mut DdNode,
        gp: &mut DdNode,
        hp: &mut DdNode,
    ) -> (r: (bool, i32, i32, i32))
        requires
            hok_var(self, *old(fp)),
            hok_var(self, *old(gp)),
            hok_var(self, *old(hp)),
        ensures
            !comp_of(*final(fp)),
            !comp_of(*final(gp)),
            forall|env: Seq<bool>| #[trigger] ite_sem(*final(fp), *final(gp), *final(hp), env)
                == (ite_sem(*old(fp), *old(gp), *old(hp), env) != r.0),
    {
        proof {
            broadcast use group_bits;
        }
        let mut f = *fp;
        let mut g = *gp;
        let mut h = *hp;

        let mut change = false;

        /* adjust pointers so that the first 2 arguments to ITE are regular */
        if f.is_complement() {
            /* ITE(!F,G,H) = ITE(F,H,G) */
            f = f.not();
            std::mem::swap(&mut g, &mut h);
            change = true;
        }
        let mut comple = false;
        if g.is_complement() {
            /* ITE(F,!G,H) = !ITE(F,G,!H) */
            g = g.not();
            h = h.not();
            change = true;
            comple = true;
        }
        if change {
            *fp = f;
            *gp = g;
            *hp = h;
        }

        /* Here we can skip the use of cuddI, because the operands are known
        ** to be non-constant.
        */
        let topf = self.perm[self.index_of(f) as usize];
        let topg = self.perm[self.index_of(g) as usize];
        let toph = self.perm[self.index_of(h.regular()) as usize];

        (comple, topf, topg, toph)
    }
}

} // verus!
