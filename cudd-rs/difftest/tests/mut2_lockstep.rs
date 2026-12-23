//! V-mut2: lockstep tests (C library against the port) for gaps found by the
//! second mutation study (`verif/MUTATION_REPORT.md`, "Round 2").
//! Each test names the surviving mutant(s) it kills.

use cudd::DdManager;
use difftest::ffi::{self, DdManager as CMgr, DdNode as CNode};
use std::os::raw::{c_double, c_int};

extern "C" {
    fn Cudd_zddIthVar(dd: *mut CMgr, i: c_int) -> *mut CNode;
    fn Cudd_zddUnion(dd: *mut CMgr, p: *mut CNode, q: *mut CNode) -> *mut CNode;
    fn Cudd_zddChange(dd: *mut CMgr, p: *mut CNode, var: c_int) -> *mut CNode;
    fn Cudd_RecursiveDerefZdd(dd: *mut CMgr, n: *mut CNode);
    fn Cudd_ExpectedUsedSlots(dd: *mut CMgr) -> c_double;
    fn Cudd_ReadUsedSlots(dd: *mut CMgr) -> c_double;
    fn Cudd_ReadZddSize(dd: *mut CMgr) -> c_int;
    fn Cudd_addConst(dd: *mut CMgr, c: c_double) -> *mut CNode;
}

/// Deterministic (a, b) pairs for the ZDD workload.
fn pairs(nz: i32, steps: usize) -> Vec<(i32, i32)> {
    let mut x: u64 = 0x2545_f491_4f6c_dd1d ^ nz as u64;
    (0..steps)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            ((x % nz as u64) as i32, ((x >> 20) % nz as u64) as i32)
        })
        .collect()
}

/// (keys, expected used slots) after every step. `Cudd_ReadUsedSlots` is
/// not compared: which slots are occupied depends on node addresses in C.
type Trace = Vec<(u32, u64)>;

fn run_c(nvars: u32, nz: i32, steps: &[(i32, i32)]) -> Trace {
    let mut out = Vec::new();
    // SAFETY: plain C calls on a manager created and freed here; every
    // intermediate result is referenced before the next call.
    unsafe {
        let dd = ffi::Cudd_Init(nvars, nz as u32, 256, 1024, 0);
        let mut f = Cudd_zddIthVar(dd, 0);
        ffi::Cudd_Ref(f);
        for &(a, b) in steps {
            let v = Cudd_zddIthVar(dd, a);
            ffi::Cudd_Ref(v);
            let c = Cudd_zddChange(dd, v, b);
            ffi::Cudd_Ref(c);
            Cudd_RecursiveDerefZdd(dd, v);
            let g = Cudd_zddUnion(dd, f, c);
            ffi::Cudd_Ref(g);
            Cudd_RecursiveDerefZdd(dd, c);
            Cudd_RecursiveDerefZdd(dd, f);
            f = g;
            out.push((
                ffi::Cudd_ReadKeys(dd),
                Cudd_ExpectedUsedSlots(dd).to_bits(),
            ));
            let used = Cudd_ReadUsedSlots(dd);
            assert!((0.0..=1.0).contains(&used));
        }
        Cudd_RecursiveDerefZdd(dd, f);
        ffi::Cudd_Quit(dd);
    }
    out
}

fn run_rust(nvars: u32, nz: i32, steps: &[(i32, i32)]) -> Trace {
    let mut out = Vec::new();
    let mut dd = DdManager::init(nvars, nz as u32, 256, 1024, 0).unwrap();
    let mut f = dd.zdd_ith_var(0).unwrap();
    dd.ref_(f);
    for &(a, b) in steps {
        let v = dd.zdd_ith_var(a).unwrap();
        dd.ref_(v);
        let c = dd.zdd_change(v, b).unwrap();
        dd.ref_(c);
        dd.recursive_deref_zdd(v);
        let g = dd.zdd_union(f, c).unwrap();
        dd.ref_(g);
        dd.recursive_deref_zdd(c);
        dd.recursive_deref_zdd(f);
        f = g;
        out.push((dd.read_keys(), dd.expected_used_slots().to_bits()));
        assert!((0.0..=1.0).contains(&dd.read_used_slots()));
    }
    dd.recursive_deref_zdd(f);
    assert_eq!(dd.check_zero_ref(), 0);
    out
}

