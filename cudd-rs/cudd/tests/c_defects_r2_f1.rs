//! Pinning tests for the round-2 C defect candidates CD-122 to CD-128 (see
//! `C_DEFECTS_R2.md`): what the port does where C has the defect. The C side is
//! reproduced by `c_defects/repro/cd12[2-8]_*.c`.

use cudd::cudd::apa::{apa_print_exponential, apa_set_to_literal, new_apa_number};
use cudd::dddmp::*;
use cudd::{CuddReorderingType as R, DdManager, DdNode};

fn mgr(n: u32) -> DdManager {
    DdManager::init(n, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap()
}

/// CD-122: C writes `invconvertids[-1]` (heap underflow). The port panics on the
/// index instead of corrupting memory (defined behaviour for C UB).
#[test]
#[should_panic(expected = "index out of bounds")]
fn cd122_matchpermids_into_smaller_manager_panics() {
    let mut dd = mgr(4);
    let f = dd.bdd_ith_var(3).unwrap();
    let mut buf: Vec<u8> = Vec::new();
    let r = cudd_bdd_store(&mut dd, Some("f"), f, None, None, DDDMP_MODE_TEXT, DDDMP_VARIDS, None, Some(&mut buf));
    assert_eq!(r, DDDMP_SUCCESS);
    let mut d2 = mgr(2);
    let mut file = DddmpFile::from_bytes(buf);
    let _ = cudd_bdd_load(&mut d2, DDDMP_VAR_MATCHPERMIDS, None, None, None, DDDMP_MODE_TEXT, None, Some(&mut file));
}

/// CD-123: C writes past `pathLengthArray[numVars + 1]`. The port panics on the
/// index (defined behaviour for C UB).
#[test]
#[should_panic(expected = "index out of bounds")]
fn cd123_short_paths_num_vars_below_path_length_panics() {
    let mut dd = mgr(8);
    let mut f = dd.read_one();
    dd.ref_(f);
    for i in (0..8).rev() {
        let x = dd.bdd_ith_var(i).unwrap();
        let t = dd.bdd_and(f, x).unwrap();
        dd.ref_(t);
        dd.recursive_deref(f);
        f = t;
    }
    let _ = dd.subset_short_paths(f, 2, 4, 0);
}

/// CD-124 (b): C overflows its clause buffer on a clause with repeated literals.
/// The port grows the buffer and reads the clause (x0).
#[test]
fn cd124_cnf_clause_with_repeated_literals_loads() {
    let text = "c .ver DDDMP-2.0\nc .nnodes 1\nc .nvars 1\nc .nsuppvars 1\nc .ids 0\nc .permids 0\n\
                c .cnfids 1\nc .nroots 1\nc .rootids 1\nc .nAddedCnfVar 0\np cnf 1 1\n1 1 1 1 1 0\n";
    let mut dd = mgr(1);
    let mut file = DddmpFile::from_bytes(text.as_bytes().to_vec());
    let (r, roots, n) = cudd_bdd_load_cnf(&mut dd, DDDMP_VAR_MATCHIDS, None, None, None, 1, None, Some(&mut file));
    assert_eq!(r, DDDMP_SUCCESS);
    assert_eq!(n, 1);
    let x0 = dd.bdd_ith_var(0).unwrap();
    assert_eq!(roots.unwrap()[0], x0);
}

/// CD-125: C leaves `dd->hooks` uninitialised; the port starts with no hook.
#[test]
fn cd125_fresh_manager_has_no_application_hook() {
    let mut dd = mgr(2);
    assert!(dd.read_application_hook().is_none());
}

fn solve_eqn_leaks(autodyn: bool) -> i32 {
    let mut dd = DdManager::init(12, 0, 256, 1 << 10, 0).unwrap();
    let x: Vec<DdNode> = (0..12).map(|i| dd.bdd_ith_var(i).unwrap()).collect();
    if autodyn {
        dd.autodyn_enable(R::Sift);
    }
    let mut s: u64 = 6;
    for _ in 0..60 {
        if autodyn {
            dd.set_next_reordering(1);
        }
        let mut f = dd.read_one();
        dd.ref_(f);
        for _ in 0..8 {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let a = dd.bdd_xor(x[((s >> 33) % 12) as usize], x[((s >> 40) % 12) as usize]).unwrap();
            dd.ref_(a);
            let b = if (s >> 60) & 1 == 1 { dd.bdd_or(f, a).unwrap() } else { dd.bdd_and(f, a.not()).unwrap() };
            dd.ref_(b);
            dd.recursive_deref(a);
            dd.recursive_deref(f);
            f = b;
        }
        let mut y = dd.read_one();
        dd.ref_(y);
        for xi in &x[6..12] {
            let t = dd.bdd_and(y, *xi).unwrap();
            dd.ref_(t);
            dd.recursive_deref(y);
            y = t;
        }
        let mut g = vec![DdNode::default(); 6];
        let (c, _yindex) = dd.solve_eqn(f, y, &mut g, 6);
        let c = c.expect("SolveEqn returned NULL");
        dd.ref_(c);
        dd.recursive_deref(c);
        for gi in &g {
            dd.recursive_deref(*gi);
        }
        dd.recursive_deref(y);
        dd.recursive_deref(f);
    }
    if autodyn {
        dd.autodyn_disable();
    }
    dd.check_zero_ref()
}

/// CD-126: kept faithful. C leaves 70 nodes referenced in this scenario
/// (`cd126_solveeqn_leak_reorder.c`); the port leaks the same number.
#[test]
fn cd126_solve_eqn_under_autodyn_leaks_like_c() {
    assert_eq!(solve_eqn_leaks(false), 0);
    assert_eq!(solve_eqn_leaks(true), 70);
}

/// CD-127 (a): C passes the NULL of `Cudd_Cofactor(f, 0)` to `cuddRef`. The port
/// returns `None`.
#[test]
fn cd127_subset_with_mask_vars_constant_mask_is_none() {
    let mut dd = mgr(3);
    let x: Vec<DdNode> = (0..3).map(|i| dd.bdd_ith_var(i).unwrap()).collect();
    let f = dd.bdd_or(x[0], x[1]).unwrap();
    dd.ref_(f);
    let one = dd.read_one();
    assert!(dd.subset_with_mask_vars(f, &x, 3, &[one], 1).is_none());
}

/// CD-128: kept faithful. 9999999 rounds up past its first digit and both C and the
/// port print only the exponent.
#[test]
fn cd128_apa_exponential_carry_like_c() {
    let mut a = new_apa_number(1);
    apa_set_to_literal(1, &mut a, 9999999);
    for p in 1..=6 {
        let mut out: Vec<u8> = Vec::new();
        assert_eq!(apa_print_exponential(&mut out, 1, &a, p), 1);
        assert_eq!(String::from_utf8(out).unwrap(), "e+06", "precision {}", p);
    }
}

/// CD-124 (a): a header `.mode` byte other than `A`/`B` makes C skip the node
/// section and `cuddRef` a NULL root (SIGSEGV). The port fails the load.
#[test]
fn cd124_unknown_mode_byte_fails_the_load() {
    let mut dd = mgr(4);
    let x0 = dd.bdd_ith_var(0).unwrap();
    let x2 = dd.bdd_ith_var(2).unwrap();
    let f = dd.bdd_and(x0, x2).unwrap();
    dd.ref_(f);
    let mut buf: Vec<u8> = Vec::new();
    let r = cudd_bdd_store(&mut dd, Some("f"), f, None, None, DDDMP_MODE_TEXT, DDDMP_VARIDS, None, Some(&mut buf));
    assert_eq!(r, DDDMP_SUCCESS);
    for byte in [b'X', 0xC1u8] {
        let mut text = buf.clone();
        let pos = text.windows(7).position(|w| w == b".mode A").unwrap();
        text[pos + 6] = byte;
        let mut d2 = mgr(4);
        let mut file = DddmpFile::from_bytes(text);
        let g = cudd_bdd_load(&mut d2, DDDMP_VAR_MATCHIDS, None, None, None, DDDMP_MODE_DEFAULT, None, Some(&mut file));
        assert!(g.is_none(), "mode byte {:#x}", byte);
    }
}
