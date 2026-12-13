//! One interface over the two implementations, so that every workload runs
//! the *same* sequence of CUDD calls on C and on Rust.
//!
//! All operations return referenced results (`Cudd_Ref` already applied);
//! callers release them with [`Mgr::d`] (`Cudd_RecursiveDeref`).

use crate::ffi;

/// Counters read after a workload. `hard` ones must agree between C and Rust;
/// cache statistics are "soft" (the cache is hashed from addresses, which
/// differ between the two implementations).
#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub keys: u64,
    pub dead: u64,
    pub slots: u64,
    pub min_dead: u64,
    pub gcs: i64,
    pub node_count: i64,
    pub peak_nodes: i64,
    pub allocated: f64,
    pub reclaimed: f64,
    pub cache_slots: u64,
    pub lookups: f64,
    pub hits: f64,
}

impl Stats {
    /// Hard counters, in a canonical printable form.
    pub fn hard(&self) -> String {
        format!(
            "keys={} dead={} slots={} minDead={} gcs={} nodeCount={} peakNodes={}",
            self.keys, self.dead, self.slots, self.min_dead, self.gcs, self.node_count, self.peak_nodes
        )
    }
}

/// Extracts a `%.0f` number from a `Cudd_PrintInfo` line.
fn info_value(info: &str, key: &str) -> f64 {
    for line in info.lines() {
        if let Some(rest) = line.strip_prefix(key) {
            return rest.trim().trim_start_matches(':').trim().parse().unwrap_or(-1.0);
        }
    }
    -1.0
}

pub trait Mgr: Sized {
    type N: Copy + PartialEq + std::fmt::Debug;
    const NAME: &'static str;

    fn new(nvars: u32, slots: u32, cache: u32, maxmem: usize) -> Self;

    /// Constants and projection functions (owned by the manager, not referenced).
    fn one(&mut self) -> Self::N;
    fn zero(&mut self) -> Self::N;
    fn add_zero(&mut self) -> Self::N;
    fn var(&mut self, i: i32) -> Self::N;
    fn not(&self, n: Self::N) -> Self::N;

    fn r(&mut self, n: Self::N);
    fn d(&mut self, n: Self::N);

    fn and(&mut self, f: Self::N, g: Self::N) -> Self::N;
    fn or(&mut self, f: Self::N, g: Self::N) -> Self::N;
    fn xor(&mut self, f: Self::N, g: Self::N) -> Self::N;
    fn ite(&mut self, f: Self::N, g: Self::N, h: Self::N) -> Self::N;
    fn exist(&mut self, f: Self::N, cube: Self::N) -> Self::N;
    fn and_abs(&mut self, f: Self::N, g: Self::N, cube: Self::N) -> Self::N;
    fn swap(&mut self, f: Self::N, x: &[Self::N], y: &[Self::N]) -> Self::N;
    fn cube(&mut self, idx: &[i32]) -> Self::N;

    fn add_var(&mut self, i: i32) -> Self::N;
    fn add_const(&mut self, v: f64) -> Self::N;
    fn add_plus(&mut self, f: Self::N, g: Self::N) -> Self::N;
    fn add_times(&mut self, f: Self::N, g: Self::N) -> Self::N;
    fn add_mm(&mut self, a: Self::N, b: Self::N, z: &[Self::N]) -> Self::N;
    fn bdd_to_add(&mut self, f: Self::N) -> Self::N;

    /// `Cudd_ReduceHeap(dd, CUDD_REORDER_SIFT, 0)`.
    fn sift(&mut self) -> i32;
    fn perm(&mut self, i: i32) -> i32;

    fn dag(&mut self, n: Self::N) -> i32;
    fn minterm(&mut self, n: Self::N, nvars: i32) -> f64;
    fn stats(&mut self) -> Stats;
}

/* ------------------------------------------------------------------------ */
/* C                                                                        */
/* ------------------------------------------------------------------------ */

pub struct CMgr {
    dd: *mut ffi::DdManager,
}

