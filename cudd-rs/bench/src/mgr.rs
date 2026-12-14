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

    /* Reordering. `method` is the C `Cudd_ReorderingType` value. */
    /// `Cudd_ReduceHeap(dd, method, 0)`.
    fn reduce_heap(&mut self, method: i32) -> i32;
    /// `Cudd_AutodynEnable(dd, method)`.
    fn autodyn(&mut self, method: i32);
    fn reorderings(&mut self) -> u32;

    /* ZDDs. Results are referenced; release them with `zd`. */
    fn zdd_vars_from_bdd(&mut self, multiplicity: i32) -> i32;
    /// `Cudd_zddIsop(L, U)`: (BDD, ZDD cover), both referenced.
    fn zdd_isop(&mut self, l: Self::N, u: Self::N) -> (Self::N, Self::N);
    fn zdd_var(&mut self, i: i32) -> Self::N;
    /// `Cudd_ReadZddOne(dd, i)`, referenced.
    fn zdd_one(&mut self, i: i32) -> Self::N;
    fn zunion(&mut self, f: Self::N, g: Self::N) -> Self::N;
    fn zinter(&mut self, f: Self::N, g: Self::N) -> Self::N;
    fn zdiff(&mut self, f: Self::N, g: Self::N) -> Self::N;
    fn zproduct(&mut self, f: Self::N, g: Self::N) -> Self::N;
    fn zunate(&mut self, f: Self::N, g: Self::N) -> Self::N;
    fn zweakdiv(&mut self, f: Self::N, g: Self::N) -> Self::N;
    fn zchange(&mut self, f: Self::N, var: i32) -> Self::N;
    fn zite(&mut self, f: Self::N, g: Self::N, h: Self::N) -> Self::N;
    fn zd(&mut self, n: Self::N);
    fn zcount(&mut self, n: Self::N) -> f64;
    fn zdag(&mut self, n: Self::N) -> i32;
    /// `Cudd_zddReduceHeap(dd, method, 0)`.
    fn zreduce_heap(&mut self, method: i32) -> i32;
    fn zperm(&mut self, i: i32) -> i32;
    fn znode_count(&mut self) -> i64;

    /* dddmp (in memory: C uses open_memstream/fmemopen). */
    /// `Dddmp_cuddBddStore(dd, "f", f, NULL, NULL, mode, DDDMP_VARIDS, NULL, fp)`.
    fn dddmp_store(&mut self, f: Self::N, binary: bool) -> Vec<u8>;
    /// `Dddmp_cuddBddLoad(dd, DDDMP_VAR_MATCHIDS, .., mode, NULL, fp)`, referenced.
    fn dddmp_load(&mut self, data: &[u8], binary: bool) -> Self::N;
}

