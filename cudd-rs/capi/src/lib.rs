//! C ABI drop-in layer for the safe-Rust CUDD port (`cudd` crate).
//!
//! Builds `libcudd_capi.so` / `libcudd_capi.a`, exporting `extern "C"`
//! functions with the names and signatures of the installed `cudd.h`, so
//! that C programs written against libcudd can link against the Rust port
//! instead. Most wrappers are generated (`gen/gen_capi.py` ->
//! `generated.rs`); the rest are in `manual.rs`. `gen/coverage.txt` lists
//! every cudd.h function and how it is exported (or why not).
//!
//! # Representation
//! * `DdManager *` points to a boxed [`ffi::CMgr`] (Rust manager plus the
//!   C `FILE *` streams); `Cudd_Init` creates it, `Cudd_Quit` frees it.
//! * `DdNode *` is a fake pointer that encodes the handle, with bit 0 the
//!   complement bit, so the cudd.h macros (`Cudd_Not`, `Cudd_Regular`,
//!   `Cudd_IsComplement`, ...) work unchanged. It is never dereferenced and
//!   is non-canonical, so a dereference in C faults ([`ffi::node_out`]).
//! * `FILE *` arguments become `std::io::Write` through `fwrite`; the
//!   manager's stdout/stderr are C's `stdout`/`stderr`.
//! * Arrays returned to C are `malloc`ed, so C frees them with `free`.
//!
//! # Unsafe
//! `unsafe` is confined to this crate (the `cudd` crate is
//! `#![forbid(unsafe_code)]`). All C pointer dereferences are in the
//! `unsafe fn`s of [`ffi`] (manager pointer, arrays, strings,
//! out-parameters, `fwrite`, `malloc`); exported functions are
//! `unsafe extern "C"` and call them in explicit `unsafe {}` blocks
//! (`unsafe_op_in_unsafe_fn` is denied).
#![deny(unsafe_op_in_unsafe_fn)]

pub mod ffi;
pub mod generated;
pub mod manual;
