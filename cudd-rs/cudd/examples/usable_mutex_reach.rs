//! Symbolic model checking of Peterson's mutual-exclusion protocol, and the
//! effect of automatic sifting on a transition relation in a bad order.
//!
//! * Each state bit has a current copy `x[i]` and a next copy `y[i]`. The
//!   transition relation `T(x, y)` is a BDD; the image of a set `S(x)` is
//!   `∃x. S(x) ∧ T(x, y)` (one `and_abstract` call), renamed from `y` to `x`
//!   with `swap_variables`. The reachable states are the least fixed point
//!   of `R = init ∨ Img(R)`.
//! * Peterson's protocol (two processes, a flag each and a shared `turn`)
//!   has 10 reachable states, and no state with both processes critical.
//! * An `n`-bit counter with an enable input is built twice with the order
//!   `x0 .. x(n-1) y0 .. y(n-1)`, which is bad for `T`: once as is, and
//!   once with `autodyn_enable(CUDD_REORDER_SIFT)`, which moves each `y[i]`
//!   next to its `x[i]`. The interleaved order is shown for reference.
//!
//! ```text
//! cargo run --example usable_mutex_reach
//! cargo run --release --example usable_mutex_reach -- 14   # counter bits
//! ```

use cudd::obj::{Bdd, Cudd, CuddError};
use cudd::CUDD_REORDER_SIFT;

/// Current- and next-state variables of a system.
struct Space {
    mgr: Cudd,
    cur: Vec<Bdd>,
    nxt: Vec<Bdd>,
}

impl Space {
    /// `interleave`: order `x0 y0 x1 y1 ..`; otherwise `x0 x1 .. y0 y1 ..`.
    fn new(mgr: &Cudd, nbits: usize, interleave: bool) -> Result<Space, CuddError> {
        let (mut cur, mut nxt) = (Vec::new(), Vec::new());
        for _ in 0..nbits {
            cur.push(mgr.bdd_new_var()?);
            if interleave {
                nxt.push(mgr.bdd_new_var()?);
            }
        }
        if !interleave {
            for _ in 0..nbits {
                nxt.push(mgr.bdd_new_var()?);
            }
        }
        Ok(Space { mgr: mgr.clone(), cur, nxt })
    }

    /// The reachable states from `init` under `trans`, and the number of
    /// image steps (breadth-first, frontier-based).
    fn reach(&self, init: &Bdd, trans: &Bdd) -> Result<(Bdd, usize), CuddError> {
        let cur_cube = self.mgr.bdd_compute_cube(&self.cur, None)?;
        let mut reached = init.clone();
        let mut frontier = init.clone();
        let mut steps = 0;
        while !frontier.is_zero() {
            steps += 1;
            let img_y = frontier.and_abstract(trans, &cur_cube)?; // ∃x. F(x) ∧ T(x, y)
            let img = img_y.swap_variables(&self.nxt, &self.cur)?; // y -> x
            frontier = img.and_not(&reached)?;
            reached = reached.or(&frontier)?;
        }
        Ok((reached, steps))
    }

    /// The number of states in `s`, a set over the current-state bits.
    /// `count_minterm(n)` counts over `n` variables, so the other
    /// `read_size() - cur.len()` variables of the manager are divided out.
    fn count(&self, s: &Bdd) -> Result<f64, CuddError> {
        let all = self.mgr.read_size();
        let others = all - self.cur.len() as i32;
        Ok(s.count_minterm(all)? / 2f64.powi(others))
    }

    /// `y[i] == x[i]`: bit `i` keeps its value.
    fn keep(&self, i: usize) -> Bdd {
        self.nxt[i].xnor(&self.cur[i]).expect("xnor")
    }
}

/// `pc` of process `p` equals `val`, on the bits `v` (current or next).
fn pc(v: &[Bdd], p: usize, val: u32) -> Bdd {
    let bit = |b: usize, on: bool| if on { v[b].clone() } else { !&v[b] };
    bit(2 * p, val & 1 != 0) & bit(2 * p + 1, val & 2 != 0)
}