/// `DDDMP_MODE_TEXT` / `DDDMP_MODE_BINARY`.
fn dddmp_mode(binary: bool) -> i32 {
    if binary {
        b'B' as i32
    } else {
        b'A' as i32
    }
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

    fn reduce_heap(&mut self, method: i32) -> i32 {
        unsafe { ffi::Cudd_ReduceHeap(self.dd, method, 0) }
    }
    fn autodyn(&mut self, method: i32) {
        unsafe { ffi::Cudd_AutodynEnable(self.dd, method) }
    }
    fn reorderings(&mut self) -> u32 {
        unsafe { ffi::Cudd_ReadReorderings(self.dd) }
    }
    fn zdd_vars_from_bdd(&mut self, multiplicity: i32) -> i32 {
        unsafe { ffi::Cudd_zddVarsFromBddVars(self.dd, multiplicity) }
    }
    fn zdd_isop(&mut self, l: Self::N, u: Self::N) -> (Self::N, Self::N) {
        let mut z: Self::N = std::ptr::null_mut();
        let b = cref!(ffi::Cudd_zddIsop(self.dd, l, u, &mut z));
        unsafe { ffi::Cudd_Ref(z) };
        (b, z)
    }
    fn zdd_var(&mut self, i: i32) -> Self::N {
        cref!(ffi::Cudd_zddIthVar(self.dd, i))
    }
    fn zdd_one(&mut self, i: i32) -> Self::N {
        cref!(ffi::Cudd_ReadZddOne(self.dd, i))
    }
    fn zunion(&mut self, f: Self::N, g: Self::N) -> Self::N {
        cref!(ffi::Cudd_zddUnion(self.dd, f, g))
    }
    fn zinter(&mut self, f: Self::N, g: Self::N) -> Self::N {
        cref!(ffi::Cudd_zddIntersect(self.dd, f, g))
    }
    fn zdiff(&mut self, f: Self::N, g: Self::N) -> Self::N {
        cref!(ffi::Cudd_zddDiff(self.dd, f, g))
    }
    fn zproduct(&mut self, f: Self::N, g: Self::N) -> Self::N {
        cref!(ffi::Cudd_zddProduct(self.dd, f, g))
    }
    fn zunate(&mut self, f: Self::N, g: Self::N) -> Self::N {
        cref!(ffi::Cudd_zddUnateProduct(self.dd, f, g))
    }
    fn zweakdiv(&mut self, f: Self::N, g: Self::N) -> Self::N {
        cref!(ffi::Cudd_zddWeakDiv(self.dd, f, g))
    }
    fn zchange(&mut self, f: Self::N, var: i32) -> Self::N {
        cref!(ffi::Cudd_zddChange(self.dd, f, var))
    }
    fn zite(&mut self, f: Self::N, g: Self::N, h: Self::N) -> Self::N {
        cref!(ffi::Cudd_zddIte(self.dd, f, g, h))
    }
    fn zd(&mut self, n: Self::N) {
        unsafe { ffi::Cudd_RecursiveDerefZdd(self.dd, n) }
    }
    fn zcount(&mut self, n: Self::N) -> f64 {
        unsafe { ffi::Cudd_zddCountDouble(self.dd, n) }
    }
    fn zdag(&mut self, n: Self::N) -> i32 {
        unsafe { ffi::Cudd_zddDagSize(n) }
    }
    fn zreduce_heap(&mut self, method: i32) -> i32 {
        unsafe { ffi::Cudd_zddReduceHeap(self.dd, method, 0) }
    }
    fn zperm(&mut self, i: i32) -> i32 {
        unsafe { ffi::Cudd_ReadPermZdd(self.dd, i) }
    }
    fn znode_count(&mut self) -> i64 {
        unsafe { ffi::Cudd_zddReadNodeCount(self.dd) as i64 }
    }
    fn dddmp_store(&mut self, f: Self::N, binary: bool) -> Vec<u8> {
        // SAFETY: open_memstream owns buf/size until fclose; we copy and free.
        unsafe {
            let mut buf: *mut std::os::raw::c_char = std::ptr::null_mut();
            let mut size: usize = 0;
            let fp = ffi::open_memstream(&mut buf, &mut size);
            assert!(!fp.is_null());
            let mut name = *b"f\0";
            let ok = ffi::Dddmp_cuddBddStore(
                self.dd,
                name.as_mut_ptr() as *mut std::os::raw::c_char,
                f,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                dddmp_mode(binary),
                0, /* DDDMP_VARIDS */
                std::ptr::null_mut(),
                fp as *mut ffi::FILE,
            );
            assert_eq!(ok, 1, "Dddmp_cuddBddStore failed");
            ffi::fclose(fp);
            let out = std::slice::from_raw_parts(buf as *const u8, size).to_vec();
            ffi::free(buf as *mut std::os::raw::c_void);
            out
        }
    }
    fn dddmp_load(&mut self, data: &[u8], binary: bool) -> Self::N {
        // SAFETY: fmemopen reads from our private copy, closed before it is dropped.
        unsafe {
            let mut copy = data.to_vec();
            let fp = ffi::fmemopen(copy.as_mut_ptr() as *mut std::os::raw::c_void, copy.len(), c"r".as_ptr());
            assert!(!fp.is_null());
            let r = ffi::Dddmp_cuddBddLoad(
                self.dd,
                0, /* DDDMP_VAR_MATCHIDS */
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                dddmp_mode(binary),
                std::ptr::null_mut(),
                fp,
            );
            ffi::fclose(fp);
            drop(copy);
            assert!(!r.is_null(), "Dddmp_cuddBddLoad failed");
            r
        }
    }
}

/* ------------------------------------------------------------------------ */
/* Rust                                                                     */
/* ------------------------------------------------------------------------ */

