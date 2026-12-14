//! [`DdImpl`] for the C CUDD library.
//!
//! Memory discipline: every node handed out by [`CImpl`] has been `Cudd_Ref`'d once
//! (see [`CImpl::keep`]) and is never dereferenced; `Cudd_Quit` on drop frees everything.
//! This keeps all handles valid for the manager's lifetime even across garbage
//! collections.

use std::cell::RefCell;
use std::collections::HashMap;

use spec::{AddFn, Family, Tt};

use crate::ffi::*;
use crate::imp::DdImpl;

/// A C `DdNode *` (possibly complemented).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CNode(pub *mut DdNode);

/// A C `DdManager` under test.
pub struct CImpl {
    /// The manager.
    pub dd: *mut DdManager,
    n: usize,
    nz: usize,
    tt_memo: RefCell<HashMap<usize, Tt>>,
    devnull: *mut std::os::raw::c_void,
}

impl Drop for CImpl {
    fn drop(&mut self) {
        // SAFETY: `dd` was returned by Cudd_Init and is quit exactly once; `devnull` was
        // opened by us and is closed after the manager no longer uses it.
        unsafe {
            Cudd_Quit(self.dd);
            if !self.devnull.is_null() {
                fclose(self.devnull);
            }
        }
    }
}

impl CImpl {
    /// References a non-NULL result and wraps it; `NULL` becomes `None`.
    pub fn keep(&mut self, p: *mut DdNode) -> Option<CNode> {
        if p.is_null() {
            None
        } else {
            // SAFETY: p is a live node of self.dd.
            unsafe { Cudd_Ref(p) };
            Some(CNode(p))
        }
    }
    /// Wraps a node that is already referenced (e.g. elements of arrays returned with
    /// their reference counts already incremented).
    pub fn adopt(&self, p: *mut DdNode) -> Option<CNode> {
        if p.is_null() {
            None
        } else {
            Some(CNode(p))
        }
    }
    /// Reads `Cudd_ReadErrorCode` (0 = `CUDD_NO_ERROR`).
    pub fn error_code(&self) -> i32 {
        // SAFETY: valid manager.
        unsafe { Cudd_ReadErrorCode(self.dd) }
    }
    /// Clears the error code.
    pub fn clear_error(&mut self) {
        // SAFETY: valid manager.
        unsafe { Cudd_ClearErrorCode(self.dd) }
    }
    /// Forgets the memoized truth tables of internal nodes. Must be called after anything
    /// that can free or move internal nodes (variable reordering, loading into a manager
    /// that garbage-collects): the memo is keyed by node address.
    pub fn clear_memo(&mut self) {
        self.tt_memo.get_mut().clear();
    }
    /// Updates the number of ZDD variables after the manager created some
    /// (`Cudd_zddVarsFromBddVars`), so that [`DdImpl::zdd_to_family`] accepts them.
    pub fn set_nz(&mut self, nz: usize) {
        self.nz = nz;
    }
    /// Updates the number of BDD variables after the manager created some (loading
    /// creates variables), so that [`DdImpl::bdd_to_tt`] accepts them.
    pub fn set_n(&mut self, n: usize) {
        self.n = n;
        self.clear_memo();
    }
    /// The `FILE *` the manager's stdout is normally redirected to (`/dev/null`).
    pub fn devnull(&self) -> *mut std::os::raw::c_void {
        self.devnull
    }
    /// The projection functions of variables `0..n` as raw pointers (for C arrays).
    pub fn bdd_var_array(&mut self) -> Vec<*mut DdNode> {
        (0..self.n).map(|i| self.bdd_ith_var(i).0).collect()
    }

    fn node_index(p: *mut DdNode) -> usize {
        // SAFETY: p is a live regular node.
        unsafe { Cudd_NodeReadIndex(p) as usize }
    }
    fn is_const(p: *mut DdNode) -> bool {
        // SAFETY: p is a live node.
        unsafe { Cudd_IsConstant(p) != 0 }
    }
    fn children(p: *mut DdNode) -> (*mut DdNode, *mut DdNode) {
        // SAFETY: p is a live regular internal node.
        unsafe { (Cudd_T(p), Cudd_E(p)) }
    }

