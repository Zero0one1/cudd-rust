//! RAII layer: port of CUDD's C++ wrapper (`cplusplus/cuddObj.hh`, `cuddObj.cc`).
//!
//! This is the API most programs should use. A [`Cudd`] is a shared handle to a
//! manager. [`Bdd`], [`Add`] and [`Zdd`] are decision diagrams that own one reference
//! to their node: creating or cloning one calls `Cudd_Ref`, and dropping it calls
//! `Cudd_RecursiveDeref` (`Cudd_RecursiveDerefZdd` for ZDDs). Reference counts are
//! never handled by hand.
//!
//! ```
//! use cudd::obj::Cudd;
//!
//! let mgr = Cudd::new();
//! let x = mgr.bdd_var(0).unwrap();
//! let y = mgr.bdd_var(1).unwrap();
//! let f = &x & &y;                       // Cudd_bddAnd
//! let g = &y | !&x;                      // Cudd_bddOr, Cudd_Not
//! assert!(f <= g);                       // Cudd_bddLeq
//! let e = f.exist_abstract(&x).unwrap(); // Cudd_bddExistAbstract
//! assert_eq!(e, y);                      // canonicity: same function, same node
//! ```
//!
//! Methods are named after the C++ members in snake_case, and each has a
//! `#[doc(alias = "BDD::ExistAbstract")]`. Operations that can fail return
//! `Result<_, CuddError>`. Operators panic on failure, the way an uncaught
//! `std::logic_error` ends a C++ program. The design and the differences from C++ are
//! in `src/obj/DESIGN_OBJ.md`.
//!
//! The C-style API is always reachable: [`Cudd::manager`] borrows the
//! [`DdManager`], [`Bdd::node`] gives the raw [`DdNode`], [`Bdd::from_node`]
//! wraps a node returned by a C-style call (adding a reference), and
//! [`Bdd::from_referenced`] wraps one the caller has already referenced.
//! [`Bdd::cudd`] is the [`Cudd`] that owns a DD.
//!
//! Beyond the C++ wrapper, the module stores and loads DDs with dddmp
//! ([`Bdd::store`], [`Cudd::bdd_load`], [`StoreOptions`], [`LoadOptions`]) and
//! has a few conveniences ([`Cudd::with_vars`], [`Cudd::zdd_empty_set_family`],
//! [`Zdd::count_u64`], [`Bdd::is_tautology`], the counts
//! [`Bdd::count_minterm_over`], [`Bdd::count_u64`] and [`Bdd::count_u128`],
//! [`Cudd::bdd_and_all`], [`Cudd::bdd_or_all`], [`Cudd::add_from_fn`],
//! [`Cudd::add_from_matrix`], the iterators [`Bdd::cubes`],
//! [`Add::cubes`] and [`Zdd::sets`], and `Display` for all three DD types);
//! see "Rust conveniences beyond cuddObj" in `src/obj/DESIGN_OBJ.md`.
//!
//! **Several managers.** DDs of different managers cannot be combined. The
//! named methods that return a `Result` (`and`, `ite`, `swap_variables`, ...)
//! return `Err(CuddError::DifferentManager)` after calling the error
//! handler; the operators (`&`, `|`, ...) and the methods that return a
//! plain value (`leq`, `correlation`, ...) panic with "Operands come from
//! different manager.". `==` is `false`, and `partial_cmp` is `None` (so
//! `<=`, `<`, `>=`, `>` are `false`). [`Bdd::transfer`] copies a BDD into
//! another manager (variables are matched by index).
//!
//! ```
//! use cudd::obj::{Cudd, CuddError};
//! let (m1, m2) = (Cudd::new(), Cudd::new());
//! let (x, y) = (m1.bdd_var(0)?, m2.bdd_var(0)?);
//! assert_eq!(x.and(&y).err(), Some(CuddError::DifferentManager));
//! assert!(x != y && x.partial_cmp(&y).is_none());
//! assert!(x.transfer(&m2)? == y);
//! # Ok::<(), CuddError>(())
//! ```
//!
//! **Argument checks.** Where C would read past the end of an array (a
//! `permute` map or `eval` input shorter than `read_size()`, `swap_variables`
//! with slices of different lengths, a `phase` shorter than the variables,
//! a `shuffle_heap` order that is not a permutation, ...), the object layer
//! returns `Err(CuddError::InvalidArg)` before calling C. The manager is left
//! unchanged. After a *linear* reordering, operations that name variables are
//! refused in the same way: see [`Bdd`](Bdd#linear-reordering).
//!
//! **Types.** Variable indices, levels, counts and sizes are `usize`, both as
//! arguments and as results, so an index that was read can be passed back as
//! it is. Phases and evaluation inputs are `bool`; the literals of a cube are
//! `Option<bool>`. Where C returns a sentinel (the level of a variable that
//! does not exist, the top variable of a constant), the result is an
//! `Option`. A `usize` that does not fit C's `int` is an invalid argument.
//!
//! ```
//! use cudd::obj::Cudd;
//! let mgr = Cudd::new();
//! let (x, y) = (mgr.bdd_var(0)?, mgr.bdd_var(1)?);
//! let f = &x & !&y;
//! let mut inputs = vec![false; mgr.read_size()];
//! let top = f.node_read_index().expect("not a constant");
//! inputs[top] = true;
//! assert!(f.eval(&inputs)?.is_one());
//! assert_eq!(f.support_indices(), [0, 1]);
//! assert_eq!(mgr.indices_to_cube(&f.support_indices())?, x & y);
//! assert_eq!(mgr.bdd_one().node_read_index(), None);
//! # Ok::<(), cudd::obj::CuddError>(())
//! ```
//!
//! **Error code.** An operation that can fail clears the manager's error code
//! before it runs, so a failure never reports the code of an earlier one.
//! [`Cudd::read_error_code`] gives the code left by the last operation, or by
//! a C-style call made since through [`Cudd::manager`]. Reads, comparisons,
//! settings, clones and drops do not change it, and neither does a call that
//! rejects its arguments before running anything.
//!
//! **Threads.** `Cudd` and the DD types are `!Send`. A manager belongs to one thread.
//! For parallel work, create one `Cudd` per thread inside that thread.
#![warn(missing_docs)]

