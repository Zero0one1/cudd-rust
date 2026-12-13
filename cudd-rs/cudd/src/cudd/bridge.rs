//! Translation from BDD to ADD and vice versa and transfer between different
//! managers (port of `cuddBridge.c`).

use std::collections::HashMap;

use super::cache::CacheOp;
use super::cudd_h::CuddValueType;
use super::cudd_int::*;
use super::util_add::c_double_to_int;

impl DdManager {
    /// Port of `Cudd_addBddThreshold`: converts an ADD to a BDD.
    ///
    /// Replaces all discriminants greater than or equal to value with 1, and
    /// all other discriminants with 0. Returns the BDD if successful; `None`
    /// otherwise.
    #[doc(alias = "Cudd_addBddThreshold")]
    pub fn add_bdd_threshold(&mut self, f: DdNode, value: CuddValueType) -> Option<DdNode> {
        let val = self.cudd_unique_const(value)?;
        self.cudd_ref(val);
        let mut res;
        loop {
            self.reordered = 0;
            res = self.add_bdd_do_threshold(f, val);
            if self.reordered != 1 {
                break;
            }
        }
        let res = match res {
            Some(r) => r,
            None => {
                self.recursive_deref(val);
                self.timeout_handler_check();
                return None;
            }
        };
        self.cudd_ref(res);
        self.recursive_deref(val);
        self.cudd_deref(res);
        Some(res)
    }

    /// Port of `Cudd_addBddStrictThreshold`: converts an ADD to a BDD.
    ///
    /// Replaces all discriminants STRICTLY greater than value with 1, and
    /// all other discriminants with 0.
    #[doc(alias = "Cudd_addBddStrictThreshold")]
    pub fn add_bdd_strict_threshold(&mut self, f: DdNode, value: CuddValueType) -> Option<DdNode> {
        let val = self.cudd_unique_const(value)?;
        self.cudd_ref(val);
        let mut res;
        loop {
            self.reordered = 0;
            res = self.add_bdd_do_strict_threshold(f, val);
            if self.reordered != 1 {
                break;
            }
        }
        let res = match res {
            Some(r) => r,
            None => {
                self.recursive_deref(val);
                self.timeout_handler_check();
                return None;
            }
        };
        self.cudd_ref(res);
        self.recursive_deref(val);
        self.cudd_deref(res);
        Some(res)
    }

    /// Port of `Cudd_addBddInterval`: converts an ADD to a BDD.
    ///
    /// Replaces all discriminants greater than or equal to lower and less
    /// than or equal to upper with 1, and all other discriminants with 0.
    #[doc(alias = "Cudd_addBddInterval")]
    pub fn add_bdd_interval(
        &mut self,
        f: DdNode,
        lower: CuddValueType,
        upper: CuddValueType,
    ) -> Option<DdNode> {
        /* Create constant nodes for the interval bounds, so that we can use
        ** the global cache.
        */
        let l = self.cudd_unique_const(lower)?;
        self.cudd_ref(l);
        let u = match self.cudd_unique_const(upper) {
            Some(u) => u,
            None => {
                self.recursive_deref(l);
                return None;
            }
        };
        self.cudd_ref(u);

        let mut res;
        loop {
            self.reordered = 0;
            res = self.add_bdd_do_interval(f, l, u);
            if self.reordered != 1 {
                break;
            }
        }
        let res = match res {
            Some(r) => r,
            None => {
                self.recursive_deref(l);
                self.recursive_deref(u);
                self.timeout_handler_check();
                return None;
            }
        };
        self.cudd_ref(res);
        self.recursive_deref(l);
        self.recursive_deref(u);
        self.cudd_deref(res);
        Some(res)
    }

    /// Port of `Cudd_addBddIthBit`: converts an ADD to a BDD by extracting
    /// the i-th bit from the leaves.
    ///
    /// Produces a BDD from an ADD by replacing all discriminants whose i-th
    /// bit is equal to 1 with 1, and all other discriminants with 0. The
    /// i-th bit refers to the integer representation of the leaf value. If
    /// the value has a fractional part, it is ignored.
    #[doc(alias = "Cudd_addBddIthBit")]
    pub fn add_bdd_ith_bit(&mut self, f: DdNode, bit: i32) -> Option<DdNode> {
        let index = self.cudd_unique_const(bit as f64)?;
        self.cudd_ref(index);

        let mut res;
        loop {
            self.reordered = 0;
            res = self.add_bdd_do_ith_bit(f, index);
            if self.reordered != 1 {
                break;
            }
        }
        let res = match res {
            Some(r) => r,
            None => {
                self.recursive_deref(index);
                self.timeout_handler_check();
                return None;
            }
        };
        self.cudd_ref(res);
        self.recursive_deref(index);
        self.cudd_deref(res);
        Some(res)
    }

