//! Timeout handlers that (un)register handlers while they run, compared with
//! C (`Cudd_RegisterTimeoutHandler` from inside the handler, as testextra.c
//! does). Each side runs on its own; only the observable outcome is compared:
//! which handlers were called how often, and which handler is registered
//! afterwards.

use std::cell::Cell;
use std::os::raw::c_void;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use cudd::{CuddErrorType, DdManager, DdTohfp};
use difftest::ffi;

/// What the first handler does when it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    /// Nothing: stays registered.
    Keep,
    /// `Cudd_RegisterTimeoutHandler(dd, NULL, NULL)`.
    Unregister,
    /// Registers the second handler.
    Replace,
}

/// Observable outcome: (calls of handler 1, calls of handler 2, registered
/// handler afterwards: 0 none, 1 first, 2 second).
type Outcome = (usize, usize, u8);

const NVARS: i32 = 60;
const HALF: i32 = 30;

/* ---- C side ---- */

// The C handlers are plain functions; the tests using them are serialised.
static C_LOCK: Mutex<()> = Mutex::new(());
static C_ACTION: AtomicUsize = AtomicUsize::new(0);
static C_CALLS1: AtomicUsize = AtomicUsize::new(0);
static C_CALLS2: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C" fn c_handler1(dd: *mut ffi::DdManager, _arg: *mut c_void) {
    C_CALLS1.fetch_add(1, Ordering::SeqCst);
    match C_ACTION.load(Ordering::SeqCst) {
        1 => ffi::Cudd_RegisterTimeoutHandler(dd, None, std::ptr::null_mut()),
        2 => ffi::Cudd_RegisterTimeoutHandler(dd, Some(c_handler2), std::ptr::null_mut()),
        _ => {}
    }
}

unsafe extern "C" fn c_handler2(_dd: *mut ffi::DdManager, _arg: *mut c_void) {
    C_CALLS2.fetch_add(1, Ordering::SeqCst);
}

/// Builds the clauses `x_i + x_{i+30}`, then conjoins them (exponential in
/// this order) under a 1 ms time limit until `attempts` conjunctions have
/// returned NULL. Only `Cudd_bddAnd` runs after the limit is set, and each
/// NULL invokes the registered handler, if any (C's error code stays
/// `CUDD_TIMEOUT_EXPIRED`, so a successful call would invoke it too).
fn c_run(action: Action, attempts: usize) -> Outcome {
    let _g = C_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    C_ACTION.store(action as usize, Ordering::SeqCst);
    C_CALLS1.store(0, Ordering::SeqCst);
    C_CALLS2.store(0, Ordering::SeqCst);
    // SAFETY: plain C calls on a manager owned by this function; every
    // referenced node is dereferenced before Cudd_Quit.
    unsafe {
        let dd = ffi::Cudd_Init(NVARS as u32, 0, ffi::CUDD_UNIQUE_SLOTS, ffi::CUDD_CACHE_SLOTS, 0);
        let one = ffi::Cudd_ReadOne(dd);
        ffi::Cudd_Ref(one);
        let mut f = one;
        let clauses: Vec<_> = (0..HALF)
            .map(|k| {
                let a = ffi::Cudd_bddIthVar(dd, k);
                let b = ffi::Cudd_bddIthVar(dd, k + HALF);
                let c = ffi::Cudd_bddOr(dd, a, b);
                ffi::Cudd_Ref(c);
                c
            })
            .collect();
        ffi::Cudd_RegisterTimeoutHandler(dd, Some(c_handler1), std::ptr::null_mut());
        ffi::Cudd_ResetStartTime(dd);
        ffi::Cudd_SetTimeLimit(dd, 1);
        let mut failures = 0;
        let mut i = 0;
        while failures < attempts && i < HALF as usize {
            let g = ffi::Cudd_bddAnd(dd, f, clauses[i]);
            if g.is_null() {
                assert_eq!(ffi::Cudd_ReadErrorCode(dd), ffi::CUDD_TIMEOUT_EXPIRED);
                failures += 1;
                continue;
            }
            ffi::Cudd_Ref(g);
            ffi::Cudd_RecursiveDeref(dd, f);
            f = g;
            i += 1;
        }
        assert_eq!(failures, attempts, "C never timed out");
        let mut arg = std::ptr::null_mut();
        let h = ffi::Cudd_ReadTimeoutHandler(dd, &mut arg);
        let registered = match h {
            None => 0,
            Some(p) if std::ptr::fn_addr_eq(p, c_handler1 as ffi::DdTohfp) => 1,
            Some(p) if std::ptr::fn_addr_eq(p, c_handler2 as ffi::DdTohfp) => 2,
            Some(_) => 9,
        };
        ffi::Cudd_RecursiveDeref(dd, f);
        for c in clauses {
            ffi::Cudd_RecursiveDeref(dd, c);
        }
        ffi::Cudd_Quit(dd);
        (C_CALLS1.load(Ordering::SeqCst), C_CALLS2.load(Ordering::SeqCst), registered)
    }
}

