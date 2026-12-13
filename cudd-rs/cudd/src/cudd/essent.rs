//! Functions for the detection of essential variables (port of
//! `cuddEssent.c`).
//!
//! The clause sets (`DdTlcInfo`) keep the C layout: a sentinel-terminated
//! array of variable pairs and a bit vector of phases (`ptruint` words of 64
//! bits). The temporary linked lists of clauses (`TlClause`) become
//! `VecDeque`s with the same insertion order (prepend = `push_front`).

use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::rc::Rc;

use super::cache::CacheOp;
use super::cudd_int::*;

/// `DdHalfWord` (32 bits on 64-bit hosts).
type DdHalfWord = u32;

/// `BitVector` (`ptruint`).
type BitVector = u64;

/// Bits per `BitVector` word (`BPL`).
const BPL: i32 = 64;
/// log2 of `BPL` (`LOGBPL`).
const LOGBPL: i32 = 6;

/// One- and two-literal clauses of a DD (`DdTlcInfo`).
///
/// Each clause consists of two literals. For one-literal clauses, the second
/// literal is FALSE (variable `CUDD_MAXINDEX`). Each literal is composed of a
/// variable and a phase (0 for positive phase, 1 for negative phase). The
/// variables are stored in an array terminated by a sentinel (a pair of
/// zeroes); the phases are stored in a bit vector. `cnt` holds, at the end,
/// the number of clauses. Clauses are sorted in decreasing order.
#[derive(Clone, Debug, Default)]
pub struct DdTlcInfo {
    vars: Vec<DdHalfWord>,
    /// `None` is C's NULL phase vector (reads as all zeroes).
    phases: Option<Vec<BitVector>>,
    cnt: DdHalfWord,
}

impl DdTlcInfo {
    /// Port of `Cudd_ReadIthClause`: accesses the i-th clause of a DD.
    ///
    /// Returns `(var1, var2, phase1, phase2)` if successful; `None` if i is
    /// out of range, or in case of error (C returns 0).
    #[doc(alias = "Cudd_ReadIthClause")]
    pub fn read_ith_clause(&self, i: i32) -> Option<(u32, u32, i32, i32)> {
        if self.vars.is_empty() || self.phases.is_none() {
            return None;
        }
        if i < 0 || (i as u32) >= self.cnt {
            return None;
        }
        let i = i as usize;
        let var1 = self.vars[2 * i];
        let var2 = self.vars[2 * i + 1];
        let phase1 = bit_vector_read(self.phases.as_deref(), 2 * i as i32) as i32;
        let phase2 = bit_vector_read(self.phases.as_deref(), 2 * i as i32 + 1) as i32;
        Some((var1, var2, phase1, phase2))
    }

    /// Number of clauses (`cnt`).
    pub fn count(&self) -> u32 {
        self.cnt
    }

    /// Port of `Cudd_tlcInfoFree`: frees a `DdTlcInfo` structure (also
    /// done by `Drop`).
    #[doc(alias = "Cudd_tlcInfoFree")]
    pub fn tlc_info_free(self) {}
}

/// Temporary clause (`struct TlClause`).
#[derive(Clone, Copy, Debug)]
struct TlClause {
    v1: DdHalfWord,
    v2: DdHalfWord,
    p1: i16,
    p2: i16,
}

