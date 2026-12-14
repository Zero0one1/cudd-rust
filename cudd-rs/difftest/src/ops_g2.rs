//! G2 (dynamic reordering) differential tests.
//!
//! The same random BDDs are built in C and Rust (lockstep, through
//! [`crate::gen_op`]); then `Cudd_ReduceHeap` is called with the same method
//! and parameters on both sides. After every reordering the harness
//! requires:
//!
//! * the same return value;
//! * the same variable order (`perm`), number of keys, slots, `minDead`, peak
//!   node count (memory chunks), and `Cudd_ReadNodeCount`;
//! * the same truth table, before and after, for every live function
//!   (C vs Rust, and Rust after vs Rust before);
//! * clean `Cudd_DebugCheck` (+ `Cudd_CheckKeys` on the Rust side).
//!
//! [`run_autodyn`] instead enables automatic reordering with a small
//! threshold and runs random operations; every step compares results and all
//! counters (including the order), and at the end the number of
//! reorderings.
//!
//! Seeds: every entry point takes an explicit seed; the test driver mixes in
//! `CUDD_DIFFTEST_SALT` and multiplies sizes by `CUDD_DIFFTEST_SCALE` (see
//! [`salt`] and [`scale`]).

use std::os::raw::{c_char, c_double, c_int, c_long, c_uint, c_void};

use cudd::{CuddAggregationType, CuddReorderingType};

use crate::{assignments, ffi, gen_op, CSide, OpResult, RSide, Rng};

#[allow(non_snake_case, dead_code)]
mod cffi {
    use super::*;
    use crate::ffi::{DdManager, DdNode};

    /// Opaque C `MtrNode`.
    #[repr(C)]
    pub struct MtrNode {
        _private: [u8; 0],
    }

    extern "C" {
        pub fn Cudd_ReduceHeap(table: *mut DdManager, heuristic: c_int, minsize: c_int) -> c_int;
        pub fn Cudd_ShuffleHeap(table: *mut DdManager, permutation: *mut c_int) -> c_int;
        pub fn Cudd_AutodynEnable(unique: *mut DdManager, method: c_int);
        pub fn Cudd_AutodynDisable(unique: *mut DdManager);
        pub fn Cudd_SetNextReordering(dd: *mut DdManager, next: c_uint);
        pub fn Cudd_ReadNextReordering(dd: *mut DdManager) -> c_uint;
        pub fn Cudd_SetSiftMaxVar(dd: *mut DdManager, smv: c_int);
        pub fn Cudd_SetSiftMaxSwap(dd: *mut DdManager, sms: c_int);
        pub fn Cudd_SetMaxGrowth(dd: *mut DdManager, mg: c_double);
        pub fn Cudd_SetMaxGrowthAlternate(dd: *mut DdManager, mg: c_double);
        pub fn Cudd_SetReorderingCycle(dd: *mut DdManager, cycle: c_int);
        pub fn Cudd_SetGroupcheck(dd: *mut DdManager, gc: c_int);
        pub fn Cudd_SetRecomb(dd: *mut DdManager, recomb: c_int);
        pub fn Cudd_SetSymmviolation(dd: *mut DdManager, symmviolation: c_int);
        pub fn Cudd_SetArcviolation(dd: *mut DdManager, arcviolation: c_int);
        pub fn Cudd_SetPopulationSize(dd: *mut DdManager, populationSize: c_int);
        pub fn Cudd_SetNumberXovers(dd: *mut DdManager, numberXovers: c_int);
        pub fn Cudd_MakeTreeNode(dd: *mut DdManager, low: c_uint, size: c_uint, type_: c_uint) -> *mut MtrNode;
        pub fn Cudd_ReadNodeCount(dd: *mut DdManager) -> c_long;
        pub fn Cudd_ReadInvPerm(dd: *mut DdManager, i: c_int) -> c_int;
        pub fn Cudd_bddSetPairIndex(dd: *mut DdManager, index: c_int, pairIndex: c_int) -> c_int;
        pub fn Cudd_bddSetVarToBeGrouped(dd: *mut DdManager, index: c_int) -> c_int;
        pub fn Cudd_bddSetVarHardGroup(dd: *mut DdManager, index: c_int) -> c_int;
        pub fn Cudd_bddSetVarToBeUngrouped(dd: *mut DdManager, index: c_int) -> c_int;
        pub fn Cudd_bddBindVar(dd: *mut DdManager, index: c_int) -> c_int;
        pub fn Cudd_ReadSymmviolation(dd: *mut DdManager) -> c_int;
        pub fn Cudd_Random(dd: *mut DdManager) -> i32;
        pub fn Cudd_ReadLinear(table: *mut DdManager, x: c_int, y: c_int) -> c_int;
        pub fn Cudd_ReadKeys(dd: *mut DdManager) -> c_uint;
        pub fn Cudd_ReadSize(dd: *mut DdManager) -> c_int;
        pub fn Cudd_bddIthVar(dd: *mut DdManager, i: c_int) -> *mut DdNode;
        pub fn Cudd_PrintGroupedOrder(dd: *mut DdManager, str_: *const c_char, data: *mut c_void) -> c_int;
        pub fn Cudd_SymmProfile(table: *mut DdManager, lower: c_int, upper: c_int);
        pub fn Cudd_PrintLinear(table: *mut DdManager) -> c_int;
    }
}

