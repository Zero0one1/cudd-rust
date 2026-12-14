//! V-audit7: C lockstep for the cuddUtil.c entry points that no other
//! difftest reaches (CountPathsToNonZero, CountLeaves, Density, SharingSize,
//! VectorSupport*, IndicesToCube, ClassifySupport, CubeArrayToBdd /
//! BddToCubeArray, the cube and node generators, bdd/addComputeCube,
//! CountMinterm at extreme `nvars`, Cudd_Srandom with extreme seeds).
//!
//! Each seed builds the same operands in C and in Rust (random BDDs and ADDs
//! over N variables, by truth table) and compares a labelled list of
//! results: scalars bit for bit, nodes by DAG size and value on every
//! assignment. Every check is deterministic (no addresses involved), so all
//! comparisons are strict. `CUDD_DIFFTEST_SALT` / `CUDD_DIFFTEST_SCALE`
//! change and multiply the seeds.

#![allow(non_snake_case)]

use cudd::{CuddErrorType, DdManager, DdNode};
use difftest::ffi::{self, DdManager as CMgr, DdNode as CNode};
use difftest::Rng;
use std::os::raw::{c_double, c_int, c_void};

extern "C" {
    fn Cudd_V(n: *mut CNode) -> c_double;
    fn Cudd_addConst(dd: *mut CMgr, c: c_double) -> *mut CNode;
    fn Cudd_addIthVar(dd: *mut CMgr, i: c_int) -> *mut CNode;
    fn Cudd_addIte(dd: *mut CMgr, f: *mut CNode, g: *mut CNode, h: *mut CNode) -> *mut CNode;
    fn Cudd_IsConstant(n: *mut CNode) -> c_int;
    fn Cudd_NodeReadIndex(n: *mut CNode) -> c_uint_;
    fn Cudd_CountPathsToNonZero(n: *mut CNode) -> c_double;
    fn Cudd_CountLeaves(n: *mut CNode) -> c_int;
    fn Cudd_Density(dd: *mut CMgr, f: *mut CNode, nvars: c_int) -> c_double;
    fn Cudd_SharingSize(a: *mut *mut CNode, n: c_int) -> c_int;
    fn Cudd_VectorSupport(dd: *mut CMgr, f: *mut *mut CNode, n: c_int) -> *mut CNode;
    fn Cudd_VectorSupportSize(dd: *mut CMgr, f: *mut *mut CNode, n: c_int) -> c_int;
    fn Cudd_VectorSupportIndices(dd: *mut CMgr, f: *mut *mut CNode, n: c_int, idx: *mut *mut c_int) -> c_int;
    fn Cudd_SupportIndices(dd: *mut CMgr, f: *mut CNode, idx: *mut *mut c_int) -> c_int;
    fn Cudd_SupportIndex(dd: *mut CMgr, f: *mut CNode) -> *mut c_int;
    fn Cudd_IndicesToCube(dd: *mut CMgr, a: *mut c_int, n: c_int) -> *mut CNode;
    fn Cudd_ClassifySupport(
        dd: *mut CMgr,
        f: *mut CNode,
        g: *mut CNode,
        common: *mut *mut CNode,
        onlyF: *mut *mut CNode,
        onlyG: *mut *mut CNode,
    ) -> c_int;
    fn Cudd_CubeArrayToBdd(dd: *mut CMgr, a: *mut c_int) -> *mut CNode;
    fn Cudd_BddToCubeArray(dd: *mut CMgr, c: *mut CNode, a: *mut c_int) -> c_int;
    fn Cudd_FirstCube(dd: *mut CMgr, f: *mut CNode, cube: *mut *mut c_int, v: *mut c_double) -> *mut c_void;
    fn Cudd_NextCube(g: *mut c_void, cube: *mut *mut c_int, v: *mut c_double) -> c_int;
    fn Cudd_FirstNode(dd: *mut CMgr, f: *mut CNode, n: *mut *mut CNode) -> *mut c_void;
    fn Cudd_NextNode(g: *mut c_void, n: *mut *mut CNode) -> c_int;
    fn Cudd_IsGenEmpty(g: *mut c_void) -> c_int;
    fn Cudd_GenFree(g: *mut c_void) -> c_int;
    fn Cudd_bddComputeCube(dd: *mut CMgr, v: *mut *mut CNode, ph: *mut c_int, n: c_int) -> *mut CNode;
    fn Cudd_addComputeCube(dd: *mut CMgr, v: *mut *mut CNode, ph: *mut c_int, n: c_int) -> *mut CNode;
    fn Cudd_EstimateCofactorSimple(f: *mut CNode, i: c_int) -> c_int;
    fn free(p: *mut c_void);

    fn fault_truncate_free_list(dd: *mut CMgr, keep: usize) -> usize;
    fn Cudd_SetMaxLive(dd: *mut CMgr, m: std::os::raw::c_uint);
    fn Cudd_ReadMaxLive(dd: *mut CMgr) -> std::os::raw::c_uint;
    fn Cudd_ClearErrorCode(dd: *mut CMgr);
    fn Cudd_CheckKeys(dd: *mut CMgr) -> c_int;
    fn Cudd_bddPickOneMinterm(dd: *mut CMgr, f: *mut CNode, v: *mut *mut CNode, n: c_int) -> *mut CNode;
    fn Cudd_bddPickArbitraryMinterms(
        dd: *mut CMgr,
        f: *mut CNode,
        v: *mut *mut CNode,
        n: c_int,
        k: c_int,
    ) -> *mut *mut CNode;
    fn Cudd_SubsetWithMaskVars(
        dd: *mut CMgr,
        f: *mut CNode,
        v: *mut *mut CNode,
        n: c_int,
        m: *mut *mut CNode,
        nm: c_int,
    ) -> *mut CNode;
}