/* ---- Rust side ---- */

fn r_run(action: Action, attempts: usize) -> Outcome {
    let calls1 = Rc::new(Cell::new(0usize));
    let calls2 = Rc::new(Cell::new(0usize));
    let mut dd = DdManager::init(NVARS as u32, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
    let make2 = {
        let calls2 = calls2.clone();
        move || -> DdTohfp {
            let calls2 = calls2.clone();
            Box::new(move |_dd: &mut DdManager| calls2.set(calls2.get() + 1))
        }
    };
    let h1: DdTohfp = {
        let calls1 = calls1.clone();
        Box::new(move |dd: &mut DdManager| {
            calls1.set(calls1.get() + 1);
            match action {
                Action::Unregister => dd.register_timeout_handler(None),
                Action::Replace => dd.register_timeout_handler(Some(make2())),
                Action::Keep => {}
            }
        })
    };
    dd.register_timeout_handler(Some(h1));
    let one = dd.read_one();
    dd.ref_(one);
    let mut f = one;
    let clauses: Vec<_> = (0..HALF)
        .map(|k| {
            let a = dd.bdd_ith_var(k).unwrap();
            let b = dd.bdd_ith_var(k + HALF).unwrap();
            let c = dd.bdd_or(a, b).unwrap();
            dd.ref_(c);
            c
        })
        .collect();
    dd.reset_start_time();
    dd.set_time_limit(1);
    let mut failures = 0;
    let mut i = 0;
    while failures < attempts && i < HALF as usize {
        let g = dd.bdd_and(f, clauses[i]);
        let Some(g) = g else {
            assert_eq!(dd.read_error_code(), CuddErrorType::TimeoutExpired);
            failures += 1;
            continue;
        };
        dd.ref_(g);
        dd.recursive_deref(f);
        f = g;
        i += 1;
    }
    assert_eq!(failures, attempts, "Rust never timed out");
    // Identify the registered handler by calling it once and seeing which
    // counter moves (the handler's own action is harmless to repeat here).
    let (b1, b2) = (calls1.get(), calls2.get());
    let registered = match dd.read_timeout_handler() {
        None => 0,
        Some(h) => {
            let mut scratch = DdManager::init(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap();
            h(&mut scratch);
            if calls1.get() > b1 {
                1
            } else if calls2.get() > b2 {
                2
            } else {
                9
            }
        }
    };
    calls1.set(b1);
    calls2.set(b2);
    dd.recursive_deref(f);
    for c in clauses {
        dd.recursive_deref(c);
    }
    (calls1.get(), calls2.get(), registered)
}

fn check(action: Action, attempts: usize, expected: Outcome) {
    let c = c_run(action, attempts);
    let r = r_run(action, attempts);
    eprintln!("{:?}: C {:?} Rust {:?}", action, c, r);
    assert_eq!(r, c, "Rust differs from C for {:?}", action);
    assert_eq!(c, expected, "C outcome for {:?}", action);
}

#[test]
fn handler_that_unregisters_itself() {
    // Called once, then no handler: the second timeout calls nothing.
    check(Action::Unregister, 2, (1, 0, 0));
}

#[test]
fn handler_that_registers_another() {
    // The replacement handles the second timeout and stays registered.
    check(Action::Replace, 2, (1, 1, 2));
}

#[test]
fn handler_that_keeps_itself() {
    check(Action::Keep, 2, (2, 0, 1));
}
