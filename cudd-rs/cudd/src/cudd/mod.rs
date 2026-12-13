//! Port of `cudd/` (one Rust module per C file).

// The core exposes crate-internal functions (`cudd*` internals, cache
// variants, operator tags) that the later work packages call; until those
// packages land, some of them have no caller yet.
#![allow(dead_code)]

pub mod cudd_h;
pub mod cudd_int;
pub(crate) mod port_util;

pub mod apa;
pub mod apa_dd;
pub mod api;
pub mod bdd_ite;
pub mod cache;
pub mod check;
pub mod init;
pub mod lcache;
pub mod refs;
pub mod reorder;
pub mod interact;
pub mod group;
pub mod window;
pub mod symmetry;
pub mod linear;
pub mod anneal;
pub mod genetic;
pub mod exact;
pub mod sat;
pub mod table;
pub mod util;
pub mod zdd_reord;
pub mod zdd_group;
pub mod zdd_lin;
pub mod zdd_symm;
pub mod api_zdd;
pub mod zdd_count;
pub mod zdd_funcs;
pub mod zdd_isop;
pub mod zdd_misc;
pub mod zdd_port;
pub mod zdd_setop;
pub mod zdd_util;