/// N030 (`Cudd_ExpectedUsedSlots`, `+=` -> `*=` in the ZDD-subtable loop):
/// the expected fraction of used unique-table slots must equal C's bit for
/// bit when the manager has ZDD variables (the BDD-only lockstep
/// suites always have `sizeZ == 0`, so the ZDD loop never ran).
#[test]
fn expected_used_slots_with_zdd_variables_matches_c() {
    for (nvars, nz, n) in [(0u32, 6, 40usize), (4, 9, 80), (2, 12, 150)] {
        let steps = pairs(nz, n);
        let c = run_c(nvars, nz, &steps);
        let r = run_rust(nvars, nz, &steps);
        for (k, (cs, rs)) in c.iter().zip(&r).enumerate() {
            assert_eq!(
                cs, rs,
                "nvars {} nz {} step {}: (keys, ExpectedUsedSlots) C {:?} Rust {:?} ({} / {})",
                nvars, nz, k, cs, rs, f64::from_bits(cs.1), f64::from_bits(rs.1)
            );
        }
    }
}

/// N198 (`Cudd_zddChange` index bound): for the indices at and around the
/// reserved `CUDD_MAXINDEX - 1`, C and the port agree on NULL vs. a result,
/// and neither creates ZDD variables for a rejected index.
#[test]
fn zdd_change_index_bound_matches_c() {
    let max = cudd::CUDD_MAXINDEX;
    for var in [max - 1, max, u32::MAX, 3, 0] {
        // SAFETY: plain C calls on a manager created and freed here.
        let c = unsafe {
            let dd = ffi::Cudd_Init(0, 4, 256, 1024, 0);
            let one = Cudd_zddIthVar(dd, 0);
            ffi::Cudd_Ref(one);
            let r = Cudd_zddChange(dd, one, var as c_int);
            let out = (r.is_null(), Cudd_ReadZddSize(dd));
            Cudd_RecursiveDerefZdd(dd, one);
            ffi::Cudd_Quit(dd);
            out
        };
        let mut dd = DdManager::init(0, 4, 256, 1024, 0).unwrap();
        let one = dd.zdd_ith_var(0).unwrap();
        dd.ref_(one);
        let r = dd.zdd_change(one, var as i32);
        let rs = (r.is_none(), dd.read_zdd_size());
        assert_eq!(c, rs, "zddChange index {}: (NULL, zdd size) C {:?} Rust {:?}", var, c, rs);
    }
}

/// N024 (`cuddUniqueConst`, `dead > minDead || 10 * constants.dead > 9 *
/// constants.keys` -> `&&`): when the constant table is full, C collects
/// garbage if either condition holds and enlarges the table otherwise. The
/// first run has many dead constants in all, but fewer than 90% of the
/// table; the second has only live constants. Slots, keys, dead nodes and
/// the number of collections must match C after every step.
#[test]
fn constant_table_growth_matches_c() {
    // `keep(k)`: does the caller keep constant number k alive?
    let runs: [(&str, fn(usize) -> bool); 3] =
        [("mostly dead", |k| k % 4 == 0), ("all live", |_| true), ("nearly all dead", |k| k % 64 == 0)];
    const STEPS: usize = 6000;
    for (what, keep) in runs {
        // SAFETY: plain C calls on a manager created and freed here.
        let c: Vec<_> = unsafe {
            let dd = ffi::Cudd_Init(2, 0, 256, 1024, 0);
            let mut out = Vec::new();
            let mut live = Vec::new();
            for k in 0..STEPS {
                let n = Cudd_addConst(dd, 10.0 + k as f64);
                ffi::Cudd_Ref(n);
                if keep(k) {
                    live.push(n);
                } else {
                    ffi::Cudd_RecursiveDeref(dd, n);
                }
                out.push((
                    ffi::Cudd_ReadSlots(dd),
                    ffi::Cudd_ReadKeys(dd),
                    ffi::Cudd_ReadDead(dd),
                    ffi::Cudd_ReadGarbageCollections(dd),
                ));
            }
            for n in live {
                ffi::Cudd_RecursiveDeref(dd, n);
            }
            ffi::Cudd_Quit(dd);
            out
        };
        let mut dd = DdManager::init(2, 0, 256, 1024, 0).unwrap();
        for (k, want) in c.iter().enumerate() {
            let n = dd.add_const(10.0 + k as f64).unwrap();
            dd.ref_(n);
            if !keep(k) {
                dd.recursive_deref(n);
            }
            let got = (dd.read_slots(), dd.read_keys(), dd.read_dead(), dd.read_garbage_collections());
            assert_eq!(*want, got, "{}, constant {}: (slots, keys, dead, collections) C vs Rust", what, k);
        }
    }
}