use std::cell::{Cell, RefCell, RefMut};
use std::fmt;
use std::rc::Rc;

use crate::cudd::cudd_int::{DdManager, DdNode};

#[macro_use]
mod abdd;
mod add;
mod bdd;
mod dddmp_io; // Rust convenience: dddmp store/load of obj DDs
mod extra; // Rust conveniences beyond cuddObj (DESIGN_OBJ.md)
mod iter; // Rust conveniences: Bdd::cubes, Zdd::sets
mod manager;
mod ops;
mod zdd;

pub use add::Add;
pub use bdd::Bdd;
pub use iter::{AddCubes, BddCubes, ZddSets};
/// Types of the C-style layer that appear in the object layer's signatures,
/// re-exported so that `cudd::obj` programs need one import path
/// (`cudd::obj::CuddReorderingType::Sift` is `CUDD_REORDER_SIFT`).
pub use crate::cudd::cudd_h::{CuddAggregationType, CuddErrorType, CuddHookType, CuddReorderingType, CuddValueType};
/// The `.varinfo` choice of [`StoreOptions::var_info`].
pub use crate::dddmp::DddmpVarInfoType;
pub use dddmp_io::{DddmpError, DddmpMode, LoadOptions, StoreOptions, VarMatch};
pub use zdd::Zdd;

/// Error-handler type (C++ `PFC`, `void (*)(std::string)`).
///
/// Handlers receive the C++ message. They are called for notification only: the
/// error itself is returned as `Err(CuddError)`.
pub type Pfc = fn(&str);

/// Port of `defaultError`.
///
/// C++ throws `std::logic_error(message)`. In Rust the returned `Err` takes the
/// place of the exception, so the default handler does nothing.
#[doc(alias = "defaultError")]
pub fn default_error(_message: &str) {}

