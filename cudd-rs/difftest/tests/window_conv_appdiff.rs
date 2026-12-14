//! Random-sweep companion of `window_conv_mult.rs` for the convergent window
//! reorderings: `cuddWindowReorder` must not run the `#ifdef DD_DEBUG` extra
//! `ddWindow3`/`ddWindow4` pass after `ddWindowConv3`/`ddWindowConv4` (fixed
//! by PERF2, 5b9fde0; rediscovered independently by the application-level
//! campaign `cudd-rs/appdiff` on testcudd `-a 12`/`-a 13`: slots 10496 vs C
//! 7680). The extra swaps can resize subtables, so `Cudd_ReadSlots` and the
//! minimum dead count differed from C.
//!
//! Unlike `window_conv_mult.rs` (one multiplier), these are random BDD pools
//! (the G2 `run_reorder` generator) with more variables and operations than
//! the `reorder_g2` sweep, so that subtables grow past `4 *
//! CUDD_UNIQUE_SLOTS` keys and get resized during the swaps; `run_reorder`
//! compares all counters (slots included), the order and every function
//! with C after each reordering. Both tests failed before the fix.

use cudd::CuddReorderingType as R;
use difftest::ops_g2::*;

fn sweep(method: R, nseeds: u64, nvars: u32, ops: usize) {
    let salt = salt();
    let mut order_changes = 0;
    for s in 1..=nseeds * scale() as u64 {
        let seed = s.wrapping_mul(2_000_029).wrapping_add(salt.wrapping_mul(7919));
        let mut cfg = ReorderConfig::new(seed, method);
        cfg.nvars = nvars + (seed % 5) as u32;
        cfg.rounds = 3;
        cfg.ops_per_round = ops;
        cfg.pool_max = 48;
        match run_reorder(&cfg) {
            Ok(st) => order_changes += st.order_changes,
            Err(e) => panic!("seed {}: {}", seed, e),
        }
    }
    eprintln!("{:?}: {} order changes", method, order_changes);
}

#[test]
fn window3_conv_large() {
    sweep(R::Window3Conv, 20, 18, 800);
}

#[test]
fn window4_conv_large() {
    sweep(R::Window4Conv, 6, 14, 400);
}
