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
use crate::cache_keys::CacheOp;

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

pub open spec fn ite_spec(f: DdNode, g: DdNode, h: DdNode, r: Option<DdNode>) -> bool {
    r.is_some() ==> forall|env: Seq<bool>| #[trigger] sem(r.unwrap(), env) == ite_sem(f, g, h, env)
}

pub open spec fn and_spec(f: DdNode, g: DdNode, r: Option<DdNode>) -> bool {
    r.is_some() ==> forall|env: Seq<bool>| #[trigger] sem(r.unwrap(), env) == (sem(f, env) && sem(g, env))
}

pub open spec fn xor_spec(f: DdNode, g: DdNode, r: Option<DdNode>) -> bool {
    r.is_some() ==> forall|env: Seq<bool>| #[trigger] sem(r.unwrap(), env) == (sem(f, env) != sem(g, env))
}

/// Terminal cases of cuddBddIteRecur / cuddBddAndRecur / cuddBddXorRecur:
/// each function below is the port function up to its first non-terminal
/// statement (`check_sync.py` kind `prefix`), followed by a call to the
/// unverified remainder.
impl DdManager {
    pub(crate) fn cudd_bdd_ite_recur(&mut self, f: DdNode, g: DdNode, h: DdNode) -> (r: Option<DdNode>)
        requires
            one_ok(old(self)),
        ensures
            ite_spec(f, g, h, r),
    {
        proof {
            broadcast use group_bits;
        }
        let (mut f, mut g, mut h) = (f, g, h);

        /* Terminal cases. */

        /* One variable cases. */
        let one = self.dd_one();
        if f == one {
            /* ITE(1,G,H) = G */
            return Some(g);
        }

        let zero = one.not();
        if f == zero {
            /* ITE(0,G,H) = H */
            return Some(h);
        }

        /* From now on, f is known not to be a constant. */
        if g == one || f == g {
            /* ITE(F,F,H) = ITE(F,1,H) = F + H */
            if h == zero {
                /* ITE(F,1,0) = F */
                return Some(f);
            } else {
                let res = self.cudd_bdd_and_recur(f.not(), h.not());
                return res.map(
                |r: DdNode| -> (o: DdNode)
                    ensures
                        o.bits() == r.bits() ^ 1u32,
                        forall|env: Seq<bool>| #[trigger] sem(o, env) == !sem(r, env),
                {
                    proof {
                        broadcast use group_bits;
                    }
                    r.not()
                }
            );
            }
        } else if g == zero || f == g.not() {
            /* ITE(F,!F,H) = ITE(F,0,H) = !F * H */
            if h == one {
                /* ITE(F,0,1) = !F */
                return Some(f.not());
            } else {
                return self.cudd_bdd_and_recur(f.not(), h);
            }
        }
        if h == zero || f == h {
            /* ITE(F,G,F) = ITE(F,G,0) = F * G */
            return self.cudd_bdd_and_recur(f, g);
        } else if h == one || f == h.not() {
            /* ITE(F,G,!F) = ITE(F,G,1) = !F + G */
            let res = self.cudd_bdd_and_recur(f, g.not());
            return res.map(
                |r: DdNode| -> (o: DdNode)
                    ensures
                        o.bits() == r.bits() ^ 1u32,
                        forall|env: Seq<bool>| #[trigger] sem(o, env) == !sem(r, env),
                {
                    proof {
                        broadcast use group_bits;
                    }
                    r.not()
                }
            );
        }

        /* Check remaining one variable case. */
        if g == h {
            /* ITE(F,G,G) = G */
            return Some(g);
        } else if g == h.not() {
            /* ITE(F,G,!G) = F <-> G */
            return self.cudd_bdd_xor_recur(f, h);
        }

        /* From here, there are no constants. */

        self.cudd_bdd_ite_recur_rest(f, g, h)
    }

    pub(crate) fn cudd_bdd_and_recur(&mut self, f: DdNode, g: DdNode) -> (r: Option<DdNode>)
        requires
            one_ok(old(self)),
        ensures
            and_spec(f, g, r),
    {
        proof {
            broadcast use group_bits;
        }
        let (mut f, mut g) = (f, g);
        let one = self.dd_one();

        /* Terminal cases. */
        let mut ff = f.regular();
        let mut gg = g.regular();
        if ff == gg {
            if f == g {
                return Some(f);
            } else {
                return Some(one.not());
            }
        }
        if ff == one {
            if f == one {
                return Some(g);
            } else {
                return Some(f);
            }
        }
        if gg == one {
            if g == one {
                return Some(f);
            } else {
                return Some(g);
            }
        }

        /* At this point f and g are not constant. */

        self.cudd_bdd_and_recur_rest(f, g)
    }

    pub(crate) fn cudd_bdd_xor_recur(&mut self, f: DdNode, g: DdNode) -> (r: Option<DdNode>)
        requires
            one_ok(old(self)),
        ensures
            xor_spec(f, g, r),
    {
        proof {
            broadcast use group_bits;
        }
        let (mut f, mut g) = (f, g);
        let one = self.dd_one();
        let zero = one.not();

        /* Terminal cases. */
        if f == g {
            return Some(zero);
        }
        if f == g.not() {
            return Some(one);
        }
        if f > g {
            /* Try to increase cache efficiency and simplify tests. */
            std::mem::swap(&mut f, &mut g);
        }
        if g == zero {
            return Some(f);
        }
        if g == one {
            return Some(f.not());
        }
        if f.is_complement() {
            f = f.not();
            g = g.not();
        }
        /* Now the first argument is regular. */
        if f == one {
            return Some(g.not());
        }

        /* At this point f and g are not constant. */

        /* Check cache. */

        self.cudd_bdd_xor_recur_rest(f, g)
    }

