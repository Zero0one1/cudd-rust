//! Combinational equivalence checking with BDDs.
//!
//! Two 8-bit adders are built gate by gate: a ripple-carry adder and a
//! carry-lookahead adder. Because BDDs are canonical, the circuits are
//! equivalent exactly when their output BDDs are the same node, so the check
//! is a handle comparison. A third adder has a deliberate bug (one XOR gate
//! replaced by an OR); the XOR of its outputs with the reference outputs is
//! non-zero, and any minterm of it is a counterexample.
//!
//! ```text
//! cargo run --example circuit_equiv
//! ```

use cudd::obj::{Bdd, Cudd};

const BITS: usize = 8;

/// Ripple-carry adder: returns the `BITS` sum bits and the carry out.
fn ripple(a: &[Bdd], b: &[Bdd], cin: &Bdd) -> Vec<Bdd> {
    let mut out = Vec::new();
    let mut c = cin.clone();
    for i in 0..BITS {
        out.push(&a[i] ^ &b[i] ^ &c);
        c = (&a[i] & &b[i]) | (&c & (&a[i] ^ &b[i]));
    }
    out.push(c);
    out
}

/// Carry-lookahead adder: every carry is computed directly from the
/// generate (`g = a & b`) and propagate (`p = a ^ b`) signals,
/// `c[i+1] = g[i] | p[i] g[i-1] | ... | p[i] ... p[0] cin`.
/// With `buggy`, the sum gate of bit 5 is an OR instead of an XOR.
fn lookahead(a: &[Bdd], b: &[Bdd], cin: &Bdd, buggy: bool) -> Vec<Bdd> {
    let g: Vec<Bdd> = (0..BITS).map(|i| &a[i] & &b[i]).collect();
    let p: Vec<Bdd> = (0..BITS).map(|i| &a[i] ^ &b[i]).collect();
    let mut carries = vec![cin.clone()];
    for i in 0..BITS {
        let mut c = g[i].clone();
        let mut prop = p[i].clone();
        for j in (0..i).rev() {
            c |= &prop & &g[j];
            prop &= &p[j];
        }
        c |= &prop & cin;
        carries.push(c);
    }
    let mut out: Vec<Bdd> = (0..BITS)
        .map(|i| if buggy && i == 5 { &p[i] | &carries[i] } else { &p[i] ^ &carries[i] })
        .collect();
    out.push(carries[BITS].clone());
    out
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mgr = Cudd::new();
    // Interleaved order a0 b0 a1 b1 ... keeps adders linear in size.
    let mut a = Vec::new();
    let mut b = Vec::new();
    for _ in 0..BITS {
        a.push(mgr.bdd_new_var()?);
        b.push(mgr.bdd_new_var()?);
    }
    let cin = mgr.bdd_new_var()?;
    let nvars = mgr.read_size();

    let reference = ripple(&a, &b, &cin);
    let good = lookahead(&a, &b, &cin, false);
    let bad = lookahead(&a, &b, &cin, true);

    // Equivalence: same function <=> same node.
    let equivalent = reference.iter().zip(&good).all(|(r, g)| r == g);
    let size: i32 = reference.iter().map(|f| f.node_count()).sum();
    println!("ripple-carry vs carry-lookahead: equivalent = {} ({} nodes in the outputs)", equivalent, size);
    assert!(equivalent);

    // The miter: OR over the outputs of (reference XOR implementation).
    let miter = reference.iter().zip(&bad).fold(mgr.bdd_zero(), |acc, (r, x)| acc | (r ^ x));
    let failing = miter.count_minterm(nvars)?;
    println!("ripple-carry vs buggy adder: {} of 2^{} input vectors differ", failing, nvars);
    assert!(!miter.is_zero());

    // Extract one counterexample and replay it on both circuits with `eval`.
    let inputs: Vec<Bdd> = a.iter().chain(&b).chain(std::iter::once(&cin)).cloned().collect();
    let cex = miter.pick_one_minterm(&inputs)?;
    let assignment: Vec<i32> = (0..nvars).map(|i| (cex <= mgr.bdd_var(i).unwrap()) as i32).collect();
    let word = |v: &[Bdd]| -> u32 {
        v.iter().enumerate().map(|(i, f)| (f.eval(&assignment).expect("one input per variable").is_one() as u32) << i).sum()
    };
    let (x, y, c) = (word(&a), word(&b), cin.eval(&assignment)?.is_one() as u32);
    let (expected, got) = (word(&reference), word(&bad));
    println!("counterexample: {} + {} + {} = {}, buggy adder gives {}", x, y, c, expected, got);
    assert_eq!(expected, x + y + c, "the reference adder is correct");
    assert_ne!(expected, got, "the counterexample must expose the bug");

    // OR and XOR differ only when both inputs are 1, so the outputs differ
    // exactly when p[5] = 1 and the carry into bit 5 (= sum[5] ^ p[5]) is 1.
    let p5 = &a[5] ^ &b[5];
    let carry5 = &reference[5] ^ &p5;
    assert!(miter == &p5 & &carry5);
    Ok(())
}