/// An error reported by the manager (C++ `checkReturnValue` and the error handlers).
///
/// `Display` gives the message that the C++ wrapper passes to its handler.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CuddError {
    /// `CUDD_MEMORY_OUT`: "Out of memory."
    MemoryOut,
    /// `CUDD_TOO_MANY_NODES`: a node limit was exceeded. The C++ DD methods return
    /// an empty DD in this case. "Too many nodes."
    TooManyNodes,
    /// `CUDD_MAX_MEM_EXCEEDED`: "Maximum memory exceeded."
    MaxMemExceeded,
    /// `CUDD_TIMEOUT_EXPIRED`: "Timeout expired.  Lag = `lag` ms."
    TimeoutExpired {
        /// `Cudd_ReadElapsedTime - Cudd_ReadTimeLimit` when the error was seen.
        lag: u64,
    },
    /// `CUDD_TERMINATION`: the termination callback asked to stop. "Terminated."
    Termination,
    /// `CUDD_INVALID_ARG`: "Invalid argument." Also returned by the object
    /// layer's own argument checks (a slice too short, an index out of range,
    /// a number that does not fit C's `int`; the manager is not called) and by
    /// [`Zdd::count`] when the count does not fit in C's `int`.
    InvalidArg,
    /// `CUDD_INTERNAL_ERROR`: "Internal error."
    InternalError,
    /// The call failed while the error code was `CUDD_NO_ERROR`: "Unexpected error."
    Unexpected,
    /// `ZDD::print` failed: "print failed".
    PrintFailed,
    /// The operands belong to different managers (C++ `DD::checkSameManager`,
    /// which calls the error handler; the default one throws): "Operands come
    /// from different manager." Methods that cannot return a `Result`
    /// (operators, `bool`/`f64` results) panic with this message instead.
    DifferentManager,
}

impl fmt::Display for CuddError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CuddError::MemoryOut => write!(f, "Out of memory."),
            CuddError::TooManyNodes => write!(f, "Too many nodes."),
            CuddError::MaxMemExceeded => write!(f, "Maximum memory exceeded."),
            CuddError::TimeoutExpired { lag } => write!(f, "Timeout expired.  Lag = {} ms.", lag),
            CuddError::Termination => write!(f, "Terminated."),
            CuddError::InvalidArg => write!(f, "Invalid argument."),
            CuddError::InternalError => write!(f, "Internal error."),
            CuddError::Unexpected => write!(f, "Unexpected error."),
            CuddError::PrintFailed => write!(f, "print failed"),
            CuddError::DifferentManager => write!(f, "Operands come from different manager."),
        }
    }
}

impl std::error::Error for CuddError {}

/// Result type of the fallible methods of this module.
pub type Result<T> = std::result::Result<T, CuddError>;

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::Bdd {}
    impl Sealed for super::Add {}
    impl Sealed for super::Zdd {}
}

/// Common view of [`Bdd`], [`Add`] and [`Zdd`] (C++ class `DD`). Used by the
/// manager methods that take a vector of DDs of any kind.
pub trait DdHandle: sealed::Sealed {
    /// Port of `DD::getNode`.
    fn node(&self) -> DdNode;
    /// The manager that owns the DD.
    fn cudd(&self) -> &Cudd;
    /// Whether this is a [`Zdd`] (selects `Cudd_zddDumpDot` in
    /// [`Cudd::dump_dot`]).
    #[doc(hidden)]
    fn is_zdd() -> bool
    where
        Self: Sized;
}

/// Common view of [`Bdd`] and [`Add`] (C++ class `ABDD`), for the generic manager
/// methods whose C++ versions are overloaded on `vector<BDD>` and `vector<ADD>`.
pub trait Abdd: DdHandle + Sized {
    #[doc(hidden)]
    fn wrap_node(mgr: &Cudd, node: DdNode) -> Self;
    #[doc(hidden)]
    fn compute_cube_raw(dd: &mut DdManager, vars: &[DdNode], n: i32) -> Option<DdNode>;
}

