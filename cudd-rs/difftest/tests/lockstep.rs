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