/// Runs `f` with the C manager's `out` redirected to a temporary file and
/// returns what was printed.
fn capture_c(dd: *mut ffi::DdManager, f: impl FnOnce()) -> String {
    // SAFETY: plain C calls on a valid manager; the temporary FILE is
    // installed only while `f` runs and closed afterwards.
    unsafe {
        let old = ffi::Cudd_ReadStdout(dd);
        let tmp = ffi::tmpfile();
        assert!(!tmp.is_null(), "tmpfile failed");
        ffi::Cudd_SetStdout(dd, tmp);
        f();
        ffi::fflush(tmp);
        ffi::rewind(tmp);
        let mut out = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let n = ffi::fread(buf.as_mut_ptr() as *mut c_void, 1, buf.len(), tmp);
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n]);
        }
        ffi::fclose(tmp);
        ffi::Cudd_SetStdout(dd, old);
        String::from_utf8_lossy(&out).into_owned()
    }
}

/// A `Write` sink shared with the test, to read back what the Rust manager
/// printed.
#[derive(Clone, Default)]
struct SharedBuf(std::rc::Rc<std::cell::RefCell<Vec<u8>>>);

impl std::io::Write for SharedBuf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Runs `f` with the Rust manager's `out` redirected to a buffer and returns
/// what was printed.
fn capture_r(dd: &mut cudd::DdManager, f: impl FnOnce(&mut cudd::DdManager)) -> String {
    let buf = SharedBuf::default();
    let old = dd.set_stdout(Box::new(buf.clone()));
    f(dd);
    dd.set_stdout(old);
    let out = buf.0.borrow().clone();
    String::from_utf8_lossy(&out).into_owned()
}

/// Compares the printouts of the G2 printing functions after a reordering:
/// `Cudd_PrintGroupedOrder` (always; it prints the group tree if any),
/// `Cudd_SymmProfile` after symmetric sifting, `Cudd_PrintLinear` after
/// linear sifting.
fn compare_printouts(c: &CSide, r: &mut RSide, method: CuddReorderingType, what: &str) -> Result<usize, String> {
    let mut checked = 0;
    let cdd = c.dd;
    let bdd = std::ffi::CString::new("BDD").unwrap();
    let mut cres = 0;
    let cs = capture_c(cdd, || {
        // SAFETY: valid manager and NUL-terminated string.
        cres = unsafe { cffi::Cudd_PrintGroupedOrder(cdd, bdd.as_ptr(), std::ptr::null_mut()) };
    });
    let mut rres = 0;
    let rs = capture_r(&mut r.dd, |dd| rres = cudd::cudd::api::print_grouped_order(dd, "BDD", 0));
    if cs != rs || cres != rres {
        return Err(format!("{}: Cudd_PrintGroupedOrder differs:\n  C    {:?} ({})\n  Rust {:?} ({})", what, cs, cres, rs, rres));
    }
    checked += 1;
    let size = r.dd.read_size();
    if matches!(method, CuddReorderingType::SymmSift | CuddReorderingType::SymmSiftConv) {
        // SAFETY: valid manager; levels in range.
        let cs = capture_c(cdd, || unsafe { cffi::Cudd_SymmProfile(cdd, 0, size - 1) });
        let rs = capture_r(&mut r.dd, |dd| dd.symm_profile(0, size - 1));
        if cs != rs {
            return Err(format!("{}: Cudd_SymmProfile differs:\n  C    {:?}\n  Rust {:?}", what, cs, rs));
        }
        checked += 1;
    }
    if matches!(method, CuddReorderingType::Linear | CuddReorderingType::LinearConverge) {
        let mut cres = 0;
        // SAFETY: valid manager whose linear matrix exists after linear sifting.
        let cs = capture_c(cdd, || cres = unsafe { cffi::Cudd_PrintLinear(cdd) });
        let mut rres = 0;
        let rs = capture_r(&mut r.dd, |dd| rres = dd.print_linear());
        if cs != rs || cres != rres {
            return Err(format!("{}: Cudd_PrintLinear differs:\n  C    {:?}\n  Rust {:?}", what, cs, rs));
        }
        checked += 1;
    }
    Ok(checked)
}