/// Peterson's protocol. Bits: pc0 (2 bits; 0 idle, 1 waiting, 2 critical),
/// pc1 (2 bits), flag0, flag1, turn.
fn peterson() -> Result<(), CuddError> {
    const FLAG: [usize; 2] = [4, 5];
    const TURN: usize = 6;
    let mgr = Cudd::new();
    let s = Space::new(&mgr, 7, true)?;
    let (x, y) = (&s.cur, &s.nxt);
    let turn_is = |v: &[Bdd], p: usize| if p == 1 { v[TURN].clone() } else { !&v[TURN] };

    let mut trans = mgr.bdd_zero();
    for p in 0..2 {
        let q = 1 - p;
        // Interleaving: the other process's bits do not change.
        let frame = s.keep(2 * q) & s.keep(2 * q + 1) & s.keep(FLAG[q]);
        // idle -> waiting: flag[p] := 1; turn := q
        let request = pc(x, p, 0) & pc(y, p, 1) & &y[FLAG[p]] & turn_is(y, q);
        // waiting -> critical when !flag[q] or turn == p
        let guard = !&x[FLAG[q]] | turn_is(x, p);
        let enter = pc(x, p, 1) & guard & pc(y, p, 2) & s.keep(FLAG[p]) & s.keep(TURN);
        // critical -> idle: flag[p] := 0
        let leave = pc(x, p, 2) & pc(y, p, 0) & !&y[FLAG[p]] & s.keep(TURN);
        trans |= (request | enter | leave) & frame;
    }
    let init = pc(x, 0, 0) & pc(x, 1, 0) & !&x[FLAG[0]] & !&x[FLAG[1]] & !&x[TURN];
    let (reached, steps) = s.reach(&init, &trans)?;
    let both_critical = pc(x, 0, 2) & pc(x, 1, 2);
    let n = s.count(&reached)?;
    println!("Peterson: {n} reachable states after {steps} image steps; T has {} nodes", trans.node_count());
    assert_eq!(n, 10.0);
    assert!((&reached & &both_critical).is_zero(), "mutual exclusion violated");
    // An unreachable state: both processes waiting with both flags clear.
    assert!(!(pc(x, 0, 1) & pc(x, 1, 1) & !&x[FLAG[0]] & !&x[FLAG[1]] <= reached));
    Ok(())
}

/// An `nbits` counter with enable input `en`: `y == (en ? x + 1 : x)`.
/// Returns the relation's size, the reachable count, steps, reorderings and
/// the peak live node count.
fn counter(nbits: usize, interleave: bool, sift: bool) -> Result<(i32, f64, usize, u32, i64), CuddError> {
    let mgr = Cudd::new();
    if sift {
        mgr.autodyn_enable(CUDD_REORDER_SIFT);
    }
    let s = Space::new(&mgr, nbits, interleave)?;
    let en = mgr.bdd_new_var()?;
    let mut carry = en.clone();
    let mut trans = mgr.bdd_one();
    for i in 0..nbits {
        trans &= s.nxt[i].xnor(&(&s.cur[i] ^ &carry))?;
        carry &= &s.cur[i];
    }
    let trans = trans.exist_abstract(&en)?; // the input is free: abstract it
    let init = s.cur.iter().fold(mgr.bdd_one(), |acc, b| acc & !b);
    let (reached, steps) = s.reach(&init, &trans)?;
    let n = s.count(&reached)?;
    Ok((trans.node_count(), n, steps, mgr.read_reorderings(), mgr.read_peak_node_count()))
}

fn main() -> Result<(), CuddError> {
    peterson()?;
    let nbits: usize = std::env::args().nth(1).map_or(10, |a| a.parse().expect("number of counter bits"));
    let mut sizes = Vec::new();
    for (label, interleave, sift) in [("interleaved", true, false), ("split", false, false), ("split + sifting", false, true)] {
        let (t, n, steps, reorderings, peak) = counter(nbits, interleave, sift)?;
        println!(
            "{nbits}-bit counter, {label:>15}: T {t:>5} nodes, {n} states in {steps} steps, {reorderings} reorderings, peak {peak} nodes"
        );
        assert_eq!(n, 2f64.powi(nbits as i32));
        sizes.push(t);
    }
    // The split order makes T exponential; sifting brings it back near the interleaved size.
    assert!(sizes[1] > 10 * sizes[0] && sizes[2] < sizes[1] / 10);
    Ok(())
}