impl DdManager {
    /// Port of `Cudd_FindEssential`: finds the essential variables of a DD.
    ///
    /// Returns the cube of the essential variables. A positive literal means
    /// that the variable must be set to 1 for the function to be 1. A
    /// negative literal means that the variable must be set to 0 for the
    /// function to be 1. Returns the cube BDD if successful; `None`
    /// otherwise.
    #[doc(alias = "Cudd_FindEssential")]
    pub fn find_essential(&mut self, f: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.dd_find_essential_recur(f);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddIsVarEssential`: determines whether a given
    /// variable is essential with a given phase in a BDD.
    ///
    /// Returns 1 if phase == 1 and f-->x_id, or if phase == 0 and f-->x_id'.
    #[doc(alias = "Cudd_bddIsVarEssential")]
    pub fn bdd_is_var_essential(&mut self, f: DdNode, id: i32, phase: i32) -> i32 {
        let var = match self.bdd_ith_var(id) {
            Some(v) => v,
            None => return 0,
        };
        let var = var.not_cond(phase == 0);
        self.bdd_leq(f, var)
    }

    /// Port of `Cudd_FindTwoLiteralClauses`: finds the two literal clauses
    /// of a DD.
    ///
    /// Returns the one- and two-literal clauses of a DD. For a constant DD,
    /// the empty set of clauses is returned. This is obviously correct for a
    /// non-zero constant. For the constant zero, it is based on the
    /// assumption that only those clauses containing variables in the
    /// support of the function are considered. Since the support of a
    /// constant function is empty, no clauses are returned.
    #[doc(alias = "Cudd_FindTwoLiteralClauses")]
    pub fn find_two_literal_clauses(&mut self, f: DdNode) -> Option<DdTlcInfo> {
        let size = self.size;

        if self.is_constant_int(f) {
            return Some(empty_clause_set());
        }
        let mut table: HashMap<DdNode, Rc<DdTlcInfo>> = HashMap::new();
        let mut tolv = bit_vector_alloc(size);
        let mut tolp = bit_vector_alloc(size);
        let mut eolv = bit_vector_alloc(size);
        let mut eolp = bit_vector_alloc(size);

        let res = self.dd_find_two_literal_clauses_recur(
            f, &mut table, &mut tolv, &mut tolp, &mut eolv, &mut eolp,
        );
        /* Dispose of table contents and free table. */
        drop(table);

        let mut res = res.map(|r| Rc::try_unwrap(r).unwrap_or_else(|r| (*r).clone()));
        if let Some(r) = res.as_mut() {
            let mut i = 0;
            while !sentinelp(r.vars[i], r.vars[i + 1]) {
                i += 2;
            }
            r.cnt = (i >> 1) as DdHalfWord;
        }

        res
    }

    /// Port of `Cudd_PrintTwoLiteralClauses`: prints the one- and
    /// two-literal clauses of a DD.
    ///
    /// The argument `names` can be `None`, in which case the variable
    /// indices are printed. `fp == None` prints to the manager's output.
    /// Returns 1 if successful; 0 otherwise.
    #[doc(alias = "Cudd_PrintTwoLiteralClauses")]
    pub fn print_two_literal_clauses(
        &mut self,
        f: DdNode,
        names: Option<&[&str]>,
        fp: Option<&mut dyn Write>,
    ) -> i32 {
        let res = match self.find_two_literal_clauses(f) {
            Some(r) => r,
            None => return 0,
        };
        let vars = &res.vars;
        let phases = res.phases.as_deref();
        let tilde = |b: i16| if b != 0 { "~" } else { " " };
        let mut buf = String::new();
        let mut i = 0usize;
        while !sentinelp(vars[i], vars[i + 1]) {
            let p0 = bit_vector_read(phases, i as i32);
            if let Some(names) = names {
                if vars[i + 1] == CUDD_MAXINDEX {
                    buf.push_str(&format!("{}{}\n", tilde(p0), names[vars[i] as usize]));
                } else {
                    let p1 = bit_vector_read(phases, i as i32 + 1);
                    buf.push_str(&format!(
                        "{}{} | {}{}\n",
                        tilde(p0),
                        names[vars[i] as usize],
                        tilde(p1),
                        names[vars[i + 1] as usize]
                    ));
                }
            } else if vars[i + 1] == CUDD_MAXINDEX {
                buf.push_str(&format!("{}{}\n", tilde(p0), vars[i] as i32));
            } else {
                let p1 = bit_vector_read(phases, i as i32 + 1);
                buf.push_str(&format!("{}{} | {}{}\n", tilde(p0), vars[i] as i32, tilde(p1), vars[i + 1] as i32));
            }
            i += 2;
        }
        match fp {
            Some(w) => {
                let _ = w.write_all(buf.as_bytes());
            }
            None => {
                let _ = self.out.write_all(buf.as_bytes());
            }
        }
        1
    }

    /*-----------------------------------------------------------------------*/
    /* Static functions                                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `ddFindEssentialRecur`: implements the recursive step of
    /// `Cudd_FindEssential`. Returns the cube BDD if successful; `None`
    /// otherwise.
    #[doc(alias = "ddFindEssentialRecur")]
    fn dd_find_essential_recur(&mut self, f: DdNode) -> Option<DdNode> {
        let one = self.dd_one();
        let ff = f.regular();
        /* If f is constant the set of essential variables is empty. */
        if self.is_constant_int(ff) {
            return Some(one);
        }

        if let Some(res) = self.cudd_cache_lookup1(CacheOp::FindEssential, f) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        let lzero = one.not();
        let azero = self.dd_zero();
        /* Find cofactors: here f is non-constant. */
        let mut t = self.cudd_t(ff);
        let mut e = self.cudd_e(ff);
        if f.is_complement() {
            t = t.not();
            e = e.not();
        }

        let index = self.node(ff).index;
        let res;
        if self.is_constant_int(t) && t != lzero && t != azero {
            /* if E is zero, index is essential, otherwise there are no
            ** essentials, because index is not essential and no other variable
            ** can be, since setting index = 1 makes the function constant and
            ** different from 0.
            */
            if e == lzero || e == azero {
                res = self.vars[index as usize];
            } else {
                res = one;
            }
        } else if t == lzero || t == azero {
            if self.is_constant_int(e) {
                /* E cannot be zero here */
                res = self.vars[index as usize].not();
            } else {
                /* E == non-constant */
                /* find essentials in the else branch */
                let ess_e = self.dd_find_essential_recur(e)?;
                self.cudd_ref(ess_e);

                /* add index to the set with negative phase */
                let r = match self.cudd_unique_inter(index as i32, one, ess_e.not()) {
                    Some(r) => r,
                    None => {
                        self.recursive_deref(ess_e);
                        return None;
                    }
                };
                res = r.not();
                self.cudd_deref(ess_e);
            }
        } else {
            /* T == non-const */
            if e == lzero || e == azero {
                /* find essentials in the then branch */
                let ess_t = self.dd_find_essential_recur(t)?;
                self.cudd_ref(ess_t);

                /* add index to the set with positive phase */
                /* use And because essT may be complemented */
                let var = self.vars[index as usize];
                res = match self.cudd_bdd_and_recur(var, ess_t) {
                    Some(r) => r,
                    None => {
                        self.recursive_deref(ess_t);
                        return None;
                    }
                };
                self.cudd_deref(ess_t);
            } else if !self.is_constant_int(e) {
                /* if E is a non-zero constant there are no essentials
                ** because T is non-constant.
                */
                let ess_t = self.dd_find_essential_recur(t)?;
                if ess_t == one {
                    res = one;
                } else {
                    self.cudd_ref(ess_t);
                    let ess_e = match self.dd_find_essential_recur(e) {
                        Some(x) => x,
                        None => {
                            self.recursive_deref(ess_t);
                            return None;
                        }
                    };
                    self.cudd_ref(ess_e);

                    /* res = intersection(essT, essE) */
                    let r = match self.cudd_bdd_literal_set_intersection_recur(ess_t, ess_e) {
                        Some(r) => r,
                        None => {
                            self.recursive_deref(ess_t);
                            self.recursive_deref(ess_e);
                            return None;
                        }
                    };
                    self.cudd_ref(r);
                    self.recursive_deref(ess_t);
                    self.recursive_deref(ess_e);
                    self.cudd_deref(r);
                    res = r;
                }
            } else {
                /* E is a non-zero constant */
                res = one;
            }
        }

        self.cudd_cache_insert1(CacheOp::FindEssential, f, res);
        Some(res)
    }

    /// Port of `ddFindTwoLiteralClausesRecur`: implements the recursive
    /// step of `Cudd_FindTwoLiteralClauses`. The DD node is assumed to be
    /// not constant. Returns a set of clauses if successful; `None`
    /// otherwise.
    #[doc(alias = "ddFindTwoLiteralClausesRecur")]
    fn dd_find_two_literal_clauses_recur(
        &mut self,
        f: DdNode,
        table: &mut HashMap<DdNode, Rc<DdTlcInfo>>,
        tolv: &mut [BitVector],
        tolp: &mut [BitVector],
        eolv: &mut [BitVector],
        eolp: &mut [BitVector],
    ) -> Option<Rc<DdTlcInfo>> {
        let ff = f.regular();

        assert!(!self.is_constant_int(ff));

        /* Check computed table.  Separate entries are necessary for
        ** a node and its complement.  We should update the counter here.
        */
        if let Some(res) = table.get(&f) {
            return Some(Rc::clone(res));
        }

        /* Easy access to the constants for BDDs and ADDs. */
        let one = self.dd_one();
        let lzero = one.not();
        let azero = self.dd_zero();

        /* Find cofactors and variable labeling the top node. */
        let mut t = self.cudd_t(ff);
        let mut e = self.cudd_e(ff);
        if f.is_complement() {
            t = t.not();
            e = e.not();
        }
        let index: DdHalfWord = self.node(ff).index;
        let size = self.size;

        let res: Rc<DdTlcInfo>;
        if self.is_constant_int(t) && t != lzero && t != azero {
            /* T is a non-zero constant.  If E is zero, then this node's index
            ** is a one-literal clause.  Otherwise, if E is a non-zero
            ** constant, there are no clauses for this node.  Finally,
            ** if E is not constant, we recursively compute its clauses, and then
            ** merge using the empty set for T.
            */
            if e == lzero || e == azero {
                /* Create the clause (index + 0). */
                let mut phases = bit_vector_alloc(2);
                bit_vector_set(&mut phases, 0, 0); /* positive phase */
                bit_vector_set(&mut phases, 1, 1); /* negative phase */
                res = Rc::new(DdTlcInfo { vars: vec![index, CUDD_MAXINDEX, 0, 0], phases: Some(phases), cnt: 0 });
            } else if self.is_constant_int(e) {
                /* If E is a non-zero constant, no clauses. */
                res = Rc::new(empty_clause_set());
            } else {
                /* E is non-constant */
                let tres = empty_clause_set();
                let eres = self.dd_find_two_literal_clauses_recur(e, table, tolv, tolp, eolv, eolp)?;
                res = Rc::new(compute_clauses(&tres, &eres, index, size, tolv, tolp, eolv, eolp));
            }
        } else if t == lzero || t == azero {
            /* T is zero.  If E is a non-zero constant, then the
            ** complement of this node's index is a one-literal clause.
            ** Otherwise, if E is not constant, we recursively compute its
            ** clauses, and then merge using the universal set for T.
            */
            if self.is_constant_int(e) {
                /* E cannot be zero here */
                /* Create the clause (!index + 0). */
                let mut phases = bit_vector_alloc(2);
                bit_vector_set(&mut phases, 0, 1); /* negative phase */
                bit_vector_set(&mut phases, 1, 1); /* negative phase */
                res = Rc::new(DdTlcInfo { vars: vec![index, CUDD_MAXINDEX, 0, 0], phases: Some(phases), cnt: 0 });
            } else {
                /* E == non-constant */
                let eres = self.dd_find_two_literal_clauses_recur(e, table, tolv, tolp, eolv, eolp)?;
                res = Rc::new(compute_clauses_with_universe(&eres, index, 1));
            }
        } else {
            /* T == non-const */
            let tres = self.dd_find_two_literal_clauses_recur(t, table, tolv, tolp, eolv, eolp)?;
            if self.is_constant_int(e) {
                if e == lzero || e == azero {
                    res = Rc::new(compute_clauses_with_universe(&tres, index, 0));
                } else {
                    let eres = empty_clause_set();
                    res = Rc::new(compute_clauses(&tres, &eres, index, size, tolv, tolp, eolv, eolp));
                }
            } else {
                let eres = self.dd_find_two_literal_clauses_recur(e, table, tolv, tolp, eolv, eolp)?;
                res = Rc::new(compute_clauses(&tres, &eres, index, size, tolv, tolp, eolv, eolp));
            }
        }

        /* Cache results. */
        table.insert(f, Rc::clone(&res));
        Some(res)
    }
}

/// Port of `computeClauses`: computes the two-literal clauses for a node
/// given the clauses for its children and the label of the node.
#[doc(alias = "computeClauses")]
#[allow(clippy::too_many_arguments)]
fn compute_clauses(
    tres: &DdTlcInfo,
    eres: &DdTlcInfo,
    label: DdHalfWord,
    size: i32,
    tolv: &mut [BitVector],
    tolp: &mut [BitVector],
    eolv: &mut [BitVector],
    eolp: &mut [BitVector],
) -> DdTlcInfo {
    let tcv = &tres.vars; /* variables of clauses for the T child */
    let tcp = tres.phases.as_deref(); /* phases of clauses for the T child */
    let ecv = &eres.vars; /* variables of clauses for the E child */
    let ecp = eres.phases.as_deref(); /* phases of clauses for the E child */
    let mut pt: usize = 0; /* index in the list of clauses of T */
    let mut pe: usize = 0; /* index in the list of clauses of E */
    let mut cv: i32 = 0; /* counter of the clauses for this node */
    let mut iclauses: VecDeque<TlClause> = VecDeque::new(); /* list of inherited clauses */
    let mut tclauses: VecDeque<TlClause> = VecDeque::new(); /* list of 1-literal clauses of T */
    let mut eclauses: VecDeque<TlClause> = VecDeque::new(); /* list of 1-literal clauses of E */
    let mut nclauses: VecDeque<TlClause> = VecDeque::new(); /* list of new (non-inherited) clauses */

    /* Initialize sets of one-literal clauses.  The one-literal clauses
    ** are stored redundantly.  These sets allow constant-time lookup, which
    ** we need when we check for implication of a two-literal clause by a
    ** one-literal clause.  The linked lists allow fast sequential
    ** processing. */
    bit_vector_clear(tolv, size);
    bit_vector_clear(tolp, size);
    bit_vector_clear(eolv, size);
    bit_vector_clear(eolp, size);

    let rd = |v: Option<&[BitVector]>, i: usize| bit_vector_read(v, i as i32);

    /* Scan the two input list.  Extract inherited two-literal clauses
    ** and set aside one-literal clauses from each list.  The incoming lists
    ** are sorted in the order defined by beforep.  The three linked list
    ** produced by this loop are sorted in the reverse order because we
    ** always append to the front of the lists.
    ** The inherited clauses are those clauses (both one- and two-literal)
    ** that are common to both children; and the two-literal clauses of
    ** one child that are implied by a one-literal clause of the other
    ** child. */
    while !sentinelp(tcv[pt], tcv[pt + 1]) || !sentinelp(ecv[pe], ecv[pe + 1]) {
        /* Deviation from C: an exhausted list (at its sentinel) is never
        ** selected.  In C, beforep() orders the sentinel (0,+0) before a
        ** clause whose first literal is ~x0 (and vice versa), so the scan
        ** would step past the sentinel and read beyond the end of the
        ** array (undefined behavior).  This can only happen when variable
        ** 0 is not the top variable; in all other cases the choice below
        ** is the one beforep() makes. */
        let t_end = sentinelp(tcv[pt], tcv[pt + 1]);
        let e_end = sentinelp(ecv[pe], ecv[pe + 1]);
        if equalp(
            tcv[pt],
            rd(tcp, pt),
            tcv[pt + 1],
            rd(tcp, pt + 1),
            ecv[pe],
            rd(ecp, pe),
            ecv[pe + 1],
            rd(ecp, pe + 1),
        ) {
            /* Add clause to inherited list. */
            iclauses.push_front(TlClause { v1: tcv[pt], v2: tcv[pt + 1], p1: rd(tcp, pt), p2: rd(tcp, pt + 1) });
            pt += 2;
            pe += 2;
            cv += 1;
        } else if e_end
            || (!t_end
                && beforep(
                    tcv[pt],
                    rd(tcp, pt),
                    tcv[pt + 1],
                    rd(tcp, pt + 1),
                    ecv[pe],
                    rd(ecp, pe),
                    ecv[pe + 1],
                    rd(ecp, pe + 1),
                ))
        {
            if oneliteralp(tcv[pt + 1]) {
                /* Add this one-literal clause to the T set. */
                tclauses.push_front(TlClause { v1: tcv[pt], v2: CUDD_MAXINDEX, p1: rd(tcp, pt), p2: 1 });
                bit_vector_set(tolv, tcv[pt] as i32, 1);
                bit_vector_set(tolp, tcv[pt] as i32, rd(tcp, pt));
            } else if impliedp(tcv[pt], rd(tcp, pt), tcv[pt + 1], rd(tcp, pt + 1), eolv, eolp) {
                /* Add clause to inherited list. */
                iclauses.push_front(TlClause { v1: tcv[pt], v2: tcv[pt + 1], p1: rd(tcp, pt), p2: rd(tcp, pt + 1) });
                cv += 1;
            }
            pt += 2;
        } else {
            /* !beforep() */
            if oneliteralp(ecv[pe + 1]) {
                /* Add this one-literal clause to the E set. */
                eclauses.push_front(TlClause { v1: ecv[pe], v2: CUDD_MAXINDEX, p1: rd(ecp, pe), p2: 1 });
                bit_vector_set(eolv, ecv[pe] as i32, 1);
                bit_vector_set(eolp, ecv[pe] as i32, rd(ecp, pe));
            } else if impliedp(ecv[pe], rd(ecp, pe), ecv[pe + 1], rd(ecp, pe + 1), tolv, tolp) {
                /* Add clause to inherited list. */
                iclauses.push_front(TlClause { v1: ecv[pe], v2: ecv[pe + 1], p1: rd(ecp, pe), p2: rd(ecp, pe + 1) });
                cv += 1;
            }
            pe += 2;
        }
    }

    /* Add one-literal clauses for the label variable to the front of
    ** the two lists. */
    tclauses.push_front(TlClause { v1: label, v2: CUDD_MAXINDEX, p1: 0, p2: 1 });
    eclauses.push_front(TlClause { v1: label, v2: CUDD_MAXINDEX, p1: 1, p2: 1 });

    /* Produce the non-inherited clauses.  We preserve the "reverse"
    ** order of the two input lists by appending to the end of the
    ** list.  In this way, iclauses and nclauses are consistent. */
    while !tclauses.is_empty() && !eclauses.is_empty() {
        let tc = tclauses[0];
        let ec = eclauses[0];
        if beforep(ec.v1, ec.p1, ec.v2, ec.p2, tc.v1, tc.p1, tc.v2, tc.p2) {
            for other in eclauses.iter() {
                if tc.v1 != other.v1 {
                    nclauses.push_back(TlClause { v1: tc.v1, v2: other.v1, p1: tc.p1, p2: other.p1 });
                    cv += 1;
                }
            }
            tclauses.pop_front();
        } else {
            for other in tclauses.iter() {
                if ec.v1 != other.v1 {
                    nclauses.push_back(TlClause { v1: ec.v1, v2: other.v1, p1: ec.p1, p2: other.p1 });
                    cv += 1;
                }
            }
            eclauses.pop_front();
        }
    }

    /* Clean up remaining clauses (tclauses and eclauses are dropped). */

    /* Merge inherited and non-inherited clauses.  Now that we know the
    ** total number, we allocate the arrays, and we fill them bottom-up
    ** to restore the proper ordering. */
    let mut vcv: Vec<DdHalfWord> = vec![0; 2 * (cv as usize + 1)];
    let mut vcp: Option<Vec<BitVector>> = if cv > 0 { Some(bit_vector_alloc(2 * cv)) } else { None };

    /* Add sentinel. */
    vcv[2 * cv as usize] = 0;
    vcv[2 * cv as usize + 1] = 0;
    while !iclauses.is_empty() || !nclauses.is_empty() {
        cv -= 1;
        let c = cv as usize;
        let take_i = match (nclauses.front(), iclauses.front()) {
            (None, _) => true,
            (Some(n), Some(i)) => beforep(n.v1, n.p1, n.v2, n.p2, i.v1, i.p1, i.v2, i.p2),
            (Some(_), None) => false,
        };
        let cl = if take_i { iclauses.pop_front().unwrap() } else { nclauses.pop_front().unwrap() };
        vcv[2 * c] = cl.v1;
        vcv[2 * c + 1] = cl.v2;
        let p = vcp.as_mut().expect("phase vector of a non-empty clause set");
        bit_vector_set(p, 2 * cv, cl.p1);
        bit_vector_set(p, 2 * cv + 1, cl.p2);
    }
    assert!(cv == 0);
    DdTlcInfo { vars: vcv, phases: vcp, cnt: 0 }
}

/// Port of `computeClausesWithUniverse`: computes the two-literal clauses
/// for a node with a zero child, given the clauses for its other child and
/// the label of the node. `phase` is 0 if the E child is zero and 1 if the
/// T child is zero.
#[doc(alias = "computeClausesWithUniverse")]
fn compute_clauses_with_universe(cres: &DdTlcInfo, label: DdHalfWord, phase: i16) -> DdTlcInfo {
    let ccv = &cres.vars; /* variables of clauses for child */
    let ccp = cres.phases.as_deref(); /* phases of clauses for child */

    /* Count entries for new list and allocate accordingly. */
    let mut i = 0usize;
    while !sentinelp(ccv[i], ccv[i + 1]) {
        i += 2;
    }
    /* At this point, i is twice the number of clauses in the child's
    ** list.  We need four more entries for this node: 2 for the one-literal
    ** clause for the label, and 2 for the sentinel. */
    let mut vcv: Vec<DdHalfWord> = vec![0; i + 4];
    let mut vcp = bit_vector_alloc(i as i32 + 4);

    /* Copy old list into new. */
    i = 0;
    while !sentinelp(ccv[i], ccv[i + 1]) {
        vcv[i] = ccv[i];
        vcv[i + 1] = ccv[i + 1];
        bit_vector_set(&mut vcp, i as i32, bit_vector_read(ccp, i as i32));
        bit_vector_set(&mut vcp, i as i32 + 1, bit_vector_read(ccp, i as i32 + 1));
        i += 2;
    }

    /* Add clause corresponding to label. */
    vcv[i] = label;
    bit_vector_set(&mut vcp, i as i32, phase);
    i += 1;
    vcv[i] = CUDD_MAXINDEX;
    bit_vector_set(&mut vcp, i as i32, 1);
    i += 1;

    /* Add sentinel. */
    vcv[i] = 0;
    vcv[i + 1] = 0;
    bit_vector_set(&mut vcp, i as i32, 0);
    bit_vector_set(&mut vcp, i as i32 + 1, 0);

    DdTlcInfo { vars: vcv, phases: Some(vcp), cnt: 0 }
}

/// Port of `emptyClauseSet`: returns an empty set of clauses. No bit vector
/// for the phases is allocated.
#[doc(alias = "emptyClauseSet")]
fn empty_clause_set() -> DdTlcInfo {
    /* Sentinel */
    DdTlcInfo { vars: vec![0, 0], phases: None /* does not matter */, cnt: 0 }
}

/// Port of `sentinelp`: returns true iff the argument is the sentinel
/// clause (both variables equal to 0).
fn sentinelp(var1: DdHalfWord, var2: DdHalfWord) -> bool {
    var1 == 0 && var2 == 0
}

/// Port of `equalp`: returns true iff the two arguments are identical
/// clauses. Since literals are sorted, we only need to compare literals in
/// the same position.
#[allow(clippy::too_many_arguments)]
fn equalp(
    var1a: DdHalfWord,
    phase1a: i16,
    var1b: DdHalfWord,
    phase1b: i16,
    var2a: DdHalfWord,
    phase2a: i16,
    var2b: DdHalfWord,
    phase2b: i16,
) -> bool {
    var1a == var2a && phase1a == phase2a && var1b == var2b && phase1b == phase2b
}

/// Port of `beforep`: returns true iff the first argument precedes the
/// second in the clause order.
///
/// A clause precedes another if its first literal precedes the first
/// literal of the other, or if the first literals are the same, and its
/// second literal precedes the second literal of the other clause. A
/// literal precedes another if it has a higher index, or if it has the same
/// index, but it has lower phase. Phase 0 is the positive phase, and it is
/// lower than Phase 1 (negative phase).
#[allow(clippy::too_many_arguments)]
fn beforep(
    var1a: DdHalfWord,
    phase1a: i16,
    var1b: DdHalfWord,
    phase1b: i16,
    var2a: DdHalfWord,
    phase2a: i16,
    var2b: DdHalfWord,
    phase2b: i16,
) -> bool {
    var1a > var2a
        || (var1a == var2a
            && (phase1a < phase2a
                || (phase1a == phase2a && (var1b > var2b || (var1b == var2b && phase1b < phase2b)))))
}

/// Port of `oneliteralp`: returns true iff the argument is a one-literal
/// clause (its second literal is the constant FALSE).
fn oneliteralp(var: DdHalfWord) -> bool {
    var == CUDD_MAXINDEX
}

/// Port of `impliedp`: returns true iff either literal of a clause is in a
/// set of literals. The first four arguments specify the clause. The
/// remaining two arguments specify the literal set.
fn impliedp(
    var1: DdHalfWord,
    phase1: i16,
    var2: DdHalfWord,
    phase2: i16,
    olv: &[BitVector],
    olp: &[BitVector],
) -> bool {
    (bit_vector_read(Some(olv), var1 as i32) != 0 && bit_vector_read(Some(olp), var1 as i32) == phase1)
        || (bit_vector_read(Some(olv), var2 as i32) != 0 && bit_vector_read(Some(olp), var2 as i32) == phase2)
}

/// Port of `bitVectorAlloc`: allocates a bit vector of `size` bits (all
/// clear).
#[doc(alias = "bitVectorAlloc")]
fn bit_vector_alloc(size: i32) -> Vec<BitVector> {
    /* Find out how many words we need.
    ** There are sizeof(BitVector) bytes per word and eight bits per byte.
    ** The C integer division rounds toward zero (relevant for size 0).
    */
    let alloc_size = ((size - 1) / (std::mem::size_of::<BitVector>() as i32 * 8)) + 1;
    vec![0; alloc_size.max(0) as usize]
}

/// Port of `bitVectorClear`: clears a bit vector of `size` bits.
#[doc(alias = "bitVectorClear")]
fn bit_vector_clear(vector: &mut [BitVector], size: i32) {
    let alloc_size = ((size - 1) / (std::mem::size_of::<BitVector>() as i32 * 8)) + 1;
    for w in vector[..alloc_size.max(0) as usize].iter_mut() {
        *w = 0;
    }
}

/// Port of `bitVectorRead`: returns the i-th entry of a bit vector.
///
/// `None` (C's NULL vector) reads as 0. A read past the allocated words is
/// undefined behaviour in C (a heap over-read); it can only happen for the
/// phase of a sentinel clause, and reads as 0 here.
#[doc(alias = "bitVectorRead")]
fn bit_vector_read(vector: Option<&[BitVector]>, i: i32) -> i16 {
    let vector = match vector {
        None => return 0,
        Some(v) => v,
    };
    let word = (i >> LOGBPL) as usize;
    let bit = i & (BPL - 1);
    match vector.get(word) {
        Some(w) => ((w >> bit) & 1) as i16,
        None => 0,
    }
}

/// Port of `bitVectorSet`: sets the i-th entry of a bit vector to a value.
#[doc(alias = "bitVectorSet")]
fn bit_vector_set(vector: &mut [BitVector], i: i32, val: i16) {
    let word = (i >> LOGBPL) as usize;
    let bit = i & (BPL - 1);
    vector[word] &= !(1u64 << bit);
    vector[word] |= (val as u64) << bit;
}