#[allow(non_camel_case_types)]
type c_uint_ = std::os::raw::c_uint;

const N: usize = 7;
const VALUES: [f64; 6] = [0.0, 1.0, 2.0, -1.0, 0.5, 7.0];
/// Seeds of `Cudd_Srandom`: the special cases (0, negative, INT_MIN, INT_MAX).
const SEEDS: [i32; 8] = [0, 1, -1, -7, i32::MIN, i32::MAX, 123_456_789, -2_000_000_000];

fn cnot(p: *mut CNode) -> *mut CNode {
    (p as usize ^ 1) as *mut CNode
}

fn fmt_f(x: f64) -> String {
    format!("{x:?}/{:x}", x.to_bits())
}

struct Recipe {
    bdds: Vec<Vec<bool>>,
    adds: Vec<Vec<f64>>,
    /// Index lists for IndicesToCube (duplicates and order on purpose).
    idx: Vec<i32>,
    /// A cube array (0, 1, 2 per variable).
    arr: Vec<i32>,
    /// Variables and phases for ComputeCube.
    vars: Vec<usize>,
    phase: Vec<i32>,
    /// CountMinterm / Density variable counts.
    nvars: [i32; 2],
}

fn recipe(seed: u64) -> Recipe {
    let mut rng = Rng::new(seed);
    let bdds = (0..4)
        .map(|k| {
            let density = [2, 3, 5, 9][k];
            (0..1usize << N).map(|_| rng.below(density) == 0).collect()
        })
        .collect();
    let adds = (0..3)
        .map(|k| {
            let spread = [2, 4, 6][k];
            (0..1usize << N).map(|_| VALUES[rng.below(spread)]).collect()
        })
        .collect();
    let idx = (0..rng.below(6)).map(|_| rng.below(N) as i32).collect();
    let arr = (0..N).map(|_| rng.below(3) as i32).collect();
    let vars: Vec<usize> = (0..N).filter(|_| rng.below(2) == 0).collect();
    let phase = vars.iter().map(|_| rng.below(2) as i32).collect();
    let pick = [0, 1, N as i32 - 3, N as i32 + 5, 1000, 1100, 2100, -3];
    let nvars = [pick[rng.below(pick.len())], pick[rng.below(pick.len())]];
    Recipe { bdds, adds, idx, arr, vars, phase, nvars }
}

/* ------------------------------------------------------------------------ */
/* C side                                                                   */
/* ------------------------------------------------------------------------ */

struct CS {
    dd: *mut CMgr,
    /// 0..N BDD vars, then 4 BDDs, then 3 ADDs.
    p: Vec<*mut CNode>,
}

impl CS {
    unsafe fn new(r: &Recipe) -> CS {
        let dd = ffi::Cudd_Init(N as u32, 0, 256, 1 << 14, 0);
        let mut s = CS { dd, p: Vec::new() };
        for i in 0..N {
            let v = ffi::Cudd_bddIthVar(dd, i as c_int);
            ffi::Cudd_Ref(v);
            s.p.push(v);
        }
        for t in &r.bdds {
            let f = s.build(t, 0);
            s.p.push(f);
        }
        for t in &r.adds {
            let f = s.build_add(t, 0);
            s.p.push(f);
        }
        s
    }

    unsafe fn build(&mut self, t: &[bool], i: usize) -> *mut CNode {
        let dd = self.dd;
        if i == N {
            let one = ffi::Cudd_ReadOne(dd);
            let f = if t[0] { one } else { cnot(one) };
            ffi::Cudd_Ref(f);
            return f;
        }
        let lo: Vec<bool> = (0..t.len() / 2).map(|k| t[2 * k]).collect();
        let hi: Vec<bool> = (0..t.len() / 2).map(|k| t[2 * k + 1]).collect();
        let h = self.build(&hi, i + 1);
        let l = self.build(&lo, i + 1);
        let f = ffi::Cudd_bddIte(dd, self.p[i], h, l);
        ffi::Cudd_Ref(f);
        ffi::Cudd_RecursiveDeref(dd, h);
        ffi::Cudd_RecursiveDeref(dd, l);
        f
    }

    unsafe fn build_add(&mut self, t: &[f64], i: usize) -> *mut CNode {
        let dd = self.dd;
        if i == N {
            let f = Cudd_addConst(dd, t[0]);
            ffi::Cudd_Ref(f);
            return f;
        }
        let lo: Vec<f64> = (0..t.len() / 2).map(|k| t[2 * k]).collect();
        let hi: Vec<f64> = (0..t.len() / 2).map(|k| t[2 * k + 1]).collect();
        let h = self.build_add(&hi, i + 1);
        let l = self.build_add(&lo, i + 1);
        let v = Cudd_addIthVar(dd, i as c_int);
        ffi::Cudd_Ref(v);
        let f = Cudd_addIte(dd, v, h, l);
        ffi::Cudd_Ref(f);
        for n in [h, l, v] {
            ffi::Cudd_RecursiveDeref(dd, n);
        }
        f
    }

