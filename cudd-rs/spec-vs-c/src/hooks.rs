//! Recording hook functions for both implementations (`Cudd_AddHook`).
//!
//! Hook functions are plain function pointers in both APIs, so they log into a
//! thread-local event list. There are [`NHOOKS`] distinct functions (ids `0..NHOOKS`); a
//! check adds them to the hook lists it wants to observe and reads the log afterwards.

use std::cell::RefCell;
use std::os::raw::{c_char, c_int, c_void};

use crate::ffi::*;

/// Number of distinct recording hook functions.
pub const NHOOKS: usize = 6;

/// One recorded call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookEvent {
    /// Which hook function (`0..NHOOKS`).
    pub id: usize,
    /// The string argument (`"DD"`, `"BDD"`, `"ZDD"`).
    pub kind: String,
    /// The third argument, as an integer.
    pub data: usize,
    /// `keys - dead` of the BDD/ADD unique table at the call.
    pub live: u64,
    /// `Cudd_ReadNextReordering` at the call.
    pub threshold: u64,
    /// The BDD order (`order[level] = index`) at the call.
    pub order: Vec<usize>,
    /// The ZDD order at the call.
    pub zorder: Vec<usize>,
}

thread_local! {
    static EVENTS: RefCell<Vec<HookEvent>> = const { RefCell::new(Vec::new()) };
    static FAIL: RefCell<bool> = const { RefCell::new(false) };
}

/// Takes the events recorded so far on this thread.
pub fn take_events() -> Vec<HookEvent> {
    EVENTS.with(|e| std::mem::take(&mut *e.borrow_mut()))
}

/// Records an event.
pub fn record(ev: HookEvent) {
    EVENTS.with(|e| e.borrow_mut().push(ev));
}

/// Makes every hook function return 0 (failure) while set.
pub fn set_fail(b: bool) {
    FAIL.with(|f| *f.borrow_mut() = b);
}

/// Value hook functions return (1 unless [`set_fail`]).
pub fn ret() -> i32 {
    if FAIL.with(|f| *f.borrow()) {
        0
    } else {
        1
    }
}

/// Records a C hook call.
///
/// # Safety
/// `dd` must be a live manager and `s` a NUL-terminated string.
unsafe fn c_record(id: usize, dd: *mut DdManager, s: *const c_char, data: *mut c_void) -> c_int {
    // SAFETY: per the contract above.
    let kind = unsafe { std::ffi::CStr::from_ptr(s) }.to_string_lossy().into_owned();
    // SAFETY: live manager.
    let (keys, dead, thr, n, nz) = unsafe {
        (Cudd_ReadKeys(dd), Cudd_ReadDead(dd), Cudd_ReadNextReordering(dd), Cudd_ReadSize(dd), Cudd_ReadZddSize(dd))
    };
    // SAFETY: valid levels.
    let order = (0..n).map(|l| unsafe { Cudd_ReadInvPerm(dd, l) as usize }).collect();
    // SAFETY: valid levels.
    let zorder = (0..nz).map(|l| unsafe { Cudd_ReadInvPermZdd(dd, l) as usize }).collect();
    record(HookEvent {
        id,
        kind,
        data: data as usize,
        live: keys as u64 - dead as u64,
        threshold: thr as u64,
        order,
        zorder,
    });
    ret()
}

macro_rules! c_hooks {
    ($($name:ident = $id:expr),*) => {
        $(
            unsafe extern "C" fn $name(dd: *mut DdManager, s: *const c_char, data: *mut c_void) -> c_int {
                // SAFETY: called by CUDD with its manager and a string literal.
                unsafe { c_record($id, dd, s, data) }
            }
        )*
        /// The C recording hook functions, by id.
        pub const C_HOOKS: [DdHfp; NHOOKS] = [$($name),*];
    };
}
c_hooks!(ch0 = 0, ch1 = 1, ch2 = 2, ch3 = 3, ch4 = 4, ch5 = 5);

/// C `DD_HFP`.
pub type DdHfp = unsafe extern "C" fn(*mut DdManager, *const c_char, *mut c_void) -> c_int;

fn r_record(id: usize, dd: &mut cudd::DdManager, s: &str, data: usize) -> i32 {
    let n = dd.read_size();
    let nz = dd.read_zdd_size();
    record(HookEvent {
        id,
        kind: s.to_string(),
        data,
        live: dd.read_keys() as u64 - dd.read_dead() as u64,
        threshold: dd.read_next_reordering() as u64,
        order: (0..n).map(|l| dd.read_inv_perm(l) as usize).collect(),
        zorder: (0..nz).map(|l| dd.read_inv_perm_zdd(l) as usize).collect(),
    });
    ret()
}

macro_rules! r_hooks {
    ($($name:ident = $id:expr),*) => {
        $(
            fn $name(dd: &mut cudd::DdManager, s: &str, data: usize) -> i32 {
                r_record($id, dd, s, data)
            }
        )*
        /// The Rust recording hook functions, by id.
        pub const R_HOOKS: [cudd::DdHfp; NHOOKS] = [$($name),*];
    };
}
r_hooks!(rh0 = 0, rh1 = 1, rh2 = 2, rh3 = 3, rh4 = 4, rh5 = 5);
