//! `cargo test -p difftest --test dddmp_g6`: dddmp (work package G6)
//! against the C library. Seeds: `1..=30 * CUDD_DIFFTEST_SCALE`, each
//! xor-ed with `CUDD_DIFFTEST_SALT`.

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

#[test]
fn dddmp_seeds() {
    let salt = env_u64("CUDD_DIFFTEST_SALT", 0);
    let scale = env_u64("CUDD_DIFFTEST_SCALE", 1).max(1);
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("dddmp_g6");
    let mut total = difftest::ops_g6::DddmpStats::default();
    let n = 30 * scale;
    for seed in 1..=n {
        let s = seed ^ salt;
        eprintln!("seed {}", s);
        match difftest::ops_g6::run_dddmp(s, 200, 12, &dir.join(format!("s{}", s))) {
            Ok(st) => {
                total.files_identical += st.files_identical;
                total.roots_compared += st.roots_compared;
                total.checks_compared += st.checks_compared;
                total.checks_failed_both += st.checks_failed_both;
                total.cnf_inconsistent_headers += st.cnf_inconsistent_headers;
                total.binary_loads += st.binary_loads;
                total.c_debugcheck_skipped += st.c_debugcheck_skipped;
                total.unreadable_bdd_files += st.unreadable_bdd_files;
                total.display_binary_c_aborts += st.display_binary_c_aborts;
            }
            Err(m) => panic!("{}", m),
        }
    }
    eprintln!(
        "dddmp difftest: {} seeds, {} files byte-identical, {} roots compared, {} debug checks compared ({} failing on both sides, {} C DebugChecks skipped), {} CNF files and {} BDD files not reloadable by C, {} binary loads, {} DisplayBinary calls skipped in C (C would abort)",
        n,
        total.files_identical,
        total.roots_compared,
        total.checks_compared,
        total.checks_failed_both,
        total.c_debugcheck_skipped,
        total.cnf_inconsistent_headers,
        total.unreadable_bdd_files,
        total.binary_loads,
        total.display_binary_c_aborts
    );
}