    unsafe fn describe(&self, n: *mut CNode, add: bool) -> String {
        if n.is_null() {
            return "NULL".into();
        }
        let dd = self.dd;
        let one = ffi::Cudd_ReadOne(dd);
        let mut vals = Vec::new();
        let mut row = vec![0 as c_int; N];
        for a in 0..1usize << N {
            for (i, x) in row.iter_mut().enumerate() {
                *x = ((a >> i) & 1) as c_int;
            }
            let leaf = ffi::Cudd_Eval(dd, n, row.as_mut_ptr());
            vals.push(if add { fmt_f(Cudd_V(leaf)) } else { ((leaf == one) as u8).to_string() });
        }
        format!("dag {} [{}]", ffi::Cudd_DagSize(n), vals.join(" "))
    }

    /// Describes, then releases a (non-referenced) result.
    unsafe fn take(&self, n: *mut CNode, add: bool) -> String {
        if n.is_null() {
            return "NULL".into();
        }
        ffi::Cudd_Ref(n);
        let s = self.describe(n, add);
        ffi::Cudd_RecursiveDeref(self.dd, n);
        s
    }

    unsafe fn ints(p: *mut c_int, n: c_int) -> String {
        let v: Vec<String> = (0..n.max(0) as usize).map(|i| (*p.add(i)).to_string()).collect();
        if !p.is_null() {
            free(p as *mut c_void);
        }
        format!("{n}: {}", v.join(","))
    }

    unsafe fn results(&mut self, r: &Recipe) -> Vec<(String, String)> {
        let dd = self.dd;
        let mut out = Vec::new();
        let p = self.p.clone();
        let fs: Vec<(String, *mut CNode)> = (0..4)
            .flat_map(|k| [(format!("B{k}"), p[N + k]), (format!("!B{k}"), cnot(p[N + k]))])
            .chain((0..3).map(|k| (format!("A{k}"), p[N + 4 + k])))
            .collect();
        for (name, f) in &fs {
            let f = *f;
            out.push((format!("{name} CountPathsToNonZero"), fmt_f(Cudd_CountPathsToNonZero(f))));
            out.push((format!("{name} CountLeaves"), Cudd_CountLeaves(f).to_string()));
            for nv in r.nvars {
                out.push((format!("{name} CountMinterm({nv})"), fmt_f(ffi::Cudd_CountMinterm(dd, f, nv))));
                out.push((format!("{name} Density({nv})"), fmt_f(Cudd_Density(dd, f, nv))));
            }
            let mut idx: *mut c_int = std::ptr::null_mut();
            let n = Cudd_SupportIndices(dd, f, &mut idx);
            out.push((format!("{name} SupportIndices"), Self::ints(idx, n)));
            let si = Cudd_SupportIndex(dd, f);
            out.push((format!("{name} SupportIndex"), Self::ints(si, ffi::Cudd_ReadSize(dd))));
            for i in 0..N as c_int {
                out.push((format!("{name} EstimateCofactorSimple({i})"), Cudd_EstimateCofactorSimple(f, i).to_string()));
            }
            // Cube generator.
            let mut cube: *mut c_int = std::ptr::null_mut();
            let mut val: c_double = 0.0;
            let gen = Cudd_FirstCube(dd, f, &mut cube, &mut val);
            let mut cubes = Vec::new();
            while Cudd_IsGenEmpty(gen) == 0 {
                let c: String = (0..N).map(|i| char::from(b"01-"[*cube.add(i) as usize])).collect();
                cubes.push(format!("{c}:{}", fmt_f(val)));
                Cudd_NextCube(gen, &mut cube, &mut val);
            }
            Cudd_GenFree(gen);
            out.push((format!("{name} cubes"), cubes.join(" ")));
            // Node generator: index (or value) of each node in order.
            let mut node: *mut CNode = std::ptr::null_mut();
            let gen = Cudd_FirstNode(dd, f, &mut node);
            let mut nodes = Vec::new();
            while Cudd_IsGenEmpty(gen) == 0 {
                nodes.push(if Cudd_IsConstant(node) != 0 {
                    format!("c{}", fmt_f(Cudd_V(node)))
                } else {
                    Cudd_NodeReadIndex(node).to_string()
                });
                Cudd_NextNode(gen, &mut node);
            }
            Cudd_GenFree(gen);
            out.push((format!("{name} nodes"), nodes.join(" ")));
            let mut arr = vec![-1 as c_int; N];
            let ok = Cudd_BddToCubeArray(dd, f, arr.as_mut_ptr());
            out.push((format!("{name} BddToCubeArray"), format!("{ok} {arr:?}")));
        }
        // Several functions at once.
        let mut v3 = vec![p[N], cnot(p[N + 1]), p[N + 4]];
        out.push(("SharingSize".into(), Cudd_SharingSize(v3.as_mut_ptr(), 3).to_string()));
        out.push(("SharingSize(0)".into(), Cudd_SharingSize(v3.as_mut_ptr(), 0).to_string()));
        let mut v2 = vec![p[N + 2], p[N + 3]];
        out.push(("VectorSupport".into(), self.take(Cudd_VectorSupport(dd, v2.as_mut_ptr(), 2), false)));
        out.push(("VectorSupportSize".into(), Cudd_VectorSupportSize(dd, v2.as_mut_ptr(), 2).to_string()));
        let mut idx: *mut c_int = std::ptr::null_mut();
        let n = Cudd_VectorSupportIndices(dd, v2.as_mut_ptr(), 2, &mut idx);
        out.push(("VectorSupportIndices".into(), Self::ints(idx, n)));
        let mut ix = r.idx.clone();
        out.push(("IndicesToCube".into(), self.take(Cudd_IndicesToCube(dd, ix.as_mut_ptr(), ix.len() as c_int), false)));
        let (mut c, mut f1, mut g1) = (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        let ok = Cudd_ClassifySupport(dd, p[N], p[N + 2], &mut c, &mut f1, &mut g1);
        let mut cl = vec![ok.to_string()];
        if ok == 1 {
            // The three cubes are returned unreferenced.
            for n in [c, f1, g1] {
                cl.push(self.take(n, false));
            }
        }
        out.push(("ClassifySupport".into(), cl.join(" | ")));
        let mut arr = r.arr.clone();
        let cube = Cudd_CubeArrayToBdd(dd, arr.as_mut_ptr());
        out.push(("CubeArrayToBdd".into(), self.take(cube, false)));
        let mut vars: Vec<*mut CNode> = r.vars.iter().map(|&i| p[i]).collect();
        let mut ph = r.phase.clone();
        let n = vars.len() as c_int;
        out.push(("bddComputeCube".into(), self.take(Cudd_bddComputeCube(dd, vars.as_mut_ptr(), ph.as_mut_ptr(), n), false)));
        out.push((
            "bddComputeCube(NULL)".into(),
            self.take(Cudd_bddComputeCube(dd, vars.as_mut_ptr(), std::ptr::null_mut(), n), false),
        ));
        let mut avars: Vec<*mut CNode> = r
            .vars
            .iter()
            .map(|&i| {
                let v = Cudd_addIthVar(dd, i as c_int);
                ffi::Cudd_Ref(v);
                v
            })
            .collect();
        out.push(("addComputeCube".into(), self.take(Cudd_addComputeCube(dd, avars.as_mut_ptr(), ph.as_mut_ptr(), n), true)));
        for v in avars {
            ffi::Cudd_RecursiveDeref(dd, v);
        }
        out
    }

    unsafe fn random(&mut self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for s in SEEDS {
            ffi::Cudd_Srandom(self.dd, s);
            let v: Vec<String> = (0..40).map(|_| ffi::Cudd_Random(self.dd).to_string()).collect();
            out.push((format!("Srandom({s})"), v.join(" ")));
        }
        out
    }

    unsafe fn checks(&mut self) -> (c_int, c_int) {
        for &n in &self.p {
            ffi::Cudd_RecursiveDeref(self.dd, n);
        }
        self.p.clear();
        (ffi::Cudd_CheckZeroRef(self.dd), ffi::Cudd_DebugCheck(self.dd))
    }
}

impl Drop for CS {
    fn drop(&mut self) {
        // SAFETY: dd came from Cudd_Init and is not used afterwards.
        unsafe { ffi::Cudd_Quit(self.dd) };
    }
}

/* ------------------------------------------------------------------------ */
/* Rust side                                                                */
/* ------------------------------------------------------------------------ */

struct RS {
    dd: DdManager,
    p: Vec<DdNode>,
}

impl RS {
    fn new(r: &Recipe) -> RS {
        let dd = DdManager::init(N as u32, 0, 256, 1 << 14, 0).unwrap();
        let mut s = RS { dd, p: Vec::new() };
        for i in 0..N {
            let v = s.dd.bdd_ith_var(i as i32).unwrap();
            s.dd.ref_(v);
            s.p.push(v);
        }
        for t in &r.bdds {
            let f = s.build(t, 0);
            s.p.push(f);
        }
        for t in &r.adds {
            let f = s.build_add(t, 0);
            s.p.push(f);
        }
        s
    }