/// Port of class `Capsule`: the state shared by a [`Cudd`] handle, its clones and
/// every DD built in it.
///
/// The C++ reference count (`Capsule::ref`, maintained by `Cudd::Cudd(const
/// Cudd &)`, `Cudd::~Cudd` and `Cudd::operator=`) is the `Rc` count; when it
/// drops to zero the capsule is dropped, and with it the manager (`Cudd_Quit`),
/// which is what `Capsule::~Capsule` does.
#[doc(alias = "Capsule::~Capsule", alias = "Cudd::~Cudd")]
pub(crate) struct Capsule {
    manager: RefCell<DdManager>,
    error_handler: Cell<Pfc>,
    timeout_handler: Cell<Pfc>,
    termination_handler: Cell<Pfc>,
    varnames: RefCell<Vec<String>>,
    verbose: Cell<bool>,
    /// Reference-count changes requested while the manager was borrowed (DDs
    /// cloned or dropped during a `Cudd::manager()` borrow), applied in order at
    /// the next access.
    pending: RefCell<Vec<(DdNode, Pending)>>,
    /// The panic of a termination callback, caught so that the interrupted
    /// operation can clean up, and resumed when the operation has returned.
    callback_panic: CallbackPanic,
}

/// A deferred reference-count change (see `Capsule::pending`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pending {
    /// `Cudd_Ref` (a DD cloned during a borrow).
    Ref,
    /// `Cudd_RecursiveDeref` (a BDD/ADD dropped during a borrow).
    Deref,
    /// `Cudd_RecursiveDerefZdd` (a ZDD dropped during a borrow).
    DerefZdd,
}

/// Slot shared between a `Capsule` and the wrapper of its termination callback.
/// It does not point back to the capsule, so it creates no `Rc` cycle.
pub(crate) type CallbackPanic = Rc<RefCell<Option<Box<dyn std::any::Any + Send>>>>;

const BUSY: &str = "cudd::obj: the manager is already in use. A method of cudd::obj was called \
while Cudd::manager() is borrowed, or from inside a manager callback (termination callback, \
hook, output stream); neither is allowed";

/// Whether every leaf of the ADD `n` is 0 or 1. The C functions that take a
/// 0-1 ADD as a condition (`Cudd_addIte`, `Cudd_addIteConstant`,
/// `Cudd_addEvalConst`) recurse without end on another constant.
pub(crate) fn is_01_add(dd: &DdManager, n: DdNode) -> bool {
    let (one, zero) = (dd.read_one(), dd.read_zero());
    let mut seen = std::collections::HashSet::new();
    let mut stack = vec![n];
    while let Some(m) = stack.pop() {
        if dd.is_constant(m) != 0 {
            if m != one && m != zero {
                return false;
            }
        } else if seen.insert(m) {
            stack.push(dd.t(m));
            stack.push(dd.e(m));
        }
    }
    true
}

/// Whether `n` is an ADD projection function (`Cudd_addIthVar`): the
/// variables of `Cudd_addXeqy`, `Cudd_addWalsh` and `Cudd_addHamming`.
pub(crate) fn is_add_var(dd: &DdManager, n: DdNode) -> bool {
    dd.is_constant(n) == 0 && dd.t(n) == dd.read_one() && dd.e(n) == dd.read_zero()
}

/// The one conversion of a caller's `usize` (index, level, count, size) to a
/// C `int`: `None` if it does not fit. [`Cudd::int`] turns that into
/// `Err(InvalidArg)`; methods that cannot return a `Result` panic with
/// "Invalid argument: ...".
pub(crate) fn c_int(n: usize) -> Option<i32> {
    i32::try_from(n).ok()
}

/// A C `int` that is an index, a count or a size (never negative here) as `usize`.
pub(crate) fn size(n: i32) -> usize {
    debug_assert!(n >= 0, "negative size {n} from the C-style layer");
    n.max(0) as usize
}

/// C's 0/1 `int` array for `v` (phases, inputs of an evaluation).
pub(crate) fn c_bools(v: &[bool]) -> Vec<i32> {
    v.iter().map(|&b| b as i32).collect()
}

fn apply_pending(dd: &mut DdManager, pending: Vec<(DdNode, Pending)>) {
    for (n, op) in pending {
        match op {
            Pending::Ref => dd.ref_(n),
            Pending::Deref => dd.recursive_deref(n),
            Pending::DerefZdd => dd.recursive_deref_zdd(n),
        }
    }
}