impl Drop for CMgr {
    fn drop(&mut self) {
        // SAFETY: dd was returned by Cudd_Init and is quit once.
        unsafe { ffi::Cudd_Quit(self.dd) }
    }
}

macro_rules! cref {
    ($e:expr) => {{
        // SAFETY: all handles come from this manager and are live.
        let r = unsafe { $e };
        assert!(!r.is_null(), "C CUDD returned NULL");
        unsafe { ffi::Cudd_Ref(r) };
        r
    }};
}

impl CMgr {
    fn print_info(&mut self) -> String {
        // SAFETY: tmpfile/fread/fclose on a file we own.
        unsafe {
            let tmp = ffi::tmpfile();
            assert!(!tmp.is_null());
            ffi::Cudd_PrintInfo(self.dd, tmp);
            ffi::fflush(tmp);
            ffi::rewind(tmp);
            let mut out = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let k = ffi::fread(buf.as_mut_ptr() as *mut std::os::raw::c_void, 1, buf.len(), tmp);
                if k == 0 {
                    break;
                }
                out.extend_from_slice(&buf[..k]);
            }
            ffi::fclose(tmp);
            String::from_utf8_lossy(&out).into_owned()
        }
    }
}

impl Mgr for CMgr {
    type N = *mut ffi::DdNode;
    const NAME: &'static str = "c";

