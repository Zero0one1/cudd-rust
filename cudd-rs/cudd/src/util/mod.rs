//! Port of the parts of `util/` that CUDD uses.
//!
//! Ported: `util_cpu_time`, `util_cpu_ctime`, `util_print_cpu_stats`,
//! `getSoftDataLimit`, `util_strsav`, `util_tilde_expand`, `util_print_time`,
//! `util_path_search`, `util_file_search`, `util_qsort` (the UCB quicksort,
//! order-exact), and `cstringstream`. [`cfmt`] adds C `printf` float
//! conversions used across the port.
//!
//! Not ported (no meaning in safe Rust, see `PROGRESS.md`): `MMalloc`,
//! `MMrealloc`, `MMout_of_memory`/`MMoutOfMemory`, the `ALLOC`/`REALLOC`/`FREE`
//! macros, `util_pipefork`.

pub mod cfmt;
mod cpu;
mod cstringstream;
mod qsort;
mod strings;

pub use cpu::{
    get_soft_data_limit, util_cpu_ctime, util_cpu_time, util_print_cpu_stats, RLIMIT_DATA_DEFAULT,
};
pub use cstringstream::CStringStream;
pub use qsort::util_qsort;
pub use strings::{
    util_file_search, util_path_search, util_print_time, util_strsav, util_tilde_expand,
};