/// Port of class `Cudd`: a shared handle to a CUDD manager.
///
/// Cloning a `Cudd` gives another handle to the same manager (C++ copy
/// constructor). The manager is freed (`Cudd_Quit`) when the last handle and the
/// last DD built in it are dropped.
pub struct Cudd {
    p: Rc<Capsule>,
}

/// Whether the function of variable `i` is the single node `(i, 1, 0)`.
pub(crate) fn is_projection(dd: &DdManager, i: i32) -> bool {
    let one = dd.read_one();
    dd.read_vars(i).is_some_and(|v| !v.is_complement() && dd.node_read_index(v) == i as u32 && dd.t(v) == one && dd.e(v) == one.not())
}

impl Cudd {
    // ------------------------------------------------------------------
    // Internal helpers (the private parts of the C++ classes).
    // ------------------------------------------------------------------

    /// Runs `f` on the manager. Derefs queued by DDs dropped during an earlier
    /// borrow are done first.
    ///
    /// Panics if the manager is already borrowed: a method of this module was
    /// called during a [`Cudd::manager`] borrow or from inside a callback that
    /// the manager is running. If the termination callback panicked during `f`,
    /// the panic is resumed here, after `f` (which the callback's wrapper made
    /// terminate) has cleaned up.
    ///
    /// Leaves the manager's error code alone: for reads, settings, reference
    /// counts and tests that cannot fail in C. Calls that can fail go through
    /// [`Cudd::op`].
    pub(crate) fn with<R>(&self, f: impl FnOnce(&mut DdManager) -> R) -> R {
        self.resume_callback_panic(); // left over from a `manager()` borrow
        let r = {
            let Ok(mut dd) = self.p.manager.try_borrow_mut() else {
                panic!("{}", BUSY);
            };
            let pending = std::mem::take(&mut *self.p.pending.borrow_mut());
            apply_pending(&mut dd, pending);
            let r = f(&mut dd);
            #[cfg(any(test, feature = "fault-injection"))]
            dd.fault_spec_point();
            r
        };
        self.resume_callback_panic();
        r
    }

    /// [`Cudd::with`] for an operation, a call that can fail in C: clears the
    /// error code first. The code that `f` leaves is therefore its own, for
    /// [`Cudd::error_from_code`] just after and for the user's
    /// [`Cudd::read_error_code`] later. A stale code of an earlier call (C
    /// never clears it) is not reported again.
    pub(crate) fn op<R>(&self, f: impl FnOnce(&mut DdManager) -> R) -> R {
        self.with(|dd| {
            dd.clear_error_code();
            f(dd)
        })
    }

    /// Resumes the panic of a termination callback (see [`Cudd::with`]). The
    /// operation was made to terminate by the callback's wrapper, not by an
    /// answer of the callback, so its `Termination` code is removed.
    pub(crate) fn resume_callback_panic(&self) {
        let payload = self.p.callback_panic.borrow_mut().take();
        if let Some(payload) = payload {
            self.with(|dd| {
                if dd.read_error_code() == CuddErrorType::Termination {
                    dd.clear_error_code();
                }
            });
            std::panic::resume_unwind(payload);
        }
    }

    /// Runs the operation `f` (see [`Cudd::op`]) on the manager and its stdout
    /// stream, which is taken out of the manager for the duration of the call.
    pub(crate) fn op_out<R>(&self, f: impl FnOnce(&mut DdManager, &mut dyn std::io::Write) -> R) -> R {
        self.op(|dd| {
            let mut out = dd.set_stdout(Box::new(std::io::sink()));
            let r = f(dd, &mut *out);
            let _ = out.flush();
            dd.set_stdout(out);
            r
        })
    }

    pub(crate) fn same(&self, other: &Cudd) -> bool {
        Rc::ptr_eq(&self.p, &other.p)
    }

    /// Port of `DD::checkSameManager`: if the managers differ, calls the error
    /// handler and returns `Err(CuddError::DifferentManager)` (C++ throws).
    #[doc(alias = "DD::checkSameManager")]
    pub(crate) fn check_same(&self, other: &Cudd) -> Result<()> {
        if self.same(other) {
            Ok(())
        } else {
            let e = CuddError::DifferentManager;
            (self.p.error_handler.get())(&e.to_string());
            Err(e)
        }
    }