/// The counters of a Rust manager (also used by the `obj` side, through
/// `Cudd::manager`).
pub fn rust_stats(dd: &mut cudd::DdManager) -> Stats {
    let mut buf: Vec<u8> = Vec::new();
    dd.print_info(&mut buf);
    let info = String::from_utf8_lossy(&buf).into_owned();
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
        rust_stats(&mut self.dd)
    }

    fn reduce_heap(&mut self, method: i32) -> i32 {
        self.dd.reduce_heap(reordering_type(method), 0)
    }
    fn autodyn(&mut self, method: i32) {
        self.dd.autodyn_enable(reordering_type(method))
    }
    fn reorderings(&mut self) -> u32 {
        self.dd.read_reorderings()
    }
    fn zdd_vars_from_bdd(&mut self, multiplicity: i32) -> i32 {
        self.dd.zdd_vars_from_bdd_vars(multiplicity)
    }
    fn zdd_isop(&mut self, l: Self::N, u: Self::N) -> (Self::N, Self::N) {
        let (b, z) = self.dd.zdd_isop(l, u).expect("Rust CUDD returned None");
        self.dd.ref_(b);
        self.dd.ref_(z);
        (b, z)
    }
    fn zdd_var(&mut self, i: i32) -> Self::N {
        rref!(self, self.dd.zdd_ith_var(i))
    }
    fn zdd_one(&mut self, i: i32) -> Self::N {
        rref!(self, self.dd.read_zdd_one(i))
    }
    fn zunion(&mut self, f: Self::N, g: Self::N) -> Self::N {
        rref!(self, self.dd.zdd_union(f, g))
    }
    fn zinter(&mut self, f: Self::N, g: Self::N) -> Self::N {
        rref!(self, self.dd.zdd_intersect(f, g))
    }
    fn zdiff(&mut self, f: Self::N, g: Self::N) -> Self::N {
        rref!(self, self.dd.zdd_diff(f, g))
    }
    fn zproduct(&mut self, f: Self::N, g: Self::N) -> Self::N {
        rref!(self, self.dd.zdd_product(f, g))
    }
    fn zunate(&mut self, f: Self::N, g: Self::N) -> Self::N {
        rref!(self, self.dd.zdd_unate_product(f, g))
    }
    fn zweakdiv(&mut self, f: Self::N, g: Self::N) -> Self::N {
        rref!(self, self.dd.zdd_weak_div(f, g))
    }
    fn zchange(&mut self, f: Self::N, var: i32) -> Self::N {
        rref!(self, self.dd.zdd_change(f, var))
    }
    fn zite(&mut self, f: Self::N, g: Self::N, h: Self::N) -> Self::N {
        rref!(self, self.dd.zdd_ite(f, g, h))
    }
    fn zd(&mut self, n: Self::N) {
        self.dd.recursive_deref_zdd(n)
    }
    fn zcount(&mut self, n: Self::N) -> f64 {
        self.dd.zdd_count_double(n)
    }
    fn zdag(&mut self, n: Self::N) -> i32 {
        self.dd.zdd_dag_size(n)
    }
    fn zreduce_heap(&mut self, method: i32) -> i32 {
        self.dd.zdd_reduce_heap(reordering_type(method), 0)
    }
    fn zperm(&mut self, i: i32) -> i32 {
        self.dd.read_perm_zdd(i)
    }
    fn znode_count(&mut self) -> i64 {
        self.dd.zdd_read_node_count()
    }
    fn dddmp_store(&mut self, f: Self::N, binary: bool) -> Vec<u8> {
        let mut buf: Vec<u8> = Vec::new();
        let ok = cudd::dddmp::cudd_bdd_store(
            &mut self.dd,
            Some("f"),
            f,
            None,
            None,
            dddmp_mode(binary),
            cudd::dddmp::DDDMP_VARIDS,
            None,
            Some(&mut buf),
        );
        assert_eq!(ok, cudd::dddmp::DDDMP_SUCCESS, "cudd_bdd_store failed");
        buf
    }
    fn dddmp_load(&mut self, data: &[u8], binary: bool) -> Self::N {
        let mut fp = cudd::dddmp::DddmpFile::from_bytes(data.to_vec());
        cudd::dddmp::cudd_bdd_load(
            &mut self.dd,
            cudd::dddmp::DDDMP_VAR_MATCHIDS,
            None,
            None,
            None,
            dddmp_mode(binary),
            None,
            Some(&mut fp),
        )
        .expect("cudd_bdd_load failed")
    }
}

/// The C `Cudd_ReorderingType` value as the Rust enum.
fn reordering_type(method: i32) -> cudd::CuddReorderingType {
    cudd::CuddReorderingType::from_i32(method).expect("reordering method")
}