    fn build(&mut self, t: &[bool], i: usize) -> DdNode {
        if i == N {
            let one = self.dd.read_one();
            let f = if t[0] { one } else { one.not() };
            self.dd.ref_(f);
            return f;
        }
        let lo: Vec<bool> = (0..t.len() / 2).map(|k| t[2 * k]).collect();
        let hi: Vec<bool> = (0..t.len() / 2).map(|k| t[2 * k + 1]).collect();
        let h = self.build(&hi, i + 1);
        let l = self.build(&lo, i + 1);
        let f = self.dd.bdd_ite(self.p[i], h, l).unwrap();
        self.dd.ref_(f);
        self.dd.recursive_deref(h);
        self.dd.recursive_deref(l);
        f
    }

    fn build_add(&mut self, t: &[f64], i: usize) -> DdNode {
        if i == N {
            let f = self.dd.add_const(t[0]).unwrap();
            self.dd.ref_(f);
            return f;
        }
        let lo: Vec<f64> = (0..t.len() / 2).map(|k| t[2 * k]).collect();
        let hi: Vec<f64> = (0..t.len() / 2).map(|k| t[2 * k + 1]).collect();
        let h = self.build_add(&hi, i + 1);
        let l = self.build_add(&lo, i + 1);
        let v = self.dd.add_ith_var(i as i32).unwrap();
        self.dd.ref_(v);
        let f = self.dd.add_ite(v, h, l).unwrap();
        self.dd.ref_(f);
        for n in [h, l, v] {
            self.dd.recursive_deref(n);
        }
        f
    }