    /// [`Cudd::check_same`] for methods that cannot return a `Result`: panics
    /// with the C++ message.
    pub(crate) fn assert_same(&self, other: &Cudd) {
        if let Err(e) = self.check_same(other) {
            panic!("{}", e);
        }
    }

    /// Reports an argument that C would use out of bounds (or with undefined
    /// behaviour): calls the error handler with the C++ message for
    /// `CUDD_INVALID_ARG` and returns `CuddError::InvalidArg`. Not in C++,
    /// which passes such arguments on to C.
    pub(crate) fn invalid_arg(&self) -> CuddError {
        (self.p.error_handler.get())("Invalid argument.");
        CuddError::InvalidArg
    }

    /// `Err(invalid_arg())` unless `ok`.
    pub(crate) fn require(&self, ok: bool) -> Result<()> {
        if ok {
            Ok(())
        } else {
            Err(self.invalid_arg())
        }
    }

    /// Runs `f`, an operation whose arguments or answer name variables by their
    /// index. `Err(InvalidArg)` if a linear reordering has changed what an index
    /// means: C then returns wrong results without an error, or loses nodes, so
    /// that its next garbage collection aborts (CD-086).
    ///
    /// If the automatic reordering is a linear one, it is off while `f` runs.
    pub(crate) fn plain_vars<T>(&self, f: impl FnOnce() -> Result<T>) -> Result<T> {
        /// Switches the automatic reordering on again, also after a panic.
        struct Pause<'a>(&'a Cudd, i32);
        impl Drop for Pause<'_> {
            fn drop(&mut self) {
                if let Ok(mut dd) = self.0.p.manager.try_borrow_mut() {
                    dd.auto_dyn = self.1;
                }
            }
        }
        self.require(self.indices_are_variables())?;
        let _pause = self.with(|dd| {
            let linear = matches!(dd.auto_method, CuddReorderingType::Linear | CuddReorderingType::LinearConverge);
            (linear && dd.auto_dyn != 0).then(|| Pause(self, std::mem::take(&mut dd.auto_dyn)))
        });
        f()
    }

    /// [`Cudd::plain_vars`] for the methods that return a plain value: panics.
    pub(crate) fn assert_plain_vars(&self, method: &str) {
        assert!(self.indices_are_variables(), "Invalid argument: {method} after a linear reordering, which changed what the indices mean");
    }

    /// Whether a node with index `i` tests the variable `i`, for all BDD variables.
    /// `false` after a linear reordering (`CuddReorderingType::Linear`,
    /// `LinearConverge`) that replaced variables by combinations of variables.
    pub(crate) fn indices_are_variables(&self) -> bool {
        self.with(|dd| dd.linear.is_empty() || (0..dd.read_size()).all(|i| is_projection(dd, i)))
    }

    /// `n` as a C `int` (see [`c_int`]), or `Err(invalid_arg())`.
    pub(crate) fn int(&self, n: usize) -> Result<i32> {
        c_int(n).ok_or_else(|| self.invalid_arg())
    }

    /// [`Cudd::int`] of every entry of `v`.
    pub(crate) fn ints(&self, v: &[usize]) -> Result<Vec<i32>> {
        v.iter().map(|&n| c_int(n)).collect::<Option<_>>().ok_or_else(|| self.invalid_arg())
    }

    /// `i` as a C `int`; `Err(InvalidArg)` unless `i < Cudd_ReadSize` (C
    /// indexes `perm`, `vars` or asserts with `i`).
    pub(crate) fn var_index(&self, i: usize) -> Result<i32> {
        self.require(i < self.read_size())?;
        self.int(i)
    }

    /// `Err(InvalidArg)` unless `p` is a substitution array (`Cudd_bddPermute`,
    /// `Cudd_addPermute`): at least one entry per variable, each entry the
    /// index of an existing variable. C reads `p[i]` for every variable and
    /// `vars[p[i]]` without checks.
    ///
    /// Returns those entries as C's `int` array.
    pub(crate) fn substitution(&self, p: &[usize]) -> Result<Vec<i32>> {
        let size = self.read_size();
        self.require(p.len() >= size && p[..size].iter().all(|&v| v < size))?;
        self.ints(&p[..size])
    }

    /// `Err(InvalidArg)` unless the first `n` entries of `p` are a permutation
    /// of `0..n` (`Cudd_ShuffleHeap`, `Cudd_zddShuffleHeap`: C reads `p[i]` for
    /// `i < n`, writes `perm[p[i]]` and reads uninitialized entries after a
    /// duplicate). Returns those entries as C's `int` array.
    pub(crate) fn permutation(&self, p: &[usize], n: usize) -> Result<Vec<i32>> {
        let mut seen = vec![false; n];
        let ok = p.len() >= n && p[..n].iter().all(|&v| v < n && !std::mem::replace(&mut seen[v], true));
        self.require(ok)?;
        self.ints(&p[..n])
    }

    pub(crate) fn verbose(&self) -> bool {
        self.p.verbose.get()
    }

    /// Writes a trace line to the manager's stdout (C++ `cout`, verbose mode).
    pub(crate) fn trace(&self, dd: &mut DdManager, what: &str, n: DdNode) {
        let r = dd.node_ref_count(n);
        let _ = writeln!(dd.read_stdout(), "{} 0x{:x} ref = {}", what, n.ptr(), r);
    }

    /// The constructor `DD(Capsule *, DdNode *)`: references `n` for the
    /// wrapper that will own it.
    ///
    /// Unlike [`Cudd::with`] this does not run the queued operations first. `n`
    /// may be the unreferenced result of the call just made, and a deref queued
    /// during that call (a termination callback dropping the last handle to the
    /// same node) would kill it. Callers with several results must therefore
    /// wrap all the unreferenced ones before any other access to the manager.
    pub(crate) fn ref_node(&self, n: DdNode, what: &str) {
        self.resume_callback_panic(); // as `with`
        let Ok(mut dd) = self.p.manager.try_borrow_mut() else {
            panic!("{}", BUSY);
        };
        dd.ref_(n);
        if self.verbose() {
            self.trace(&mut dd, what, n);
        }
    }

    /// The copy constructor: references `n`, which the DD being copied already
    /// references. During a [`Cudd::manager`] borrow the `Cudd_Ref` is queued, as
    /// drops are: the node cannot be freed meanwhile, because the original's
    /// reference is released (if at all) by a deref queued after this one.
    pub(crate) fn ref_copy(&self, n: DdNode, what: &str) {
        match self.p.manager.try_borrow_mut() {
            Ok(dd) => {
                drop(dd);
                self.ref_node(n, what);
            }
            Err(_) => self.p.pending.borrow_mut().push((n, Pending::Ref)),
        }
    }

    /// The destructors `ABDD::~ABDD` and `ZDD::~ZDD`.
    pub(crate) fn deref_node(&self, n: DdNode, zdd: bool) {
        match self.p.manager.try_borrow_mut() {
            Ok(mut dd) => {
                // Queued operations first, in order: a `Cudd_Ref` queued by a
                // clone during a `manager()` borrow must not run after this
                // deref has made the node dead (that would revive it without
                // fixing the dead counts).
                let pending = std::mem::take(&mut *self.p.pending.borrow_mut());
                apply_pending(&mut dd, pending);
                if zdd {
                    dd.recursive_deref_zdd(n);
                } else {
                    dd.recursive_deref(n);
                }
                if self.verbose() {
                    let what = if zdd { "ZDD destructor called for node" } else { "ADD/BDD destructor called for node" };
                    self.trace(&mut dd, what, n);
                }
            }
            Err(_) => self.p.pending.borrow_mut().push((n, if zdd { Pending::DerefZdd } else { Pending::Deref })),
        }
    }

    /// Error for a failed call, as `DD::checkReturnValue` reports it (`int_variant`
    /// selects the `int` overload, whose timeout message ends in a newline).
    pub(crate) fn dd_error(&self, int_variant: bool) -> CuddError {
        self.error_from_code(false, int_variant)
    }

    /// Error for a failed call, as `Cudd::checkReturnValue` reports it.
    pub(crate) fn mgr_error(&self) -> CuddError {
        self.error_from_code(true, true)
    }

    /// The error for the code that the operation just run left (it was cleared
    /// before the operation, see [`Cudd::op`]); for [`Bdd::from_raw`], the code
    /// left by the caller's C-style call. Reads the code and leaves it for
    /// [`Cudd::read_error_code`].
    fn error_from_code(&self, mgr_level: bool, nl: bool) -> CuddError {
        let (code, lag) = self.with(|dd| (dd.read_error_code(), dd.read_elapsed_time().wrapping_sub(dd.read_time_limit())));
        let p = &self.p;
        let (err, handler, msg): (CuddError, Option<Pfc>, String) = match code {
            CuddErrorType::MemoryOut => (CuddError::MemoryOut, Some(p.error_handler.get()), "Out of memory.".into()),
            CuddErrorType::TooManyNodes => (
                CuddError::TooManyNodes,
                if mgr_level { Some(p.error_handler.get()) } else { None },
                "Too many nodes.".into(),
            ),
            CuddErrorType::MaxMemExceeded => {
                (CuddError::MaxMemExceeded, Some(p.error_handler.get()), "Maximum memory exceeded.".into())
            }
            CuddErrorType::TimeoutExpired => (
                CuddError::TimeoutExpired { lag },
                Some(p.timeout_handler.get()),
                format!("Timeout expired.  Lag = {} ms.{}", lag, if nl { "\n" } else { "" }),
            ),
            CuddErrorType::Termination => {
                (CuddError::Termination, Some(p.termination_handler.get()), "Terminated.\n".into())
            }
            CuddErrorType::InvalidArg => (CuddError::InvalidArg, Some(p.error_handler.get()), "Invalid argument.".into()),
            CuddErrorType::InternalError => {
                (CuddError::InternalError, Some(p.error_handler.get()), "Internal error.".into())
            }
            CuddErrorType::NoError => (CuddError::Unexpected, Some(p.error_handler.get()), "Unexpected error.".into()),
        };
        if let Some(h) = handler {
            h(&msg);
        }
        err
    }

    /// `DD::checkReturnValue(const void *)`.
    #[doc(alias = "DD::checkReturnValue")]
    pub(crate) fn check(&self, r: Option<DdNode>) -> Result<DdNode> {
        r.ok_or_else(|| self.dd_error(false))
    }

    /// `DD::checkReturnValue(int, int)`: `ok` is `result == expected`.
    pub(crate) fn check_int(&self, ok: bool) -> Result<()> {
        if ok {
            Ok(())
        } else {
            Err(self.dd_error(true))
        }
    }

    /// `Cudd::checkReturnValue(const void *)`.
    #[doc(alias = "Cudd::checkReturnValue")]
    pub(crate) fn mgr_check(&self, r: Option<DdNode>) -> Result<DdNode> {
        r.ok_or_else(|| self.mgr_error())
    }

    /// `Cudd::checkReturnValue(const int)`: `ok` is `result != 0`.
    pub(crate) fn mgr_check_int(&self, ok: bool) -> Result<()> {
        if ok {
            Ok(())
        } else {
            Err(self.mgr_error())
        }
    }

    /// Borrows the manager for direct use of the C-style API (port of
    /// `Cudd::getManager`).
    ///
    /// While the borrow is alive, cloning and dropping DDs is fine: their
    /// `Cudd_Ref`/`Cudd_RecursiveDeref` calls are queued and run, in order, at the
    /// next access to the manager. (So `check_zero_ref` and the reference counts
    /// read through this borrow do not yet include them.) Every other method of
    /// this module panics during the borrow, because it needs the manager too.
    ///
    /// # Panics
    ///
    /// If the manager is already borrowed.
    #[doc(alias = "Cudd::getManager")]
    pub fn manager(&self) -> RefMut<'_, DdManager> {
        self.resume_callback_panic();
        let Ok(mut dd) = self.p.manager.try_borrow_mut() else {
            panic!("{}", BUSY);
        };
        let pending = std::mem::take(&mut *self.p.pending.borrow_mut());
        apply_pending(&mut dd, pending);
        dd
    }
}

use std::io::Write as _;