/// `CUDD_DIFFTEST_SALT` (default 0): mixed into every seed.
pub fn salt() -> u64 {
    std::env::var("CUDD_DIFFTEST_SALT").ok().and_then(|s| s.parse().ok()).unwrap_or(0)
}

/// `CUDD_DIFFTEST_SCALE` (default 1): multiplies the number of seeds/rounds.
pub fn scale() -> usize {
    std::env::var("CUDD_DIFFTEST_SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(1).max(1)
}

/// A variable group created with `Cudd_MakeTreeNode(low, size, type)`.
#[derive(Clone, Copy, Debug)]
pub struct Group {
    pub low: u32,
    pub size: u32,
    pub fixed: bool,
}

/// Lazy-sifting attributes of one variable.
#[derive(Clone, Copy, Debug)]
pub struct LazyAttr {
    pub index: i32,
    pub pair: i32,
    /// 0 = none, 1 = to be grouped, 2 = hard group, 3 = to be ungrouped.
    pub group: u8,
}

/// Reordering parameters set on both managers before the run.
#[derive(Clone, Debug)]
pub struct ReorderParams {
    pub sift_max_var: Option<i32>,
    pub sift_max_swap: Option<i32>,
    pub max_growth: Option<f64>,
    pub max_growth_alt: Option<f64>,
    pub reord_cycle: Option<i32>,
    pub groupcheck: Option<CuddAggregationType>,
    pub recomb: Option<i32>,
    pub symmviolation: Option<i32>,
    pub arcviolation: Option<i32>,
    pub population: Option<i32>,
    pub xovers: Option<i32>,
    pub groups: Vec<Group>,
    pub lazy: Vec<LazyAttr>,
    pub bind: Vec<i32>,
}

impl Default for ReorderParams {
    fn default() -> Self {
        ReorderParams {
            sift_max_var: None,
            sift_max_swap: None,
            max_growth: None,
            max_growth_alt: None,
            reord_cycle: None,
            groupcheck: None,
            recomb: None,
            symmviolation: None,
            arcviolation: None,
            population: None,
            xovers: None,
            groups: Vec::new(),
            lazy: Vec::new(),
            bind: Vec::new(),
        }
    }
}

/// Configuration of a [`run_reorder`] run.
#[derive(Clone, Debug)]
pub struct ReorderConfig {
    pub seed: u64,
    pub nvars: u32,
    /// Number of build-then-reorder rounds.
    pub rounds: usize,
    /// Random operations per round.
    pub ops_per_round: usize,
    pub method: CuddReorderingType,
    pub params: ReorderParams,
    /// Also apply a random `Cudd_ShuffleHeap` after each reordering.
    pub shuffle: bool,
    pub pool_max: usize,
    /// Variables created with `Cudd_bddNewVar` (or, if `extra_at_level`,
    /// `Cudd_bddNewVarAtLevel`) after the parameters and groups are set:
    /// groups may name variables that do not exist yet. (Reordering while a
    /// group extends past the existing variables is C undefined behaviour,
    /// see PROGRESS.md, so the variables are created first.)
    pub extra_vars: u32,
    pub extra_at_level: bool,
}

impl ReorderConfig {
    pub fn new(seed: u64, method: CuddReorderingType) -> ReorderConfig {
        ReorderConfig {
            seed,
            nvars: 8,
            rounds: 4,
            ops_per_round: 60,
            method,
            params: ReorderParams::default(),
            shuffle: false,
            pool_max: 24,
            extra_vars: 0,
            extra_at_level: false,
        }
    }
}

/// Statistics of a successful run (for the logs).
#[derive(Clone, Debug, Default)]
pub struct ReorderStats {
    pub reorders: usize,
    pub order_changes: usize,
    pub shuffles: usize,
    pub functions_checked: usize,
    pub final_nodes: i64,
    pub ops: usize,
    /// Printouts (PrintGroupedOrder, SymmProfile, PrintLinear) compared.
    pub printouts: usize,
    /// `Op::Tree(1, ..)` steps skipped on both sides (C would abort at
    /// mtrGroup.c:648, see [`crate::skip_tree_print`]).
    pub tree_print_skipped: usize,
}

fn apply_params_c(c: &CSide, p: &ReorderParams) {
    let dd = c.dd;
    // SAFETY: plain C calls on a live manager.
    unsafe {
        if let Some(v) = p.sift_max_var {
            cffi::Cudd_SetSiftMaxVar(dd, v);
        }
        if let Some(v) = p.sift_max_swap {
            cffi::Cudd_SetSiftMaxSwap(dd, v);
        }
        if let Some(v) = p.max_growth {
            cffi::Cudd_SetMaxGrowth(dd, v);
        }
        if let Some(v) = p.max_growth_alt {
            cffi::Cudd_SetMaxGrowthAlternate(dd, v);
        }
        if let Some(v) = p.reord_cycle {
            cffi::Cudd_SetReorderingCycle(dd, v);
        }
        if let Some(v) = p.groupcheck {
            cffi::Cudd_SetGroupcheck(dd, v as c_int);
        }
        if let Some(v) = p.recomb {
            cffi::Cudd_SetRecomb(dd, v);
        }
        if let Some(v) = p.symmviolation {
            cffi::Cudd_SetSymmviolation(dd, v);
        }
        if let Some(v) = p.arcviolation {
            cffi::Cudd_SetArcviolation(dd, v);
        }
        if let Some(v) = p.population {
            cffi::Cudd_SetPopulationSize(dd, v);
        }
        if let Some(v) = p.xovers {
            cffi::Cudd_SetNumberXovers(dd, v);
        }
        for g in &p.groups {
            cffi::Cudd_MakeTreeNode(dd, g.low, g.size, if g.fixed { 4 } else { 0 });
        }
        for l in &p.lazy {
            cffi::Cudd_bddSetPairIndex(dd, l.index, l.pair);
            match l.group {
                1 => {
                    cffi::Cudd_bddSetVarToBeGrouped(dd, l.index);
                }
                2 => {
                    cffi::Cudd_bddSetVarHardGroup(dd, l.index);
                }
                3 => {
                    cffi::Cudd_bddSetVarToBeUngrouped(dd, l.index);
                }
                _ => {}
            }
        }
        for &b in &p.bind {
            cffi::Cudd_bddBindVar(dd, b);
        }
    }
}

fn apply_params_r(r: &mut RSide, p: &ReorderParams) {
    let dd = &mut r.dd;
    if let Some(v) = p.sift_max_var {
        dd.set_sift_max_var(v);
    }
    if let Some(v) = p.sift_max_swap {
        dd.set_sift_max_swap(v);
    }
    if let Some(v) = p.max_growth {
        dd.set_max_growth(v);
    }
    if let Some(v) = p.max_growth_alt {
        dd.set_max_growth_alternate(v);
    }
    if let Some(v) = p.reord_cycle {
        dd.set_reordering_cycle(v);
    }
    if let Some(v) = p.groupcheck {
        dd.set_groupcheck(v);
    }
    if let Some(v) = p.recomb {
        dd.set_recomb(v);
    }
    if let Some(v) = p.symmviolation {
        dd.set_symmviolation(v);
    }
    if let Some(v) = p.arcviolation {
        dd.set_arcviolation(v);
    }
    if let Some(v) = p.population {
        dd.set_population_size(v);
    }
    if let Some(v) = p.xovers {
        dd.set_number_xovers(v);
    }
    for g in &p.groups {
        dd.make_tree_node(g.low, g.size, if g.fixed { cudd::mtr::MTR_FIXED } else { cudd::mtr::MTR_DEFAULT });
    }
    for l in &p.lazy {
        dd.bdd_set_pair_index(l.index, l.pair);
        match l.group {
            1 => {
                dd.bdd_set_var_to_be_grouped(l.index);
            }
            2 => {
                dd.bdd_set_var_hard_group(l.index);
            }
            3 => {
                dd.bdd_set_var_to_be_ungrouped(l.index);
            }
            _ => {}
        }
    }
    for &b in &p.bind {
        dd.bdd_bind_var(b);
    }
}

/// Compares the results of one lockstep operation (truth table and DAG size
/// of a node result, or the scalar result).
fn compare_op(
    c: &CSide,
    r: &mut RSide,
    co: OpResult<*mut ffi::DdNode>,
    ro: OpResult<cudd::DdNode>,
    seed: u64,
) -> Result<(), String> {
    match (co, ro) {
        (OpResult::Node(cn), OpResult::Node(rn)) => match (cn, rn) {
            (None, None) => Ok(()),
            (Some(cn), Some(rn)) => {
                let n = r.dd.read_size() as usize;
                let rows = assignments(n, seed);
                if c.eval_rows(cn, &rows) != r.eval_rows(rn, &rows) {
                    return Err("truth tables differ".into());
                }
                let (cs, rs) = (c.dag_size(cn), r.dd.dag_size(rn));
                if cs != rs {
                    return Err(format!("DagSize C {} Rust {}", cs, rs));
                }
                Ok(())
            }
            (cn, rn) => Err(format!("NULL mismatch: C {} Rust {}", cn.is_some(), rn.is_some())),
        },
        (OpResult::Scalar(cs), OpResult::Scalar(rs)) => {
            if cs != rs {
                Err(format!("result C {} Rust {}", cs, rs))
            } else {
                Ok(())
            }
        }
        (OpResult::Unit, OpResult::Unit) => Ok(()),
        (co, ro) => Err(format!("result kinds differ: {:?} / {:?}", co, ro)),
    }
}

/// Truth tables (on `rows`) of every pool function, both sides.
fn pool_tables(c: &CSide, r: &RSide, rows: &[Vec<i32>]) -> (Vec<Vec<bool>>, Vec<Vec<bool>>) {
    let ct = c.pool.iter().map(|&f| c.eval_rows(f, rows)).collect();
    let rt = r.pool.iter().map(|&f| r.eval_rows(f, rows)).collect();
    (ct, rt)
}

/// `Cudd_CountMinterm` of every pool function, on both sides (it creates
/// constant nodes, so it must run in lockstep). Panics if C and Rust differ.
fn pool_minterms(c: &mut CSide, r: &mut RSide) -> Vec<f64> {
    let n = r.dd.read_size();
    let pool = r.pool.clone();
    let rm: Vec<f64> = pool.iter().map(|&f| r.dd.count_minterm(f, n)).collect();
    // SAFETY: pool nodes belong to the C manager.
    let cm: Vec<f64> = c.pool.iter().map(|&f| unsafe { ffi::Cudd_CountMinterm(c.dd, f, n) }).collect();
    assert_eq!(cm, rm, "Cudd_CountMinterm differs between C and Rust");
    rm
}

fn c_node_count(c: &CSide) -> i64 {
    // SAFETY: read-only accessor.
    unsafe { cffi::Cudd_ReadNodeCount(c.dd) as i64 }
}

/// Compares everything that must agree after a reordering or shuffle.
fn compare_after_reorder(
    c: &mut CSide,
    r: &mut RSide,
    rows: &[Vec<i32>],
    before: &[Vec<bool>],
    minterms_before: &[f64],
    linear: bool,
    what: &str,
) -> Result<(), String> {
    let cc = c.counters();
    let rc = r.counters();
    if cc != rc {
        return Err(format!("{}: counters differ:\n  C    {:?}\n  Rust {:?}", what, cc, rc));
    }
    let cn = c_node_count(c);
    let rn = r.dd.read_node_count();
    if cn != rn {
        return Err(format!("{}: ReadNodeCount C {} Rust {}", what, cn, rn));
    }
    let (ct, rt) = pool_tables(c, r, rows);
    if ct != rt {
        return Err(format!("{}: pool truth tables differ between C and Rust", what));
    }
    if !linear {
        if rt != before {
            return Err(format!("{}: a function changed during reordering (Rust)", what));
        }
    } else {
        // Linear sifting replaces variables by linear combinations: each
        // function f becomes g with f(a) = g(T(a)) for an affine bijection
        // T. Its number of minterms is invariant (and so is the truth table
        // as a multiset; compared on all rows when n <= 10).
        let n = r.dd.read_size();
        let after = pool_minterms(c, r);
        for (k, (ma, mb)) in after.iter().zip(minterms_before).enumerate() {
            if ma != mb {
                return Err(format!("{}: pool[{}] minterm count changed from {} to {}", what, k, mb, ma));
            }
        }
        if n as usize <= crate::FULL_TABLE_VARS {
            for (k, (b, a)) in before.iter().zip(&rt).enumerate() {
                let (nb, na) = (b.iter().filter(|&&v| v).count(), a.iter().filter(|&&v| v).count());
                if nb != na {
                    return Err(format!("{}: pool[{}] true rows changed from {} to {}", what, k, nb, na));
                }
            }
        }
        // The linear transform matrices agree.
        for i in 0..n {
            for j in 0..n {
                // SAFETY: the C matrix exists after linear sifting.
                let cv = unsafe { cffi::Cudd_ReadLinear(c.dd, i, j) };
                let rv = r.dd.read_linear(i, j);
                if cv != rv {
                    return Err(format!("{}: linear matrix ({},{}) C {} Rust {}", what, i, j, cv, rv));
                }
            }
        }
    }
    for (k, (&cf, &rf)) in c.pool.iter().zip(&r.pool).enumerate() {
        let (cs, rs) = (c.dag_size(cf), r.dd.dag_size(rf));
        if cs != rs {
            return Err(format!("{}: DagSize of pool[{}] C {} Rust {}", what, k, cs, rs));
        }
    }
    let cd = c.debug_check();
    let rd = r.debug_check();
    if cd != 0 || rd != 0 {
        return Err(format!("{}: DebugCheck C {} Rust {}", what, cd, rd));
    }
    Ok(())
}

/// [`gen_op`] without the group-tree operations that are invalid under
/// reordering: `Op::Tree(0, ..)` calls `Mtr_MakeGroup` directly on the
/// installed tree, which leaves the new group's `index` unset (only
/// `Cudd_MakeTreeNode` sets it), so `bddFixTree`/`Mtr_ReorderGroups` would
/// then place the group from a meaningless index (in C this trips the
/// assertion in `Mtr_PrintGroupedOrder` or loops); `Op::Tree(2, ..)`
/// (`Cudd_FreeTree`) would drop the groups a G2 test configured. Both sides
/// see the same filtered sequence.
fn gen_op_g2(rng: &mut Rng, pool_len: usize, size: usize, max_vars: usize, pool_max: usize) -> crate::Op {
    loop {
        let op = gen_op(rng, pool_len, size, max_vars, pool_max);
        if !matches!(op, crate::Op::Tree(0, ..) | crate::Op::Tree(2, ..)) {
            return op;
        }
    }
}

/// `CUDD_REORDER_EXACT` overflows its subset table in C when the reordered
/// range contains unused variables (projection function referenced only by
/// the manager, no other node at its level): the skip test in `cuddExact`
/// looks at level `j+lower-1` instead of the variable being moved, so more
/// subsets than `getMaxBinomial(size-unused)` are stored (heap overflow, UB;
/// observed as a segfault in `updateEntry`). For Exact runs the harness
/// therefore references every projection function on both sides (in
/// lockstep), so that no variable is unused. `reffed` counts the variables
/// already referenced.
fn ref_all_vars_for_exact(c: &CSide, r: &mut RSide, method: CuddReorderingType, reffed: &mut i32) {
    if method != CuddReorderingType::Exact {
        return;
    }
    let size = r.dd.read_size();
    while *reffed < size {
        // SAFETY: plain C calls; the index is in range.
        unsafe { ffi::Cudd_Ref(cffi::Cudd_bddIthVar(c.dd, *reffed)) };
        let v = r.dd.bdd_ith_var(*reffed).expect("existing variable");
        r.dd.ref_(v);
        *reffed += 1;
    }
}

/// Builds random BDDs in lockstep and reorders them `rounds` times with
/// `cfg.method`, comparing order, sizes and functions after each call.
pub fn run_reorder(cfg: &ReorderConfig) -> Result<ReorderStats, String> {
    let mut rng = Rng::new(cfg.seed);
    let mut c = CSide::new(cfg.nvars);
    let mut r = RSide::new(cfg.nvars);
    let seed32 = (cfg.seed % 100_000) as i32 + 1;
    c.srandom(seed32);
    r.dd.srandom(seed32);
    // With variables inserted at a level, the groups are defined after the
    // insertion: C's cuddInsertSubtables does `tree->size += n` even when
    // Cudd_MakeTreeNode already extended the root past `size`, after which
    // ddCheckPermuation (Cudd_ShuffleHeap) reads uninitialized `invperm`
    // entries (UB; observed as a segfault). Appended variables (ddResizeTable
    // uses `max`) keep groups that extend past the existing variables.
    if !cfg.extra_at_level {
        apply_params_c(&c, &cfg.params);
        apply_params_r(&mut r, &cfg.params);
    }
    let mut stats = ReorderStats::default();
    for k in 0..cfg.extra_vars {
        let op = if cfg.extra_at_level { crate::Op::NewVarAtLevel(rng.below(64) + k as usize) } else { crate::Op::NewVar };
        let co = c.apply(&op);
        let ro = r.apply(&op);
        compare_op(&c, &mut r, co, ro, cfg.seed).map_err(|e| format!("seed {} extra var: {}", cfg.seed, e))?;
    }
    if cfg.extra_at_level {
        // Cudd_MakeTreeNode takes the index of the first variable and puts
        // the group at its level; after insertions at random levels
        // `perm[low] + size` may exceed `size`, and C would again read
        // `invperm` past the variables in use. Such groups are moved to end
        // at the last level (same adjusted groups on both sides).
        let size = r.dd.read_size() as u32;
        let mut params = cfg.params.clone();
        for g in params.groups.iter_mut() {
            let level = if g.low < size { r.dd.read_perm(g.low as i32) as u32 } else { g.low };
            if level + g.size > size {
                g.low = r.dd.read_inv_perm((size - g.size.min(size)) as i32) as u32;
            }
        }
        apply_params_c(&c, &params);
        apply_params_r(&mut r, &params);
    }
    let nv = (cfg.nvars + cfg.extra_vars) as usize;
    let mut reffed = 0;
    ref_all_vars_for_exact(&c, &mut r, cfg.method, &mut reffed);

    // Every variable is in the pool once, so that projection functions have
    // external references in some runs and not in others.
    for step in 0..cfg.rounds {
        for k in 0..cfg.ops_per_round {
            let op = gen_op_g2(&mut rng, r.pool.len(), r.dd.read_size() as usize, nv, cfg.pool_max);
            /* Tree(1): C would abort at mtrGroup.c:648 on an inconsistent tree. */
            let (co, ro) = if crate::skip_tree_print(&c, &r, &op)
                .map_err(|e| format!("seed {} round {} op {} {:?}: {}", cfg.seed, step, k, op, e))?
            {
                stats.tree_print_skipped += 1;
                (OpResult::Unit, OpResult::Unit)
            } else {
                (c.apply(&op), r.apply(&op))
            };
            stats.ops += 1;
            compare_op(&c, &mut r, co, ro, cfg.seed ^ k as u64)
                .map_err(|e| format!("seed {} round {} op {} {:?}: {}", cfg.seed, step, k, op, e))?;
            ref_all_vars_for_exact(&c, &mut r, cfg.method, &mut reffed);
            let cc = c.counters();
            let rc = r.counters();
            if cc != rc {
                return Err(format!(
                    "seed {} round {} op {} {:?}: counters differ:\n  C    {:?}\n  Rust {:?}",
                    cfg.seed, step, k, op, cc, rc
                ));
            }
        }
        let n = r.dd.read_size() as usize;
        let rows = assignments(n, cfg.seed.wrapping_add(step as u64));
        let (_, before) = pool_tables(&c, &r, &rows);
        let minterms = pool_minterms(&mut c, &mut r);
        let perm_before = r.counters().perm;

        // SAFETY: plain C call.
        let cres = unsafe { cffi::Cudd_ReduceHeap(c.dd, cfg.method as c_int, 0) };
        let rres = r.dd.reduce_heap(cfg.method, 0);
        let what = format!("seed {} round {} ReduceHeap({:?})", cfg.seed, step, cfg.method);
        if cres != rres {
            return Err(format!("{}: return value C {} Rust {}", what, cres, rres));
        }
        let linear = matches!(cfg.method, CuddReorderingType::Linear | CuddReorderingType::LinearConverge);
        compare_after_reorder(&mut c, &mut r, &rows, &before, &minterms, linear, &what)?;
        stats.printouts += compare_printouts(&c, &mut r, cfg.method, &what)?;
        // Shuffling preserves the functions as they are now.
        let (_, before) = pool_tables(&c, &r, &rows);
        let minterms = pool_minterms(&mut c, &mut r);
        stats.reorders += 1;
        stats.functions_checked += r.pool.len();
        if r.counters().perm != perm_before {
            stats.order_changes += 1;
        }

        if cfg.shuffle {
            // A random permutation (Fisher-Yates with the test generator).
            let mut p: Vec<i32> = (0..n as i32).collect();
            for i in (1..n).rev() {
                let j = rng.below(i + 1);
                p.swap(i, j);
            }
            let mut cp = p.clone();
            // SAFETY: cp has `size` entries.
            let cres = unsafe { cffi::Cudd_ShuffleHeap(c.dd, cp.as_mut_ptr()) };
            let rres = r.dd.shuffle_heap(&p);
            let what = format!("seed {} round {} ShuffleHeap({:?})", cfg.seed, step, p);
            if cres != rres {
                return Err(format!("{}: return value C {} Rust {}", what, cres, rres));
            }
            compare_after_reorder(&mut c, &mut r, &rows, &before, &minterms, false, &what)?;
            stats.shuffles += 1;
        }
    }
    stats.final_nodes = r.dd.read_node_count();
    Ok(stats)
}

/// Configuration of a [`run_autodyn`] run.
#[derive(Clone, Debug)]
pub struct AutodynConfig {
    pub seed: u64,
    pub nvars: u32,
    pub max_vars: usize,
    pub steps: usize,
    pub method: CuddReorderingType,
    /// Initial `Cudd_SetNextReordering` threshold.
    pub next_reordering: u32,
    pub params: ReorderParams,
    pub pool_max: usize,
}

/// Enables automatic dynamic reordering with a small threshold on both sides
/// and runs random operations in lockstep. Every step compares results and
/// all counters (keys, slots, GC count, order, ...); at the end, the number
/// of reorderings and the node count.
pub fn run_autodyn(cfg: &AutodynConfig) -> Result<ReorderStats, String> {
    let mut rng = Rng::new(cfg.seed);
    let mut c = CSide::new(cfg.nvars);
    let mut r = RSide::new(cfg.nvars);
    let seed32 = (cfg.seed % 100_000) as i32 + 1;
    c.srandom(seed32);
    r.dd.srandom(seed32);
    apply_params_c(&c, &cfg.params);
    apply_params_r(&mut r, &cfg.params);
    // SAFETY: plain C calls.
    unsafe {
        cffi::Cudd_AutodynEnable(c.dd, cfg.method as c_int);
        cffi::Cudd_SetNextReordering(c.dd, cfg.next_reordering);
    }
    r.dd.autodyn_enable(cfg.method);
    r.dd.set_next_reordering(cfg.next_reordering);
    let mut stats = ReorderStats::default();
    let mut reffed = 0;
    ref_all_vars_for_exact(&c, &mut r, cfg.method, &mut reffed);

    for step in 1..=cfg.steps {
        let op = gen_op_g2(&mut rng, r.pool.len(), r.dd.read_size() as usize, cfg.max_vars, cfg.pool_max);
        /* Tree(1): C would abort at mtrGroup.c:648 on an inconsistent tree. */
        let (co, ro) = if crate::skip_tree_print(&c, &r, &op)
            .map_err(|e| format!("seed {} step {} {:?}: {}", cfg.seed, step, op, e))?
        {
            stats.tree_print_skipped += 1;
            (OpResult::Unit, OpResult::Unit)
        } else {
            (c.apply(&op), r.apply(&op))
        };
        stats.ops += 1;
        compare_op(&c, &mut r, co, ro, cfg.seed ^ step as u64)
            .map_err(|e| format!("seed {} step {} {:?}: {}", cfg.seed, step, op, e))?;
        ref_all_vars_for_exact(&c, &mut r, cfg.method, &mut reffed);
        let cc = c.counters();
        let rc = r.counters();
        if cc != rc {
            return Err(format!(
                "seed {} step {} {:?}: counters differ:\n  C    {:?}\n  Rust {:?}",
                cfg.seed, step, op, cc, rc
            ));
        }
        // SAFETY: read-only accessors.
        let (creord, cnext) = unsafe { (ffi::Cudd_ReadReorderings(c.dd), cffi::Cudd_ReadNextReordering(c.dd)) };
        let (rreord, rnext) = (r.dd.read_reorderings(), r.dd.read_next_reordering());
        if creord != rreord || cnext != rnext {
            return Err(format!(
                "seed {} step {} {:?}: reorderings C {} Rust {}, next C {} Rust {}",
                cfg.seed, step, op, creord, rreord, cnext, rnext
            ));
        }
        if step % 50 == 0 || step == cfg.steps {
            let n = r.dd.read_size() as usize;
            let rows = assignments(n, cfg.seed ^ step as u64);
            let (ct, rt) = pool_tables(&c, &r, &rows);
            if ct != rt {
                return Err(format!("seed {} step {}: pool truth tables differ", cfg.seed, step));
            }
            let cd = c.debug_check();
            let rd = r.debug_check();
            if cd != 0 || rd != 0 {
                return Err(format!("seed {} step {}: DebugCheck C {} Rust {}", cfg.seed, step, cd, rd));
            }
            stats.functions_checked += r.pool.len();
        }
    }
    stats.reorders = r.dd.read_reorderings() as usize;
    stats.final_nodes = r.dd.read_node_count();
    let cn = c_node_count(&c);
    if cn != stats.final_nodes {
        return Err(format!("seed {}: final ReadNodeCount C {} Rust {}", cfg.seed, cn, stats.final_nodes));
    }
    Ok(stats)
}
