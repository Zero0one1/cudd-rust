//! `cargo test -p difftest --test reorder_g4b`: ZDD reordering (G4b)
//! against C. Seeds are shifted by `CUDD_DIFFTEST_SALT`, lengths scaled by
//! `CUDD_DIFFTEST_SCALE`.

use difftest::ops_g4b::run_seeds;

#[test]
fn zdd_reorder_lockstep() {
    let verbose = std::env::var("G4B_VERBOSE").is_ok();
    let st = run_seeds(1, 24, 400, 25, verbose).unwrap_or_else(|m| panic!("{}", m));
    eprintln!("{:?}", st);
    assert!(st.order_changes > 0 && st.shuffles > 0 && st.align_checks > 0 && st.vars_from_bdd > 0);
}

#[test]
fn zdd_reorder_dense() {
    /* Mostly reordering operations on small pools. */
    let verbose = std::env::var("G4B_VERBOSE").is_ok();
    let st = run_seeds(1001, 12, 300, 60, verbose).unwrap_or_else(|m| panic!("{}", m));
    eprintln!("{:?}", st);
    assert!(st.order_changes > 0);
}

#[test]
fn zdd_reorder_shrinks_subtables() {
    /* zddReorderPostprocess halves sparse subtables: memory accounting,
    ** slots and results against C. */
    let mut freed = 0;
    for (k, m) in [cudd::CuddReorderingType::Sift, cudd::CuddReorderingType::SymmSift, cudd::CuddReorderingType::Linear, cudd::CuddReorderingType::None]
        .into_iter()
        .enumerate()
    {
        freed += difftest::ops_g4b::run_shrink(k as u64 + difftest::ops_g4a::salt(), m).unwrap_or_else(|e| panic!("{}", e));
    }
    eprintln!("slots freed by zddReorderPostprocess: {}", freed);
    assert!(freed > 0);
}
