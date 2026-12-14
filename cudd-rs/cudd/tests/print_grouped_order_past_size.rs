//! `Cudd_PrintGroupedOrder` with a group tree that reaches past the existing
//! levels (V-cov, C_DEFECTS CD-072). C reads `invperm` out of bounds there and
//! prints garbage; the port prints the level itself for such levels (the
//! "position == index" convention for variables that do not exist yet) and
//! must not panic. Levels that exist print as in C.

use cudd::cudd::api::print_grouped_order;
use cudd::{CuddReorderingType, DdManager};

fn grouped(dd: &mut DdManager, what: &str) -> String {
    let buf = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    struct W(std::rc::Rc<std::cell::RefCell<Vec<u8>>>);
    impl std::io::Write for W {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.borrow_mut().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let old = dd.set_stdout(Box::new(W(buf.clone())));
    assert_eq!(print_grouped_order(dd, what, 0), 1);
    dd.set_stdout(old);
    let s = String::from_utf8(buf.borrow().clone()).unwrap();
    s
}

/// A group made before its variables (`Cudd_MakeTreeNode(dd, 1, 4)` with 3
/// variables): levels 3 and 4 do not exist.
#[test]
fn group_past_size_prints_levels() {
    let mut dd = DdManager::init(3, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    assert!(dd.make_tree_node(1, 4, cudd::mtr::MTR_DEFAULT).is_some());
    assert_eq!(grouped(&mut dd, "BDD"), "(0,(1,2,3,4))\n");
}

/// `bddFixTree` (after `cuddBddAlignToZdd`) recomputes the root's `low` from
/// `perm[root->index]` too, so the root can start below level 0 and span
/// past `size`. Search a few seeds for that state and print it.
#[test]
fn root_moved_by_bdd_fix_tree_prints_without_panic() {
    let mut moved = 0;
    for seed in 1..200u64 {
        let n = 6;
        let mut st = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut rnd = |k: u64| {
            st ^= st << 13;
            st ^= st >> 7;
            st ^= st << 17;
            (st % k) as i32
        };
        let mut dd = DdManager::init(n, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
        let mut f = dd.read_logic_zero();
        dd.ref_(f);
        for _ in 0..4 {
            let a = dd.bdd_ith_var(rnd(n as u64)).unwrap();
            let b = dd.bdd_ith_var(rnd(n as u64)).unwrap();
            let t = dd.bdd_and(a, b.not()).unwrap();
            dd.ref_(t);
            let g = dd.bdd_or(f, t).unwrap();
            dd.ref_(g);
            dd.recursive_deref(t);
            dd.recursive_deref(f);
            f = g;
        }
        assert!(dd.make_tree_node(2, 2, cudd::mtr::MTR_DEFAULT).is_some());
        assert_eq!(dd.zdd_vars_from_bdd_vars(1), 1);
        let z = dd.zdd_port_from_bdd(f).unwrap();
        dd.ref_(z);
        dd.bdd_realign_enable();
        assert_eq!(dd.zdd_reduce_heap(CuddReorderingType::Sift, 0), 1);
        let root = dd.read_tree().unwrap();
        let (low, size) = (dd.mtr()[root].low, dd.mtr()[root].size);
        let text = grouped(&mut dd, "BDD");
        if low > 0 {
            moved += 1;
            // Existing levels map through invperm, the rest print as levels.
            let digits: Vec<i32> = text
                .split(|c: char| !c.is_ascii_digit())
                .filter(|t| !t.is_empty())
                .map(|t| t.parse().unwrap())
                .collect();
            let expect: Vec<i32> =
                (low..low + size).map(|l| if (l as i32) < n as i32 { dd.read_inv_perm(l as i32) } else { l as i32 }).collect();
            assert_eq!(digits, expect, "seed {}: {}", seed, text);
        }
        dd.recursive_deref_zdd(z);
        dd.recursive_deref(f);
        assert_eq!(dd.debug_check(), 0);
    }
    assert!(moved > 0, "no seed moved the root");
    eprintln!("{} of 199 seeds moved the root", moved);
}
