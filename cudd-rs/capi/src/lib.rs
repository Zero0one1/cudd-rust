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
//! `#![forbid(unsafe_code)]`); `unsafe_op_in_unsafe_fn` is denied, so every
//! unsafe operation sits in an explicit `unsafe {}` block. Inventory:
//! * [`ffi`]: the libc declarations (`stdout`, `stderr`, `fwrite`, `fflush`,
//!   `malloc`, `realloc`, `free`, `fgetc`, `ungetc`) and 14 `unsafe fn`
//!   helpers that hold the C pointer dereferences: the manager pointer
//!   (`mgr`, `cmgr`, `mgr_of_node`, `mgr_free`), arrays (`nodes_in`,
//!   `arr_in`, `arr_out`, ...), strings (`cstr`, `names_in`) and
//!   out-parameters (`put`, `get`). `DdNode *` values are never dereferenced.
//! * `generated.rs`: 375 exported `unsafe extern "C"` functions; their
//!   `unsafe {}` blocks only call the [`ffi`] helpers.
//! * `manual.rs`: the hand-written exports; besides [`ffi`] calls it has
//!   `Box::into_raw`/`from_raw` for `DdGen *` and `DdTlcInfo *`, 4
//!   `transmute`s from a stored `usize` back to the C function pointer it
//!   came from (hooks, timeout and out-of-memory callbacks), and one naked
//!   x86-64 function (`Cudd_LdblCountMinterm`, returns an x87 `long double`).
//! * C hooks and the timeout handler are called with the manager pointer while
//!   the Rust caller holds `&mut DdManager`; a C callback that calls back into
//!   this library re-borrows the manager, as C code does with its pointer.
//!   That pointer is derived from the caller's `&mut DdManager` ([`ffi::mgr_ptr`]),
//!   so the re-borrow is a child of it, except that the `CMgr` fields
//!   outside `dd` (slot, `FILE *`s) are reached by an offset outside the
//!   reference's range (a container-of pattern that Stacked Borrows rejects;
//!   no live reference covers those bytes, so no compiler assumption is
//!   broken). AUDIT6: a C *termination callback* gets no manager pointer, so
//!   if it calls into this library it must use a saved `DdManager *` (the
//!   root pointer) while the running operation holds a protected
//!   `&mut DdManager`: formally an aliasing violation (undefined behaviour in
//!   Rust's model), harmless in practice only because the operation reads
//!   nothing it cached across the callback. Re-registering or unregistering
//!   the termination callback from inside it also drops the boxed closure
//!   while it runs. Termination callbacks should only read their own state
//!   (`t_audit6.c` exercises the re-entrant case, which works on x86-64).
#![deny(unsafe_op_in_unsafe_fn)]

pub mod ffi;
pub mod generated;
pub mod manual;
