//! `difftest::env_parse`: a set but malformed variable must panic instead of
//! silently using the default (a hex `CUDD_DIFFTEST_SALT` used to mean 0).
//! One test only: the environment is process-wide.

#[test]
fn env_parse_rejects_malformed_values() {
    const NAME: &str = "CUDD_DIFFTEST_ENV_PARSE_PROBE";
    // SAFETY: single test in this binary, no other thread reads the environment.
    unsafe { std::env::remove_var(NAME) };
    assert_eq!(difftest::env_parse::<u64>(NAME, 7), 7);
    unsafe { std::env::set_var(NAME, " 42 ") };
    assert_eq!(difftest::env_parse::<u64>(NAME, 7), 42);
    unsafe { std::env::set_var(NAME, "0x1f") };
    let r = std::panic::catch_unwind(|| difftest::env_parse::<u64>(NAME, 7));
    let msg = r.expect_err("malformed value must panic");
    let msg = msg.downcast_ref::<String>().expect("panic message");
    assert!(msg.contains(NAME) && msg.contains("0x1f"), "{msg}");
    unsafe { std::env::remove_var(NAME) };
}
