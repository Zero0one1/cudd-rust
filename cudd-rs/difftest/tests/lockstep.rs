//! `cargo test -p difftest`: lockstep runs against the C library.

#[test]
fn lockstep_seeds() {
    for seed in 1..=40u64 {
        let cfg = difftest::RunConfig::new(seed, 1500);
        if let Err(m) = difftest::run(&cfg) {
            panic!("{}", m);
        }
    }
}

#[test]
fn print_debug_text_matches_c() {
    use difftest::{CSide, Op, OpResult, RSide};
    let mut c = CSide::new(4);
    let mut r = RSide::new(4);
    let ops = [Op::IthVar(0), Op::IthVar(1), Op::IthVar(3), Op::Xor(0, 1), Op::Ite(2, 3, 0), Op::Nor(4, 2)];
    for op in &ops {
        c.apply(op);
        r.apply(op);
    }
    for pr in 0..=2 {
        for i in 0..6 {
            let op = Op::PrintDebug(i, pr);
            match (c.apply(&op), r.apply(&op)) {
                (OpResult::Scalar(a), OpResult::Scalar(b)) => {
                    assert_eq!(a, b);
                    if pr == 2 && i == 4 {
                        assert!(a.contains("nodes") && a.contains(" 1\n"), "unexpected text {:?}", a);
                    }
                }
                _ => unreachable!(),
            }
        }
    }
}

#[test]
fn lockstep_20_vars_sampled() {
    // Bigger diagrams: unique-table growth, cache resizing and many GCs.
    for seed in 1000..1010u64 {
        let mut cfg = difftest::RunConfig::new(seed, 3000);
        cfg.max_vars = 20;
        cfg.pool_max = 200;
        if let Err(m) = difftest::run(&cfg) {
            panic!("{}", m);
        }
    }
}
