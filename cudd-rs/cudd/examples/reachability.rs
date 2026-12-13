//! Symbolic reachability with `and_abstract` (relational product).
//!
//! The system is an `n`-bit counter that counts up from 0 and resets to 0
//! after reaching `limit`. Present-state variables `x[i]` and next-state
//! variables `y[i]` are interleaved in the order. The image of a set of
//! states `S(x)` is `exists x. S(x) & T(x, y)`, computed in one call to
//! `and_abstract`, then renamed from `y` to `x` with `swap_variables`.
//!
//! ```text
//! cargo run --release --example reachability -- 10 700
//! ```

use cudd::obj::{Bdd, Cudd};

/// The BDD of `v == value` over the bits `v` (bit 0 first).
fn equals(mgr: &Cudd, v: &[Bdd], value: u64) -> Bdd {
    let mut f = mgr.bdd_one();
    for (i, b) in v.iter().enumerate() {
        f &= if (value >> i) & 1 == 1 { b.clone() } else { !b };
    }
    f
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1).map(|s| s.parse::<u64>());
    let n = args.next().transpose()?.unwrap_or(10) as usize;
    let limit = args.next().transpose()?.unwrap_or(700).min((1 << n) - 1);

    let mgr = Cudd::new();
    let mut x = Vec::new();
    let mut y = Vec::new();
    for _ in 0..n {
        x.push(mgr.bdd_new_var()?);
        y.push(mgr.bdd_new_var()?);
    }

    // y = x + 1 (ripple-carry incrementer), unless x == limit, then y = 0.
    let mut inc = mgr.bdd_one();
    let mut carry = mgr.bdd_one();
    for i in 0..n {
        inc &= y[i].xnor(&(&x[i] ^ &carry))?;
        carry &= &x[i];
    }
    let at_limit = equals(&mgr, &x, limit);
    let reset = equals(&mgr, &y, 0);
    let t = at_limit.ite(&reset, &inc)?;

    let x_cube = mgr.compute_cube(&x)?;
    let init = equals(&mgr, &x, 0);
    let mut reached = init.clone();
    let mut frontier = init;
    let mut steps = 0;
    while !frontier.is_zero() {
        // Image: exists x. frontier(x) & T(x, y), renamed to x.
        let image = frontier.and_abstract(&t, &x_cube)?.swap_variables(&y, &x)?;
        frontier = &image - &reached; // new states only
        reached |= image;
        steps += 1;
    }
    println!(
        "{}-bit counter with reset at {}: {} reachable states after {} image steps, \
         BDD of {} nodes",
        n,
        limit,
        reached.count_minterm(n as i32)?,
        steps,
        reached.node_count()
    );
    let expected = (0..=limit).fold(mgr.bdd_zero(), |acc, v| acc | equals(&mgr, &x, v));
    assert!(reached == expected);
    Ok(())
}
