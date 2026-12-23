//! Arithmetic with ADDs (algebraic decision diagrams).
//!
//! ADDs map Boolean assignments to real numbers. This example encodes two
//! 3-bit unsigned integers `a` and `b` as ADDs, computes `a + b`, `a * b`
//! and `max(a, b)`, finds the extreme values, and turns an arithmetic
//! condition into a BDD with a threshold.
//!
//! ```text
//! cargo run --example add_arithmetic
//! ```

use cudd::obj::{Add, Cudd};

const BITS: usize = 3;

/// The ADD whose value is the unsigned integer encoded by `bits`.
fn number(mgr: &Cudd, bits: &[Add]) -> Result<Add, cudd::obj::CuddError> {
    let mut f = mgr.add_zero();
    for (i, b) in bits.iter().enumerate() {
        f = f.plus(&b.times(&mgr.constant((1u32 << i) as f64)?)?)?;
    }
    Ok(f)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mgr = Cudd::new();
    let a_bits: Vec<Add> = (0..BITS).map(|_| mgr.add_new_var()).collect::<Result<_, _>>()?;
    let b_bits: Vec<Add> = (0..BITS).map(|_| mgr.add_new_var()).collect::<Result<_, _>>()?;
    let a = number(&mgr, &a_bits)?;
    let b = number(&mgr, &b_bits)?;

    // Operators panic on errors (like the C++ wrapper's default handler);
    // the named methods return a Result.
    let sum = &a + &b;
    let product = &a * &b;
    let max = a.maximum(&b)?;
    println!("a + b: {} nodes, values {}..={}", sum.node_count(), val(&sum.find_min()?), val(&sum.find_max()?));
    println!("a * b: {} nodes, max {}", product.node_count(), val(&product.find_max()?));
    println!("max(a, b): {} nodes, {} leaves", max.node_count(), max.count_leaves());

    // Evaluate at a = 5, b = 6. The inputs are indexed by variable index:
    // a uses indices 0..3, b uses 3..6, bit 0 first.
    let mut inputs = vec![false; 2 * BITS];
    for i in 0..BITS {
        inputs[i] = (5 >> i) & 1 == 1;
        inputs[BITS + i] = (6 >> i) & 1 == 1;
    }
    println!(
        "at a = 5, b = 6: a + b = {}, a * b = {}, max = {}",
        val(&sum.eval(&inputs)?),
        val(&product.eval(&inputs)?),
        val(&max.eval(&inputs)?)
    );

    // From arithmetic to logic: the set of pairs with a * b >= 20 is a BDD.
    let big = product.bdd_threshold(20.0)?;
    println!("pairs with a * b >= 20: {}", big.count_minterm(2 * BITS)?);

    // Summing out b: exists b over an ADD adds up the values of both
    // cofactors, so this is sum over b of (a + b) = 8a + 28.
    let b_cube = mgr.compute_cube(&b_bits)?;
    let summed = sum.exist_abstract(&b_cube)?;
    let expected = &(&a * &mgr.constant(8.0)?) + &mgr.constant(28.0)?;
    assert!(summed == expected);
    println!("sum over b of (a + b) == 8a + 28: {}", summed == expected);
    Ok(())
}

fn val(f: &Add) -> f64 {
    f.value().expect("a constant ADD")
}