    fn describe(&mut self, n: DdNode, add: bool) -> String {
        let one = self.dd.read_one();
        let mut vals = Vec::new();
        let mut row = vec![0i32; N];
        for a in 0..1usize << N {
            for (i, x) in row.iter_mut().enumerate() {
                *x = ((a >> i) & 1) as i32;
            }
            let leaf = self.dd.eval(n, &row);
            vals.push(if add { fmt_f(self.dd.v(leaf)) } else { ((leaf == one) as u8).to_string() });
        }
        format!("dag {} [{}]", self.dd.dag_size(n), vals.join(" "))
    }

    fn take(&mut self, n: Option<DdNode>, add: bool) -> String {
        let Some(n) = n else {
            return "NULL".into();
        };
        self.dd.ref_(n);
        let s = self.describe(n, add);
        self.dd.recursive_deref(n);
        s
    }

    fn ints(v: &[i32]) -> String {
        format!("{}: {}", v.len(), v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","))
    }

    fn results(&mut self, r: &Recipe) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let p = self.p.clone();
        let fs: Vec<(String, DdNode)> = (0..4)
            .flat_map(|k| [(format!("B{k}"), p[N + k]), (format!("!B{k}"), p[N + k].not())])
            .chain((0..3).map(|k| (format!("A{k}"), p[N + 4 + k])))
            .collect();
        for (name, f) in &fs {
            let f = *f;
            out.push((format!("{name} CountPathsToNonZero"), fmt_f(self.dd.count_paths_to_non_zero(f))));
            out.push((format!("{name} CountLeaves"), self.dd.count_leaves(f).to_string()));
            for nv in r.nvars {
                out.push((format!("{name} CountMinterm({nv})"), fmt_f(self.dd.count_minterm(f, nv))));
                out.push((format!("{name} Density({nv})"), fmt_f(self.dd.density(f, nv))));
            }
            let si = self.dd.support_indices(f);
            out.push((format!("{name} SupportIndices"), Self::ints(&si)));
            let si = self.dd.support_index(f);
            out.push((format!("{name} SupportIndex"), Self::ints(&si)));
            for i in 0..N as i32 {
                out.push((
                    format!("{name} EstimateCofactorSimple({i})"),
                    self.dd.estimate_cofactor_simple(f, i).to_string(),
                ));
            }
            let mut cubes = Vec::new();
            let mut gen = self.dd.first_cube(f).unwrap();
            while gen.is_gen_empty() == 0 {
                let c: String = gen.cube()[..N].iter().map(|&x| char::from(b"01-"[x as usize])).collect();
                cubes.push(format!("{c}:{}", fmt_f(gen.value())));
                self.dd.next_cube(&mut gen);
            }
            self.dd.gen_free(gen);
            out.push((format!("{name} cubes"), cubes.join(" ")));
            let mut nodes = Vec::new();
            let mut gen = self.dd.first_node(f).unwrap();
            while gen.is_gen_empty() == 0 {
                let node = gen.node();
                nodes.push(if self.dd.is_constant(node) != 0 {
                    format!("c{}", fmt_f(self.dd.v(node)))
                } else {
                    self.dd.node_read_index(node).to_string()
                });
                self.dd.next_node(&mut gen);
            }
            self.dd.gen_free(gen);
            out.push((format!("{name} nodes"), nodes.join(" ")));
            let mut arr = vec![-1i32; N];
            let ok = self.dd.bdd_to_cube_array(f, &mut arr);
            out.push((format!("{name} BddToCubeArray"), format!("{ok} {arr:?}")));
        }
        let v3 = [p[N], p[N + 1].not(), p[N + 4]];
        out.push(("SharingSize".into(), self.dd.sharing_size(&v3).to_string()));
        out.push(("SharingSize(0)".into(), self.dd.sharing_size(&v3[..0]).to_string()));
        let v2 = [p[N + 2], p[N + 3]];
        let vs = self.dd.vector_support(&v2);
        out.push(("VectorSupport".into(), self.take(vs, false)));
        out.push(("VectorSupportSize".into(), self.dd.vector_support_size(&v2).to_string()));
        let vi = self.dd.vector_support_indices(&v2);
        out.push(("VectorSupportIndices".into(), Self::ints(&vi)));
        let c = self.dd.indices_to_cube(&r.idx);
        out.push(("IndicesToCube".into(), self.take(c, false)));
        let cl = match self.dd.classify_support(p[N], p[N + 2]) {
            None => "0".to_string(),
            Some((c, f1, g1)) => {
                let mut cl = vec!["1".to_string()];
                for n in [c, f1, g1] {
                    cl.push(self.take(Some(n), false));
                }
                cl.join(" | ")
            }
        };
        out.push(("ClassifySupport".into(), cl));
        let cube = self.dd.cube_array_to_bdd(&r.arr);
        out.push(("CubeArrayToBdd".into(), self.take(cube, false)));
        let vars: Vec<DdNode> = r.vars.iter().map(|&i| p[i]).collect();
        let n = vars.len() as i32;
        let c = self.dd.bdd_compute_cube(&vars, Some(&r.phase), n);
        out.push(("bddComputeCube".into(), self.take(c, false)));
        let c = self.dd.bdd_compute_cube(&vars, None, n);
        out.push(("bddComputeCube(NULL)".into(), self.take(c, false)));
        let avars: Vec<DdNode> = r
            .vars
            .iter()
            .map(|&i| {
                let v = self.dd.add_ith_var(i as i32).unwrap();
                self.dd.ref_(v);
                v
            })
            .collect();
        let c = self.dd.add_compute_cube(&avars, Some(&r.phase), n);
        out.push(("addComputeCube".into(), self.take(c, true)));
        for v in avars {
            self.dd.recursive_deref(v);
        }
        out
    }

    fn random(&mut self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for s in SEEDS {
            self.dd.srandom(s);
            let v: Vec<String> = (0..40).map(|_| self.dd.random().to_string()).collect();
            out.push((format!("Srandom({s})"), v.join(" ")));
        }
        out
    }

    fn checks(&mut self) -> (i32, i32) {
        for n in std::mem::take(&mut self.p) {
            self.dd.recursive_deref(n);
        }
        (self.dd.check_zero_ref(), self.dd.debug_check())
    }
}

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(default)
}

