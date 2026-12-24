//! Port of class `Cudd` (the manager handle).

use std::cell::{Cell, RefCell};
use std::io::{BufRead, Write};
use std::rc::Rc;

use super::{c_bools, c_int, default_error, size, Abdd, Add, Bdd, Capsule, Cudd, DdHandle, Pfc, Result, Zdd};
use crate::cudd::apa::{self, DdApaDigit, DdApaNumber};
use crate::cudd::cudd_h::{
    CuddAggregationType, CuddErrorType, CuddHookType, CuddReorderingType, CuddValueType, DdHfp, DdOomfp, DdThfp,
    CUDD_CACHE_SLOTS, CUDD_OUT_OF_MEM, CUDD_UNIQUE_SLOTS,
};
use crate::cudd::cudd_int::{DdManager, DdNode, CUDD_CONST_INDEX, CUDD_MAXINDEX};
use crate::cudd::read::CFile;
use crate::mtr::MtrNode;

fn raw<D: DdHandle>(mgr: &Cudd, v: &[D]) -> Result<Vec<DdNode>> {
    v.iter()
        .map(|d| {
            mgr.check_same(d.cudd())?;
            Ok(d.node())
        })
        .collect()
}

/// [`raw`] for methods that cannot return a `Result`: panics on DDs of
/// another manager.
fn raw_or_panic<D: DdHandle>(mgr: &Cudd, v: &[D]) -> Vec<DdNode> {
    raw(mgr, v).unwrap_or_else(|e| panic!("{}", e))
}

/// `read(i)` for the four permutation readers. C returns -1 for an `i` that
/// is out of range and `CUDD_CONST_INDEX` for `CUDD_CONST_INDEX`.
fn perm_entry(i: i32, read: impl FnOnce(i32) -> i32) -> Option<usize> {
    let r = read(i);
    (r != CUDD_CONST_INDEX as i32).then(|| usize::try_from(r).ok()).flatten()
}

impl Default for Cudd {
    /// `Cudd()` with all default arguments.
    fn default() -> Cudd {
        Cudd::new()
    }
}

impl Clone for Cudd {
    /// Port of the copy constructor `Cudd(const Cudd &)`: another handle to the
    /// same manager. Assignment (`Cudd::operator=`) is `clone` followed by
    /// dropping the old handle.
    #[doc(alias = "Cudd::Cudd", alias = "Cudd::operator=")]
    fn clone(&self) -> Cudd {
        if self.verbose() {
            // Skipped during a `manager()` borrow, so that cloning never panics.
            if let Ok(mut dd) = self.p.manager.try_borrow_mut() {
                let _ = writeln!(dd.read_stdout(), "Cudd Copy Constructor");
            }
        }
        self.clone_quiet()
    }
}

impl std::fmt::Debug for Cudd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Cudd({:#x})", self.addr())
    }
}

/// Runs `f` with automatic reordering off, for the few operations that C does not
/// protect against a reordering that starts inside them.
pub(crate) fn without_autodyn<R>(dd: &mut DdManager, f: impl FnOnce(&mut DdManager) -> R) -> R {
    let saved = (dd.auto_dyn, dd.auto_dyn_z);
    (dd.auto_dyn, dd.auto_dyn_z) = (0, 0);
    let r = f(dd);
    (dd.auto_dyn, dd.auto_dyn_z) = saved;
    r
}

impl Cudd {
    pub(crate) fn clone_quiet(&self) -> Cudd {
        Cudd { p: Rc::clone(&self.p) }
    }

    pub(crate) fn addr(&self) -> usize {
        Rc::as_ptr(&self.p) as usize
    }

    /// Calls the error handler with `msg` (C++ `p->errorHandler(msg)`).
    pub(crate) fn call_error_handler(&self, msg: &str) {
        (self.p.error_handler.get())(msg);
    }

    // ------------------------------------------------------------------
    // Construction, handlers, names, verbosity.
    // ------------------------------------------------------------------

    /// Port of `Cudd::Cudd` with its default arguments: no variables,
    /// `CUDD_UNIQUE_SLOTS`, `CUDD_CACHE_SLOTS`, no memory limit.
    #[doc(alias = "Cudd::Cudd")]
    pub fn new() -> Cudd {
        Cudd::with_params(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0)
    }

    /// Port of `Cudd::Cudd(numVars, numVarsZ, numSlots, cacheSize, maxMemory)`
    /// (`Cudd_Init`).
    ///
    /// # Panics
    ///
    /// If the manager cannot be created (C++ calls the error handler with "Out
    /// of memory"), or if a number of variables does not fit C's `int`.
    #[doc(alias = "Capsule::Capsule")]
    pub fn with_params(num_vars: usize, num_vars_z: usize, num_slots: u32, cache_size: u32, max_memory: usize) -> Cudd {
        let (Some(n), Some(nz)) = (c_int(num_vars), c_int(num_vars_z)) else {
            panic!("Invalid argument: a number of variables does not fit C's int");
        };
        let manager = match DdManager::init(n as u32, nz as u32, num_slots, cache_size, max_memory) {
            Some(m) => m,
            None => panic!("Out of memory"),
        };
        Cudd {
            p: Rc::new(Capsule {
                manager: RefCell::new(manager),
                error_handler: Cell::new(default_error),
                timeout_handler: Cell::new(default_error),
                termination_handler: Cell::new(default_error),
                varnames: RefCell::new(Vec::new()),
                verbose: Cell::new(false),
                pending: RefCell::new(Vec::new()),
                callback_panic: Rc::new(RefCell::new(None)),
            }),
        }
    }

    /// Port of `Cudd::setHandler`: installs the error handler and returns the
    /// previous one.
    ///
    /// As in C++, a node limit exceeded by a DD method (such as
    /// [`Bdd::and_limit`]) is returned as `Err(CuddError::TooManyNodes)`
    /// without calling the handler.
    #[doc(alias = "Cudd::setHandler")]
    pub fn set_handler(&self, new_handler: Pfc) -> Pfc {
        self.p.error_handler.replace(new_handler)
    }

    /// Port of `Cudd::getHandler`.
    #[doc(alias = "Cudd::getHandler")]
    pub fn get_handler(&self) -> Pfc {
        self.p.error_handler.get()
    }

    /// Port of `Cudd::setTimeoutHandler`.
    #[doc(alias = "Cudd::setTimeoutHandler")]
    pub fn set_timeout_handler(&self, new_handler: Pfc) -> Pfc {
        self.p.timeout_handler.replace(new_handler)
    }

    /// Port of `Cudd::getTimeoutHandler`.
    #[doc(alias = "Cudd::getTimeoutHandler")]
    pub fn get_timeout_handler(&self) -> Pfc {
        self.p.timeout_handler.get()
    }

    /// Port of `Cudd::setTerminationHandler`.
    #[doc(alias = "Cudd::setTerminationHandler")]
    pub fn set_termination_handler(&self, new_handler: Pfc) -> Pfc {
        self.p.termination_handler.replace(new_handler)
    }

    /// Port of `Cudd::getTerminationHandler`.
    #[doc(alias = "Cudd::getTerminationHandler")]
    pub fn get_termination_handler(&self) -> Pfc {
        self.p.termination_handler.get()
    }

    /// Port of `Cudd::pushVariableName`. Names are used by [`Cudd::order_string`]
    /// (and by `Display for Bdd` once `Cudd_FactoredFormString` is ported) when
    /// every BDD variable has one.
    #[doc(alias = "Cudd::pushVariableName")]
    pub fn push_variable_name(&self, s: impl Into<String>) {
        self.p.varnames.borrow_mut().push(s.into());
    }

    /// Port of `Cudd::clearVariableNames`.
    #[doc(alias = "Cudd::clearVariableNames")]
    pub fn clear_variable_names(&self) {
        self.p.varnames.borrow_mut().clear();
    }

    /// Port of `Cudd::getVariableName`: the `i`-th pushed name (`None` where C++
    /// throws `std::out_of_range`).
    #[doc(alias = "Cudd::getVariableName")]
    pub fn get_variable_name(&self, i: usize) -> Option<String> {
        self.p.varnames.borrow().get(i).cloned()
    }

    /// Port of `Cudd::makeVerbose`: traces DD construction and destruction on the
    /// manager's stdout.
    #[doc(alias = "Cudd::makeVerbose")]
    pub fn make_verbose(&self) {
        self.p.verbose.set(true);
    }

    /// Port of `Cudd::makeTerse`.
    #[doc(alias = "Cudd::makeTerse")]
    pub fn make_terse(&self) {
        self.p.verbose.set(false);
    }

    /// Port of `Cudd::isVerbose`.
    #[doc(alias = "Cudd::isVerbose")]
    pub fn is_verbose(&self) -> bool {
        self.p.verbose.get()
    }

