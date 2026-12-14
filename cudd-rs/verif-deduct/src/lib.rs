//! Deductive (Verus) proofs about pure kernels of the cudd-rs port.
//! See REPORT.md. Each `*_copy` item mirrors the port text exactly once the
//! Verus annotations are erased; `check_sync.py` enforces that.
#![allow(unused_parens, dead_code, non_snake_case, unused_imports)]
pub mod bignum;
pub mod apa_consts;
pub mod apa;
pub mod handles;
pub mod hashes;
pub mod random;
pub mod unique;
pub mod qsort;
pub mod cache_keys;
pub mod prime;
pub mod ite;