fn compare(ctx: &str, c: &[(String, String)], r: &[(String, String)]) -> usize {
    assert_eq!(c.len(), r.len(), "{ctx}: number of results");
    for ((cl, cv), (rl, rv)) in c.iter().zip(r) {
        assert_eq!(cl, rl, "{ctx}: labels");
        assert_eq!(cv, rv, "{ctx}: {cl}");
    }
    c.len()
}

#[test]
fn audit7_util_functions_match_c() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1).max(1);
    let mut compared = 0;
    for case in 0..(40 * scale) {
        let seed = 0xa7a7_0000 + case + salt * 1_000_003;
        let r = recipe(seed);
        // SAFETY: the C manager is used only through this CS.
        let mut c = unsafe { CS::new(&r) };
        let mut rs = RS::new(&r);
        let ctx = format!("seed {seed:#x}");
        let cr = unsafe { c.results(&r) };
        let rr = rs.results(&r);
        compared += compare(&ctx, &cr, &rr);
        let cc = unsafe { c.checks() };
        assert_eq!(cc, rs.checks(), "{ctx}: CheckZeroRef / DebugCheck");
        assert_eq!(cc, (0, 0), "{ctx}: references left after release");
    }
    println!("util functions: {compared} results compared");
}

#[test]
fn audit7_srandom_extreme_seeds_match_c() {
    let r = recipe(1);
    // SAFETY: as above.
    let mut c = unsafe { CS::new(&r) };
    let mut rs = RS::new(&r);
    let cr = unsafe { c.random() };
    let rr = rs.random();
    compare("Srandom", &cr, &rr);
}

/* ------------------------------------------------------------------------ */
/* Out of nodes at every allocation                                         */
/* ------------------------------------------------------------------------ */

/// Node-producing cuddUtil.c operations for the fault sweep.
#[derive(Clone, Copy, Debug)]
enum FOp {
    VectorSupport,
    ClassifySupport,
    IndicesToCube,
    CubeArrayToBdd,
    BddComputeCube,
    AddComputeCube,
    PickOneMinterm(usize),
    PickArbitraryMinterms(usize, i32),
    SubsetWithMaskVars(usize),
}

/// Not `Cudd_SubsetWithMaskVars`: it uses the results of `Cudd_Support`
/// (cuddUtil.c:1701-1702) and `Cudd_Cofactor` (:1718-1726) without a NULL
/// check, so C dereferences NULL when an allocation fails (segfault seen);
/// the port returns `None` (`?`).
const FOPS: [FOp; 10] = [
    FOp::VectorSupport,
    FOp::ClassifySupport,
    FOp::IndicesToCube,
    FOp::CubeArrayToBdd,
    FOp::BddComputeCube,
    FOp::AddComputeCube,
    FOp::PickOneMinterm(0),
    FOp::PickOneMinterm(2),
    FOp::PickArbitraryMinterms(1, 5),
    FOp::PickArbitraryMinterms(0, 3),
];