    /* The non-terminal remainder of each function (cofactors, cache,
    ** recursion, unique table) is NOT verified: it is assumed to meet the
    ** same specification (inductive hypothesis). */
    #[verifier::external_body]
    fn cudd_bdd_ite_recur_rest(&mut self, f: DdNode, g: DdNode, h: DdNode) -> (r: Option<DdNode>)
        ensures
            ite_spec(f, g, h, r),
    {
        unimplemented!()
    }

    #[verifier::external_body]
    fn cudd_bdd_and_recur_rest(&mut self, f: DdNode, g: DdNode) -> (r: Option<DdNode>)
        ensures
            and_spec(f, g, r),
    {
        unimplemented!()
    }

    #[verifier::external_body]
    fn cudd_bdd_xor_recur_rest(&mut self, f: DdNode, g: DdNode) -> (r: Option<DdNode>)
        ensures
            xor_spec(f, g, r),
    {
        unimplemented!()
    }
}

/* ---- Round 3, target 3: regular then-edge at the cuddUniqueInter calls ----
** Extra model assumptions, used only here:
** (A2) the all-ones assignment `ones()` makes every regular handle true.
**      This is the semantic form of CUDD's canonical-form invariant
**      (then-edges are regular and the only terminal, ONE, is regular,
**      so following then-edges from a regular node reaches ONE).
** (A3) cuddUniqueInter(i, t, e) denotes the Shannon node
**      `if x_i then t else e` (`var_sem` is the projection on x_i).
** These laws are not token-checked against the port; the call sites are
** quoted in REPORT.md. */

pub uninterp spec fn ones() -> Seq<bool>;

pub uninterp spec fn var_sem(i: int, env: Seq<bool>) -> bool;

pub open spec fn canon_a2() -> bool {
    forall|b: u32| #[trigger] rsem(b, ones()) || b & 1u32 == 1u32
}

/// cuddBddIteRecur combine step: `t = ite(fv, gv, hv)` with fv, gv regular
/// (then-cofactors of regular nodes, or f, g themselves, which
/// bddVarToCanonicalSimple made regular). Any correct result is then regular,
/// so `cuddUniqueInter(index, t, e)` gets a regular then-edge, even though
/// the port (like C) does no complement push there.
pub proof fn law_ite_then_regular(fv: DdNode, gv: DdNode, hv: DdNode, t: DdNode)
    requires
        canon_a2(),
        !comp_of(fv),
        !comp_of(gv),
        ite_spec(fv, gv, hv, Some(t)),
    ensures
        !comp_of(t),
{
    broadcast use group_bits;
    let x = t.bits();
    assert(((x & !1u32) & 1u32) == 0u32) by (bit_vector);
    assert(rsem(fv.bits() & !1u32, ones()));
    assert(rsem(gv.bits() & !1u32, ones()));
    assert(rsem(t.bits() & !1u32, ones()));
    assert(Some(t).unwrap() == t);
    assert(sem(fv, ones()) && sem(gv, ones()));
    assert(ite_sem(fv, gv, hv, ones()));
    assert(sem(Some(t).unwrap(), ones()));
}

/// The same fact for the ITE shortcut `ITE(F,G,H) = (v,G,H)`: G is regular
/// there by the bddVarToCanonicalSimple ensures (proved above).
///
/// cuddBddAndRecur / cuddBddXorRecur combine step (the complement push):
/// `if t is complemented { !cuddUniqueInter(i, !t, !e) } else { cuddUniqueInter(i, t, e) }`
/// passes a regular then-edge and denotes `if x_i then t else e`.
#[verifier::external_body]
fn unique_inter_model(index: i32, t: DdNode, e: DdNode) -> (r: Option<DdNode>)
    requires
        !comp_of(t),
    ensures
        r.is_some() ==> forall|env: Seq<bool>| #[trigger] sem(r.unwrap(), env)
            == if var_sem(index as int, env) { sem(t, env) } else { sem(e, env) },
{
    unimplemented!()
}

fn law_complement_push(index: i32, t: DdNode, e: DdNode) -> (r: Option<DdNode>)
    ensures
        r.is_some() ==> forall|env: Seq<bool>| #[trigger] sem(r.unwrap(), env)
            == if var_sem(index as int, env) { sem(t, env) } else { sem(e, env) },
{
    proof {
        broadcast use group_bits;
    }
    if t.is_complement() {
        let tn = t.not();
        let en = e.not();
        match unique_inter_model(index, tn, en) {
            Some(r) => {
                let o = r.not();
                proof {
                    assert forall|env: Seq<bool>| #[trigger] sem(o, env)
                        == if var_sem(index as int, env) { sem(t, env) } else { sem(e, env) } by {
                        assert(sem(r, env) == if var_sem(index as int, env) { sem(tn, env) } else { sem(en, env) });
                        assert(sem(tn, env) == !sem(t, env));
                        assert(sem(en, env) == !sem(e, env));
                    }
                }
                Some(o)
            },
            None => None,
        }
    } else {
        unique_inter_model(index, t, e)
    }
}

} // verus!