    /// Port of `Cudd_BddToAdd`: converts a BDD to a 0-1 ADD.
    ///
    /// (As in C, there is no timeout-handler call in this wrapper.)
    #[doc(alias = "Cudd_BddToAdd")]
    pub fn bdd_to_add(&mut self, b: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.dd_bdd_to_add_recur(b);
            if self.reordered != 1 {
                break;
            }
        }
        res
    }

    /// Port of `Cudd_addBddPattern`: converts an ADD to a BDD.
    ///
    /// Replaces all discriminants different from 0 with 1.
    #[doc(alias = "Cudd_addBddPattern")]
    pub fn add_bdd_pattern(&mut self, f: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_add_bdd_do_pattern(f);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddTransfer`: converts a BDD from a manager (`self`,
    /// the source) to another one (`dd_destination`).
    ///
    /// The orders of the variables in the two managers may be different.
    /// Returns the BDD in the destination manager if successful; `None`
    /// otherwise.
    #[doc(alias = "Cudd_bddTransfer")]
    pub fn bdd_transfer(&self, dd_destination: &mut DdManager, f: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            dd_destination.reordered = 0;
            res = cudd_bdd_transfer(self, dd_destination, f);
            if dd_destination.reordered != 1 {
                break;
            }
        }
        dd_destination.timeout_handler_check();
        res
    }

    /// Port of `cuddAddBddDoPattern`: performs the recursive step for
    /// `Cudd_addBddPattern`.
    #[doc(alias = "cuddAddBddDoPattern")]
    pub(crate) fn cudd_add_bdd_do_pattern(&mut self, f: DdNode) -> Option<DdNode> {
        /* Check terminal case. */
        if self.is_constant_int(f) {
            let one = self.dd_one();
            return Some(one.not_cond(f == self.dd_zero()));
        }

        /* Check cache. */
        if let Some(res) = self.cudd_cache_lookup1(CacheOp::AddBddPattern, f) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Recursive step. */
        let v = self.index_of(f);
        let fv = self.cudd_t(f);
        let fvn = self.cudd_e(f);

        let t = self.cudd_add_bdd_do_pattern(fv)?;
        self.cudd_ref(t);

        let e = match self.cudd_add_bdd_do_pattern(fvn) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);
        let res = self.bridge_make_bdd_node(v, t, e)?;
        self.cudd_deref(t);
        self.cudd_deref(e);

        /* Store result. */
        self.cudd_cache_insert1(CacheOp::AddBddPattern, f, res);

        Some(res)
    }

    /// The node-building tail shared by the `addBddDo*` recursions of
    /// `cuddBridge.c` (identical code in each C function): builds the BDD
    /// node (v, T, E) in canonical form. On failure it releases T and E and
    /// returns `None`, as the C code does.
    #[inline]
    fn bridge_make_bdd_node(&mut self, v: u32, t: DdNode, e: DdNode) -> Option<DdNode> {
        if t.is_complement() {
            let res = if t == e { Some(t.not()) } else { self.cudd_unique_inter(v as i32, t.not(), e.not()) };
            match res {
                Some(r) => Some(r.not()),
                None => {
                    self.recursive_deref(t);
                    self.recursive_deref(e);
                    None
                }
            }
        } else {
            let res = if t == e { Some(t) } else { self.cudd_unique_inter(v as i32, t, e) };
            match res {
                Some(r) => Some(r),
                None => {
                    self.recursive_deref(t);
                    self.recursive_deref(e);
                    None
                }
            }
        }
    }

    /// Port of `addBddDoThreshold` (static): implements the recursive step
    /// of `Cudd_addBddThreshold`.
    #[doc(alias = "addBddDoThreshold")]
    fn add_bdd_do_threshold(&mut self, f: DdNode, val: DdNode) -> Option<DdNode> {
        /* Check terminal case. */
        if self.is_constant_int(f) {
            let one = self.dd_one();
            return Some(one.not_cond(self.cudd_v(f) < self.cudd_v(val)));
        }

        /* Check cache. */
        if let Some(res) = self.cudd_cache_lookup2(CacheOp::AddBddDoThreshold, f, val) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Recursive step. */
        let v = self.index_of(f);
        let fv = self.cudd_t(f);
        let fvn = self.cudd_e(f);

        let t = self.add_bdd_do_threshold(fv, val)?;
        self.cudd_ref(t);

        let e = match self.add_bdd_do_threshold(fvn, val) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);
        let res = self.bridge_make_bdd_node(v, t, e)?;
        self.cudd_deref(t);
        self.cudd_deref(e);

        /* Store result. */
        self.cudd_cache_insert2(CacheOp::AddBddDoThreshold, f, val, res);

        Some(res)
    }

    /// Port of `addBddDoStrictThreshold` (static): implements the recursive
    /// step of `Cudd_addBddStrictThreshold`.
    #[doc(alias = "addBddDoStrictThreshold")]
    fn add_bdd_do_strict_threshold(&mut self, f: DdNode, val: DdNode) -> Option<DdNode> {
        /* Check terminal case. */
        if self.is_constant_int(f) {
            let one = self.dd_one();
            return Some(one.not_cond(self.cudd_v(f) <= self.cudd_v(val)));
        }

        /* Check cache. */
        if let Some(res) = self.cudd_cache_lookup2(CacheOp::AddBddDoStrictThreshold, f, val) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Recursive step. */
        let v = self.index_of(f);
        let fv = self.cudd_t(f);
        let fvn = self.cudd_e(f);

        let t = self.add_bdd_do_strict_threshold(fv, val)?;
        self.cudd_ref(t);

        let e = match self.add_bdd_do_strict_threshold(fvn, val) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);
        let res = self.bridge_make_bdd_node(v, t, e)?;
        self.cudd_deref(t);
        self.cudd_deref(e);

        /* Store result. */
        self.cudd_cache_insert2(CacheOp::AddBddDoStrictThreshold, f, val, res);

        Some(res)
    }

    /// Port of `addBddDoInterval` (static): implements the recursive step of
    /// `Cudd_addBddInterval`.
    #[doc(alias = "addBddDoInterval")]
    fn add_bdd_do_interval(&mut self, f: DdNode, l: DdNode, u: DdNode) -> Option<DdNode> {
        /* Check terminal case. */
        if self.is_constant_int(f) {
            let one = self.dd_one();
            let fv = self.cudd_v(f);
            return Some(one.not_cond(fv < self.cudd_v(l) || fv > self.cudd_v(u)));
        }

        /* Check cache. */
        if let Some(res) = self.cudd_cache_lookup(DD_ADD_BDD_DO_INTERVAL_TAG, f, l, u) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Recursive step. */
        let v = self.index_of(f);
        let fv = self.cudd_t(f);
        let fvn = self.cudd_e(f);

        let t = self.add_bdd_do_interval(fv, l, u)?;
        self.cudd_ref(t);

        let e = match self.add_bdd_do_interval(fvn, l, u) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);
        let res = self.bridge_make_bdd_node(v, t, e)?;
        self.cudd_deref(t);
        self.cudd_deref(e);

        /* Store result. */
        self.cudd_cache_insert(DD_ADD_BDD_DO_INTERVAL_TAG, f, l, u, res);

        Some(res)
    }

    /// Port of `addBddDoIthBit` (static): implements the recursive step of
    /// `Cudd_addBddIthBit`.
    #[doc(alias = "addBddDoIthBit")]
    fn add_bdd_do_ith_bit(&mut self, f: DdNode, index: DdNode) -> Option<DdNode> {
        /* Check terminal case. */
        if self.is_constant_int(f) {
            /* mask = 1 << ((int) cuddV(index)); value = (int) cuddV(f);
            ** (x86-64 conversions) */
            let mask: i32 = 1i32.wrapping_shl(c_double_to_int(self.cudd_v(index)) as u32);
            let value: i32 = c_double_to_int(self.cudd_v(f));
            let one = self.dd_one();
            return Some(one.not_cond((value & mask) == 0));
        }

        /* Check cache. */
        if let Some(res) = self.cudd_cache_lookup2(CacheOp::AddBddDoIthBit, f, index) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Recursive step. */
        let v = self.index_of(f);
        let fv = self.cudd_t(f);
        let fvn = self.cudd_e(f);

        let t = self.add_bdd_do_ith_bit(fv, index)?;
        self.cudd_ref(t);

        let e = match self.add_bdd_do_ith_bit(fvn, index) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);
        let res = self.bridge_make_bdd_node(v, t, e)?;
        self.cudd_deref(t);
        self.cudd_deref(e);

        /* Store result. */
        self.cudd_cache_insert2(CacheOp::AddBddDoIthBit, f, index, res);

        Some(res)
    }

    /// Port of `ddBddToAddRecur` (static): performs the recursive step for
    /// `Cudd_BddToAdd`.
    #[doc(alias = "ddBddToAddRecur")]
    fn dd_bdd_to_add_recur(&mut self, b: DdNode) -> Option<DdNode> {
        let one = self.dd_one();

        if self.is_constant_int(b) {
            if b == one {
                return Some(one);
            } else {
                return Some(self.dd_zero());
            }
        }

        /* Check visited table */
        if let Some(res) = self.cudd_cache_lookup1(CacheOp::DdBddToAddRecur, b) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        let complement = b.is_complement();
        let bt = self.cudd_t(b.regular());
        let be = self.cudd_e(b.regular());

        let t = self.dd_bdd_to_add_recur(bt)?;
        self.cudd_ref(t);
        let e = match self.dd_bdd_to_add_recur(be) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);

        /* No need to check for T == E, because it is guaranteed not to happen. */
        let mut res = match self.cudd_unique_inter(self.index_of(b) as i32, t, e) {
            Some(r) => r,
            None => {
                self.recursive_deref(t);
                self.recursive_deref(e);
                return None;
            }
        };
        self.cudd_deref(t);
        self.cudd_deref(e);

        if complement {
            self.cudd_ref(res);
            let res1 = match self.cudd_add_cmpl_recur(res) {
                Some(r) => r,
                None => {
                    self.recursive_deref(res);
                    return None;
                }
            };
            self.cudd_ref(res1);
            self.recursive_deref(res);
            res = res1;
            self.cudd_deref(res);
        }

        /* Store result. */
        self.cudd_cache_insert1(CacheOp::DdBddToAddRecur, b, res);

        Some(res)
    }
}

/// Port of `cuddBddTransfer`: converts a BDD from a manager to another one.
///
/// The C code keeps the already-translated nodes in an `st` table keyed by
/// node address; here it is a `HashMap` keyed by the source handle. The only
/// iteration over the table dereferences every stored value, which does not
/// depend on the iteration order.
#[doc(alias = "cuddBddTransfer")]
pub(crate) fn cudd_bdd_transfer(dd_s: &DdManager, dd_d: &mut DdManager, f: DdNode) -> Option<DdNode> {
    let mut table: HashMap<DdNode, DdNode> = HashMap::new();
    let res = cudd_bdd_transfer_recur(dd_s, dd_d, f, &mut table);
    if let Some(r) = res {
        dd_d.cudd_ref(r);
    }

    /* Dereference all elements in the table and dispose of the table.
    ** This must be done also if res is NULL to avoid leaks in case of
    ** reordering. */
    for (_key, value) in table.drain() {
        dd_d.recursive_deref(value);
    }

    if let Some(r) = res {
        dd_d.cudd_deref(r);
    }
    res
}

/// Port of `cuddBddTransferRecur` (static): performs the recursive step of
/// `Cudd_bddTransfer`.
#[doc(alias = "cuddBddTransferRecur")]
fn cudd_bdd_transfer_recur(
    dd_s: &DdManager,
    dd_d: &mut DdManager,
    f: DdNode,
    table: &mut HashMap<DdNode, DdNode>,
) -> Option<DdNode> {
    let one = dd_d.dd_one();
    let comple = f.is_complement();

    /* Trivial cases. */
    if dd_s.is_constant_int(f) {
        return Some(one.not_cond(comple));
    }

    /* Make canonical to increase the utilization of the cache. */
    let f = f.not_cond(comple);
    /* Now f is a regular pointer to a non-constant node. */

    /* Check the cache. */
    if let Some(&res) = table.get(&f) {
        return Some(res.not_cond(comple));
    }

    /* Recursive step. */
    let index = dd_s.index_of(f);
    let ft = dd_s.cudd_t(f);
    let fe = dd_s.cudd_e(f);

    let t = cudd_bdd_transfer_recur(dd_s, dd_d, ft, table)?;
    dd_d.cudd_ref(t);

    let e = match cudd_bdd_transfer_recur(dd_s, dd_d, fe, table) {
        Some(e) => e,
        None => {
            dd_d.recursive_deref(t);
            return None;
        }
    };
    dd_d.cudd_ref(e);

    let zero = one.not();
    let var = match dd_d.cudd_unique_inter(index as i32, one, zero) {
        Some(v) => v,
        None => {
            dd_d.recursive_deref(t);
            dd_d.recursive_deref(e);
            return None;
        }
    };
    let res = match dd_d.cudd_bdd_ite_recur(var, t, e) {
        Some(r) => r,
        None => {
            dd_d.recursive_deref(t);
            dd_d.recursive_deref(e);
            return None;
        }
    };
    dd_d.cudd_ref(res);
    dd_d.recursive_deref(t);
    dd_d.recursive_deref(e);

    table.insert(f, res);

    Some(res.not_cond(comple))
}