    fn new(nvars: u32, slots: u32, cache: u32, maxmem: usize) -> Self {
        // SAFETY: plain constructor.
        let dd = unsafe { ffi::Cudd_Init(nvars, 0, slots, cache, maxmem) };
        assert!(!dd.is_null());
        CMgr { dd }
    }
    fn one(&mut self) -> Self::N {
        unsafe { ffi::Cudd_ReadOne(self.dd) }
    }
    fn zero(&mut self) -> Self::N {
        unsafe { ffi::Cudd_ReadLogicZero(self.dd) }
    }
    fn add_zero(&mut self) -> Self::N {
        unsafe { ffi::Cudd_ReadZero(self.dd) }
    }
    fn var(&mut self, i: i32) -> Self::N {
        unsafe { ffi::Cudd_bddIthVar(self.dd, i) }
    }
    fn not(&self, n: Self::N) -> Self::N {
        (n as usize ^ 1) as Self::N
    }
    fn r(&mut self, n: Self::N) {
        unsafe { ffi::Cudd_Ref(n) }
    }
    fn d(&mut self, n: Self::N) {
        unsafe { ffi::Cudd_RecursiveDeref(self.dd, n) }
    }
    fn and(&mut self, f: Self::N, g: Self::N) -> Self::N {
        cref!(ffi::Cudd_bddAnd(self.dd, f, g))
    }
    fn or(&mut self, f: Self::N, g: Self::N) -> Self::N {
        cref!(ffi::Cudd_bddOr(self.dd, f, g))
    }
    fn xor(&mut self, f: Self::N, g: Self::N) -> Self::N {
        cref!(ffi::Cudd_bddXor(self.dd, f, g))
    }
    fn ite(&mut self, f: Self::N, g: Self::N, h: Self::N) -> Self::N {
        cref!(ffi::Cudd_bddIte(self.dd, f, g, h))
    }
    fn exist(&mut self, f: Self::N, cube: Self::N) -> Self::N {
        cref!(ffi::Cudd_bddExistAbstract(self.dd, f, cube))
    }
    fn and_abs(&mut self, f: Self::N, g: Self::N, cube: Self::N) -> Self::N {
        cref!(ffi::Cudd_bddAndAbstract(self.dd, f, g, cube))
    }
    fn swap(&mut self, f: Self::N, x: &[Self::N], y: &[Self::N]) -> Self::N {
        let mut x = x.to_vec();
        let mut y = y.to_vec();
        cref!(ffi::Cudd_bddSwapVariables(self.dd, f, x.as_mut_ptr(), y.as_mut_ptr(), x.len() as i32))
    }
    fn cube(&mut self, idx: &[i32]) -> Self::N {
        let mut a = idx.to_vec();
        cref!(ffi::Cudd_IndicesToCube(self.dd, a.as_mut_ptr(), a.len() as i32))
    }
    fn add_var(&mut self, i: i32) -> Self::N {
        cref!(ffi::Cudd_addIthVar(self.dd, i))
    }
    fn add_const(&mut self, v: f64) -> Self::N {
        cref!(ffi::Cudd_addConst(self.dd, v))
    }
    fn add_plus(&mut self, f: Self::N, g: Self::N) -> Self::N {
        cref!(ffi::Cudd_addApply(self.dd, ffi::Cudd_addPlus, f, g))
    }
    fn add_times(&mut self, f: Self::N, g: Self::N) -> Self::N {
        cref!(ffi::Cudd_addApply(self.dd, ffi::Cudd_addTimes, f, g))
    }
    fn add_mm(&mut self, a: Self::N, b: Self::N, z: &[Self::N]) -> Self::N {
        let mut z = z.to_vec();
        cref!(ffi::Cudd_addMatrixMultiply(self.dd, a, b, z.as_mut_ptr(), z.len() as i32))
    }
    fn bdd_to_add(&mut self, f: Self::N) -> Self::N {
        cref!(ffi::Cudd_BddToAdd(self.dd, f))
    }
    fn sift(&mut self) -> i32 {
        unsafe { ffi::Cudd_ReduceHeap(self.dd, 4, 0) }
    }
    fn perm(&mut self, i: i32) -> i32 {
        unsafe { ffi::Cudd_ReadPerm(self.dd, i) }
    }
    fn dag(&mut self, n: Self::N) -> i32 {
        unsafe { ffi::Cudd_DagSize(n) }
    }
    fn minterm(&mut self, n: Self::N, nvars: i32) -> f64 {
        unsafe { ffi::Cudd_CountMinterm(self.dd, n, nvars) }
    }
    fn stats(&mut self) -> Stats {
        let info = self.print_info();
        let dd = self.dd;
        unsafe {
            Stats {
                keys: ffi::Cudd_ReadKeys(dd) as u64,
                dead: ffi::Cudd_ReadDead(dd) as u64,
                slots: ffi::Cudd_ReadSlots(dd) as u64,
                min_dead: ffi::Cudd_ReadMinDead(dd) as u64,
                gcs: ffi::Cudd_ReadGarbageCollections(dd) as i64,
                node_count: ffi::Cudd_ReadNodeCount(dd) as i64,
                peak_nodes: ffi::Cudd_ReadPeakNodeCount(dd) as i64,
                allocated: info_value(&info, "Total number of nodes allocated"),
                reclaimed: info_value(&info, "Total number of nodes reclaimed"),
                cache_slots: ffi::Cudd_ReadCacheSlots(dd) as u64,
                lookups: ffi::Cudd_ReadCacheLookUps(dd),
                hits: ffi::Cudd_ReadCacheHits(dd),
            }
        }
    }
}

/* ------------------------------------------------------------------------ */
/* Rust                                                                     */
/* ------------------------------------------------------------------------ */

pub struct RMgr {
    dd: cudd::DdManager,
}

macro_rules! rref {
    ($s:ident, $e:expr) => {{
        let r = $e.expect("Rust CUDD returned None");
        $s.dd.ref_(r);
        r
    }};
}

impl Mgr for RMgr {
    type N = cudd::DdNode;
    const NAME: &'static str = "rust";

