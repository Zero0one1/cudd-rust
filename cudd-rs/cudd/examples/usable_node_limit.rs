//! Handling failures in the object layer: node limits and several managers.
//!
//! * `and_limit(g, limit)` fails with `Err(CuddError::TooManyNodes)` when
//!   the operation needs more than about `limit` new nodes. A program can
//!   then fall back, here by retrying with a larger limit. Three details
//!   matter: `limit == 0` means no limit; the limit is checked only when the
//!   manager's free list of nodes runs out, so it is not exact; and a result
//!   found in the computed table costs no new node, so it never fails.
//! * The error handler (`set_handler`) is not called for this error.
//! * The manager's error code (`read_error_code`) stays set after a failure,
//!   until `clear_error_code`.
//! * DDs of two managers cannot be combined: the named methods (`and`, ...)
//!   return `Err(CuddError::DifferentManagers)`, the operators (`&`, `|`,
//!   ...) panic, `==` is `false` and `<=` is `false` both ways.
//!   `transfer` copies a BDD into another manager.
//!
//! ```text
//! cargo run --example usable_node_limit
//! ```

use cudd::obj::{Bdd, Cudd, CuddError};
use cudd::CuddErrorType;

/// `f ∧ g` with a node budget that grows tenfold after each failure.
fn and_with_budget(f: &Bdd, g: &Bdd, mut budget: u32) -> Result<(Bdd, u32), CuddError> {
    loop {
        match f.and_limit(g, budget) {
            Ok(h) => return Ok((h, budget)),
            Err(CuddError::TooManyNodes) => {
                println!("  and_limit({budget}): too many nodes, retrying");
                budget *= 10;
            }
            Err(e) => return Err(e),
        }
    }
}

fn main() -> Result<(), CuddError> {
    let mgr = Cudd::new();
    let x: Vec<Bdd> = (0..20).map(|_| mgr.bdd_new_var()).collect::<Result<_, _>>()?;
    // f = x0 x10 | x1 x11 | .. | x9 x19 needs 2^11 - 1 nodes in this order.
    let f = (0..10).fold(mgr.bdd_zero(), |acc, i| acc | (&x[i] & &x[i + 10]));
    let parity = x.iter().fold(mgr.bdd_zero(), |acc, v| acc ^ v);
    println!("f: {} nodes, parity: {} nodes", f.node_count(), parity.node_count());

    // Most errors are also reported to a handler, if one is installed. A
    // node limit hit by a DD method is not: as in C++, where those methods
    // return an empty DD without calling the handler. So `report` stays
    // silent below.
    fn report(message: &str) {
        println!("  handler: {message}");
    }
    mgr.set_handler(report);

    // 1. A node budget, and recovery.
    let (h, budget) = and_with_budget(&f, &parity, 10)?;
    println!("f & parity: {} nodes, within a budget of {budget} new nodes", h.node_count());
    assert!(budget > 10);
    assert_eq!(mgr.read_error_code(), CuddErrorType::TooManyNodes); // still set
    mgr.clear_error_code();

    // The result is now in the computed table: the same call needs no new
    // node and succeeds with any limit.
    assert!(f.and_limit(&parity, 1)? == h);

    // 2. Two managers.
    let other = Cudd::new();
    let y: Vec<Bdd> = (0..2).map(|_| other.bdd_new_var()).collect::<Result<_, _>>()?;
    assert!(x[0] != y[0]); // different managers: never equal
    assert!(!(x[0] <= y[0]) && !(y[0] <= x[0])); // and not comparable
    assert_eq!(x[0].and(&y[0]).err(), Some(CuddError::DifferentManagers));
    // &x[0] & &y[0] would panic here. Copy first:
    let x0 = x[0].transfer(&other)?;
    assert!(x0 == y[0]); // the same variable index in `other`
    let both = &x0 & &y[1];
    println!("in the other manager: x0 & x1 has {} nodes", both.node_count());
    assert_eq!(both.count_minterm(2)?, 1.0);
    // And back.
    assert!(both.transfer(&mgr)? == &x[0] & &x[1]);
    Ok(())
}
