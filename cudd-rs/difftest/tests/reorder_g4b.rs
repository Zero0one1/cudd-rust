//! `cargo test -p difftest --test reorder_g4b`: ZDD reordering (G4b)
//! against C. Seeds are shifted by `CUDD_DIFFTEST_SALT`, lengths scaled by
//! `CUDD_DIFFTEST_SCALE`.

use difftest::ops_g4b::run_seeds;

#[test]
fn zdd_reorder_lockstep() {
    let verbose = std::env::var("G4B_VERBOSE").is_ok();
    let st = run_seeds(1, 8, 300, 25, verbose).unwrap_or_else(|m| panic!("{}", m));
    eprintln!("{:?}", st);
    assert!(st.order_changes > 0 && st.shuffles > 0 && st.align_checks > 0 && st.vars_from_bdd > 0);
}

#[test]
fn zdd_reorder_dense() {
    /* Mostly reordering operations on small pools. */
    let verbose = std::env::var("G4B_VERBOSE").is_ok();
    let st = run_seeds(1001, 6, 200, 60, verbose).unwrap_or_else(|m| panic!("{}", m));
    eprintln!("{:?}", st);
    assert!(st.order_changes > 0);
}

#[test]
fn zdd_reorder_shrinks_subtables() {
    /* zddReorderPostprocess halves sparse subtables: memory accounting,
    ** slots and results against C. */
    /* Whether a subtable shrinks depends on the seed (with some salts none
    ** of the first four seeds shrinks one), so more seeds are tried, all
    ** compared with C, until slots were freed (at most 8 rounds). */
    let mut freed = 0;
    for round in 0..8u64 {
        for (k, m) in [cudd::CuddReorderingType::Sift, cudd::CuddReorderingType::SymmSift, cudd::CuddReorderingType::Linear, cudd::CuddReorderingType::None]
            .into_iter()
            .enumerate()
        {
            let seed = round * 4 + k as u64 + difftest::ops_g4a::salt();
            freed += difftest::ops_g4b::run_shrink(seed, m).unwrap_or_else(|e| panic!("{}", e));
        }
        if freed > 0 {
            break;
        }
    }
    eprintln!("slots freed by zddReorderPostprocess: {}", freed);
    assert!(freed > 0);
}

#[test]
fn zdd_vars_from_bdd_vars_again_then_isop() {
    /* Cudd_zddVarsFromBddVars(2) with existing ZDD variables (shuffle
    ** branch), after new and reordered BDD variables, then Cudd_zddIsop. */
    let mut n = 0;
    for s in 0..40 {
        n += difftest::ops_g4b::run_vars_from_bdd_isop(s + difftest::ops_g4a::salt()).unwrap_or_else(|e| panic!("{}", e));
    }
    eprintln!("ISOPs compared: {}", n);
    assert!(n > 0);
}