    fn tt_rec(&self, p: *mut DdNode) -> Tt {
        let reg = Cudd_Regular(p);
        let key = reg as usize;
        let cached = self.tt_memo.borrow().get(&key).cloned();
        let t = match cached {
            Some(t) => t,
            None => {
                let t = if Self::is_const(reg) {
                    // SAFETY: valid manager.
                    let one = unsafe { Cudd_ReadOne(self.dd) };
                    assert!(reg == one, "malformed BDD: reaches a constant other than 1 (value {})", unsafe {
                        Cudd_V(reg)
                    });
                    Tt::one(self.n)
                } else {
                    let i = Self::node_index(reg);
                    assert!(i < self.n, "BDD node with index {i} >= nvars {}", self.n);
                    let (th, el) = Self::children(reg);
                    assert!(!Cudd_IsComplement(th), "malformed BDD: complemented then-arc");
                    let (a, b) = (self.tt_rec(th), self.tt_rec(el));
                    Tt::var(self.n, i).ite(&a, &b)
                };
                self.tt_memo.borrow_mut().insert(key, t.clone());
                t
            }
        };
        if Cudd_IsComplement(p) {
            t.not()
        } else {
            t
        }
    }
}

impl DdImpl for CImpl {
    type Bdd = CNode;
    type Add = CNode;
    type Zdd = CNode;
    const NAME: &'static str = "C CUDD 3.0";

    fn new(nvars: usize, nzvars: usize) -> Self {
        // SAFETY: plain constructor call.
        let dd = unsafe { Cudd_Init(nvars as u32, nzvars as u32, CUDD_UNIQUE_SLOTS, 1 << 12, 0) };
        assert!(!dd.is_null(), "Cudd_Init failed");
        // Cudd_CheckKeys prints statistics on the manager's stdout: silence it
        // (errors still go to the manager's stderr).
        // SAFETY: NUL-terminated literals; the FILE is closed in Drop after Cudd_Quit.
        let devnull = unsafe { fopen(c"/dev/null".as_ptr(), c"w".as_ptr()) };
        if !devnull.is_null() {
            // SAFETY: valid manager and FILE.
            unsafe { Cudd_SetStdout(dd, devnull) };
        }
        CImpl { dd, n: nvars, nz: nzvars, tt_memo: RefCell::new(HashMap::new()), devnull }
    }
    fn nvars(&self) -> usize {
        self.n
    }
    fn nzvars(&self) -> usize {
        self.nz
    }
    fn order(&self) -> Vec<usize> {
        // SAFETY: valid manager and level.
        (0..self.n).map(|l| unsafe { Cudd_ReadInvPerm(self.dd, l as i32) as usize }).collect()
    }
    fn zdd_order(&self) -> Vec<usize> {
        // SAFETY: valid manager and level.
        (0..self.nz).map(|l| unsafe { Cudd_ReadInvPermZdd(self.dd, l as i32) as usize }).collect()
    }
    fn check_invariants(&mut self) -> Result<(), String> {
        // SAFETY: valid manager.
        let (d, k) = unsafe { (Cudd_DebugCheck(self.dd), Cudd_CheckKeys(self.dd)) };
        if d == 0 && k == 0 {
            Ok(())
        } else {
            Err(format!("Cudd_DebugCheck = {d}, Cudd_CheckKeys = {k}"))
        }
    }

    fn bdd_one(&mut self) -> CNode {
        // SAFETY: valid manager.
        CNode(unsafe { Cudd_ReadOne(self.dd) })
    }
    fn bdd_zero(&mut self) -> CNode {
        // SAFETY: valid manager.
        CNode(unsafe { Cudd_ReadLogicZero(self.dd) })
    }
    fn bdd_ith_var(&mut self, i: usize) -> CNode {
        // SAFETY: valid manager; projection functions are referenced by the manager.
        let p = unsafe { Cudd_bddIthVar(self.dd, i as i32) };
        self.keep(p).expect("Cudd_bddIthVar returned NULL")
    }
    fn bdd_not(&mut self, f: CNode) -> CNode {
        CNode(Cudd_Not(f.0))
    }
    fn bdd_ite(&mut self, f: CNode, g: CNode, h: CNode) -> Option<CNode> {
        // SAFETY: live nodes of this manager.
        let p = unsafe { Cudd_bddIte(self.dd, f.0, g.0, h.0) };
        self.keep(p)
    }
    fn bdd_to_tt(&self, f: CNode) -> Tt {
        self.tt_rec(f.0)
    }
    fn bdd_dag_size(&self, f: CNode) -> usize {
        // SAFETY: live node.
        unsafe { Cudd_DagSize(f.0) as usize }
    }

