//! V-stress: regimes the default lockstep harnesses do not reach.
//!
//! The other difftest runners use small variable counts, a generous memory
//! budget and (mostly) no reordering. This module adds:
//!
//! * [`cfg`](crate::stress::cfg): a thread-local configuration applied by the `CSide`/`RSide`
//!   constructors, so that every existing runner can be executed with
//!   automatic reordering inside its operations, node/memory limits,
//!   logging (and vetoing) GC/reordering hooks, and reference checks before
//!   `Cudd_Quit`;
//! * [`dd`](crate::stress::dd): one interface ([`Dd`](crate::stress::dd::Dd)) over C and Rust, used by
//! * [`work`](crate::stress::work): structured workloads (adders, multipliers, queens, random
//!   CNF, a mixed stream of BDD/ADD operations), and
//! * [`regimes`](crate::stress::regimes): limit runs (failing midway, compared with C), timeout runs
//!   (oracle-checked), fingerprints.
//!
//! Tests: `difftest/tests/stress_*.rs`; large problems: the `stress` binary.
//!
//! Environment: `CUDD_DIFFTEST_SALT` (seeds), `CUDD_STRESS_SCALE` (sizes and
//! repetitions; default 1 keeps every stress test file well under a minute
//! in a debug build).
//!
//! Determinism: the computed table hashes node addresses, so C's hit pattern
//! depends on where `malloc` put the nodes while Rust's depends on arena
//! indices. With the default cache sizes collisions are rare enough that all
//! counters agree (as in the other difftests); with tiny caches they need
//! not, and C itself is then not reproducible across runs (see
//! `bench/RESULTS.md`, `image:40:gc`). Regimes with tiny caches therefore
//! compare results and oracle checks, and report counter differences
//! together with a C-vs-C check (two C managers in one process).

pub mod cffi;
pub mod cfg;
pub mod dd;
pub mod regimes;
pub mod work;

/// `CUDD_DIFFTEST_SALT` (default 0).
pub fn salt() -> u64 {
    std::env::var("CUDD_DIFFTEST_SALT").ok().and_then(|s| s.parse().ok()).unwrap_or(0)
}

/// `CUDD_STRESS_SCALE` (default 1, at least 1).
pub fn scale() -> usize {
    std::env::var("CUDD_STRESS_SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(1).max(1)
}

/// Seed number `i` of a test, mixed with the salt.
pub fn seed(i: u64) -> u64 {
    i.wrapping_mul(1_000_003).wrapping_add(salt().wrapping_mul(7919))
}
