//! The faithful C-style API: `DdManager`, raw `DdNode` handles, and explicit
//! reference counting, exactly as in a C program that uses CUDD.
//!
//! Rules (same as C):
//! * every `Cudd_*` function is a `DdManager` method without the prefix,
//!   snake_cased (`Cudd_bddAnd` -> `bdd_and`, `Cudd_RecursiveDeref` ->
//!   `recursive_deref`); rustdoc search also finds the C name;
//! * a function that returns a node returns `Option<DdNode>`; `None` is C's
//!   `NULL`, and `read_error_code()` says why;
//! * a returned node is *not* referenced. Call `ref_` before the next call
//!   that may garbage-collect or reorder, and `recursive_deref` when done;
//! * projection functions (`bdd_ith_var`) and constants need no reference
//!   (doing it anyway is harmless as long as it is balanced).
//!
//! At the end, `check_zero_ref` verifies that all references were released,
//! and `debug_check` / `check_keys` verify the unique table.
//!
//! ```text
//! cargo run --example c_style_api
//! ```

use cudd::{CuddErrorType, DdManager, DdNode, CUDD_CACHE_SLOTS, CUDD_REORDER_SIFT, CUDD_UNIQUE_SLOTS};

/// `f = x0 x1 | x0 x2 | x1 x2` (majority of three), built with ref/deref.
fn majority(dd: &mut DdManager, x: &[DdNode]) -> Option<DdNode> {
    let t1 = dd.bdd_and(x[0], x[1])?;
    dd.ref_(t1);
    let t2 = match dd.bdd_and(x[0], x[2]) {
        Some(t) => t,
        None => {
            dd.recursive_deref(t1);
            return None;
        }
    };
    dd.ref_(t2);
    let t3 = dd.bdd_and(x[1], x[2]);
    let t3 = match t3 {
        Some(t) => t,
        None => {
            dd.recursive_deref(t1);
            dd.recursive_deref(t2);
            return None;
        }
    };
    dd.ref_(t3);
    let t12 = dd.bdd_or(t1, t2);
    // t1 and t2 are no longer needed, whatever the outcome.
    dd.recursive_deref(t1);
    dd.recursive_deref(t2);
    let t12 = match t12 {
        Some(t) => t,
        None => {
            dd.recursive_deref(t3);
            return None;
        }
    };
    dd.ref_(t12);
    let f = dd.bdd_or(t12, t3);
    dd.recursive_deref(t12);
    dd.recursive_deref(t3);
    let f = f?;
    dd.ref_(f); // the caller owns this reference
    Some(f)
}

fn main() {
    // Cudd_Init(numVars, numVarsZ, numSlots, cacheSize, maxMemory); 0 = default.
    let mut dd = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).expect("Cudd_Init");
    let x: Vec<DdNode> = (0..3).map(|i| dd.bdd_ith_var(i).expect("Cudd_bddIthVar")).collect();

    let f = majority(&mut dd, &x).expect("out of memory");
    let nvars = dd.read_size();
    println!("majority: {} nodes, {} minterms", dd.dag_size(f), dd.count_minterm(f, nvars));
    assert_eq!(dd.count_minterm(f, nvars), 4.0);
    assert_eq!(dd.dag_size(f), 5); // 4 internal nodes (x1 twice) + 1 constant

    // The same function with ITE: f = x0 ? (x1 | x2) : (x1 & x2).
    let or12 = dd.bdd_or(x[1], x[2]).unwrap();
    dd.ref_(or12);
    let and12 = dd.bdd_and(x[1], x[2]).unwrap();
    dd.ref_(and12);
    let g = dd.bdd_ite(x[0], or12, and12).unwrap();
    dd.ref_(g);
    dd.recursive_deref(or12);
    dd.recursive_deref(and12);
    assert_eq!(f, g, "canonicity: equal functions are equal handles");
    dd.recursive_deref(g);

    // Complement edges: negation is free and never fails.
    let nf = f.not();
    assert_eq!(dd.count_minterm(nf, nvars), 4.0);
    assert_eq!(dd.bdd_and(f, nf), Some(dd.read_logic_zero()));

    // Existential quantification of x0: (x1 | x2).
    let ex = dd.bdd_exist_abstract(f, x[0]).unwrap();
    dd.ref_(ex);
    let expected = dd.bdd_or(x[1], x[2]).unwrap();
    assert_eq!(ex, expected);
    dd.recursive_deref(ex);

    // Evaluation at x = (1, 0, 1): returns a constant node.
    assert_eq!(dd.eval(f, &[1, 0, 1]), dd.read_one());
    assert_eq!(dd.eval(f, &[1, 0, 0]), dd.read_logic_zero());

    // Failure is reported as None plus an error code. `bdd_or_limit` gives
    // up when more than `limit` new nodes would be needed (as in C, the limit
    // is checked only when the free list of nodes is empty, so it is not
    // exact). p = x0 y0 | .. | x10 y10 with all x before all y has 2^12 - 1
    // nodes; adding the pair x11 y11 needs thousands of new ones.
    let pairs = 12;
    let xs: Vec<DdNode> = (0..pairs).map(|i| dd.bdd_ith_var(3 + i).unwrap()).collect();
    let ys: Vec<DdNode> = (0..pairs).map(|i| dd.bdd_ith_var(3 + pairs + i).unwrap()).collect();
    let mut p = dd.read_logic_zero();
    dd.ref_(p);
    for i in 0..(pairs - 1) as usize {
        let t = dd.bdd_and(xs[i], ys[i]).unwrap();
        dd.ref_(t);
        let q = dd.bdd_or(p, t).unwrap();
        dd.ref_(q);
        dd.recursive_deref(t);
        dd.recursive_deref(p);
        p = q;
    }
    let last = dd.bdd_and(xs[pairs as usize - 1], ys[pairs as usize - 1]).unwrap();
    dd.ref_(last);
    let r = dd.bdd_or_limit(p, last, 0);
    println!("bdd_or_limit(.., 0) = {:?}, error code {:?}", r, dd.read_error_code());
    assert!(r.is_none());
    assert_eq!(dd.read_error_code(), CuddErrorType::TooManyNodes);
    dd.clear_error_code();
    // Without a limit it succeeds.
    let r = dd.bdd_or(p, last).unwrap();
    dd.ref_(r);
    println!("without the limit: {} nodes", dd.dag_size(r));
    assert_eq!(dd.dag_size(r), (1 << (pairs + 1)) - 1);

    // Reordering keeps every referenced handle valid: sifting puts each
    // x_i next to y_i and r shrinks to 2 * 12 + 1 nodes.
    assert_eq!(dd.reduce_heap(CUDD_REORDER_SIFT, 0), 1);
    println!("after sifting: {} nodes", dd.dag_size(r));
    assert_eq!(dd.dag_size(r), 2 * pairs + 1);
    let nvars = dd.read_size(); // 27 variables now
    assert_eq!(dd.count_minterm(f, nvars), 4.0 * (1u64 << 24) as f64);
    for n in [p, last, r] {
        dd.recursive_deref(n);
    }

    dd.recursive_deref(f);
    // All references released: no node other than projection functions and
    // constants is still referenced.
    assert_eq!(dd.check_zero_ref(), 0);
    assert_eq!(dd.debug_check(), 0);
    assert_eq!(dd.check_keys(), 0);
    println!("all references released; DebugCheck and CheckKeys clean");
    // `dd` is dropped here (Cudd_Quit).
}