    /// Port of `Cudd::info` (`Cudd_PrintInfo`), on the manager's stdout.
    #[doc(alias = "Cudd::info")]
    pub fn info(&self) -> Result<()> {
        let r = self.op_out(|dd, out| dd.print_info(out));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::info` writing to `fp`.
    pub fn info_to(&self, fp: &mut dyn Write) -> Result<()> {
        let r = self.op(|dd| dd.print_info(fp));
        self.mgr_check_int(r != 0)
    }

    // ------------------------------------------------------------------
    // Variables and constants.
    // ------------------------------------------------------------------

    fn mk_bdd(&self, r: Option<DdNode>) -> Result<Bdd> {
        let n = self.mgr_check(r)?;
        Ok(Bdd::wrap(self, n))
    }

    fn mk_add(&self, r: Option<DdNode>) -> Result<Add> {
        let n = self.mgr_check(r)?;
        Ok(Add::wrap(self, n))
    }

    fn mk_zdd(&self, r: Option<DdNode>) -> Result<Zdd> {
        let n = self.mgr_check(r)?;
        Ok(Zdd::wrap(self, n))
    }

    /// Port of `Cudd::bddVar()`: a new BDD variable (`Cudd_bddNewVar`).
    #[doc(alias = "Cudd::bddVar")]
    #[doc(alias = "Cudd::bddVar()")]
    pub fn bdd_new_var(&self) -> Result<Bdd> {
        let r = self.op(|dd| dd.bdd_new_var());
        self.mk_bdd(r)
    }

    /// Port of `Cudd::bddVar(int)`: the BDD variable with index `index`
    /// (`Cudd_bddIthVar`), created if needed.
    #[doc(alias = "Cudd::bddVar(int)")]
    pub fn bdd_var(&self, index: usize) -> Result<Bdd> {
        let index = self.int(index)?;
        let r = self.op(|dd| dd.bdd_ith_var(index));
        self.mk_bdd(r)
    }

    /// Port of `Cudd::bddOne`.
    #[doc(alias = "Cudd::bddOne")]
    pub fn bdd_one(&self) -> Bdd {
        let n = self.with(|dd| dd.read_one());
        Bdd::wrap(self, n)
    }

    /// Port of `Cudd::bddZero` (`Cudd_ReadLogicZero`).
    #[doc(alias = "Cudd::bddZero")]
    pub fn bdd_zero(&self) -> Bdd {
        let n = self.with(|dd| dd.read_logic_zero());
        Bdd::wrap(self, n)
    }

    /// Port of `Cudd::addVar()`: a new ADD variable (`Cudd_addNewVar`).
    #[doc(alias = "Cudd::addVar")]
    #[doc(alias = "Cudd::addVar()")]
    pub fn add_new_var(&self) -> Result<Add> {
        let r = self.op(|dd| dd.add_new_var());
        self.mk_add(r)
    }

    /// Port of `Cudd::addVar(int)` (`Cudd_addIthVar`).
    #[doc(alias = "Cudd::addVar(int)")]
    pub fn add_var(&self, index: usize) -> Result<Add> {
        self.plain_vars(|| {
            let index = self.int(index)?;
            let r = self.op(|dd| dd.add_ith_var(index));
            self.mk_add(r)
        })
    }

    /// Port of `Cudd::addOne`.
    #[doc(alias = "Cudd::addOne")]
    pub fn add_one(&self) -> Add {
        let n = self.with(|dd| dd.read_one());
        Add::wrap(self, n)
    }

    /// Port of `Cudd::addZero` (`Cudd_ReadZero`).
    #[doc(alias = "Cudd::addZero")]
    pub fn add_zero(&self) -> Add {
        let n = self.with(|dd| dd.read_zero());
        Add::wrap(self, n)
    }

    /// Port of `Cudd::constant` (`Cudd_addConst`).
    #[doc(alias = "Cudd::constant")]
    pub fn constant(&self, c: CuddValueType) -> Result<Add> {
        let r = self.op(|dd| dd.add_const(c));
        self.mk_add(r)
    }

    /// Port of `Cudd::plusInfinity`.
    #[doc(alias = "Cudd::plusInfinity")]
    pub fn plus_infinity(&self) -> Add {
        let n = self.with(|dd| dd.read_plus_infinity());
        Add::wrap(self, n)
    }

    /// Port of `Cudd::minusInfinity`.
    #[doc(alias = "Cudd::minusInfinity")]
    pub fn minus_infinity(&self) -> Add {
        let n = self.with(|dd| dd.read_minus_infinity());
        Add::wrap(self, n)
    }

    /// Port of `Cudd::zddVar` (`Cudd_zddIthVar`): the family of all the
    /// subsets of the manager's ZDD variables that contain `index` (the ZDD
    /// of the function `x_index`), not the single set `{index}`. That one is
    /// `mgr.zdd_empty_set_family().change(index)`.
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::with_vars(0, 4);
    /// assert_eq!(mgr.zdd_var(1)?.count_u64(), Some(8)); // 2^3 sets contain 1
    /// assert_eq!(mgr.zdd_empty_set_family().change(1)?.count_u64(), Some(1));
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "Cudd::zddVar")]
    pub fn zdd_var(&self, index: usize) -> Result<Zdd> {
        let index = self.int(index)?;
        // C builds an illegal ZDD if a reordering starts inside (CD-065).
        let r = self.op(|dd| without_autodyn(dd, |dd| dd.zdd_ith_var(index)));
        self.mk_zdd(r)
    }

    /// Port of `Cudd::zddOne` (`Cudd_ReadZddOne`): the ZDD of the universe of
    /// the variables with index `>= i`, that is the family of all subsets of
    /// these variables (`2^(n - i)` sets with `n` ZDD variables). `zdd_one(0)`
    /// is the power set of all the ZDD variables; `zdd_one(n)` is `{{}}`
    /// ([`Cudd::zdd_empty_set_family`]). The result depends on the number of
    /// ZDD variables that exist when it is called.
    #[doc(alias = "Cudd::zddOne")]
    pub fn zdd_one(&self, i: usize) -> Result<Zdd> {
        let i = self.int(i)?;
        let r = self.op(|dd| dd.read_zdd_one(i));
        self.mk_zdd(r)
    }

    /// Port of `Cudd::zddZero` (`Cudd_ReadZero`): the empty family.
    #[doc(alias = "Cudd::zddZero")]
    pub fn zdd_zero(&self) -> Zdd {
        let n = self.with(|dd| dd.read_zero());
        Zdd::wrap(self, n)
    }

    /// Port of `Cudd::addNewVarAtLevel`: a new variable, with the next free
    /// index, at position `level` of the order.
    #[doc(alias = "Cudd::addNewVarAtLevel")]
    pub fn add_new_var_at_level(&self, level: usize) -> Result<Add> {
        let level = self.int(level)?;
        let r = self.op(|dd| dd.add_new_var_at_level(level));
        self.mk_add(r)
    }

    /// Port of `Cudd::bddNewVarAtLevel`: a new variable, with the next free
    /// index, at position `level` of the order.
    #[doc(alias = "Cudd::bddNewVarAtLevel")]
    pub fn bdd_new_var_at_level(&self, level: usize) -> Result<Bdd> {
        let level = self.int(level)?;
        let r = self.op(|dd| dd.bdd_new_var_at_level(level));
        self.mk_bdd(r)
    }

    /// Port of `Cudd::ReadVars`: the projection function of variable `i`,
    /// `Err(CuddError::Unexpected)` if it does not exist (unlike
    /// [`Cudd::bdd_var`], which creates it).
    #[doc(alias = "Cudd::ReadVars")]
    pub fn read_vars(&self, i: usize) -> Result<Bdd> {
        let i = self.int(i)?;
        let r = self.op(|dd| dd.read_vars(i));
        self.mk_bdd(r)
    }

    /// Port of `Cudd::background` (`Cudd_ReadBackground`).
    #[doc(alias = "Cudd::background")]
    pub fn background(&self) -> Add {
        let n = self.with(|dd| dd.read_background());
        Add::wrap(self, n)
    }

    /// Port of `Cudd::SetBackground`.
    #[doc(alias = "Cudd::SetBackground")]
    pub fn set_background(&self, bg: &Add) {
        if !self.same(&bg.mgr) {
            let msg = "Background comes from different manager.";
            self.call_error_handler(msg);
            panic!("{}", msg);
        }
        self.with(|dd| dd.set_background(bg.node));
    }

    // ------------------------------------------------------------------
    // Time limits and callbacks.
    // ------------------------------------------------------------------

    /// Port of `Cudd::ReadStartTime`.
    #[doc(alias = "Cudd::ReadStartTime")]
    pub fn read_start_time(&self) -> u64 {
        self.with(|dd| dd.read_start_time())
    }

    /// Port of `Cudd::ReadElapsedTime`.
    #[doc(alias = "Cudd::ReadElapsedTime")]
    pub fn read_elapsed_time(&self) -> u64 {
        self.with(|dd| dd.read_elapsed_time())
    }

    /// Port of `Cudd::SetStartTime`.
    #[doc(alias = "Cudd::SetStartTime")]
    pub fn set_start_time(&self, st: u64) {
        self.with(|dd| dd.set_start_time(st))
    }

    /// Port of `Cudd::ResetStartTime`.
    #[doc(alias = "Cudd::ResetStartTime")]
    pub fn reset_start_time(&self) {
        self.with(|dd| dd.reset_start_time())
    }

    /// Port of `Cudd::ReadTimeLimit`.
    #[doc(alias = "Cudd::ReadTimeLimit")]
    pub fn read_time_limit(&self) -> u64 {
        self.with(|dd| dd.read_time_limit())
    }

    /// Port of `Cudd::SetTimeLimit`: sets a time limit in milliseconds and
    /// returns the old one.
    #[doc(alias = "Cudd::SetTimeLimit")]
    pub fn set_time_limit(&self, tl: u64) -> u64 {
        self.with(|dd| dd.set_time_limit(tl))
    }

    /// Port of `Cudd::UpdateTimeLimit`.
    #[doc(alias = "Cudd::UpdateTimeLimit")]
    pub fn update_time_limit(&self) {
        self.with(|dd| dd.update_time_limit())
    }

    /// Port of `Cudd::IncreaseTimeLimit`.
    #[doc(alias = "Cudd::IncreaseTimeLimit")]
    pub fn increase_time_limit(&self, increase: u64) {
        self.with(|dd| dd.increase_time_limit(increase))
    }

    /// Port of `Cudd::UnsetTimeLimit`.
    #[doc(alias = "Cudd::UnsetTimeLimit")]
    pub fn unset_time_limit(&self) {
        self.with(|dd| dd.unset_time_limit())
    }

    /// Port of `Cudd::TimeLimited`.
    #[doc(alias = "Cudd::TimeLimited")]
    pub fn time_limited(&self) -> bool {
        self.with(|dd| dd.time_limited()) != 0
    }

    /// Port of `Cudd::RegisterTerminationCallback`. The C callback argument is
    /// captured by the closure.
    ///
    /// The callback runs while the manager is busy, so it must not use this
    /// module: any method of a `Cudd` or a DD panics there. If the callback
    /// panics, the panic is caught, the running operation is told to terminate
    /// (so it releases its intermediate results, as on `CUDD_TERMINATION`), and
    /// the panic is resumed when the operation returns. Until the callback is
    /// unregistered the manager owns it: a callback that captures a `Cudd` or a
    /// DD of this manager keeps the manager alive (an `Rc` cycle), and it is
    /// freed only by [`Cudd::unregister_termination_callback`].
    #[doc(alias = "Cudd::RegisterTerminationCallback")]
    pub fn register_termination_callback(&self, mut callback: DdThfp) {
        let slot = Rc::clone(&self.p.callback_panic);
        let wrapped: DdThfp = Box::new(move || {
            if slot.borrow().is_some() {
                return true; // already panicked: keep asking to terminate
            }
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(&mut callback)) {
                Ok(stop) => stop,
                Err(payload) => {
                    *slot.borrow_mut() = Some(payload);
                    true
                }
            }
        });
        self.with(|dd| dd.register_termination_callback(wrapped))
    }

    /// Port of `Cudd::UnregisterTerminationCallback`.
    #[doc(alias = "Cudd::UnregisterTerminationCallback")]
    pub fn unregister_termination_callback(&self) {
        self.with(|dd| dd.unregister_termination_callback())
    }

    /// Port of `Cudd::RegisterOutOfMemoryCallback`.
    #[doc(alias = "Cudd::RegisterOutOfMemoryCallback")]
    pub fn register_out_of_memory_callback(&self, callback: DdOomfp) -> DdOomfp {
        self.with(|dd| dd.register_out_of_memory_callback(callback))
    }

    /// Port of `Cudd::UnregisterOutOfMemoryCallback`.
    #[doc(alias = "Cudd::UnregisterOutOfMemoryCallback")]
    pub fn unregister_out_of_memory_callback(&self) {
        self.with(|dd| dd.unregister_out_of_memory_callback())
    }

    /// Port of `Cudd::InstallOutOfMemoryHandler` (`Cudd_InstallOutOfMemoryHandler`).
    #[doc(alias = "Cudd::InstallOutOfMemoryHandler")]
    pub fn install_out_of_memory_handler(&self, new_handler: DdOomfp) -> DdOomfp {
        crate::cudd::api::install_out_of_memory_handler(new_handler)
    }

    // ------------------------------------------------------------------
    // Reordering parameters.
    // ------------------------------------------------------------------

    /// Port of `Cudd::AutodynEnable` (C++ default method: `CUDD_REORDER_SIFT`).
    #[doc(alias = "Cudd::AutodynEnable")]
    pub fn autodyn_enable(&self, method: CuddReorderingType) {
        self.with(|dd| dd.autodyn_enable(method))
    }

    /// Port of `Cudd::AutodynDisable`.
    #[doc(alias = "Cudd::AutodynDisable")]
    pub fn autodyn_disable(&self) {
        self.with(|dd| dd.autodyn_disable())
    }

    /// Port of `Cudd::ReorderingStatus`: whether automatic reordering is on, and
    /// the method.
    #[doc(alias = "Cudd::ReorderingStatus")]
    pub fn reordering_status(&self) -> (bool, CuddReorderingType) {
        let (r, m) = self.with(|dd| dd.reordering_status());
        (r != 0, m)
    }

    /// Port of `Cudd::AutodynEnableZdd`.
    #[doc(alias = "Cudd::AutodynEnableZdd")]
    pub fn autodyn_enable_zdd(&self, method: CuddReorderingType) {
        self.with(|dd| dd.autodyn_enable_zdd(method))
    }

    /// Port of `Cudd::AutodynDisableZdd`.
    #[doc(alias = "Cudd::AutodynDisableZdd")]
    pub fn autodyn_disable_zdd(&self) {
        self.with(|dd| dd.autodyn_disable_zdd())
    }

    /// Port of `Cudd::ReorderingStatusZdd`.
    #[doc(alias = "Cudd::ReorderingStatusZdd")]
    pub fn reordering_status_zdd(&self) -> (bool, CuddReorderingType) {
        let (r, m) = self.with(|dd| dd.reordering_status_zdd());
        (r != 0, m)
    }

    /// Port of `Cudd::zddRealignmentEnabled`.
    #[doc(alias = "Cudd::zddRealignmentEnabled")]
    pub fn zdd_realignment_enabled(&self) -> bool {
        self.with(|dd| dd.zdd_realignment_enabled()) != 0
    }

    /// Port of `Cudd::zddRealignEnable`.
    #[doc(alias = "Cudd::zddRealignEnable")]
    pub fn zdd_realign_enable(&self) {
        self.with(|dd| dd.zdd_realign_enable())
    }

    /// Port of `Cudd::zddRealignDisable`.
    #[doc(alias = "Cudd::zddRealignDisable")]
    pub fn zdd_realign_disable(&self) {
        self.with(|dd| dd.zdd_realign_disable())
    }

    /// Port of `Cudd::bddRealignmentEnabled`.
    #[doc(alias = "Cudd::bddRealignmentEnabled")]
    pub fn bdd_realignment_enabled(&self) -> bool {
        self.with(|dd| dd.bdd_realignment_enabled()) != 0
    }

    /// Port of `Cudd::bddRealignEnable`.
    #[doc(alias = "Cudd::bddRealignEnable")]
    pub fn bdd_realign_enable(&self) {
        self.with(|dd| dd.bdd_realign_enable())
    }

    /// Port of `Cudd::bddRealignDisable`.
    #[doc(alias = "Cudd::bddRealignDisable")]
    pub fn bdd_realign_disable(&self) {
        self.with(|dd| dd.bdd_realign_disable())
    }

    /// Port of `Cudd::ReduceHeap` (C++ default heuristic: `CUDD_REORDER_SIFT`):
    /// reorders the BDD variables now, unless the manager has fewer than
    /// `minsize` live nodes.
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::obj::{Bdd, Cudd};
    /// use cudd::CUDD_REORDER_SIFT;
    /// let mgr = Cudd::new();
    /// let v: Vec<Bdd> = (0..6).map(|i| mgr.bdd_var(i)).collect::<Result<_, _>>()?;
    /// // x0 y0 | x1 y1 | x2 y2 in the bad order x0 x1 x2 y0 y1 y2.
    /// let f = (&v[0] & &v[3]) | (&v[1] & &v[4]) | (&v[2] & &v[5]);
    /// assert_eq!(f.node_count(), 15);
    /// mgr.reduce_heap(CUDD_REORDER_SIFT, 0)?;
    /// assert_eq!(f.node_count(), 7); // f is unchanged as a function
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "Cudd::ReduceHeap")]
    pub fn reduce_heap(&self, heuristic: CuddReorderingType, minsize: usize) -> Result<()> {
        let minsize = self.int(minsize)?;
        let r = self.op(|dd| dd.reduce_heap(heuristic, minsize));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::zddReduceHeap`: [`Cudd::reduce_heap`] for the ZDD
    /// variables.
    #[doc(alias = "Cudd::zddReduceHeap")]
    pub fn zdd_reduce_heap(&self, heuristic: CuddReorderingType, minsize: usize) -> Result<()> {
        let minsize = self.int(minsize)?;
        let r = self.op(|dd| dd.zdd_reduce_heap(heuristic, minsize));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::ReadReorderings`.
    #[doc(alias = "Cudd::ReadReorderings")]
    pub fn read_reorderings(&self) -> u32 {
        self.with(|dd| dd.read_reorderings())
    }

    /// Port of `Cudd::ReadMaxReorderings`.
    #[doc(alias = "Cudd::ReadMaxReorderings")]
    pub fn read_max_reorderings(&self) -> u32 {
        self.with(|dd| dd.read_max_reorderings())
    }

    /// Port of `Cudd::SetMaxReorderings`.
    #[doc(alias = "Cudd::SetMaxReorderings")]
    pub fn set_max_reorderings(&self, mr: u32) {
        self.with(|dd| dd.set_max_reorderings(mr))
    }

    /// Port of `Cudd::ReadReorderingTime`.
    #[doc(alias = "Cudd::ReadReorderingTime")]
    pub fn read_reordering_time(&self) -> i64 {
        self.with(|dd| dd.read_reordering_time())
    }

    /// Port of `Cudd::ReadSiftMaxVar`.
    #[doc(alias = "Cudd::ReadSiftMaxVar")]
    pub fn read_sift_max_var(&self) -> usize {
        self.with(|dd| dd.read_sift_max_var()).max(0) as usize
    }

    /// Port of `Cudd::SetSiftMaxVar`.
    ///
    /// # Panics
    ///
    /// If `smv` does not fit C's `int`.
    #[doc(alias = "Cudd::SetSiftMaxVar")]
    pub fn set_sift_max_var(&self, smv: usize) {
        let smv = c_int(smv).expect("Invalid argument: set_sift_max_var with a number that does not fit C's int");
        self.with(|dd| dd.set_sift_max_var(smv))
    }

    /// Port of `Cudd::ReadSiftMaxSwap`.
    #[doc(alias = "Cudd::ReadSiftMaxSwap")]
    pub fn read_sift_max_swap(&self) -> usize {
        self.with(|dd| dd.read_sift_max_swap()).max(0) as usize
    }

    /// Port of `Cudd::SetSiftMaxSwap`.
    ///
    /// # Panics
    ///
    /// If `sms` does not fit C's `int`.
    #[doc(alias = "Cudd::SetSiftMaxSwap")]
    pub fn set_sift_max_swap(&self, sms: usize) {
        let sms = c_int(sms).expect("Invalid argument: set_sift_max_swap with a number that does not fit C's int");
        self.with(|dd| dd.set_sift_max_swap(sms))
    }

    /// Port of `Cudd::ReadMaxGrowth`.
    #[doc(alias = "Cudd::ReadMaxGrowth")]
    pub fn read_max_growth(&self) -> f64 {
        self.with(|dd| dd.read_max_growth())
    }

    /// Port of `Cudd::SetMaxGrowth`.
    #[doc(alias = "Cudd::SetMaxGrowth")]
    pub fn set_max_growth(&self, mg: f64) {
        self.with(|dd| dd.set_max_growth(mg))
    }

    /// Port of `Cudd::ReadTree`.
    #[doc(alias = "Cudd::ReadTree")]
    pub fn read_tree(&self) -> Option<MtrNode> {
        self.with(|dd| dd.read_tree())
    }

    /// Port of `Cudd::SetTree`. The tree must be built in `manager().mtr_mut()`.
    #[doc(alias = "Cudd::SetTree")]
    pub fn set_tree(&self, tree: Option<MtrNode>) {
        self.with(|dd| dd.set_tree(tree))
    }

    /// Port of `Cudd::FreeTree`.
    #[doc(alias = "Cudd::FreeTree")]
    pub fn free_tree(&self) {
        self.with(|dd| dd.free_tree())
    }

    /// Port of `Cudd::MakeTreeNode`: creates a variable group of `size`
    /// variables starting at index `low` (`type_` is `MTR_DEFAULT` or
    /// `MTR_FIXED`). Like C++, a failure is `None` and is not reported to
    /// the error handler.
    #[doc(alias = "Cudd::MakeTreeNode")]
    pub fn make_tree_node(&self, low: usize, size: usize, type_: u32) -> Option<MtrNode> {
        let (low, size) = (c_int(low)?, c_int(size)?);
        self.with(|dd| dd.make_tree_node(low as u32, size as u32, type_))
    }

    /// Port of `Cudd::ShuffleHeap`: reorders the variables so that
    /// `permutation[i]` is the index of the variable at level `i`.
    ///
    /// # Errors
    ///
    /// `Err(CuddError::InvalidArg)` if the first `read_size()` entries of
    /// `permutation` are not a permutation of `0..read_size()`.
    #[doc(alias = "Cudd::ShuffleHeap")]
    pub fn shuffle_heap(&self, permutation: &[usize]) -> Result<()> {
        let permutation = self.permutation(permutation, self.read_size())?;
        let r = self.op(|dd| dd.shuffle_heap(&permutation));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::SymmProfile`: prints the symmetry groups between
    /// levels `lower` and `upper` inclusive (on the manager's stdout).
    ///
    /// # Panics
    ///
    /// If `lower <= upper` and `upper` is not a level (C reads past its table).
    #[doc(alias = "Cudd::SymmProfile")]
    pub fn symm_profile(&self, lower: usize, upper: usize) {
        assert!(lower > upper || upper < self.read_size(), "Invalid argument: symm_profile with a level that does not exist");
        if let (Some(lower), Some(upper)) = (c_int(lower), c_int(upper)) {
            self.with(|dd| dd.symm_profile(lower, upper))
        }
    }

    /// Port of `Cudd::MakeZddTreeNode`: creates a ZDD variable group of
    /// `size` variables starting at index `low` (`type_` is `MTR_DEFAULT` or
    /// `MTR_FIXED`). Like C++, a failure is `None` and is not reported to
    /// the error handler.
    #[doc(alias = "Cudd::MakeZddTreeNode")]
    pub fn make_zdd_tree_node(&self, low: usize, size: usize, type_: u32) -> Option<MtrNode> {
        let (low, size) = (c_int(low)?, c_int(size)?);
        self.with(|dd| dd.make_zdd_tree_node(low as u32, size as u32, type_))
    }

    /// Port of `Cudd::zddShuffleHeap`: reorders the ZDD variables so that
    /// `permutation[i]` is the index of the ZDD variable at level `i`.
    ///
    /// # Errors
    ///
    /// `Err(CuddError::InvalidArg)` if the first `read_zdd_size()` entries of
    /// `permutation` are not a permutation of `0..read_zdd_size()`.
    #[doc(alias = "Cudd::zddShuffleHeap")]
    pub fn zdd_shuffle_heap(&self, permutation: &[usize]) -> Result<()> {
        let permutation = self.permutation(permutation, self.read_zdd_size())?;
        let r = self.op(|dd| dd.zdd_shuffle_heap(&permutation));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::zddSymmProfile`: prints the ZDD symmetry groups between
    /// levels `lower` (inclusive) and `upper` (exclusive, unlike
    /// [`Cudd::symm_profile`]; as in C) on the manager's stdout.
    ///
    /// # Panics
    ///
    /// If `lower < upper` and `upper` is more than the number of ZDD variables.
    #[doc(alias = "Cudd::zddSymmProfile")]
    pub fn zdd_symm_profile(&self, lower: usize, upper: usize) {
        assert!(lower >= upper || upper <= self.read_zdd_size(), "Invalid argument: zdd_symm_profile with a level that does not exist");
        if let (Some(lower), Some(upper)) = (c_int(lower), c_int(upper)) {
            self.with(|dd| dd.zdd_symm_profile(lower, upper))
        }
    }

    /// Port of `Cudd::PrintLinear`: prints the linear transform matrix (on
    /// the manager's stdout).
    #[doc(alias = "Cudd::PrintLinear")]
    pub fn print_linear(&self) -> Result<()> {
        let r = self.op(|dd| dd.print_linear());
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::ReadLinear`: the entry in row `x` and column `y` of the
    /// linear transform matrix. It exists only after a linear reordering
    /// (`CUDD_REORDER_LINEAR`) of all the present variables.
    ///
    /// # Panics
    ///
    /// If `x` or `y` is not a variable index, or there is no matrix.
    #[doc(alias = "Cudd::ReadLinear")]
    pub fn read_linear(&self, x: usize, y: usize) -> bool {
        self.with(|dd| {
            let n = size(dd.read_size());
            let ok = x < n && y < n && dd.linear_size == dd.read_size() && !dd.linear.is_empty();
            assert!(ok, "Invalid argument: read_linear without a matrix entry for the variables");
            dd.read_linear(x as i32, y as i32) != 0
        })
    }

    /// Port of `Cudd::ReadPerm`: the level of variable `i`, or `None` if there is none (C
    /// returns -1, or `CUDD_CONST_INDEX` for that index).
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::with_vars(3, 0);
    /// mgr.shuffle_heap(&[2, 0, 1])?; // variable 2 on top
    /// assert_eq!(mgr.read_perm(2), Some(0));
    /// assert_eq!(mgr.read_inv_perm(0), Some(2));
    /// assert_eq!(mgr.read_perm(3), None);
    /// let order: Vec<usize> = (0..mgr.read_size()).map_while(|l| mgr.read_inv_perm(l)).collect();
    /// mgr.shuffle_heap(&order)?; // no cast
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "Cudd::ReadPerm")]
    pub fn read_perm(&self, i: usize) -> Option<usize> {
        perm_entry(c_int(i)?, |i| self.with(|dd| dd.read_perm(i)))
    }

    /// Port of `Cudd::ReadPermZdd`: the level of ZDD variable `i`, or `None` if there is none (C
    /// returns -1, or `CUDD_CONST_INDEX` for that index).
    #[doc(alias = "Cudd::ReadPermZdd")]
    pub fn read_perm_zdd(&self, i: usize) -> Option<usize> {
        perm_entry(c_int(i)?, |i| self.with(|dd| dd.read_perm_zdd(i)))
    }

    /// Port of `Cudd::ReadInvPerm`: the index of the variable at level `i`, or `None` if there is none (C
    /// returns -1, or `CUDD_CONST_INDEX` for that index).
    #[doc(alias = "Cudd::ReadInvPerm")]
    pub fn read_inv_perm(&self, i: usize) -> Option<usize> {
        perm_entry(c_int(i)?, |i| self.with(|dd| dd.read_inv_perm(i)))
    }

    /// Port of `Cudd::ReadInvPermZdd`: the index of the ZDD variable at level `i`, or `None` if there is none (C
    /// returns -1, or `CUDD_CONST_INDEX` for that index).
    #[doc(alias = "Cudd::ReadInvPermZdd")]
    pub fn read_inv_perm_zdd(&self, i: usize) -> Option<usize> {
        perm_entry(c_int(i)?, |i| self.with(|dd| dd.read_inv_perm_zdd(i)))
    }

    /// Port of `Cudd::ReadGroupcheck`.
    #[doc(alias = "Cudd::ReadGroupcheck")]
    pub fn read_groupcheck(&self) -> CuddAggregationType {
        self.with(|dd| dd.read_groupcheck())
    }

    /// Port of `Cudd::SetGroupcheck`.
    #[doc(alias = "Cudd::SetGroupcheck")]
    pub fn set_groupcheck(&self, gc: CuddAggregationType) {
        self.with(|dd| dd.set_groupcheck(gc))
    }

    /// Port of `Cudd::ReadRecomb`.
    #[doc(alias = "Cudd::ReadRecomb")]
    pub fn read_recomb(&self) -> i32 {
        self.with(|dd| dd.read_recomb())
    }

    /// Port of `Cudd::SetRecomb`.
    #[doc(alias = "Cudd::SetRecomb")]
    pub fn set_recomb(&self, recomb: i32) {
        self.with(|dd| dd.set_recomb(recomb))
    }

    /// Port of `Cudd::ReadSymmviolation`.
    #[doc(alias = "Cudd::ReadSymmviolation")]
    pub fn read_symmviolation(&self) -> i32 {
        self.with(|dd| dd.read_symmviolation())
    }

    /// Port of `Cudd::SetSymmviolation`.
    #[doc(alias = "Cudd::SetSymmviolation")]
    pub fn set_symmviolation(&self, symmviolation: i32) {
        self.with(|dd| dd.set_symmviolation(symmviolation))
    }

    /// Port of `Cudd::ReadArcviolation`.
    #[doc(alias = "Cudd::ReadArcviolation")]
    pub fn read_arcviolation(&self) -> i32 {
        self.with(|dd| dd.read_arcviolation())
    }

    /// Port of `Cudd::SetArcviolation`.
    #[doc(alias = "Cudd::SetArcviolation")]
    pub fn set_arcviolation(&self, arcviolation: i32) {
        self.with(|dd| dd.set_arcviolation(arcviolation))
    }

    /// Port of `Cudd::ReadPopulationSize`.
    #[doc(alias = "Cudd::ReadPopulationSize")]
    pub fn read_population_size(&self) -> usize {
        self.with(|dd| dd.read_population_size()).max(0) as usize
    }

    /// Port of `Cudd::SetPopulationSize`.
    ///
    /// # Panics
    ///
    /// If `population_size` does not fit C's `int`.
    #[doc(alias = "Cudd::SetPopulationSize")]
    pub fn set_population_size(&self, population_size: usize) {
        let population_size = c_int(population_size).expect("Invalid argument: set_population_size with a number that does not fit C's int");
        self.with(|dd| dd.set_population_size(population_size))
    }

    /// Port of `Cudd::ReadNumberXovers`.
    #[doc(alias = "Cudd::ReadNumberXovers")]
    pub fn read_number_xovers(&self) -> usize {
        self.with(|dd| dd.read_number_xovers()).max(0) as usize
    }

    /// Port of `Cudd::SetNumberXovers`.
    ///
    /// # Panics
    ///
    /// If `number_xovers` does not fit C's `int`.
    #[doc(alias = "Cudd::SetNumberXovers")]
    pub fn set_number_xovers(&self, number_xovers: usize) {
        let number_xovers = c_int(number_xovers).expect("Invalid argument: set_number_xovers with a number that does not fit C's int");
        self.with(|dd| dd.set_number_xovers(number_xovers))
    }

    /// Port of `Cudd::ReadOrderRandomization`.
    #[doc(alias = "Cudd::ReadOrderRandomization")]
    pub fn read_order_randomization(&self) -> u32 {
        self.with(|dd| dd.read_order_randomization())
    }

    /// Port of `Cudd::SetOrderRandomization`.
    #[doc(alias = "Cudd::SetOrderRandomization")]
    pub fn set_order_randomization(&self, factor: u32) {
        self.with(|dd| dd.set_order_randomization(factor))
    }

    /// Port of `Cudd::ReadNextReordering`.
    #[doc(alias = "Cudd::ReadNextReordering")]
    pub fn read_next_reordering(&self) -> u32 {
        self.with(|dd| dd.read_next_reordering())
    }

    /// Port of `Cudd::SetNextReordering`.
    #[doc(alias = "Cudd::SetNextReordering")]
    pub fn set_next_reordering(&self, next: u32) {
        self.with(|dd| dd.set_next_reordering(next))
    }

    /// Port of `Cudd::ReadSwapSteps`.
    #[doc(alias = "Cudd::ReadSwapSteps")]
    pub fn read_swap_steps(&self) -> f64 {
        self.with(|dd| dd.read_swap_steps())
    }

    /// Port of `Cudd::EnableReorderingReporting`.
    #[doc(alias = "Cudd::EnableReorderingReporting")]
    pub fn enable_reordering_reporting(&self) -> Result<()> {
        let r = self.op(|dd| dd.enable_reordering_reporting());
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::DisableReorderingReporting`.
    #[doc(alias = "Cudd::DisableReorderingReporting")]
    pub fn disable_reordering_reporting(&self) -> Result<()> {
        let r = self.op(|dd| dd.disable_reordering_reporting());
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::ReorderingReporting`.
    #[doc(alias = "Cudd::ReorderingReporting")]
    pub fn reordering_reporting(&self) -> bool {
        self.with(|dd| dd.reordering_reporting()) != 0
    }

    // ------------------------------------------------------------------
    // Cache, unique table and memory statistics.
    // ------------------------------------------------------------------

    /// Port of `Cudd::ReadCacheSlots`.
    #[doc(alias = "Cudd::ReadCacheSlots")]
    pub fn read_cache_slots(&self) -> u32 {
        self.with(|dd| dd.read_cache_slots())
    }

    /// Port of `Cudd::ReadCacheUsedSlots`.
    #[doc(alias = "Cudd::ReadCacheUsedSlots")]
    pub fn read_cache_used_slots(&self) -> f64 {
        self.with(|dd| dd.read_cache_used_slots())
    }

    /// Port of `Cudd::ReadCacheLookUps`.
    #[doc(alias = "Cudd::ReadCacheLookUps")]
    pub fn read_cache_look_ups(&self) -> f64 {
        self.with(|dd| dd.read_cache_look_ups())
    }

    /// Port of `Cudd::ReadCacheHits`.
    #[doc(alias = "Cudd::ReadCacheHits")]
    pub fn read_cache_hits(&self) -> f64 {
        self.with(|dd| dd.read_cache_hits())
    }

    /// Port of `Cudd::ReadMinHit`.
    #[doc(alias = "Cudd::ReadMinHit")]
    pub fn read_min_hit(&self) -> u32 {
        self.with(|dd| dd.read_min_hit())
    }

    /// Port of `Cudd::SetMinHit`.
    #[doc(alias = "Cudd::SetMinHit")]
    pub fn set_min_hit(&self, hr: u32) {
        self.with(|dd| dd.set_min_hit(hr))
    }

    /// Port of `Cudd::ReadLooseUpTo`.
    #[doc(alias = "Cudd::ReadLooseUpTo")]
    pub fn read_loose_up_to(&self) -> u32 {
        self.with(|dd| dd.read_loose_up_to())
    }

    /// Port of `Cudd::SetLooseUpTo`.
    #[doc(alias = "Cudd::SetLooseUpTo")]
    pub fn set_loose_up_to(&self, lut: u32) {
        self.with(|dd| dd.set_loose_up_to(lut))
    }

    /// Port of `Cudd::ReadMaxCache`.
    #[doc(alias = "Cudd::ReadMaxCache")]
    pub fn read_max_cache(&self) -> u32 {
        self.with(|dd| dd.read_max_cache())
    }

    /// Port of `Cudd::ReadMaxCacheHard`.
    #[doc(alias = "Cudd::ReadMaxCacheHard")]
    pub fn read_max_cache_hard(&self) -> u32 {
        self.with(|dd| dd.read_max_cache_hard())
    }

    /// Port of `Cudd::SetMaxCacheHard`.
    #[doc(alias = "Cudd::SetMaxCacheHard")]
    pub fn set_max_cache_hard(&self, mc: u32) {
        self.with(|dd| dd.set_max_cache_hard(mc))
    }

    /// Port of `Cudd::ReadSize`: the number of BDD variables.
    #[doc(alias = "Cudd::ReadSize")]
    pub fn read_size(&self) -> usize {
        size(self.with(|dd| dd.read_size()))
    }

    /// Port of `Cudd::ReadZddSize`: the number of ZDD variables.
    #[doc(alias = "Cudd::ReadZddSize")]
    pub fn read_zdd_size(&self) -> usize {
        size(self.with(|dd| dd.read_zdd_size()))
    }

    /// Port of `Cudd::ReadSlots`.
    #[doc(alias = "Cudd::ReadSlots")]
    pub fn read_slots(&self) -> u32 {
        self.with(|dd| dd.read_slots())
    }

    /// Port of `Cudd::ReadKeys`.
    #[doc(alias = "Cudd::ReadKeys")]
    pub fn read_keys(&self) -> u32 {
        self.with(|dd| dd.read_keys())
    }

    /// Port of `Cudd::ReadDead`.
    #[doc(alias = "Cudd::ReadDead")]
    pub fn read_dead(&self) -> u32 {
        self.with(|dd| dd.read_dead())
    }

    /// Port of `Cudd::ReadMinDead`.
    #[doc(alias = "Cudd::ReadMinDead")]
    pub fn read_min_dead(&self) -> u32 {
        self.with(|dd| dd.read_min_dead())
    }

    /// Port of `Cudd::ReadGarbageCollections`.
    #[doc(alias = "Cudd::ReadGarbageCollections")]
    pub fn read_garbage_collections(&self) -> usize {
        size(self.with(|dd| dd.read_garbage_collections()))
    }

    /// Port of `Cudd::ReadGarbageCollectionTime`.
    #[doc(alias = "Cudd::ReadGarbageCollectionTime")]
    pub fn read_garbage_collection_time(&self) -> i64 {
        self.with(|dd| dd.read_garbage_collection_time())
    }

    /// Port of `Cudd::ReadEpsilon`.
    #[doc(alias = "Cudd::ReadEpsilon")]
    pub fn read_epsilon(&self) -> CuddValueType {
        self.with(|dd| dd.read_epsilon())
    }

    /// Port of `Cudd::SetEpsilon`.
    #[doc(alias = "Cudd::SetEpsilon")]
    pub fn set_epsilon(&self, ep: CuddValueType) {
        self.with(|dd| dd.set_epsilon(ep))
    }

    /// Port of `Cudd::GarbageCollectionEnabled`.
    #[doc(alias = "Cudd::GarbageCollectionEnabled")]
    pub fn garbage_collection_enabled(&self) -> bool {
        self.with(|dd| dd.garbage_collection_enabled()) != 0
    }

    /// Port of `Cudd::EnableGarbageCollection`.
    #[doc(alias = "Cudd::EnableGarbageCollection")]
    pub fn enable_garbage_collection(&self) {
        self.with(|dd| dd.enable_garbage_collection())
    }

    /// Port of `Cudd::DisableGarbageCollection`.
    #[doc(alias = "Cudd::DisableGarbageCollection")]
    pub fn disable_garbage_collection(&self) {
        self.with(|dd| dd.disable_garbage_collection())
    }

    /// Port of `Cudd::DeadAreCounted`.
    #[doc(alias = "Cudd::DeadAreCounted")]
    pub fn dead_are_counted(&self) -> bool {
        self.with(|dd| dd.dead_are_counted()) != 0
    }

    /// Port of `Cudd::TurnOnCountDead`.
    #[doc(alias = "Cudd::TurnOnCountDead")]
    pub fn turn_on_count_dead(&self) {
        self.with(|dd| dd.turn_on_count_dead())
    }

    /// Port of `Cudd::TurnOffCountDead`.
    #[doc(alias = "Cudd::TurnOffCountDead")]
    pub fn turn_off_count_dead(&self) {
        self.with(|dd| dd.turn_off_count_dead())
    }

    /// Port of `Cudd::ReadMemoryInUse`.
    #[doc(alias = "Cudd::ReadMemoryInUse")]
    pub fn read_memory_in_use(&self) -> usize {
        self.with(|dd| dd.read_memory_in_use())
    }

    /// Port of `Cudd::ReadPeakNodeCount`.
    #[doc(alias = "Cudd::ReadPeakNodeCount")]
    pub fn read_peak_node_count(&self) -> usize {
        self.with(|dd| dd.read_peak_node_count()).max(0) as usize
    }

    /// Port of `Cudd::ReadNodeCount`.
    #[doc(alias = "Cudd::ReadNodeCount")]
    pub fn read_node_count(&self) -> usize {
        self.with(|dd| dd.read_node_count()).max(0) as usize
    }

    /// Port of `Cudd::zddReadNodeCount`.
    #[doc(alias = "Cudd::zddReadNodeCount")]
    pub fn zdd_read_node_count(&self) -> usize {
        self.with(|dd| dd.zdd_read_node_count()).max(0) as usize
    }

    /// Port of `Cudd::ReadMaxLive`.
    #[doc(alias = "Cudd::ReadMaxLive")]
    pub fn read_max_live(&self) -> u32 {
        self.with(|dd| dd.read_max_live())
    }

    /// Port of `Cudd::SetMaxLive`.
    #[doc(alias = "Cudd::SetMaxLive")]
    pub fn set_max_live(&self, max_live: u32) {
        self.with(|dd| dd.set_max_live(max_live))
    }

    /// Port of `Cudd::ReadMaxMemory`.
    #[doc(alias = "Cudd::ReadMaxMemory")]
    pub fn read_max_memory(&self) -> usize {
        self.with(|dd| dd.read_max_memory())
    }

    /// Port of `Cudd::SetMaxMemory`: sets the memory limit (bytes) and returns
    /// the old one.
    #[doc(alias = "Cudd::SetMaxMemory")]
    pub fn set_max_memory(&self, max_memory: usize) -> usize {
        self.with(|dd| dd.set_max_memory(max_memory))
    }

    /// Port of `Cudd::Reserve`: reserves room for `amount` more
    /// BDD variables without creating them.
    #[doc(alias = "Cudd::Reserve")]
    pub fn reserve(&self, amount: usize) -> Result<()> {
        let amount = self.int(amount)?;
        let r = self.op(|dd| dd.reserve(amount));
        self.mgr_check_int(r != 0)
    }

    // ------------------------------------------------------------------
    // Hooks, error code, streams.
    // ------------------------------------------------------------------

    /// Port of `Cudd::AddHook`.
    #[doc(alias = "Cudd::AddHook")]
    pub fn add_hook(&self, f: DdHfp, where_: CuddHookType) -> Result<()> {
        let r = self.op(|dd| dd.add_hook(f, where_));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::RemoveHook`.
    #[doc(alias = "Cudd::RemoveHook")]
    pub fn remove_hook(&self, f: DdHfp, where_: CuddHookType) -> Result<()> {
        let r = self.op(|dd| dd.remove_hook(f, where_));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::IsInHook`.
    #[doc(alias = "Cudd::IsInHook")]
    pub fn is_in_hook(&self, f: DdHfp, where_: CuddHookType) -> bool {
        self.with(|dd| dd.is_in_hook(f, where_)) != 0
    }

    /// Port of `Cudd::ReadErrorCode`: the code left by the last operation of
    /// this module that ran, or by a C-style call made since through
    /// [`Cudd::manager`].
    ///
    /// An operation is a call that can fail in C (it builds a DD, allocates,
    /// reorders, prints or checks). It starts with a clear code, so the code
    /// of a failure lasts until the next operation. Reads such as
    /// [`Cudd::read_size`] or [`Bdd::node_count`], comparisons, settings,
    /// clones and drops keep it, and so does a call that is rejected before it
    /// runs (`Err(CuddError::InvalidArg)` from an argument check,
    /// `Err(CuddError::DifferentManager)`).
    ///
    /// ```
    /// use cudd::obj::{Cudd, CuddErrorType};
    /// let mgr = Cudd::new();
    /// let x = mgr.bdd_var(0)?;
    /// assert!(x.exist_abstract(&!&x).is_err()); // not a positive cube
    /// assert_eq!(mgr.read_size(), 1);
    /// assert_eq!(mgr.read_error_code(), CuddErrorType::InvalidArg);
    /// let _ = x.and(&mgr.bdd_one())?;
    /// assert_eq!(mgr.read_error_code(), CuddErrorType::NoError);
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    #[doc(alias = "Cudd::ReadErrorCode")]
    pub fn read_error_code(&self) -> CuddErrorType {
        self.with(|dd| dd.read_error_code())
    }

    /// Port of `Cudd::ClearErrorCode`. Not needed between operations, which
    /// clear the code themselves.
    #[doc(alias = "Cudd::ClearErrorCode")]
    pub fn clear_error_code(&self) {
        self.with(|dd| dd.clear_error_code())
    }

    /// Port of `Cudd::ReadStdout`: runs `f` on the manager's output stream.
    #[doc(alias = "Cudd::ReadStdout")]
    pub fn with_stdout<R>(&self, f: impl FnOnce(&mut dyn Write) -> R) -> R {
        self.with(|dd| f(dd.read_stdout()))
    }

    /// Port of `Cudd::SetStdout`: replaces the manager's output stream and
    /// returns the previous one.
    #[doc(alias = "Cudd::SetStdout")]
    pub fn set_stdout(&self, fp: Box<dyn Write>) -> Box<dyn Write> {
        self.with(|dd| dd.set_stdout(fp))
    }

    /// Port of `Cudd::ReadStderr`: runs `f` on the manager's error stream.
    #[doc(alias = "Cudd::ReadStderr")]
    pub fn with_stderr<R>(&self, f: impl FnOnce(&mut dyn Write) -> R) -> R {
        self.with(|dd| f(dd.read_stderr()))
    }

    /// Port of `Cudd::SetStderr`: replaces the manager's error stream and
    /// returns the previous one.
    #[doc(alias = "Cudd::SetStderr")]
    pub fn set_stderr(&self, fp: Box<dyn Write>) -> Box<dyn Write> {
        self.with(|dd| dd.set_stderr(fp))
    }

    /// Port of `Cudd::DebugCheck` (`Cudd_DebugCheck`).
    #[doc(alias = "Cudd::DebugCheck")]
    pub fn debug_check(&self) -> Result<()> {
        let r = self.op(|dd| dd.debug_check());
        self.mgr_check_int(r == 0)
    }

    /// Port of `Cudd::CheckKeys` (`Cudd_CheckKeys`).
    #[doc(alias = "Cudd::CheckKeys")]
    pub fn check_keys(&self) -> Result<()> {
        let r = self.op(|dd| dd.check_keys());
        self.mgr_check_int(r == 0)
    }

    // ------------------------------------------------------------------
    // Variable binding, random numbers, misc.
    // ------------------------------------------------------------------

    /// Port of `Cudd::bddBindVar`: prevents the sifting of the variable `index`
    /// (it still moves when others are sifted). `false` if there is no such
    /// variable.
    #[doc(alias = "Cudd::bddBindVar")]
    pub fn bdd_bind_var(&self, index: usize) -> bool {
        c_int(index).is_some_and(|i| self.with(|dd| dd.bdd_bind_var(i)) != 0)
    }

    /// Port of `Cudd::bddUnbindVar`: undoes [`Cudd::bdd_bind_var`]. `false` if
    /// there is no such variable.
    #[doc(alias = "Cudd::bddUnbindVar")]
    pub fn bdd_unbind_var(&self, index: usize) -> bool {
        c_int(index).is_some_and(|i| self.with(|dd| dd.bdd_unbind_var(i)) != 0)
    }

    /// Port of `Cudd::bddVarIsBound` (`false` if there is no such variable).
    #[doc(alias = "Cudd::bddVarIsBound")]
    pub fn bdd_var_is_bound(&self, index: usize) -> bool {
        c_int(index).is_some_and(|i| self.with(|dd| dd.bdd_var_is_bound(i)) != 0)
    }

    /// Port of `Cudd::Prime` (`Cudd_Prime`): the smallest prime `>= pr`.
    #[doc(alias = "Cudd::Prime")]
    pub fn prime(&self, pr: u32) -> u32 {
        crate::cudd::table::cudd_prime(pr)
    }

    /// Port of `Cudd::PrintVersion`.
    #[doc(alias = "Cudd::PrintVersion")]
    pub fn print_version(&self, fp: &mut dyn Write) {
        crate::cudd::util::print_version(fp)
    }

    /// Port of `Cudd::AverageDistance`.
    #[doc(alias = "Cudd::AverageDistance")]
    pub fn average_distance(&self) -> f64 {
        self.with(|dd| dd.average_distance())
    }

    /// Port of `Cudd::Random` (`Cudd_Random`, bit-exact with C).
    #[doc(alias = "Cudd::Random")]
    pub fn random(&self) -> i32 {
        self.with(|dd| dd.random())
    }

    /// Port of `Cudd::Srandom`.
    #[doc(alias = "Cudd::Srandom")]
    pub fn srandom(&self, seed: i32) {
        self.with(|dd| dd.srandom(seed))
    }

    /// Port of `Cudd::OrderString`: the variables in level order, by name if
    /// every variable has one, else as `x<index>`.
    #[doc(alias = "Cudd::OrderString")]
    pub fn order_string(&self) -> String {
        let names = self.p.varnames.borrow();
        self.with(|dd| {
            let nvars = dd.read_size();
            let has_names = names.len() == size(nvars);
            let mut s = String::new();
            for level in 0..nvars {
                if level > 0 {
                    s.push(' ');
                }
                let index = dd.read_inv_perm(level);
                if has_names {
                    s.push_str(&names[index as usize]);
                } else {
                    s.push_str(&format!("x{}", index));
                }
            }
            s
        })
    }

    // ------------------------------------------------------------------
    // Arbitrary-precision arithmetic.
    // ------------------------------------------------------------------

    /// Port of `Cudd::ApaNumberOfDigits`.
    #[doc(alias = "Cudd::ApaNumberOfDigits")]
    pub fn apa_number_of_digits(&self, binary_digits: i32) -> i32 {
        apa::apa_number_of_digits(binary_digits)
    }

    /// Port of `Cudd::NewApaNumber`: a zeroed number of `digits` digits.
    #[doc(alias = "Cudd::NewApaNumber")]
    pub fn new_apa_number(&self, digits: i32) -> DdApaNumber {
        vec![0; digits.max(0) as usize]
    }

    /// Port of `Cudd::ApaCopy`.
    #[doc(alias = "Cudd::ApaCopy")]
    pub fn apa_copy(&self, digits: i32, source: &[DdApaDigit], dest: &mut [DdApaDigit]) {
        apa::apa_copy(digits, source, dest)
    }

    /// Port of `Cudd::ApaAdd`: `sum = a + b`, returns the carry.
    #[doc(alias = "Cudd::ApaAdd")]
    pub fn apa_add(&self, digits: i32, a: &[DdApaDigit], b: &[DdApaDigit], sum: &mut [DdApaDigit]) -> DdApaDigit {
        apa::apa_add(digits, a, b, sum)
    }

    /// Port of `Cudd::ApaSubtract`: `diff = a - b`, returns the borrow.
    #[doc(alias = "Cudd::ApaSubtract")]
    pub fn apa_subtract(&self, digits: i32, a: &[DdApaDigit], b: &[DdApaDigit], diff: &mut [DdApaDigit]) -> DdApaDigit {
        apa::apa_subtract(digits, a, b, diff)
    }

    /// Port of `Cudd::ApaShortDivision`: returns the remainder.
    #[doc(alias = "Cudd::ApaShortDivision")]
    pub fn apa_short_division(
        &self,
        digits: i32,
        dividend: &[DdApaDigit],
        divisor: DdApaDigit,
        quotient: &mut [DdApaDigit],
    ) -> DdApaDigit {
        apa::apa_short_division(digits, dividend, divisor, quotient)
    }

    /// Port of `Cudd::ApaShiftRight`.
    #[doc(alias = "Cudd::ApaShiftRight")]
    pub fn apa_shift_right(&self, digits: i32, in_: DdApaDigit, a: &[DdApaDigit], b: &mut [DdApaDigit]) {
        apa::apa_shift_right(digits, in_, a, b)
    }

    /// Port of `Cudd::ApaSetToLiteral`.
    #[doc(alias = "Cudd::ApaSetToLiteral")]
    pub fn apa_set_to_literal(&self, digits: i32, number: &mut [DdApaDigit], literal: DdApaDigit) {
        apa::apa_set_to_literal(digits, number, literal)
    }

    /// Port of `Cudd::ApaPowerOfTwo`.
    #[doc(alias = "Cudd::ApaPowerOfTwo")]
    pub fn apa_power_of_two(&self, digits: i32, number: &mut [DdApaDigit], power: i32) {
        apa::apa_power_of_two(digits, number, power)
    }

    /// Port of `Cudd::ApaPrintHex` with `fp = stdout` (the manager's stdout).
    #[doc(alias = "Cudd::ApaPrintHex")]
    pub fn apa_print_hex(&self, digits: i32, number: &[DdApaDigit]) -> Result<()> {
        let r = self.op_out(|_, out| apa::apa_print_hex(out, digits, number));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::ApaPrintHex` writing to `fp`.
    pub fn apa_print_hex_to(&self, digits: i32, number: &[DdApaDigit], fp: &mut dyn Write) -> Result<()> {
        self.clear_error_code(); // no manager call: a failure is "Unexpected error."
        let r = apa::apa_print_hex(fp, digits, number);
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::ApaPrintDecimal` with `fp = stdout`.
    #[doc(alias = "Cudd::ApaPrintDecimal")]
    pub fn apa_print_decimal(&self, digits: i32, number: &[DdApaDigit]) -> Result<()> {
        let r = self.op_out(|_, out| apa::apa_print_decimal(out, digits, number));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::ApaPrintDecimal` writing to `fp`.
    pub fn apa_print_decimal_to(&self, digits: i32, number: &[DdApaDigit], fp: &mut dyn Write) -> Result<()> {
        self.clear_error_code(); // no manager call: a failure is "Unexpected error."
        let r = apa::apa_print_decimal(fp, digits, number);
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::ApaStringDecimal`.
    #[doc(alias = "Cudd::ApaStringDecimal")]
    pub fn apa_string_decimal(&self, digits: i32, number: &[DdApaDigit]) -> String {
        apa::apa_string_decimal(digits, number)
    }

    /// Port of `Cudd::ApaPrintExponential` with `fp = stdout`.
    #[doc(alias = "Cudd::ApaPrintExponential")]
    pub fn apa_print_exponential(&self, digits: i32, number: &[DdApaDigit], precision: i32) -> Result<()> {
        let r = self.op_out(|_, out| apa::apa_print_exponential(out, digits, number, precision));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::ApaPrintExponential` writing to `fp`.
    pub fn apa_print_exponential_to(
        &self,
        digits: i32,
        number: &[DdApaDigit],
        precision: i32,
        fp: &mut dyn Write,
    ) -> Result<()> {
        self.clear_error_code(); // no manager call: a failure is "Unexpected error."
        let r = apa::apa_print_exponential(fp, digits, number, precision);
        self.mgr_check_int(r != 0)
    }

    // ------------------------------------------------------------------
    // Functions of vectors of variables.
    // ------------------------------------------------------------------

    /// Port of `Cudd::Walsh` (`Cudd_addWalsh`).
    #[doc(alias = "Cudd::Walsh")]
    pub fn walsh(&self, x: &[Add], y: &[Add]) -> Result<Add> {
        let (xs, ys) = (raw(self, x)?, raw(self, y)?);
        let vars = self.with(|dd| xs.iter().chain(&ys).all(|&n| super::is_add_var(dd, n)));
        self.require(ys.len() >= xs.len() && vars)?;
        let n = self.int(xs.len())?;
        let r = self.op(|dd| dd.add_walsh(&xs, &ys, n));
        self.mk_add(r)
    }

    /// Port of `Cudd::addResidue` (`Cudd_addResidue`): the residue modulo `m`
    /// of the `n`-bit number held by the variables of index `top..top + n`
    /// (`options`: `CUDD_RESIDUE_DEFAULT`, `CUDD_RESIDUE_MSB`,
    /// `CUDD_RESIDUE_TC`).
    #[doc(alias = "Cudd::addResidue")]
    pub fn add_residue(&self, n: usize, m: i32, options: i32, top: usize) -> Result<Add> {
        self.plain_vars(|| {
            let (n, top) = (self.int(n)?, self.int(top)?);
            if !(n < 1 && m < 2) {
                // C divides by `m` and indexes the variables `top..top + n`.
                self.require(m >= 1 && (top as i64) + (n as i64) < CUDD_MAXINDEX as i64 - 1)?;
            }
            let r = self.op(|dd| dd.add_residue(n, m, options, top));
            self.mk_add(r)
        })
    }

    /// Port of `Cudd::Xgty`: `x > y` for the binary numbers `x` and `y` (`z` are
    /// the intermediate variables of the C interface).
    #[doc(alias = "Cudd::Xgty")]
    pub fn xgty(&self, z: &[Bdd], x: &[Bdd], y: &[Bdd]) -> Result<Bdd> {
        let (zs, xs, ys) = (raw(self, z)?, raw(self, x)?, raw(self, y)?);
        self.require(!zs.is_empty() && xs.len() >= zs.len() && ys.len() >= zs.len())?;
        let n = self.int(zs.len())?;
        let r = self.op(|dd| dd.xgty(n, &zs, &xs, &ys));
        self.mk_bdd(r)
    }

    /// Port of `Cudd::Xeqy(vector<BDD>, vector<BDD>)`: `x = y`.
    #[doc(alias = "Cudd::Xeqy")]
    pub fn xeqy(&self, x: &[Bdd], y: &[Bdd]) -> Result<Bdd> {
        let (xs, ys) = (raw(self, x)?, raw(self, y)?);
        self.require(!xs.is_empty() && ys.len() >= xs.len())?;
        let n = self.int(xs.len())?;
        let r = self.op(|dd| dd.xeqy(n, &xs, &ys));
        self.mk_bdd(r)
    }

    /// Port of `Cudd::Xeqy(vector<ADD>, vector<ADD>)`: the 0-1 ADD of `x = y`.
    /// (C++ passes `x` twice; this passes `x` and `y`.)
    pub fn add_xeqy(&self, x: &[Add], y: &[Add]) -> Result<Add> {
        let (xs, ys) = (raw(self, x)?, raw(self, y)?);
        let vars = self.with(|dd| xs.iter().chain(&ys).all(|&n| super::is_add_var(dd, n)));
        self.require(!xs.is_empty() && ys.len() >= xs.len() && vars)?;
        let n = self.int(xs.len())?;
        let r = self.op(|dd| dd.add_xeqy(n, &xs, &ys));
        self.mk_add(r)
    }

    /// Port of `Cudd::Dxygtdxz`.
    #[doc(alias = "Cudd::Dxygtdxz")]
    pub fn dxygtdxz(&self, x: &[Bdd], y: &[Bdd], z: &[Bdd]) -> Result<Bdd> {
        let (xs, ys, zs) = (raw(self, x)?, raw(self, y)?, raw(self, z)?);
        self.require(!xs.is_empty() && ys.len() >= xs.len() && zs.len() >= xs.len())?;
        let n = self.int(xs.len())?;
        let r = self.op(|dd| dd.dxygtdxz(n, &xs, &ys, &zs));
        self.mk_bdd(r)
    }

    /// Port of `Cudd::Dxygtdyz`.
    #[doc(alias = "Cudd::Dxygtdyz")]
    pub fn dxygtdyz(&self, x: &[Bdd], y: &[Bdd], z: &[Bdd]) -> Result<Bdd> {
        let (xs, ys, zs) = (raw(self, x)?, raw(self, y)?, raw(self, z)?);
        self.require(!xs.is_empty() && ys.len() >= xs.len() && zs.len() >= xs.len())?;
        let n = self.int(xs.len())?;
        let r = self.op(|dd| dd.dxygtdyz(n, &xs, &ys, &zs));
        self.mk_bdd(r)
    }

    /// Port of `Cudd::Inequality`: `x - y >= c`.
    #[doc(alias = "Cudd::Inequality")]
    pub fn inequality(&self, c: i32, x: &[Bdd], y: &[Bdd]) -> Result<Bdd> {
        let (xs, ys) = (raw(self, x)?, raw(self, y)?);
        // C asserts `N < 32` (debug).
        self.require(ys.len() >= xs.len() && xs.len() < 32)?;
        let n = self.int(xs.len())?;
        let r = self.op(|dd| dd.inequality(n, c, &xs, &ys));
        self.mk_bdd(r)
    }

    /// Port of `Cudd::Disequality`: `x - y != c`.
    #[doc(alias = "Cudd::Disequality")]
    pub fn disequality(&self, c: i32, x: &[Bdd], y: &[Bdd]) -> Result<Bdd> {
        let (xs, ys) = (raw(self, x)?, raw(self, y)?);
        // C asserts `N < 32` (debug); with 31 bits there is no terminal
        // case and the loop computes `c + 2`.
        self.require(ys.len() >= xs.len() && xs.len() < 32 && (xs.len() < 31 || c < i32::MAX - 1))?;
        let n = self.int(xs.len())?;
        let r = self.op(|dd| dd.disequality(n, c, &xs, &ys));
        self.mk_bdd(r)
    }

    /// Port of `Cudd::Interval`: `lower_b <= x <= upper_b`.
    #[doc(alias = "Cudd::Interval")]
    pub fn interval(&self, x: &[Bdd], lower_b: u32, upper_b: u32) -> Result<Bdd> {
        let xs = raw(self, x)?;
        let n = self.int(xs.len())?;
        let r = self.op(|dd| dd.bdd_interval(n, &xs, lower_b, upper_b));
        self.mk_bdd(r)
    }

    /// Port of `Cudd::Hamming` (`Cudd_addHamming`).
    #[doc(alias = "Cudd::Hamming")]
    pub fn hamming(&self, x_vars: &[Add], y_vars: &[Add]) -> Result<Add> {
        let (xs, ys) = (raw(self, x_vars)?, raw(self, y_vars)?);
        self.require(ys.len() >= xs.len())?;
        // Fixed C++ bug: `Cudd_addHamming` takes BDD variables (it calls
        // `Cudd_bddIte` on them), but C++ passes the ADD nodes, which crashes
        // C. Each ADD projection function is mapped to the BDD variable of
        // the same index; any other ADD is an invalid argument.
        let vars = self.with(|dd| xs.iter().chain(&ys).all(|&n| super::is_add_var(dd, n)));
        self.require(vars)?;
        let n = self.int(xs.len())?;
        let r = self.op(|dd| {
            // The variables exist (they are the variables of ADD nodes).
            let mut bdd_vars =
                |v: &[DdNode]| -> Option<Vec<DdNode>> { v.iter().map(|&x| dd.bdd_ith_var(dd.node_read_index(x) as i32)).collect() };
            let (bx, by) = (bdd_vars(&xs)?, bdd_vars(&ys)?);
            dd.add_hamming(&bx, &by, n)
        });
        self.mk_add(r)
    }

    /// Port of `Cudd::SharingSize`: the number of nodes of the DDs in `nodes`,
    /// shared nodes counted once.
    #[doc(alias = "Cudd::SharingSize")]
    pub fn sharing_size<D: DdHandle>(&self, nodes: &[D]) -> Result<usize> {
        let ns = raw(self, nodes)?;
        let r = self.op(|dd| dd.sharing_size(&ns));
        self.mgr_check_int(ns.is_empty() || r > 0)?;
        Ok(size(r))
    }

    /// Port of `Cudd::nodeCount`: like [`Cudd::sharing_size`] for BDDs.
    #[doc(alias = "Cudd::nodeCount")]
    pub fn node_count(&self, roots: &[Bdd]) -> Result<usize> {
        let ns = raw(self, roots)?;
        let r = self.op(|dd| dd.sharing_size(&ns));
        self.mgr_check_int(r > 0)?;
        Ok(size(r))
    }

    /// Port of `Cudd::VectorSupport`: the cube of the variables in the support
    /// of any of `roots`.
    #[doc(alias = "Cudd::VectorSupport")]
    pub fn vector_support<D: Abdd>(&self, roots: &[D]) -> Result<Bdd> {
        let ns = raw(self, roots)?;
        let r = self.op(|dd| dd.vector_support(&ns));
        self.mk_bdd(r)
    }

    /// Port of `Cudd::SupportIndices`: the indices of the variables in the
    /// support of any of `roots`.
    #[doc(alias = "Cudd::SupportIndices")]
    pub fn support_indices<D: Abdd>(&self, roots: &[D]) -> Vec<usize> {
        let ns = raw_or_panic(self, roots);
        self.with(|dd| dd.vector_support_indices(&ns)).into_iter().map(size).collect()
    }

    /// Port of `Cudd::VectorSupportSize`.
    #[doc(alias = "Cudd::VectorSupportSize")]
    pub fn vector_support_size<D: Abdd>(&self, roots: &[D]) -> Result<usize> {
        let ns = raw(self, roots)?;
        let r = self.op(|dd| dd.vector_support_size(&ns));
        self.mgr_check_int(r != CUDD_OUT_OF_MEM)?;
        Ok(size(r))
    }

    /// Port of `Cudd::bddComputeCube`: the cube of `vars`, where `phase[i]`
    /// says whether the literal of `vars[i]` is positive (`None`: all are).
    ///
    /// ```
    /// use cudd::obj::Cudd;
    /// let mgr = Cudd::new();
    /// let v = [mgr.bdd_var(0)?, mgr.bdd_var(1)?];
    /// assert!(mgr.bdd_compute_cube(&v, Some(&[true, false]))? == &v[0] & !&v[1]);
    /// # Ok::<(), cudd::obj::CuddError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// `Err(CuddError::InvalidArg)` if `phase` is shorter than `vars`.
    #[doc(alias = "Cudd::bddComputeCube")]
    pub fn bdd_compute_cube(&self, vars: &[Bdd], phase: Option<&[bool]>) -> Result<Bdd> {
        let vs = raw(self, vars)?;
        self.require(phase.is_none_or(|p| p.len() >= vs.len()))?;
        let (phase, n) = (phase.map(c_bools), self.int(vs.len())?);
        let r = self.op(|dd| dd.bdd_compute_cube(&vs, phase.as_deref(), n));
        self.mk_bdd(r)
    }

    /// Port of `Cudd::addComputeCube`: the 0-1 ADD of the cube of `vars`,
    /// with `phase` as in [`Cudd::bdd_compute_cube`].
    ///
    /// # Errors
    ///
    /// `Err(CuddError::InvalidArg)` if `phase` is shorter than `vars`.
    #[doc(alias = "Cudd::addComputeCube")]
    pub fn add_compute_cube(&self, vars: &[Add], phase: Option<&[bool]>) -> Result<Add> {
        let vs = raw(self, vars)?;
        self.require(phase.is_none_or(|p| p.len() >= vs.len()))?;
        let (phase, n) = (phase.map(c_bools), self.int(vs.len())?);
        let r = self.op(|dd| dd.add_compute_cube(&vs, phase.as_deref(), n));
        self.mk_add(r)
    }

    /// Port of `Cudd::computeCube(vector<BDD>)` and `Cudd::computeCube(vector<ADD>)`:
    /// the positive cube of `vars`, a BDD or an ADD like the inputs.
    #[doc(alias = "Cudd::computeCube")]
    pub fn compute_cube<D: Abdd>(&self, vars: &[D]) -> Result<D> {
        let vs = raw(self, vars)?;
        let n = self.int(vs.len())?;
        let r = self.op(|dd| D::compute_cube_raw(dd, &vs, n));
        let n = self.mgr_check(r)?;
        Ok(D::wrap_node(self, n))
    }

    /// Port of `Cudd::IndicesToCube`: the cube (conjunction of positive
    /// literals) of the variables of index `array[i]`. As with
    /// [`Cudd::bdd_var`], variables that do not exist yet are created.
    #[doc(alias = "Cudd::IndicesToCube")]
    pub fn indices_to_cube(&self, array: &[usize]) -> Result<Bdd> {
        let array = self.ints(array)?;
        let r = self.op(|dd| dd.indices_to_cube(&array));
        self.mk_bdd(r)
    }

    // ------------------------------------------------------------------
    // Matrix readers.
    // ------------------------------------------------------------------

    /// Port of `Cudd::Harwell` (`Cudd_addHarwell`): reads a matrix in
    /// Harwell-Boeing format. `x`, `y`, `xn`, `yn_` hold the existing row and
    /// column variables and are extended as needed: the `i`-th row variable
    /// has the index `bx + i * sx`, the `j`-th column variable `by + j * sy`.
    /// `pr` is C's verbosity. Returns the ADD and the numbers of rows and
    /// columns.
    ///
    /// # Errors
    ///
    /// `Err(CuddError::InvalidArg)` if `xn` or `yn_` is shorter than `x` or
    /// `y`, or if the indices of 32 more variables do not fit C's `int`. A
    /// file that cannot be read gives `Err(CuddError::Unexpected)`.
    #[doc(alias = "Cudd::Harwell")]
    #[allow(clippy::too_many_arguments)]
    pub fn harwell(
        &self,
        fp: &mut dyn BufRead,
        x: &mut Vec<Add>,
        y: &mut Vec<Add>,
        xn: &mut Vec<Add>,
        yn_: &mut Vec<Add>,
        bx: usize,
        sx: usize,
        by: usize,
        sy: usize,
        pr: i32,
    ) -> Result<(Add, usize, usize)> {
        let ((bx, sx), (by, sy)) = (self.stride(bx, sx, x.len())?, self.stride(by, sy, y.len())?);
        self.read_matrix(fp, x, y, xn, yn_, |dd, f, e, xa, ya, xna, yna, nx, ny, m, n| {
            dd.add_harwell(f, e, xa, ya, xna, yna, nx, ny, m, n, bx, sx, by, sy, pr)
        })
    }

    /// Port of `Cudd::Read(FILE *, vector<ADD>& ..)` (`Cudd_addRead`): reads a
    /// sparse matrix. Same conventions as [`Cudd::harwell`].
    #[doc(alias = "Cudd::Read")]
    #[allow(clippy::too_many_arguments)]
    pub fn add_read(
        &self,
        fp: &mut dyn BufRead,
        x: &mut Vec<Add>,
        y: &mut Vec<Add>,
        xn: &mut Vec<Add>,
        yn_: &mut Vec<Add>,
        bx: usize,
        sx: usize,
        by: usize,
        sy: usize,
    ) -> Result<(Add, usize, usize)> {
        let ((bx, sx), (by, sy)) = (self.stride(bx, sx, x.len())?, self.stride(by, sy, y.len())?);
        self.read_matrix(fp, x, y, xn, yn_, |dd, f, e, xa, ya, xna, yna, nx, ny, m, n| {
            dd.add_read(f, e, xa, ya, xna, yna, nx, ny, m, n, bx, sx, by, sy)
        })
    }

    /// The first index and the step of the variables of a matrix reader, of
    /// which `n` exist, as C `int`s. C computes `base + i * step` for the new
    /// ones (at most 32: the file's dimensions are `int`s); `Err(InvalidArg)`
    /// if that could overflow.
    fn stride(&self, base: usize, step: usize, n: usize) -> Result<(i32, i32)> {
        let last = n.max(32).checked_mul(step).and_then(|k| k.checked_add(base));
        self.require(last.is_some_and(|l| c_int(l).is_some()))?;
        Ok((self.int(base)?, self.int(step)?))
    }

    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    fn read_matrix(
        &self,
        fp: &mut dyn BufRead,
        x: &mut Vec<Add>,
        y: &mut Vec<Add>,
        xn: &mut Vec<Add>,
        yn_: &mut Vec<Add>,
        call: impl FnOnce(
            &mut DdManager,
            &mut CFile<'_>,
            &mut DdNode,
            &mut Vec<DdNode>,
            &mut Vec<DdNode>,
            &mut Vec<DdNode>,
            &mut Vec<DdNode>,
            &mut i32,
            &mut i32,
            &mut i32,
            &mut i32,
        ) -> i32,
    ) -> Result<(Add, usize, usize)> {
        self.require(xn.len() >= x.len() && yn_.len() >= y.len())?;
        let mut xa = raw(self, x)?;
        let mut xna = raw(self, &xn[..x.len()])?;
        let mut ya = raw(self, y)?;
        let mut yna = raw(self, &yn_[..y.len()])?;
        let (mut nx, mut ny) = (self.int(x.len())?, self.int(y.len())?);
        let (mut m, mut n) = (0, 0);
        let mut e = DdNode::NULL;
        let r = self.op(|dd| {
            let mut f = CFile::new(fp);
            call(dd, &mut f, &mut e, &mut xa, &mut ya, &mut xna, &mut yna, &mut nx, &mut ny, &mut m, &mut n)
        });
        // C returns the new variables (x[i], xn[i], y[j], yn[j] past the
        // inputs) and E referenced, also when it fails after building them
        // (a bad entry line). C++ wraps them with one more reference and never
        // releases C's (and on failure throws without releasing anything), so
        // every read leaked. Here each node ends with exactly its wrapper's
        // reference, and a failure releases them all (AUDIT6).
        let (x0, y0) = (x.len(), y.len());
        let new_nodes = |nx: i32, ny: i32| -> Vec<DdNode> {
            let mut v = Vec::new();
            for i in x0..nx.max(0) as usize {
                v.extend([xa[i], xna[i]]);
            }
            for j in y0..ny.max(0) as usize {
                v.extend([ya[j], yna[j]]);
            }
            v
        };
        if r == 0 {
            let err = self.mgr_error();
            let mut release = new_nodes(nx, ny);
            if e != DdNode::NULL {
                release.push(e);
            }
            self.with(|dd| release.iter().for_each(|&f| dd.recursive_deref(f)));
            return Err(err);
        }
        for i in x0..nx as usize {
            x.push(Add::wrap(self, xa[i]));
            xn.push(Add::wrap(self, xna[i]));
        }
        for j in y0..ny as usize {
            y.push(Add::wrap(self, ya[j]));
            yn_.push(Add::wrap(self, yna[j]));
        }
        let created = new_nodes(nx, ny);
        self.with(|dd| {
            created.iter().for_each(|&f| dd.deref(f));
            dd.deref(e)
        });
        Ok((Add::wrap(self, e), size(m), size(n)))
    }

    /// Port of `Cudd::Read(FILE *, vector<BDD>& ..)` (`Cudd_bddRead`): reads a
    /// graph as a BDD over row variables `x` and column variables `y`.
    #[allow(clippy::too_many_arguments)]
    pub fn bdd_read(
        &self,
        fp: &mut dyn BufRead,
        x: &mut Vec<Bdd>,
        y: &mut Vec<Bdd>,
        bx: usize,
        sx: usize,
        by: usize,
        sy: usize,
    ) -> Result<(Bdd, usize, usize)> {
        let ((bx, sx), (by, sy)) = (self.stride(bx, sx, x.len())?, self.stride(by, sy, y.len())?);
        let mut xa = raw(self, x)?;
        let mut ya = raw(self, y)?;
        let (mut nx, mut ny) = (self.int(x.len())?, self.int(y.len())?);
        let (mut m, mut n) = (0, 0);
        let mut e = DdNode::NULL;
        let r = self.op(|dd| {
            let mut f = CFile::new(fp);
            dd.bdd_read(&mut f, &mut e, &mut xa, &mut ya, &mut nx, &mut ny, &mut m, &mut n, bx, sx, by, sy)
        });
        // As in `read_matrix`: C references the new variables and E (also on
        // a late failure); release C's references (AUDIT6).
        let (x0, y0) = (x.len(), y.len());
        let created: Vec<DdNode> = xa[x0..(nx.max(0) as usize).max(x0)]
            .iter()
            .chain(&ya[y0..(ny.max(0) as usize).max(y0)])
            .copied()
            .collect();
        if r == 0 {
            let err = self.mgr_error();
            self.with(|dd| {
                created.iter().for_each(|&f| dd.recursive_deref(f));
                if e != DdNode::NULL {
                    dd.recursive_deref(e);
                }
            });
            return Err(err);
        }
        for &n in &xa[x0..nx as usize] {
            x.push(Bdd::wrap(self, n));
        }
        for &n in &ya[y0..ny as usize] {
            y.push(Bdd::wrap(self, n));
        }
        self.with(|dd| {
            created.iter().for_each(|&f| dd.deref(f));
            dd.deref(e)
        });
        Ok((Bdd::wrap(self, e), size(m), size(n)))
    }
}

/// ZDD variables and trees, and the dump functions (C files of work packages
/// G4a and G5).
impl Cudd {
    /// The variable names, if there is one for every BDD variable (the test
    /// `operator<<` uses).
    pub(crate) fn variable_names_if_complete(&self) -> Option<Vec<String>> {
        let names = self.p.varnames.borrow().clone();
        (names.len() == self.read_size()).then_some(names)
    }

    /// Port of `Cudd::zddVarsFromBddVars`: creates `multiplicity` ZDD
    /// variables for each BDD variable (`multiplicity` 0 is
    /// `Err(CuddError::InvalidArg)`).
    #[doc(alias = "Cudd::zddVarsFromBddVars")]
    pub fn zdd_vars_from_bdd_vars(&self, multiplicity: usize) -> Result<()> {
        let multiplicity = self.int(multiplicity)?;
        // Without a BDD group tree, C groups all ZDD variables in one tree
        // node and walks a mask of `size` entries over `sizeZ / multiplicity`
        // of them: extra ZDD variables write past the mask.
        let ok = self.with(|dd| {
            let (size, size_z) = (dd.read_size(), dd.read_zdd_size());
            multiplicity < 1
                || size.checked_mul(multiplicity).is_some_and(|n| multiplicity == 1 || dd.read_tree().is_some() || size_z <= n)
        });
        self.require(ok)?;
        let r = self.op(|dd| dd.zdd_vars_from_bdd_vars(multiplicity));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::ReadZddTree`.
    #[doc(alias = "Cudd::ReadZddTree")]
    pub fn read_zdd_tree(&self) -> Option<MtrNode> {
        self.with(|dd| dd.read_zdd_tree())
    }

    /// Port of `Cudd::SetZddTree`. The tree must be built in
    /// `manager().mtr_mut()`.
    #[doc(alias = "Cudd::SetZddTree")]
    pub fn set_zdd_tree(&self, tree: Option<MtrNode>) {
        self.with(|dd| dd.set_zdd_tree(tree))
    }

    /// Port of `Cudd::FreeZddTree`.
    #[doc(alias = "Cudd::FreeZddTree")]
    pub fn free_zdd_tree(&self) {
        self.with(|dd| dd.free_zdd_tree())
    }

    /// Port of `Cudd::zddPrintSubtable`. As in C, the node lines go to the
    /// manager's stdout and the subtable headers to the process's standard
    /// output.
    #[doc(alias = "Cudd::zddPrintSubtable")]
    pub fn zdd_print_subtable(&self) {
        self.with(|dd| {
            let _ = dd.read_stdout().flush();
            dd.zdd_print_subtable()
        })
    }

    /// Port of `Cudd::DumpDot` (`Cudd_DumpDot` for BDDs and ADDs,
    /// `Cudd_zddDumpDot` for ZDDs) with `fp = stdout`: writes the DDs in DOT
    /// format on the manager's stdout. `inames`/`onames` name the inputs and
    /// outputs (`None`: C's `NULL`).
    #[doc(alias = "Cudd::DumpDot")]
    pub fn dump_dot<D: DdHandle>(&self, nodes: &[D], inames: Option<&[&str]>, onames: Option<&[&str]>) -> Result<()> {
        let f = raw(self, nodes)?;
        let n = self.int(f.len())?;
        let r = self.op_out(|dd, out| dump_dot_raw::<D>(dd, n, &f, inames, onames, out));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::DumpDot` with an explicit `fp`.
    pub fn dump_dot_to<D: DdHandle>(
        &self,
        nodes: &[D],
        inames: Option<&[&str]>,
        onames: Option<&[&str]>,
        fp: &mut dyn Write,
    ) -> Result<()> {
        let f = raw(self, nodes)?;
        let n = self.int(f.len())?;
        let r = self.op(|dd| dump_dot_raw::<D>(dd, n, &f, inames, onames, fp));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::DumpDaVinci` (BDDs or ADDs) with `fp = stdout`.
    #[doc(alias = "Cudd::DumpDaVinci")]
    pub fn dump_da_vinci<D: Abdd>(&self, nodes: &[D], inames: Option<&[&str]>, onames: Option<&[&str]>) -> Result<()> {
        let f = raw(self, nodes)?;
        let n = self.int(f.len())?;
        let r = self.op_out(|dd, out| dd.dump_da_vinci(n, &f, inames, onames, out));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::DumpDaVinci` with an explicit `fp`.
    pub fn dump_da_vinci_to<D: Abdd>(
        &self,
        nodes: &[D],
        inames: Option<&[&str]>,
        onames: Option<&[&str]>,
        fp: &mut dyn Write,
    ) -> Result<()> {
        let f = raw(self, nodes)?;
        let n = self.int(f.len())?;
        let r = self.op(|dd| dd.dump_da_vinci(n, &f, inames, onames, fp));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::DumpBlif` with `fp = stdout`: writes the BDDs as a BLIF
    /// model named `mname` (`None`: `"DD"`). `mv` selects the multi-valued
    /// (`.def`) form of the output.
    #[doc(alias = "Cudd::DumpBlif")]
    pub fn dump_blif(
        &self,
        nodes: &[Bdd],
        inames: Option<&[&str]>,
        onames: Option<&[&str]>,
        mname: Option<&str>,
        mv: bool,
    ) -> Result<()> {
        let f = raw(self, nodes)?;
        let n = self.int(f.len())?;
        let r = self.op_out(|dd, out| dd.dump_blif(n, &f, inames, onames, mname, out, mv as i32));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::DumpBlif` with an explicit `fp`.
    pub fn dump_blif_to(
        &self,
        nodes: &[Bdd],
        inames: Option<&[&str]>,
        onames: Option<&[&str]>,
        mname: Option<&str>,
        fp: &mut dyn Write,
        mv: bool,
    ) -> Result<()> {
        let f = raw(self, nodes)?;
        let n = self.int(f.len())?;
        let r = self.op(|dd| dd.dump_blif(n, &f, inames, onames, mname, fp, mv as i32));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::DumpDDcal` with `fp = stdout`.
    #[doc(alias = "Cudd::DumpDDcal")]
    pub fn dump_ddcal(&self, nodes: &[Bdd], inames: Option<&[&str]>, onames: Option<&[&str]>) -> Result<()> {
        let f = raw(self, nodes)?;
        let n = self.int(f.len())?;
        // C gives two nodes the same name if a reordering starts inside (CD-150).
        let r = self.op_out(|dd, out| without_autodyn(dd, |dd| dd.dump_ddcal(n, &f, inames, onames, out)));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::DumpDDcal` with an explicit `fp`.
    pub fn dump_ddcal_to(
        &self,
        nodes: &[Bdd],
        inames: Option<&[&str]>,
        onames: Option<&[&str]>,
        fp: &mut dyn Write,
    ) -> Result<()> {
        let f = raw(self, nodes)?;
        let n = self.int(f.len())?;
        let r = self.op(|dd| without_autodyn(dd, |dd| dd.dump_ddcal(n, &f, inames, onames, fp)));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::DumpFactoredForm` with `fp = stdout`.
    #[doc(alias = "Cudd::DumpFactoredForm")]
    pub fn dump_factored_form(&self, nodes: &[Bdd], inames: Option<&[&str]>, onames: Option<&[&str]>) -> Result<()> {
        let f = raw(self, nodes)?;
        let n = self.int(f.len())?;
        let r = self.op_out(|dd, out| dd.dump_factored_form(n, &f, inames, onames, out));
        self.mgr_check_int(r != 0)
    }

    /// Port of `Cudd::DumpFactoredForm` with an explicit `fp`.
    pub fn dump_factored_form_to(
        &self,
        nodes: &[Bdd],
        inames: Option<&[&str]>,
        onames: Option<&[&str]>,
        fp: &mut dyn Write,
    ) -> Result<()> {
        let f = raw(self, nodes)?;
        let n = self.int(f.len())?;
        let r = self.op(|dd| dd.dump_factored_form(n, &f, inames, onames, fp));
        self.mgr_check_int(r != 0)
    }
}

fn dump_dot_raw<D: DdHandle>(
    dd: &mut DdManager,
    n: i32,
    f: &[DdNode],
    inames: Option<&[&str]>,
    onames: Option<&[&str]>,
    fp: &mut dyn Write,
) -> i32 {
    if D::is_zdd() {
        dd.zdd_dump_dot(n, f, inames, onames, fp)
    } else {
        dd.dump_dot(n, f, inames, onames, fp)
    }
}