impl CS {
    /// Runs `op`; describes and releases its result(s).
    unsafe fn fop(&mut self, op: FOp, r: &Recipe) -> String {
        let dd = self.dd;
        let p = self.p.clone();
        let mut all: Vec<*mut CNode> = p[..N].to_vec();
        match op {
            FOp::VectorSupport => {
                let mut v = vec![p[N + 2], p[N + 3], p[N + 4]];
                self.take(Cudd_VectorSupport(dd, v.as_mut_ptr(), 3), false)
            }
            FOp::ClassifySupport => {
                let (mut c, mut f1, mut g1) = (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
                let ok = Cudd_ClassifySupport(dd, p[N], p[N + 5], &mut c, &mut f1, &mut g1);
                if ok == 0 {
                    return "0".into();
                }
                [c, f1, g1].iter().map(|&n| self.take(n, false)).collect::<Vec<_>>().join(" | ")
            }
            FOp::IndicesToCube => {
                let mut ix: Vec<c_int> = (0..N as c_int).rev().chain(r.idx.iter().copied()).collect();
                self.take(Cudd_IndicesToCube(dd, ix.as_mut_ptr(), ix.len() as c_int), false)
            }
            FOp::CubeArrayToBdd => {
                let mut a: Vec<c_int> = r.arr.iter().map(|&x| if x == 2 { 1 } else { x }).collect();
                self.take(Cudd_CubeArrayToBdd(dd, a.as_mut_ptr()), false)
            }
            FOp::BddComputeCube => {
                let mut ph: Vec<c_int> = (0..N as c_int).map(|i| i & 1).collect();
                self.take(Cudd_bddComputeCube(dd, all.as_mut_ptr(), ph.as_mut_ptr(), N as c_int), false)
            }
            FOp::AddComputeCube => {
                let mut av: Vec<*mut CNode> = (0..N).map(|i| p[N + 7 + i]).collect();
                let mut ph: Vec<c_int> = (0..N as c_int).map(|i| (i + 1) & 1).collect();
                self.take(Cudd_addComputeCube(dd, av.as_mut_ptr(), ph.as_mut_ptr(), N as c_int), true)
            }
            FOp::PickOneMinterm(k) => {
                ffi::Cudd_Srandom(dd, 7);
                self.take(Cudd_bddPickOneMinterm(dd, p[N + k], all.as_mut_ptr(), N as c_int), false)
            }
            FOp::PickArbitraryMinterms(k, m) => {
                ffi::Cudd_Srandom(dd, 11);
                let v = Cudd_bddPickArbitraryMinterms(dd, p[N + k], all.as_mut_ptr(), N as c_int, m);
                if v.is_null() {
                    return "NULL".into();
                }
                let mut out = Vec::new();
                for i in 0..m as usize {
                    // Returned unreferenced (cuddDeref before the return).
                    out.push(self.take(*v.add(i), false));
                }
                free(v as *mut c_void);
                out.join(" | ")
            }
            FOp::SubsetWithMaskVars(k) => {
                ffi::Cudd_Srandom(dd, 13);
                let mut m: Vec<*mut CNode> = p[..3].to_vec();
                self.take(Cudd_SubsetWithMaskVars(dd, p[N + k], all.as_mut_ptr(), N as c_int, m.as_mut_ptr(), 3), false)
            }
        }
    }

    /// Adds the N ADD projection functions to the pool (positions N+7..).
    unsafe fn add_vars(&mut self) {
        for i in 0..N {
            let v = Cudd_addIthVar(self.dd, i as c_int);
            ffi::Cudd_Ref(v);
            self.p.push(v);
        }
    }
}

impl RS {
    fn fop(&mut self, op: FOp, r: &Recipe) -> String {
        let p = self.p.clone();
        let all: Vec<DdNode> = p[..N].to_vec();
        match op {
            FOp::VectorSupport => {
                let v = self.dd.vector_support(&[p[N + 2], p[N + 3], p[N + 4]]);
                self.take(v, false)
            }
            FOp::ClassifySupport => match self.dd.classify_support(p[N], p[N + 5]) {
                None => "0".into(),
                Some((c, f1, g1)) => {
                    [c, f1, g1].iter().map(|&n| self.take(Some(n), false)).collect::<Vec<_>>().join(" | ")
                }
            },
            FOp::IndicesToCube => {
                let ix: Vec<i32> = (0..N as i32).rev().chain(r.idx.iter().copied()).collect();
                let c = self.dd.indices_to_cube(&ix);
                self.take(c, false)
            }
            FOp::CubeArrayToBdd => {
                let a: Vec<i32> = r.arr.iter().map(|&x| if x == 2 { 1 } else { x }).collect();
                let c = self.dd.cube_array_to_bdd(&a);
                self.take(c, false)
            }
            FOp::BddComputeCube => {
                let ph: Vec<i32> = (0..N as i32).map(|i| i & 1).collect();
                let c = self.dd.bdd_compute_cube(&all, Some(&ph), N as i32);
                self.take(c, false)
            }
            FOp::AddComputeCube => {
                let av: Vec<DdNode> = (0..N).map(|i| p[N + 7 + i]).collect();
                let ph: Vec<i32> = (0..N as i32).map(|i| (i + 1) & 1).collect();
                let c = self.dd.add_compute_cube(&av, Some(&ph), N as i32);
                self.take(c, true)
            }
            FOp::PickOneMinterm(k) => {
                self.dd.srandom(7);
                let c = self.dd.bdd_pick_one_minterm(p[N + k], &all, N as i32);
                self.take(c, false)
            }
            FOp::PickArbitraryMinterms(k, m) => {
                self.dd.srandom(11);
                match self.dd.bdd_pick_arbitrary_minterms(p[N + k], &all, N as i32, m) {
                    None => "NULL".into(),
                    Some(v) => {
                        let mut out = Vec::new();
                        for n in v {
                            out.push(self.take(Some(n), false));
                        }
                        out.join(" | ")
                    }
                }
            }
            FOp::SubsetWithMaskVars(k) => {
                self.dd.srandom(13);
                let c = self.dd.subset_with_mask_vars(p[N + k], &all, N as i32, &p[..3], 3);
                self.take(c, false)
            }
        }
    }