    fn new(nvars: u32, slots: u32, cache: u32, maxmem: usize) -> Self {
        RMgr { dd: cudd::DdManager::init(nvars, 0, slots, cache, maxmem).expect("init") }
    }
    fn one(&mut self) -> Self::N {
        self.dd.read_one()
    }
    fn zero(&mut self) -> Self::N {
        self.dd.read_logic_zero()
    }
    fn add_zero(&mut self) -> Self::N {
        self.dd.read_zero()
    }
    fn var(&mut self, i: i32) -> Self::N {
        self.dd.bdd_ith_var(i).expect("var")
    }
    fn not(&self, n: Self::N) -> Self::N {
        n.not()
    }
    fn r(&mut self, n: Self::N) {
        self.dd.ref_(n)
    }
    fn d(&mut self, n: Self::N) {
        self.dd.recursive_deref(n)
    }
    fn and(&mut self, f: Self::N, g: Self::N) -> Self::N {
        rref!(self, self.dd.bdd_and(f, g))
    }
    fn or(&mut self, f: Self::N, g: Self::N) -> Self::N {
        rref!(self, self.dd.bdd_or(f, g))
    }
    fn xor(&mut self, f: Self::N, g: Self::N) -> Self::N {
        rref!(self, self.dd.bdd_xor(f, g))
    }
    fn ite(&mut self, f: Self::N, g: Self::N, h: Self::N) -> Self::N {
        rref!(self, self.dd.bdd_ite(f, g, h))
    }
    fn exist(&mut self, f: Self::N, cube: Self::N) -> Self::N {
        rref!(self, self.dd.bdd_exist_abstract(f, cube))
    }
    fn and_abs(&mut self, f: Self::N, g: Self::N, cube: Self::N) -> Self::N {
        rref!(self, self.dd.bdd_and_abstract(f, g, cube))
    }
    fn swap(&mut self, f: Self::N, x: &[Self::N], y: &[Self::N]) -> Self::N {
        rref!(self, self.dd.bdd_swap_variables(f, x, y, x.len() as i32))
    }
    fn cube(&mut self, idx: &[i32]) -> Self::N {
        rref!(self, self.dd.indices_to_cube(idx))
    }
    fn add_var(&mut self, i: i32) -> Self::N {
        rref!(self, self.dd.add_ith_var(i))
    }
    fn add_const(&mut self, v: f64) -> Self::N {
        rref!(self, self.dd.add_const(v))
    }
    fn add_plus(&mut self, f: Self::N, g: Self::N) -> Self::N {
        rref!(self, self.dd.add_apply(cudd::DdAop::Plus, f, g))
    }
    fn add_times(&mut self, f: Self::N, g: Self::N) -> Self::N {
        rref!(self, self.dd.add_apply(cudd::DdAop::Times, f, g))
    }
    fn add_mm(&mut self, a: Self::N, b: Self::N, z: &[Self::N]) -> Self::N {
        rref!(self, self.dd.add_matrix_multiply(a, b, z, z.len() as i32))
    }
    fn bdd_to_add(&mut self, f: Self::N) -> Self::N {
        rref!(self, self.dd.bdd_to_add(f))
    }
    fn sift(&mut self) -> i32 {
        self.dd.reduce_heap(cudd::CUDD_REORDER_SIFT, 0)
    }
    fn perm(&mut self, i: i32) -> i32 {
        self.dd.read_perm(i)
    }
    fn dag(&mut self, n: Self::N) -> i32 {
        self.dd.dag_size(n)
    }
    fn minterm(&mut self, n: Self::N, nvars: i32) -> f64 {
        self.dd.count_minterm(n, nvars)
    }
    fn stats(&mut self) -> Stats {
        let mut buf: Vec<u8> = Vec::new();
        self.dd.print_info(&mut buf);
        let info = String::from_utf8_lossy(&buf).into_owned();
        let dd = &mut self.dd;
        Stats {
            keys: dd.read_keys() as u64,
            dead: dd.read_dead() as u64,
            slots: dd.read_slots() as u64,
            min_dead: dd.read_min_dead() as u64,
            gcs: dd.read_garbage_collections() as i64,
            node_count: dd.read_node_count(),
            peak_nodes: dd.read_peak_node_count(),
            allocated: info_value(&info, "Total number of nodes allocated"),
            reclaimed: info_value(&info, "Total number of nodes reclaimed"),
            cache_slots: dd.read_cache_slots() as u64,
            lookups: dd.read_cache_look_ups(),
            hits: dd.read_cache_hits(),
        }
    }
}