    fn add_const(&mut self, c: f64) -> CNode {
        // SAFETY: valid manager.
        let p = unsafe { Cudd_addConst(self.dd, c) };
        self.keep(p).expect("Cudd_addConst returned NULL")
    }
    fn add_ith_var(&mut self, i: usize) -> CNode {
        // SAFETY: valid manager.
        let p = unsafe { Cudd_addIthVar(self.dd, i as i32) };
        self.keep(p).expect("Cudd_addIthVar returned NULL")
    }
    fn add_ite(&mut self, f: CNode, g: CNode, h: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let p = unsafe { Cudd_addIte(self.dd, f.0, g.0, h.0) };
        self.keep(p)
    }
    fn add_to_fn(&self, f: CNode) -> AddFn {
        fn rec(p: *mut DdNode, n: usize, memo: &mut HashMap<usize, AddFn>) -> AddFn {
            assert!(!Cudd_IsComplement(p), "malformed ADD: complemented arc");
            if let Some(a) = memo.get(&(p as usize)) {
                return a.clone();
            }
            let a = if CImpl::is_const(p) {
                // SAFETY: constant node.
                AddFn::constant(n, unsafe { Cudd_V(p) })
            } else {
                let i = CImpl::node_index(p);
                assert!(i < n, "ADD node with index {i} >= nvars {n}");
                let (th, el) = CImpl::children(p);
                let (a, b) = (rec(th, n, memo), rec(el, n, memo));
                AddFn::from_fn(n, |m| if m >> i & 1 == 1 { a.get(m) } else { b.get(m) })
            };
            memo.insert(p as usize, a.clone());
            a
        }
        rec(f.0, self.n, &mut HashMap::new())
    }
    fn add_dag_size(&self, f: CNode) -> usize {
        // SAFETY: live node.
        unsafe { Cudd_DagSize(f.0) as usize }
    }

    fn zdd_empty(&mut self) -> CNode {
        // SAFETY: valid manager.
        CNode(unsafe { Cudd_ReadZero(self.dd) })
    }
    fn zdd_base(&mut self) -> CNode {
        // SAFETY: valid manager.
        CNode(unsafe { Cudd_ReadOne(self.dd) })
    }
    fn zdd_change(&mut self, p: CNode, var: usize) -> Option<CNode> {
        // SAFETY: live node.
        let r = unsafe { Cudd_zddChange(self.dd, p.0, var as i32) };
        self.keep(r)
    }
    fn zdd_union(&mut self, p: CNode, q: CNode) -> Option<CNode> {
        // SAFETY: live nodes.
        let r = unsafe { Cudd_zddUnion(self.dd, p.0, q.0) };
        self.keep(r)
    }
    fn zdd_to_family(&self, z: CNode) -> Family {
        fn rec(d: &CImpl, p: *mut DdNode, memo: &mut HashMap<usize, Family>) -> Family {
            assert!(!Cudd_IsComplement(p), "malformed ZDD: complemented arc");
            if let Some(f) = memo.get(&(p as usize)) {
                return f.clone();
            }
            // SAFETY: valid manager.
            let (one, zero) = unsafe { (Cudd_ReadOne(d.dd), Cudd_ReadZero(d.dd)) };
            let f = if p == one {
                Family::base(d.nz)
            } else if p == zero {
                Family::empty(d.nz)
            } else {
                assert!(!CImpl::is_const(p), "malformed ZDD: constant other than 0/1");
                let i = CImpl::node_index(p);
                assert!(i < d.nz, "ZDD node with index {i} >= nzvars {}", d.nz);
                let (th, el) = CImpl::children(p);
                let t = rec(d, th, memo);
                assert!(t.sets().iter().all(|s| s >> i & 1 == 0), "malformed ZDD: variable repeated on a path");
                assert!(!t.is_empty(), "malformed ZDD: then-child is the empty family");
                rec(d, el, memo).union(&t.map(|s| s | (1 << i)))
            };
            memo.insert(p as usize, f.clone());
            f
        }
        rec(self, z.0, &mut HashMap::new())
    }
    fn zdd_dag_size(&self, z: CNode) -> usize {
        // SAFETY: live node.
        unsafe { Cudd_DagSize(z.0) as usize }
    }
}