    fn add_vars(&mut self) {
        for i in 0..N {
            let v = self.dd.add_ith_var(i as i32).unwrap();
            self.dd.ref_(v);
            self.p.push(v);
        }
    }
}

/// One case: fresh managers, free list cut after `keep` nodes and maxLive 0.
/// Returns whether the operation failed.
fn fault_case(op: FOp, r: &Recipe, keep: usize, ctx: &str) -> bool {
    // SAFETY: the C manager is used only through this CS.
    let mut c = unsafe { CS::new(r) };
    let mut rs = RS::new(r);
    unsafe { c.add_vars() };
    rs.add_vars();
    let (cmax, rmax) = (unsafe { Cudd_ReadMaxLive(c.dd) }, rs.dd.read_max_live());
    unsafe {
        fault_truncate_free_list(c.dd, keep);
        Cudd_SetMaxLive(c.dd, 0);
    }
    rs.dd.fault_truncate_free_list(keep);
    rs.dd.set_max_live(0);
    let ct = unsafe { c.fop(op, r) };
    let rt = rs.fop(op, r);
    assert_eq!(ct, rt, "{ctx}: result under the limit");
    let cerr = unsafe { ffi::Cudd_ReadErrorCode(c.dd) };
    let rerr = rs.dd.read_error_code() as i32;
    assert_eq!(cerr, rerr, "{ctx}: error code");
    let failed = ct.contains("NULL") || ct == "0";
    if failed {
        assert_eq!(rerr, CuddErrorType::TooManyNodes as i32, "{ctx}: error code of a failure");
    }
    assert_eq!(unsafe { ffi::Cudd_ReadKeys(c.dd) }, rs.dd.read_keys(), "{ctx}: keys");
    assert_eq!(unsafe { ffi::Cudd_ReadDead(c.dd) }, rs.dd.read_dead(), "{ctx}: dead");
    unsafe {
        Cudd_SetMaxLive(c.dd, cmax);
        Cudd_ClearErrorCode(c.dd);
    }
    rs.dd.set_max_live(rmax);
    rs.dd.clear_error_code();
    let ct = unsafe { c.fop(op, r) };
    let rt = rs.fop(op, r);
    assert_eq!(ct, rt, "{ctx}: result without the limit");
    assert!(!rt.contains("NULL"), "{ctx}: fails without a limit");
    let cc = unsafe { c.checks() };
    let ck = unsafe { Cudd_CheckKeys(c.dd) };
    let rc = rs.checks();
    let rk = rs.dd.check_keys();
    assert_eq!((cc, ck), (rc, rk), "{ctx}: CheckZeroRef / DebugCheck / CheckKeys C vs Rust");
    assert_eq!(cc.0, 0, "{ctx}: references left after the failure");
    if cc.1 != 0 || ck != 0 {
        // CD-003: a failed cuddUniqueConst (Cudd_CountMinterm stores its
        // counts as constants, e.g. inside Cudd_bddPickArbitraryMinterms)
        // leaves the constant key count one too high; the port keeps it.
        println!("{ctx}: C and Rust both report DebugCheck {} CheckKeys {ck} (CD-003)", cc.1);
    }
    failed
}

#[test]
fn audit7_util_out_of_nodes_at_every_allocation() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1).max(1);
    let mut total = 0;
    let mut never = Vec::new();
    for case in 0..(3 * scale) {
        let seed = 0xa7fa_0000 + case + salt * 1_000_003;
        let r = recipe(seed);
        for op in FOPS {
            let mut keep = 0;
            let mut failures = 0;
            loop {
                let ctx = format!("seed {seed:#x} {op:?} keep {keep}");
                total += 1;
                if !fault_case(op, &r, keep, &ctx) {
                    break;
                }
                failures += 1;
                keep += 1;
                assert!(keep < 2000, "{ctx}: still failing");
            }
            if failures == 0 {
                never.push(format!("{op:?}"));
            }
        }
    }
    println!("util fault sweep: {total} cases; never failed: {never:?}");
}

/// `Cudd_SubsetWithMaskVars` under allocation failure, Rust only (C
/// dereferences NULL there, see `FOPS`): the port fails cleanly, leaves no
/// references behind, and succeeds once the limit is lifted with the C
/// result.
#[test]
fn audit7_subset_with_mask_vars_out_of_nodes_rust_only() {
    let mut cases = 0;
    for case in 0..3u64 {
        let seed = 0xa7fb_0000 + case;
        let r = recipe(seed);
        // Reference result from C without a limit.
        let expected = {
            // SAFETY: the C manager is used only through this CS.
            let mut c = unsafe { CS::new(&r) };
            unsafe { c.add_vars() };
            unsafe { c.fop(FOp::SubsetWithMaskVars(3), &r) }
        };
        let mut keep = 0;
        loop {
            let ctx = format!("seed {seed:#x} keep {keep}");
            let mut rs = RS::new(&r);
            rs.add_vars();
            let rmax = rs.dd.read_max_live();
            rs.dd.fault_truncate_free_list(keep);
            rs.dd.set_max_live(0);
            let rt = rs.fop(FOp::SubsetWithMaskVars(3), &r);
            let failed = rt.contains("NULL");
            if failed {
                assert_eq!(rs.dd.read_error_code(), CuddErrorType::TooManyNodes, "{ctx}: error code");
            } else {
                assert_eq!(rt, expected, "{ctx}: result under the limit");
            }
            rs.dd.set_max_live(rmax);
            rs.dd.clear_error_code();
            let rt = rs.fop(FOp::SubsetWithMaskVars(3), &r);
            assert_eq!(rt, expected, "{ctx}: result without the limit");
            assert_eq!(rs.checks().0, 0, "{ctx}: references left after the failure");
            cases += 1;
            if !failed {
                break;
            }
            keep += 1;
            assert!(keep < 2000, "{ctx}: still failing");
        }
    }
    println!("SubsetWithMaskVars (Rust only): {cases} cases");
}
