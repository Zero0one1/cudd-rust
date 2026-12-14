//! Application interface functions (port of `cuddAPI.c`).
//!
//! Not ported here (assigned to G4-zdd): `Cudd_zddVarsFromBddVars`,
//! `addMultiplicityGroups`, `Cudd_ReadZddTree`, `Cudd_SetZddTree`,
//! `Cudd_FreeZddTree` (the `tree_z` field exists).

use std::any::Any;
use std::io::Write;
use std::sync::Mutex;

use crate::mtr::{MtrArena, MtrNode};

use super::cudd_h::*;
use super::cudd_int::*;
use super::port_util::{fmt_g, get_soft_data_limit, util_cpu_time};
use crate::util::cfmt;

/// Selects the hook list for `where_` (shared by the hook functions).
fn hook_list(dd: &mut DdManager, where_: CuddHookType) -> &mut Vec<DdHfp> {
    match where_ {
        CuddHookType::PreGcHook => &mut dd.pre_gc_hook,
        CuddHookType::PostGcHook => &mut dd.post_gc_hook,
        CuddHookType::PreReorderingHook => &mut dd.pre_reordering_hook,
        CuddHookType::PostReorderingHook => &mut dd.post_reordering_hook,
    }
}

impl DdManager {
    /// Calls the functions of the hook list `where_` in order, the way C
    /// walks its linked list (`hook = hook->next` after each call, in
    /// `cuddGarbageCollect`, `Cudd_ReduceHeap` and `Cudd_zddReduceHeap`):
    /// the list is read live, so a hook appended by a running hook is called
    /// in the same pass and a later hook removed by a running hook is
    /// skipped. Hooks are unique in a list (`Cudd_AddHook` refuses
    /// duplicates), so the successor of the hook just called is found by
    /// its position. Returns 0 as soon as a hook returns 0; 1 otherwise.
    ///
    /// A hook that removes itself makes C read `hook->next` from the freed
    /// entry (undefined behavior; the freed entry typically still holds the
    /// old successor); here the walk continues with that old successor,
    /// which now sits at the removed hook's position.
    pub(crate) fn run_hooks(&mut self, where_: CuddHookType, s: &str, data: usize) -> i32 {
        let mut i = 0;
        while let Some(&h) = hook_list(self, where_).get(i) {
            let res = h(self, s, data);
            if res == 0 {
                return 0;
            }
            i = match hook_list(self, where_).iter().position(|&g| std::ptr::fn_addr_eq(g, h)) {
                Some(p) => p + 1,
                None => i,
            };
        }
        1
    }
}

/// Port of `Cudd_StdPreReordHook`: sample hook function to call before
/// reordering. Prints on the manager's stdout reordering method and initial
/// size. Returns 1 if successful; 0 otherwise.
#[doc(alias = "Cudd_StdPreReordHook")]
pub fn std_pre_reord_hook(dd: &mut DdManager, str_: &str, data: usize) -> i32 {
    use CuddReorderingType::*;
    let method = CuddReorderingType::from_i32(data as i32);

    if write!(dd.out, "{} reordering with ", str_).is_err() {
        return 0;
    }
    if let Some(SiftConverge | SymmSiftConv | GroupSiftConv | Window2Conv | Window3Conv | Window4Conv | LinearConverge) =
        method
    {
        if write!(dd.out, "converging ").is_err() {
            return 0;
        }
    }
    let name = match method {
        Some(Random | RandomPivot) => "random",
        Some(Sift | SiftConverge) => "sifting",
        Some(SymmSift | SymmSiftConv) => "symmetric sifting",
        Some(LazySift) => "lazy sifting",
        Some(GroupSift | GroupSiftConv) => "group sifting",
        Some(Window2 | Window3 | Window4 | Window2Conv | Window3Conv | Window4Conv) => "window",
        Some(Annealing) => "annealing",
        Some(Genetic) => "genetic",
        Some(Linear | LinearConverge) => "linear sifting",
        Some(Exact) => "exact",
        _ => return 0,
    };
    if write!(dd.out, "{}", name).is_err() {
        return 0;
    }

    let count = if str_ == "BDD" { dd.read_node_count() } else { dd.zdd_read_node_count() };
    if write!(dd.out, ": from {} to ... ", count).is_err() {
        return 0;
    }
    let _ = dd.out.flush();
    1
}

/// Port of `Cudd_StdPostReordHook`: sample hook function to call after
/// reordering. Prints on the manager's stdout final size and reordering time.
/// Returns 1 if successful; 0 otherwise.
#[doc(alias = "Cudd_StdPostReordHook")]
pub fn std_post_reord_hook(dd: &mut DdManager, str_: &str, data: usize) -> i32 {
    let initial_time = data as u64;
    let final_time = util_cpu_time();
    let total_time_sec = final_time.wrapping_sub(initial_time) as f64 / 1000.0;

    let count = if str_ == "BDD" { dd.read_node_count() } else { dd.zdd_read_node_count() };
    if writeln!(dd.out, "{} nodes in {} sec", count, fmt_g(total_time_sec)).is_err() {
        return 0;
    }
    if dd.out.flush().is_err() {
        return 0;
    }
    1
}

/// Port of `Cudd_PrintGroupedOrder`: hook function to print the current
/// variable order. It may be called before or after reordering. Prints on
/// the manager's stdout a parenthesized list that describes the variable
/// groups. Returns 1 if successful; 0 otherwise.
///
#[doc(alias = "Cudd_PrintGroupedOrder")]
pub fn print_grouped_order(dd: &mut DdManager, str_: &str, _data: usize) -> i32 {
    let is_bdd = str_ != "ZDD";
    let tree = if is_bdd { dd.tree } else { dd.tree_z };
    let size = if is_bdd { dd.size } else { dd.size_z };
    if let Some(tree) = tree {
        // Only the existing levels: past `size` C reads stale or
        // uninitialised entries (CD-072); see `MtrArena::print_grouped_order`.
        let invperm = if is_bdd { &dd.invperm } else { &dd.invperm_z };
        let invperm = &invperm[..(size.max(0) as usize).min(invperm.len())];
        return dd.mtr.print_grouped_order(tree, invperm, &mut *dd.out);
    }
    for i in 0..size as usize {
        let v = if is_bdd { dd.invperm[i] } else { dd.invperm_z[i] };
        if write!(dd.out, "{}{}", if i == 0 { '(' } else { ',' }, v).is_err() {
            return 0;
        }
    }
    writeln!(dd.out, ")").is_ok() as i32
}

impl DdManager {
    /// Port of `Cudd_addNewVar`: returns a new ADD variable. The new variable
    /// has an index equal to the largest previous index plus 1.
    #[doc(alias = "Cudd_addNewVar")]
    pub fn add_new_var(&mut self) -> Option<DdNode> {
        if self.size as u32 >= CUDD_MAXINDEX - 1 {
            self.error_code = CuddErrorType::InvalidArg;
            return None;
        }
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_unique_inter(self.size, self.dd_one(), self.dd_zero());
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_addNewVarAtLevel`: returns a new ADD variable at a
    /// specified level. The new variable has an index equal to the largest
    /// previous index plus 1 and is positioned at the specified level.
    #[doc(alias = "Cudd_addNewVarAtLevel")]
    pub fn add_new_var_at_level(&mut self, level: i32) -> Option<DdNode> {
        if self.size as u32 >= CUDD_MAXINDEX - 1 {
            self.error_code = CuddErrorType::InvalidArg;
            return None;
        }
        if level >= self.size {
            return self.add_ith_var(level);
        }
        if self.cudd_insert_subtables(1, level) == 0 {
            return None;
        }
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_unique_inter(self.size - 1, self.dd_one(), self.dd_zero());
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddNewVar`: returns a new BDD variable. The new variable
    /// has an index equal to the largest previous index plus 1.
    ///
    /// The variable is placed at the bottom of the order and is referenced by
    /// the manager (no [`DdManager::ref_`] needed). Returns `None` when the
    /// manager already has the maximum number of variables
    /// (`CUDD_INVALID_ARG`) or memory runs out.
    #[doc(alias = "Cudd_bddNewVar")]
    pub fn bdd_new_var(&mut self) -> Option<DdNode> {
        if self.size as u32 >= CUDD_MAXINDEX - 1 {
            self.error_code = CuddErrorType::InvalidArg;
            return None;
        }
        let one = self.one;
        self.cudd_unique_inter(self.size, one, one.not())
    }

    /// Port of `Cudd_bddNewVarAtLevel`: returns a new BDD variable at a
    /// specified level. The new variable has an index equal to the largest
    /// previous index plus 1 and is positioned at the specified level.
    #[doc(alias = "Cudd_bddNewVarAtLevel")]
    pub fn bdd_new_var_at_level(&mut self, level: i32) -> Option<DdNode> {
        if self.size as u32 >= CUDD_MAXINDEX - 1 {
            self.error_code = CuddErrorType::InvalidArg;
            return None;
        }
        if level >= self.size {
            return self.bdd_ith_var(level);
        }
        if self.cudd_insert_subtables(1, level) == 0 {
            return None;
        }
        Some(self.vars[self.size as usize - 1])
    }

    /// Port of `Cudd_bddIsVar`: returns 1 if the given node is a BDD
    /// variable; 0 otherwise (also for a complemented variable `!x`).
    ///
    /// C applies `cuddT`/`cuddE` to `f` without `Cudd_Regular`; for a
    /// complemented handle that reads through a misaligned pointer (UB) and
    /// in practice yields 0. Here complemented handles return 0 explicitly.
    #[doc(alias = "Cudd_bddIsVar")]
    pub fn bdd_is_var(&self, f: DdNode) -> i32 {
        let one = self.dd_one();
        (!f.is_null() && !f.is_complement() && self.cudd_t(f) == one && self.cudd_e(f) == one.not()) as i32
    }

    /// Port of `Cudd_addIthVar`: returns the ADD variable with index i.
    /// Retrieves the ADD variable with index i if it already exists, or
    /// creates a new ADD variable.
    #[doc(alias = "Cudd_addIthVar")]
    pub fn add_ith_var(&mut self, i: i32) -> Option<DdNode> {
        if i as u32 >= CUDD_MAXINDEX - 1 {
            self.error_code = CuddErrorType::InvalidArg;
            return None;
        }
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_unique_inter(i, self.dd_one(), self.dd_zero());
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_bddIthVar`: returns the BDD variable with index i.
    /// Retrieves the BDD variable with index i if it already exists, or
    /// creates a new BDD variable.
    ///
    /// Creating variable `i` also creates every missing variable of smaller
    /// index. Projection functions are referenced by the manager, so the
    /// result needs no [`DdManager::ref_`]. Returns `None` with
    /// `CUDD_INVALID_ARG` if `i` is negative or not below
    /// `CUDD_MAXINDEX - 1`, or `None` if memory runs out.
    #[doc(alias = "Cudd_bddIthVar")]
    pub fn bdd_ith_var(&mut self, i: i32) -> Option<DdNode> {
        if i as u32 >= CUDD_MAXINDEX - 1 {
            self.error_code = CuddErrorType::InvalidArg;
            return None;
        }
        if i < self.size {
            Some(self.vars[i as usize])
        } else {
            let one = self.one;
            self.cudd_unique_inter(i, one, one.not())
        }
    }

    /// Port of `Cudd_zddIthVar`: returns the ZDD variable with index i.
    /// Retrieves the ZDD variable with index i if it already exists, or
    /// creates a new ZDD variable.
    #[doc(alias = "Cudd_zddIthVar")]
    pub fn zdd_ith_var(&mut self, i: i32) -> Option<DdNode> {
        if i as u32 >= CUDD_MAXINDEX - 1 {
            self.error_code = CuddErrorType::InvalidArg;
            return None;
        }
        /* The i-th variable function has the following structure:
        ** at the level corresponding to index i there is a node whose "then"
        ** child points to the universe, and whose "else" child points to zero.
        ** Above that level there are nodes with identical children.
        */

        /* First we build the node at the level of index i. */
        // C tests `i < dd->sizeZ - 1` (the index) and then reads
        // `dd->univ[dd->permZ[i] + 1]`. With a non-identity ZDD order:
        // * C defect kept: index `sizeZ - 1` at a level above the last one
        //   gets `DD_ONE` as lower part, so the result is not the i-th
        //   variable function (C is well defined here; the port follows it).
        // * Deviation (C undefined behaviour): an index below `sizeZ - 1`
        //   whose level is the last one makes C read `univ[sizeZ]`, past the
        //   end of the array. The port uses `DD_ONE` (the correct lower part
        //   for the last level) instead of reading out of bounds.
        let lower = if i < self.size_z - 1 {
            let level = self.perm_z[i as usize];
            if level + 1 < self.size_z {
                self.univ.as_ref().unwrap()[(level + 1) as usize]
            } else {
                self.dd_one()
            }
        } else {
            self.dd_one()
        };
        let mut zvar;
        loop {
            self.reordered = 0;
            zvar = self.cudd_unique_inter_zdd(i, lower, self.dd_zero());
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();

        let mut zvar = zvar?;
        self.cudd_ref(zvar);

        /* Now we add the "filler" nodes above the level of index i. */
        let mut j = self.perm_z[i as usize] - 1;
        while j >= 0 {
            let mut res;
            loop {
                self.reordered = 0;
                res = self.cudd_unique_inter_zdd(self.invperm_z[j as usize], zvar, zvar);
                if self.reordered != 1 {
                    break;
                }
            }
            let r = match res {
                Some(r) => r,
                None => {
                    self.recursive_deref_zdd(zvar);
                    self.timeout_handler_check();
                    return None;
                }
            };
            self.cudd_ref(r);
            self.recursive_deref_zdd(zvar);
            zvar = r;
            j -= 1;
        }
        self.cudd_deref(zvar);
        Some(zvar)
    }

    // Cudd_zddVarsFromBddVars: see api_zdd.rs (both branches ported).

    /// Port of `Cudd_ReadMaxIndex`: returns the maximum possible index for a
    /// variable.
    #[doc(alias = "Cudd_ReadMaxIndex")]
    pub fn read_max_index() -> u32 {
        CUDD_MAXINDEX
    }

    /// Port of `Cudd_addConst`: returns the ADD for constant c (retrieves it
    /// if it already exists, or creates a new one).
    #[doc(alias = "Cudd_addConst")]
    pub fn add_const(&mut self, c: CuddValueType) -> Option<DdNode> {
        self.cudd_unique_const(c)
    }

    /// Port of `Cudd_IsConstant`: returns 1 if the node is a constant node
    /// (rather than an internal node).
    #[doc(alias = "Cudd_IsConstant")]
    pub fn is_constant(&self, node: DdNode) -> i32 {
        (self.node(node).index == CUDD_CONST_INDEX) as i32
    }

    /// Port of `Cudd_IsNonConstant`: returns 1 if a DD node is not constant.
    /// This function is useful to test the results of `Cudd_bddIteConstant`,
    /// `Cudd_addIteConstant`, `Cudd_addEvalConst`.
    #[doc(alias = "Cudd_IsNonConstant")]
    pub fn is_non_constant(&self, f: DdNode) -> i32 {
        (f == DD_NON_CONSTANT || !self.is_constant_int(f)) as i32
    }

    /// Port of `Cudd_T`: returns the then child of an internal node (the
    /// complement bit of `node` is ignored).
    #[doc(alias = "Cudd_T")]
    pub fn t(&self, node: DdNode) -> DdNode {
        self.node(node).t
    }

    /// Port of `Cudd_E`: returns the else child of an internal node (the
    /// complement bit of `node` is ignored).
    #[doc(alias = "Cudd_E")]
    pub fn e(&self, node: DdNode) -> DdNode {
        self.node(node).e
    }

    /// Port of `Cudd_V`: returns the value of a constant node.
    #[doc(alias = "Cudd_V")]
    pub fn v(&self, node: DdNode) -> CuddValueType {
        self.node(node).value()
    }

    /// Port of `Cudd_ReadStartTime`: returns the start time of the manager
    /// (initially the creation time), in milliseconds.
    #[doc(alias = "Cudd_ReadStartTime")]
    pub fn read_start_time(&self) -> u64 {
        self.start_time
    }

    /// Port of `Cudd_ReadElapsedTime`: returns the time elapsed since the
    /// start time of the manager, in milliseconds.
    #[doc(alias = "Cudd_ReadElapsedTime")]
    pub fn read_elapsed_time(&self) -> u64 {
        util_cpu_time().wrapping_sub(self.start_time)
    }

    /// Port of `Cudd_SetStartTime`: sets the start time of the manager.
    #[doc(alias = "Cudd_SetStartTime")]
    pub fn set_start_time(&mut self, st: u64) {
        self.start_time = st;
    }

    /// Port of `Cudd_ResetStartTime`: resets the start time of the manager.
    #[doc(alias = "Cudd_ResetStartTime")]
    pub fn reset_start_time(&mut self) {
        self.start_time = util_cpu_time();
    }

    /// Port of `Cudd_ReadTimeLimit`: returns the time limit for the manager
    /// (`u64::MAX`, i.e. `~0UL`, if there is no limit).
    #[doc(alias = "Cudd_ReadTimeLimit")]
    pub fn read_time_limit(&self) -> u64 {
        self.time_limit
    }

    /// Port of `Cudd_SetTimeLimit`: sets the time limit for the manager.
    /// Returns the old time limit.
    #[doc(alias = "Cudd_SetTimeLimit")]
    pub fn set_time_limit(&mut self, tl: u64) -> u64 {
        let ret = self.time_limit;
        self.time_limit = tl;
        ret
    }

    /// Port of `Cudd_UpdateTimeLimit`: updates the time limit for the manager
    /// by subtracting the elapsed time from it.
    #[doc(alias = "Cudd_UpdateTimeLimit")]
    pub fn update_time_limit(&mut self) {
        if self.time_limit == u64::MAX {
            return;
        }
        let elapsed = util_cpu_time().wrapping_sub(self.start_time);
        if self.time_limit >= elapsed {
            self.time_limit -= elapsed;
        } else {
            self.time_limit = 0;
        }
    }

    /// Port of `Cudd_IncreaseTimeLimit`: increases the time limit for the
    /// manager.
    #[doc(alias = "Cudd_IncreaseTimeLimit")]
    pub fn increase_time_limit(&mut self, increase: u64) {
        if self.time_limit == u64::MAX {
            self.time_limit = increase;
        } else {
            self.time_limit = self.time_limit.wrapping_add(increase);
        }
    }

    /// Port of `Cudd_UnsetTimeLimit`: unsets the time limit for the manager.
    #[doc(alias = "Cudd_UnsetTimeLimit")]
    pub fn unset_time_limit(&mut self) {
        self.time_limit = u64::MAX;
    }

    /// Port of `Cudd_TimeLimited`: returns 1 if the manager has a time limit;
    /// 0 otherwise.
    #[doc(alias = "Cudd_TimeLimited")]
    pub fn time_limited(&self) -> i32 {
        (self.time_limit != u64::MAX) as i32
    }

    /// Port of `Cudd_RegisterTerminationCallback`: installs a termination
    /// callback. The callback (which captures its own argument) is invoked
    /// periodically; returning true requests termination.
    #[doc(alias = "Cudd_RegisterTerminationCallback")]
    pub fn register_termination_callback(&mut self, callback: DdThfp) {
        self.termination_callback = Some(callback);
    }

    /// Port of `Cudd_UnregisterTerminationCallback`: unregisters a
    /// termination callback.
    #[doc(alias = "Cudd_UnregisterTerminationCallback")]
    pub fn unregister_termination_callback(&mut self) {
        self.termination_callback = None;
    }

    /// Port of `Cudd_RegisterOutOfMemoryCallback`: installs an out-of-memory
    /// callback. Returns the old callback.
    ///
    /// The callback is kept for API fidelity; allocation failures abort the
    /// process in safe Rust, so it is never invoked by the core.
    #[doc(alias = "Cudd_RegisterOutOfMemoryCallback")]
    pub fn register_out_of_memory_callback(&mut self, callback: DdOomfp) -> DdOomfp {
        std::mem::replace(&mut self.out_of_mem_callback, callback)
    }

    /// Port of `Cudd_UnregisterOutOfMemoryCallback`: unregisters an
    /// out-of-memory callback (reinstalls `Cudd_OutOfMemSilent`).
    #[doc(alias = "Cudd_UnregisterOutOfMemoryCallback")]
    pub fn unregister_out_of_memory_callback(&mut self) {
        self.out_of_mem_callback = super::util::out_of_mem_silent;
    }

    /// Port of `Cudd_RegisterTimeoutHandler`: registers a timeout handler
    /// function (the closure captures its own argument). Passing `None`
    /// unregisters a previously registered handler.
    #[doc(alias = "Cudd_RegisterTimeoutHandler")]
    ///
    /// A handler may (un)register handlers while it runs, as in C; the last
    /// registration wins. While a handler runs, `read_timeout_handler`
    /// returns `None` (the closure is borrowed by the call).
    pub fn register_timeout_handler(&mut self, handler: Option<DdTohfp>) {
        self.timeout_handler = handler;
        self.timeout_handler_gen = self.timeout_handler_gen.wrapping_add(1);
    }

    /// Port of `Cudd_ReadTimeoutHandler`: reads the current timeout handler
    /// function.
    #[doc(alias = "Cudd_ReadTimeoutHandler")]
    pub fn read_timeout_handler(&mut self) -> Option<&mut DdTohfp> {
        self.timeout_handler.as_mut()
    }

    /// Port of `Cudd_AutodynEnable`: enables automatic dynamic reordering of
    /// BDDs and ADDs. Since the death row makes reordering too frequent, it
    /// is shrunk to one entry.
    #[doc(alias = "Cudd_AutodynEnable")]
    pub fn autodyn_enable(&mut self, method: CuddReorderingType) {
        self.auto_dyn = 1;
        if method != CuddReorderingType::Same {
            self.auto_method = method;
        }
        /* If reordering is enabled, using the death row causes too many
        ** invocations. Hence, we shrink the death row to just one entry.
        */
        self.cudd_clear_death_row();
        self.death_row_depth = 1;
        self.dead_mask = (self.death_row_depth - 1) as u32;
        if self.next_dead as u32 > self.dead_mask {
            self.next_dead = 0;
        }
        self.death_row.truncate(self.death_row_depth as usize);
        self.death_row.resize(self.death_row_depth as usize, DdNode::NULL);
    }

    /// Port of `Cudd_AutodynDisable`: disables automatic dynamic reordering.
    #[doc(alias = "Cudd_AutodynDisable")]
    pub fn autodyn_disable(&mut self) {
        self.auto_dyn = 0;
    }

    /// Port of `Cudd_ReorderingStatus`: reports the status of automatic
    /// dynamic reordering of BDDs and ADDs. Returns `(autoDyn, autoMethod)`.
    #[doc(alias = "Cudd_ReorderingStatus")]
    pub fn reordering_status(&self) -> (i32, CuddReorderingType) {
        (self.auto_dyn, self.auto_method)
    }

    /// Port of `Cudd_AutodynEnableZdd`: enables automatic dynamic reordering
    /// of ZDDs.
    #[doc(alias = "Cudd_AutodynEnableZdd")]
    pub fn autodyn_enable_zdd(&mut self, method: CuddReorderingType) {
        self.auto_dyn_z = 1;
        if method != CuddReorderingType::Same {
            self.auto_method_z = method;
        }
    }

    /// Port of `Cudd_AutodynDisableZdd`: disables automatic dynamic
    /// reordering of ZDDs.
    #[doc(alias = "Cudd_AutodynDisableZdd")]
    pub fn autodyn_disable_zdd(&mut self) {
        self.auto_dyn_z = 0;
    }

    /// Port of `Cudd_ReorderingStatusZdd`: reports the status of automatic
    /// dynamic reordering of ZDDs. Returns `(autoDynZ, autoMethodZ)`.
    #[doc(alias = "Cudd_ReorderingStatusZdd")]
    pub fn reordering_status_zdd(&self) -> (i32, CuddReorderingType) {
        (self.auto_dyn_z, self.auto_method_z)
    }

    /// Port of `Cudd_zddRealignmentEnabled`: tells whether the realignment of
    /// ZDD order to BDD order is enabled.
    #[doc(alias = "Cudd_zddRealignmentEnabled")]
    pub fn zdd_realignment_enabled(&self) -> i32 {
        self.realign
    }

    /// Port of `Cudd_zddRealignEnable`: enables realignment of ZDD order to
    /// BDD order.
    #[doc(alias = "Cudd_zddRealignEnable")]
    pub fn zdd_realign_enable(&mut self) {
        self.realign = 1;
    }

    /// Port of `Cudd_zddRealignDisable`: disables realignment of ZDD order to
    /// BDD order.
    #[doc(alias = "Cudd_zddRealignDisable")]
    pub fn zdd_realign_disable(&mut self) {
        self.realign = 0;
    }

    /// Port of `Cudd_bddRealignmentEnabled`: tells whether the realignment of
    /// BDD order to ZDD order is enabled.
    #[doc(alias = "Cudd_bddRealignmentEnabled")]
    pub fn bdd_realignment_enabled(&self) -> i32 {
        self.realign_z
    }

    /// Port of `Cudd_bddRealignEnable`: enables realignment of the BDD
    /// variable order to the ZDD variable order.
    #[doc(alias = "Cudd_bddRealignEnable")]
    pub fn bdd_realign_enable(&mut self) {
        self.realign_z = 1;
    }

    /// Port of `Cudd_bddRealignDisable`: disables realignment of the BDD
    /// variable order to the ZDD variable order.
    #[doc(alias = "Cudd_bddRealignDisable")]
    pub fn bdd_realign_disable(&mut self) {
        self.realign_z = 0;
    }

    /// Port of `Cudd_ReadOne`: returns the one constant of the manager. The
    /// one constant is common to ADDs and BDDs.
    #[doc(alias = "Cudd_ReadOne")]
    pub fn read_one(&self) -> DdNode {
        self.one
    }

    /// Port of `Cudd_ReadZddOne`: returns the ZDD for the constant 1 function
    /// (the universe over the variables at levels `i..`). `None` if `i < 0`.
    #[doc(alias = "Cudd_ReadZddOne")]
    pub fn read_zdd_one(&self, i: i32) -> Option<DdNode> {
        if i < 0 {
            return None;
        }
        Some(if i < self.size_z {
            self.univ.as_ref().unwrap()[i as usize]
        } else {
            self.dd_one()
        })
    }

    /// Port of `Cudd_ReadZero`: returns the zero constant of the manager (the
    /// arithmetic zero, used by ADDs; not the logical zero of BDDs).
    #[doc(alias = "Cudd_ReadZero")]
    pub fn read_zero(&self) -> DdNode {
        self.dd_zero()
    }

    /// Port of `Cudd_ReadLogicZero`: returns the logic zero constant of the
    /// manager (the complement of the one constant).
    #[doc(alias = "Cudd_ReadLogicZero")]
    pub fn read_logic_zero(&self) -> DdNode {
        self.dd_one().not()
    }

    /// Port of `Cudd_ReadPlusInfinity`: reads the plus-infinity constant.
    #[doc(alias = "Cudd_ReadPlusInfinity")]
    pub fn read_plus_infinity(&self) -> DdNode {
        self.plusinfinity
    }

    /// Port of `Cudd_ReadMinusInfinity`: reads the minus-infinity constant.
    #[doc(alias = "Cudd_ReadMinusInfinity")]
    pub fn read_minus_infinity(&self) -> DdNode {
        self.minusinfinity
    }

    /// Port of `Cudd_ReadBackground`: reads the background constant.
    #[doc(alias = "Cudd_ReadBackground")]
    pub fn read_background(&self) -> DdNode {
        self.background
    }

    /// Port of `Cudd_SetBackground`: sets the background constant of the
    /// manager. It assumes that the DdNode pointer bck is already referenced.
    #[doc(alias = "Cudd_SetBackground")]
    pub fn set_background(&mut self, bck: DdNode) {
        self.background = bck;
    }

    /// Port of `Cudd_ReadCacheSlots`: reads the number of slots in the cache.
    #[doc(alias = "Cudd_ReadCacheSlots")]
    pub fn read_cache_slots(&self) -> u32 {
        self.cache_slots
    }

    /// Port of `Cudd_ReadCacheUsedSlots`: reads the fraction of used slots in
    /// the cache.
    #[doc(alias = "Cudd_ReadCacheUsedSlots")]
    pub fn read_cache_used_slots(&self) -> f64 {
        let slots = self.cache_slots as usize;
        let used = self.cache[..slots].iter().filter(|c| c.h != 0).count();
        used as f64 / self.cache_slots as f64
    }

    /// Port of `Cudd_ReadCacheLookUps`: returns the number of cache
    /// look-ups.
    #[doc(alias = "Cudd_ReadCacheLookUps")]
    pub fn read_cache_look_ups(&self) -> f64 {
        self.cache_hits + self.cache_misses + self.tot_cachehits + self.tot_cache_misses
    }

    /// Port of `Cudd_ReadCacheHits`: returns the number of cache hits.
    #[doc(alias = "Cudd_ReadCacheHits")]
    pub fn read_cache_hits(&self) -> f64 {
        self.cache_hits + self.tot_cachehits
    }

    /// Port of `Cudd_ReadRecursiveCalls`: returns the number of recursive
    /// calls if the package is compiled with `DD_COUNT` defined (it is not:
    /// returns -1).
    #[doc(alias = "Cudd_ReadRecursiveCalls")]
    pub fn read_recursive_calls(&self) -> f64 {
        -1.0
    }

    /// Port of `Cudd_ReadMinHit`: reads the hit rate that causes resizing of
    /// the computed table.
    #[doc(alias = "Cudd_ReadMinHit")]
    pub fn read_min_hit(&self) -> u32 {
        /* Internally, the package manipulates the ratio of hits to
        ** misses instead of the ratio of hits to accesses. */
        (0.5 + 100.0 * self.min_hit / (1.0 + self.min_hit)) as u32
    }

    /// Port of `Cudd_SetMinHit`: sets the hit rate that causes resizing of
    /// the computed table.
    #[doc(alias = "Cudd_SetMinHit")]
    pub fn set_min_hit(&mut self, hr: u32) {
        /* Internally, the package manipulates the ratio of hits to
        ** misses instead of the ratio of hits to accesses. */
        self.min_hit = hr as f64 / (100.0 - hr as f64);
    }

    /// Port of `Cudd_ReadLooseUpTo`: reads the looseUpTo parameter of the
    /// manager.
    #[doc(alias = "Cudd_ReadLooseUpTo")]
    pub fn read_loose_up_to(&self) -> u32 {
        self.loose_up_to
    }

    /// Port of `Cudd_SetLooseUpTo`: sets the looseUpTo parameter of the
    /// manager (0 means: derive it from the data size limit).
    #[doc(alias = "Cudd_SetLooseUpTo")]
    pub fn set_loose_up_to(&mut self, lut: u32) {
        let mut lut = lut;
        if lut == 0 {
            let datalimit = get_soft_data_limit();
            lut = (datalimit / (SIZEOF_DDNODE * DD_MAX_LOOSE_FRACTION)) as u32;
        }
        self.loose_up_to = lut;
    }

    /// Port of `Cudd_ReadMaxCache`: returns the soft limit for the cache
    /// size.
    #[doc(alias = "Cudd_ReadMaxCache")]
    pub fn read_max_cache(&self) -> u32 {
        (2u32.wrapping_mul(self.cache_slots)).wrapping_add(self.cache_slack as u32)
    }

    /// Port of `Cudd_ReadMaxCacheHard`: reads the maxCacheHard parameter of
    /// the manager.
    #[doc(alias = "Cudd_ReadMaxCacheHard")]
    pub fn read_max_cache_hard(&self) -> u32 {
        self.max_cache_hard
    }

    /// Port of `Cudd_SetMaxCacheHard`: sets the maxCacheHard parameter of the
    /// manager (0 means: derive it from the data size limit).
    #[doc(alias = "Cudd_SetMaxCacheHard")]
    pub fn set_max_cache_hard(&mut self, mc: u32) {
        let mut mc = mc;
        if mc == 0 {
            let datalimit = get_soft_data_limit();
            mc = (datalimit / (SIZEOF_DDCACHE * DD_MAX_CACHE_FRACTION)) as u32;
        }
        self.max_cache_hard = mc;
    }

    /// Port of `Cudd_ReadSize`: returns the number of BDD variables in
    /// existence.
    #[doc(alias = "Cudd_ReadSize")]
    pub fn read_size(&self) -> i32 {
        self.size
    }

    /// Port of `Cudd_ReadZddSize`: returns the number of ZDD variables in
    /// existence.
    #[doc(alias = "Cudd_ReadZddSize")]
    pub fn read_zdd_size(&self) -> i32 {
        self.size_z
    }

    /// Port of `Cudd_ReadSlots`: returns the total number of slots of the
    /// unique table.
    #[doc(alias = "Cudd_ReadSlots")]
    pub fn read_slots(&self) -> u32 {
        self.slots
    }

    /// Port of `Cudd_ReadUsedSlots`: reads the fraction of used slots in the
    /// unique table.
    #[doc(alias = "Cudd_ReadUsedSlots")]
    pub fn read_used_slots(&self) -> f64 {
        let mut used: usize = 0;
        let sentinel = DdNode::NULL;

        /* Scan each BDD/ADD subtable. */
        for i in 0..self.size as usize {
            let subtable = &self.subtables[i];
            used += subtable.nodelist[..subtable.slots as usize]
                .iter()
                .filter(|&&n| n != sentinel)
                .count();
        }

        /* Scan the ZDD subtables. */
        for i in 0..self.size_z as usize {
            let subtable = &self.subtable_z[i];
            used += subtable.nodelist[..subtable.slots as usize]
                .iter()
                .filter(|n| !n.is_null())
                .count();
        }

        /* Constant table. */
        let subtable = &self.constants;
        used += subtable.nodelist[..subtable.slots as usize]
            .iter()
            .filter(|n| !n.is_null())
            .count();

        used as f64 / self.slots as f64
    }

    /// Port of `Cudd_ExpectedUsedSlots`: computes the expected fraction of
    /// used slots in the unique table.
    #[doc(alias = "Cudd_ExpectedUsedSlots")]
    pub fn expected_used_slots(&self) -> f64 {
        let mut empty = 0.0;

        /* To each subtable we apply the corollary to Theorem 8.5 (occupancy
        ** distribution) from Sedgewick and Flajolet's Analysis of Algorithms.
        ** The corollary says that for a table with M buckets and a load ratio
        ** of r, the expected number of empty buckets is asymptotically given
        ** by M * exp(-r).
        */

        /* Scan each BDD/ADD subtable. */
        for i in 0..self.size as usize {
            let subtable = &self.subtables[i];
            empty += subtable.slots as f64 * (-(subtable.keys as f64) / subtable.slots as f64).exp();
        }

        /* Scan the ZDD subtables. */
        for i in 0..self.size_z as usize {
            let subtable = &self.subtable_z[i];
            empty += subtable.slots as f64 * (-(subtable.keys as f64) / subtable.slots as f64).exp();
        }

        /* Constant table. */
        let subtable = &self.constants;
        empty += subtable.slots as f64 * (-(subtable.keys as f64) / subtable.slots as f64).exp();

        1.0 - empty / self.slots as f64
    }

    /// Port of `Cudd_ReadKeys`: returns the number of nodes in the unique
    /// table (including the dead ones).
    #[doc(alias = "Cudd_ReadKeys")]
    pub fn read_keys(&self) -> u32 {
        self.keys
    }

    /// Port of `Cudd_ReadDead`: returns the number of dead nodes in the
    /// unique table.
    #[doc(alias = "Cudd_ReadDead")]
    pub fn read_dead(&self) -> u32 {
        self.dead
    }

    /// Port of `Cudd_ReadMinDead`: reads the minDead parameter of the
    /// manager.
    #[doc(alias = "Cudd_ReadMinDead")]
    pub fn read_min_dead(&self) -> u32 {
        self.min_dead
    }

    /// Port of `Cudd_ReadReorderings`: returns the number of times
    /// reordering has occurred.
    #[doc(alias = "Cudd_ReadReorderings")]
    pub fn read_reorderings(&self) -> u32 {
        self.reorderings
    }

    /// Port of `Cudd_ReadMaxReorderings`: returns the maximum number of times
    /// reordering may be invoked.
    #[doc(alias = "Cudd_ReadMaxReorderings")]
    pub fn read_max_reorderings(&self) -> u32 {
        self.max_reorderings
    }

    /// Port of `Cudd_SetMaxReorderings`: sets the maximum number of times
    /// reordering may be invoked.
    #[doc(alias = "Cudd_SetMaxReorderings")]
    pub fn set_max_reorderings(&mut self, mr: u32) {
        self.max_reorderings = mr;
    }

    /// Port of `Cudd_ReadReorderingTime`: returns the time spent in
    /// reordering (milliseconds).
    #[doc(alias = "Cudd_ReadReorderingTime")]
    pub fn read_reordering_time(&self) -> i64 {
        self.reord_time as i64
    }

    /// Port of `Cudd_ReadGarbageCollections`: returns the number of times
    /// garbage collection has occurred.
    #[doc(alias = "Cudd_ReadGarbageCollections")]
    pub fn read_garbage_collections(&self) -> i32 {
        self.garbage_collections
    }

    /// Port of `Cudd_ReadGarbageCollectionTime`: returns the time spent in
    /// garbage collection (milliseconds).
    #[doc(alias = "Cudd_ReadGarbageCollectionTime")]
    pub fn read_garbage_collection_time(&self) -> i64 {
        self.gc_time as i64
    }

    /// Port of `Cudd_ReadNodesFreed`: -1 (the package is not compiled with
    /// `DD_STATS`).
    #[doc(alias = "Cudd_ReadNodesFreed")]
    pub fn read_nodes_freed(&self) -> f64 {
        -1.0
    }

    /// Port of `Cudd_ReadNodesDropped`: -1 (the package is not compiled with
    /// `DD_STATS`).
    #[doc(alias = "Cudd_ReadNodesDropped")]
    pub fn read_nodes_dropped(&self) -> f64 {
        -1.0
    }

    /// Port of `Cudd_ReadUniqueLookUps`: -1 (the package is not compiled with
    /// `DD_UNIQUE_PROFILE`).
    #[doc(alias = "Cudd_ReadUniqueLookUps")]
    pub fn read_unique_look_ups(&self) -> f64 {
        -1.0
    }

    /// Port of `Cudd_ReadUniqueLinks`: -1 (the package is not compiled with
    /// `DD_UNIQUE_PROFILE`).
    #[doc(alias = "Cudd_ReadUniqueLinks")]
    pub fn read_unique_links(&self) -> f64 {
        -1.0
    }

    /// Port of `Cudd_ReadSiftMaxVar`: reads the siftMaxVar parameter.
    #[doc(alias = "Cudd_ReadSiftMaxVar")]
    pub fn read_sift_max_var(&self) -> i32 {
        self.sift_max_var
    }

    /// Port of `Cudd_SetSiftMaxVar`: sets the siftMaxVar parameter.
    #[doc(alias = "Cudd_SetSiftMaxVar")]
    pub fn set_sift_max_var(&mut self, smv: i32) {
        self.sift_max_var = smv;
    }

    /// Port of `Cudd_ReadSiftMaxSwap`: reads the siftMaxSwap parameter.
    #[doc(alias = "Cudd_ReadSiftMaxSwap")]
    pub fn read_sift_max_swap(&self) -> i32 {
        self.sift_max_swap
    }

    /// Port of `Cudd_SetSiftMaxSwap`: sets the siftMaxSwap parameter.
    #[doc(alias = "Cudd_SetSiftMaxSwap")]
    pub fn set_sift_max_swap(&mut self, sms: i32) {
        self.sift_max_swap = sms;
    }

    /// Port of `Cudd_ReadMaxGrowth`: reads the maxGrowth parameter.
    #[doc(alias = "Cudd_ReadMaxGrowth")]
    pub fn read_max_growth(&self) -> f64 {
        self.max_growth
    }

    /// Port of `Cudd_SetMaxGrowth`: sets the maxGrowth parameter.
    #[doc(alias = "Cudd_SetMaxGrowth")]
    pub fn set_max_growth(&mut self, mg: f64) {
        self.max_growth = mg;
    }

    /// Port of `Cudd_ReadMaxGrowthAlternate`: reads the maxGrowthAlt
    /// parameter.
    #[doc(alias = "Cudd_ReadMaxGrowthAlternate")]
    pub fn read_max_growth_alternate(&self) -> f64 {
        self.max_growth_alt
    }

    /// Port of `Cudd_SetMaxGrowthAlternate`: sets the maxGrowthAlt parameter.
    #[doc(alias = "Cudd_SetMaxGrowthAlternate")]
    pub fn set_max_growth_alternate(&mut self, mg: f64) {
        self.max_growth_alt = mg;
    }

    /// Port of `Cudd_ReadReorderingCycle`: reads the reordCycle parameter.
    #[doc(alias = "Cudd_ReadReorderingCycle")]
    pub fn read_reordering_cycle(&self) -> i32 {
        self.reord_cycle
    }

    /// Port of `Cudd_SetReorderingCycle`: sets the reordCycle parameter.
    #[doc(alias = "Cudd_SetReorderingCycle")]
    pub fn set_reordering_cycle(&mut self, cycle: i32) {
        self.reord_cycle = cycle;
    }

    /// Port of `Cudd_ReadTree`: returns the variable group tree of the
    /// manager (a node of [`Self::mtr`]).
    #[doc(alias = "Cudd_ReadTree")]
    pub fn read_tree(&self) -> Option<MtrNode> {
        self.tree
    }

    /// Port of `Cudd_SetTree`: sets the variable group tree of the manager.
    /// The tree must have been built in this manager's arena
    /// ([`Self::mtr_mut`]); the previous tree is freed.
    #[doc(alias = "Cudd_SetTree")]
    pub fn set_tree(&mut self, tree: Option<MtrNode>) {
        if self.tree.is_some() {
            self.mtr.free_tree(self.tree);
        }
        self.tree = tree;
        let Some(tree) = tree else { return };

        fix_var_tree(&mut self.mtr, tree, &self.perm, self.size);
    }

    /// Port of `Cudd_FreeTree`: frees the variable group tree of the manager.
    #[doc(alias = "Cudd_FreeTree")]
    pub fn free_tree(&mut self) {
        if self.tree.is_some() {
            self.mtr.free_tree(self.tree);
            self.tree = None;
        }
    }

    /// Rust-only: the arena holding this manager's variable group trees. In
    /// C, `MtrNode`s are separately allocated; here trees passed to
    /// [`Self::set_tree`] must be built with `dd.mtr_mut().init_group_tree(..)`
    /// and friends.
    pub fn mtr(&self) -> &MtrArena {
        &self.mtr
    }

    /// Rust-only: mutable access to the group tree arena (see [`Self::mtr`]).
    pub fn mtr_mut(&mut self) -> &mut MtrArena {
        &mut self.mtr
    }

    /// Port of `Cudd_NodeReadIndex`: returns the index of the node (the
    /// complement bit is ignored).
    #[doc(alias = "Cudd_NodeReadIndex")]
    pub fn node_read_index(&self, node: DdNode) -> u32 {
        self.node(node).index
    }

    /// Rust-only accessor for `Cudd_Regular(node)->ref`, which C applications
    /// (e.g. `testcudd.c`) read directly from the node structure.
    pub fn node_ref_count(&self, node: DdNode) -> u32 {
        self.node(node).ref_
    }

    /// Port of `Cudd_ReadPerm`: returns the current position of the i-th
    /// variable in the order (-1 for an out-of-range index).
    #[doc(alias = "Cudd_ReadPerm")]
    pub fn read_perm(&self, i: i32) -> i32 {
        if i == CUDD_CONST_INDEX as i32 {
            return CUDD_CONST_INDEX as i32;
        }
        if i < 0 || i >= self.size {
            return -1;
        }
        self.perm[i as usize]
    }

    /// Port of `Cudd_ReadPermZdd`: returns the current position of the i-th
    /// ZDD variable in the order.
    #[doc(alias = "Cudd_ReadPermZdd")]
    pub fn read_perm_zdd(&self, i: i32) -> i32 {
        if i == CUDD_CONST_INDEX as i32 {
            return CUDD_CONST_INDEX as i32;
        }
        if i < 0 || i >= self.size_z {
            return -1;
        }
        self.perm_z[i as usize]
    }

    /// Port of `Cudd_ReadInvPerm`: returns the index of the variable
    /// currently in the i-th position of the order.
    #[doc(alias = "Cudd_ReadInvPerm")]
    pub fn read_inv_perm(&self, i: i32) -> i32 {
        if i == CUDD_CONST_INDEX as i32 {
            return CUDD_CONST_INDEX as i32;
        }
        if i < 0 || i >= self.size {
            return -1;
        }
        self.invperm[i as usize]
    }

    /// Port of `Cudd_ReadInvPermZdd`: returns the index of the ZDD variable
    /// currently in the i-th position of the order.
    #[doc(alias = "Cudd_ReadInvPermZdd")]
    pub fn read_inv_perm_zdd(&self, i: i32) -> i32 {
        if i == CUDD_CONST_INDEX as i32 {
            return CUDD_CONST_INDEX as i32;
        }
        if i < 0 || i >= self.size_z {
            return -1;
        }
        self.invperm_z[i as usize]
    }

    /// Port of `Cudd_ReadVars`: returns the i-th element of the vars array.
    ///
    /// C accepts `i == size` (an off-by-one that reads an unused slot); here
    /// that slot reads as `None` when it holds no variable.
    #[doc(alias = "Cudd_ReadVars")]
    pub fn read_vars(&self, i: i32) -> Option<DdNode> {
        if i < 0 || i > self.size {
            return None;
        }
        self.vars.get(i as usize).copied().filter(|v| !v.is_null())
    }

    /// Port of `Cudd_ReadEpsilon`: reads the epsilon parameter of the
    /// manager (tolerance for comparing ADD constants).
    #[doc(alias = "Cudd_ReadEpsilon")]
    pub fn read_epsilon(&self) -> CuddValueType {
        self.epsilon
    }

    /// Port of `Cudd_SetEpsilon`: sets the epsilon parameter of the manager.
    #[doc(alias = "Cudd_SetEpsilon")]
    pub fn set_epsilon(&mut self, ep: CuddValueType) {
        self.epsilon = ep;
    }

    /// Port of `Cudd_ReadGroupcheck`: reads the groupcheck parameter.
    #[doc(alias = "Cudd_ReadGroupcheck")]
    pub fn read_groupcheck(&self) -> CuddAggregationType {
        self.groupcheck
    }

    /// Port of `Cudd_SetGroupcheck`: sets the groupcheck parameter.
    #[doc(alias = "Cudd_SetGroupcheck")]
    pub fn set_groupcheck(&mut self, gc: CuddAggregationType) {
        self.groupcheck = gc;
    }

    /// Port of `Cudd_GarbageCollectionEnabled`: returns 1 if garbage
    /// collection is enabled; 0 otherwise.
    #[doc(alias = "Cudd_GarbageCollectionEnabled")]
    pub fn garbage_collection_enabled(&self) -> i32 {
        self.gc_enabled
    }

    /// Port of `Cudd_EnableGarbageCollection`: enables garbage collection.
    #[doc(alias = "Cudd_EnableGarbageCollection")]
    pub fn enable_garbage_collection(&mut self) {
        self.gc_enabled = 1;
    }

    /// Port of `Cudd_DisableGarbageCollection`: disables garbage collection.
    #[doc(alias = "Cudd_DisableGarbageCollection")]
    pub fn disable_garbage_collection(&mut self) {
        self.gc_enabled = 0;
    }

    /// Port of `Cudd_DeadAreCounted`: tells whether dead nodes are counted
    /// towards triggering reordering.
    #[doc(alias = "Cudd_DeadAreCounted")]
    pub fn dead_are_counted(&self) -> i32 {
        if self.count_dead == 0 {
            1
        } else {
            0
        }
    }

    /// Port of `Cudd_TurnOnCountDead`: causes the dead nodes to be counted
    /// towards triggering reordering.
    #[doc(alias = "Cudd_TurnOnCountDead")]
    pub fn turn_on_count_dead(&mut self) {
        self.count_dead = 0;
    }

    /// Port of `Cudd_TurnOffCountDead`: causes the dead nodes not to be
    /// counted towards triggering reordering.
    #[doc(alias = "Cudd_TurnOffCountDead")]
    pub fn turn_off_count_dead(&mut self) {
        self.count_dead = !0u32;
    }

    /// Port of `Cudd_ReadRecomb`: returns the current value of the
    /// recombination parameter used in group sifting.
    #[doc(alias = "Cudd_ReadRecomb")]
    pub fn read_recomb(&self) -> i32 {
        self.recomb
    }

    /// Port of `Cudd_SetRecomb`: sets the value of the recombination
    /// parameter used in group sifting.
    #[doc(alias = "Cudd_SetRecomb")]
    pub fn set_recomb(&mut self, recomb: i32) {
        self.recomb = recomb;
    }

    /// Port of `Cudd_ReadSymmviolation`: returns the current value of the
    /// symmviolation parameter.
    #[doc(alias = "Cudd_ReadSymmviolation")]
    pub fn read_symmviolation(&self) -> i32 {
        self.symmviolation
    }

    /// Port of `Cudd_SetSymmviolation`: sets the value of the symmviolation
    /// parameter.
    #[doc(alias = "Cudd_SetSymmviolation")]
    pub fn set_symmviolation(&mut self, symmviolation: i32) {
        self.symmviolation = symmviolation;
    }

    /// Port of `Cudd_ReadArcviolation`: returns the current value of the
    /// arcviolation parameter.
    #[doc(alias = "Cudd_ReadArcviolation")]
    pub fn read_arcviolation(&self) -> i32 {
        self.arcviolation
    }

    /// Port of `Cudd_SetArcviolation`: sets the value of the arcviolation
    /// parameter.
    #[doc(alias = "Cudd_SetArcviolation")]
    pub fn set_arcviolation(&mut self, arcviolation: i32) {
        self.arcviolation = arcviolation;
    }

    /// Port of `Cudd_ReadPopulationSize`: reads the current size of the
    /// population used by the genetic algorithm.
    #[doc(alias = "Cudd_ReadPopulationSize")]
    pub fn read_population_size(&self) -> i32 {
        self.population_size
    }

    /// Port of `Cudd_SetPopulationSize`: sets the size of the population
    /// used by the genetic algorithm.
    #[doc(alias = "Cudd_SetPopulationSize")]
    pub fn set_population_size(&mut self, population_size: i32) {
        self.population_size = population_size;
    }

    /// Port of `Cudd_ReadNumberXovers`: reads the current number of
    /// crossovers used by the genetic algorithm.
    #[doc(alias = "Cudd_ReadNumberXovers")]
    pub fn read_number_xovers(&self) -> i32 {
        self.number_xovers
    }

    /// Port of `Cudd_SetNumberXovers`: sets the number of crossovers used by
    /// the genetic algorithm.
    #[doc(alias = "Cudd_SetNumberXovers")]
    pub fn set_number_xovers(&mut self, number_xovers: i32) {
        self.number_xovers = number_xovers;
    }

    /// Port of `Cudd_ReadOrderRandomization`: returns the order
    /// randomization factor.
    #[doc(alias = "Cudd_ReadOrderRandomization")]
    pub fn read_order_randomization(&self) -> u32 {
        self.randomize_order
    }

    /// Port of `Cudd_SetOrderRandomization`: sets the order randomization
    /// factor.
    #[doc(alias = "Cudd_SetOrderRandomization")]
    pub fn set_order_randomization(&mut self, factor: u32) {
        self.randomize_order = factor;
    }

    /// Port of `Cudd_ReadMemoryInUse`: returns the memory in use by the
    /// manager measured in bytes (computed with the sizes of the C
    /// structures, see `DESIGN.md`).
    #[doc(alias = "Cudd_ReadMemoryInUse")]
    pub fn read_memory_in_use(&self) -> usize {
        self.memused
    }

    /// Port of `Cudd_PrintInfo`: prints out statistics and settings for a
    /// CUDD manager. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "Cudd_PrintInfo")]
    pub fn print_info(&mut self, fp: &mut dyn Write) -> i32 {
        macro_rules! p {
            ($($arg:tt)*) => {
                if write!(fp, $($arg)*).is_err() {
                    return 0;
                }
            };
        }
        let yn = |b: bool| if b { "yes" } else { "no" };

        /* Modifiable parameters. */
        p!("**** CUDD modifiable parameters ****\n");
        p!("Hard limit for cache size: {}\n", self.read_max_cache_hard());
        p!("Cache hit threshold for resizing: {}%\n", self.read_min_hit());
        p!("Garbage collection enabled: {}\n", yn(self.garbage_collection_enabled() != 0));
        p!("Limit for fast unique table growth: {}\n", self.read_loose_up_to());
        p!("Maximum number of variables sifted per reordering: {}\n", self.read_sift_max_var());
        p!("Maximum number of variable swaps per reordering: {}\n", self.read_sift_max_swap());
        p!("Maximum growth while sifting a variable: {}\n", fmt_g(self.read_max_growth()));
        let (auto_dyn, auto_method) = self.reordering_status();
        p!("Dynamic reordering of BDDs enabled: {}\n", yn(auto_dyn != 0));
        p!("Default BDD reordering method: {}\n", auto_method as i32);
        let (auto_dyn_z, auto_method_z) = self.reordering_status_zdd();
        p!("Dynamic reordering of ZDDs enabled: {}\n", yn(auto_dyn_z != 0));
        p!("Default ZDD reordering method: {}\n", auto_method_z as i32);
        p!("Realignment of ZDDs to BDDs enabled: {}\n", yn(self.zdd_realignment_enabled() != 0));
        p!("Realignment of BDDs to ZDDs enabled: {}\n", yn(self.bdd_realignment_enabled() != 0));
        p!("Dead nodes counted in triggering reordering: {}\n", yn(self.dead_are_counted() != 0));
        p!("Group checking criterion: {}\n", self.read_groupcheck() as u32);
        p!("Recombination threshold: {}\n", self.read_recomb());
        p!("Symmetry violation threshold: {}\n", self.read_symmviolation());
        p!("Arc violation threshold: {}\n", self.read_arcviolation());
        p!("GA population size: {}\n", self.read_population_size());
        p!("Number of crossovers for GA: {}\n", self.read_number_xovers());
        p!("Next reordering threshold: {}\n", self.read_next_reordering());

        /* Non-modifiable parameters. */
        p!("**** CUDD non-modifiable parameters ****\n");
        p!("Memory in use: {}\n", self.read_memory_in_use());
        p!("Peak number of nodes: {}\n", self.read_peak_node_count());
        p!("Peak number of live nodes: {}\n", self.read_peak_live_node_count());
        p!("Number of BDD variables: {}\n", self.size);
        p!("Number of ZDD variables: {}\n", self.size_z);
        p!("Number of cache entries: {}\n", self.cache_slots);
        p!("Number of cache look-ups: {}\n", cfmt::fmt_f(self.read_cache_look_ups(), 0));
        p!("Number of cache hits: {}\n", cfmt::fmt_f(self.read_cache_hits(), 0));
        p!("Number of cache insertions: {}\n", cfmt::fmt_f(self.cacheinserts, 0));
        p!("Number of cache collisions: {}\n", cfmt::fmt_f(self.cachecollisions, 0));
        p!("Number of cache deletions: {}\n", cfmt::fmt_f(self.cachedeletions, 0));
        if self.cudd_cache_profile(fp) == 0 {
            return 0;
        }
        p!("Soft limit for cache size: {}\n", self.read_max_cache());
        p!("Number of buckets in unique table: {}\n", self.slots);
        p!(
            "Used buckets in unique table: {}% (expected {}%)\n",
            cfmt::fmt_f(100.0 * self.read_used_slots(), 2),
            cfmt::fmt_f(100.0 * self.expected_used_slots(), 2)
        );
        p!("Number of BDD and ADD nodes: {}\n", self.keys);
        p!("Number of ZDD nodes: {}\n", self.keys_z);
        p!("Number of dead BDD and ADD nodes: {}\n", self.dead);
        p!("Number of dead ZDD nodes: {}\n", self.dead_z);
        p!("Total number of nodes allocated: {}\n", cfmt::fmt_f(self.allocated, 0));
        p!("Total number of nodes reclaimed: {}\n", cfmt::fmt_f(self.reclaimed, 0));
        p!("Garbage collections so far: {}\n", self.read_garbage_collections());
        p!(
            "Time for garbage collection: {} sec\n",
            cfmt::fmt_f(self.read_garbage_collection_time() as f64 / 1000.0, 2)
        );
        p!("Reorderings so far: {}\n", self.reorderings as i32);
        p!("Time for reordering: {} sec\n", cfmt::fmt_f(self.read_reordering_time() as f64 / 1000.0, 2));

        1
    }

    /// Port of `Cudd_ReadPeakNodeCount`: reports the peak number of nodes
    /// (the number of nodes allocated in memory chunks, live or dead).
    #[doc(alias = "Cudd_ReadPeakNodeCount")]
    pub fn read_peak_node_count(&self) -> i64 {
        (self.memory_list.len() * DD_MEM_CHUNK) as i64
    }

    /// Port of `Cudd_ReadPeakLiveNodeCount`: reports the peak number of live
    /// nodes.
    #[doc(alias = "Cudd_ReadPeakLiveNodeCount")]
    pub fn read_peak_live_node_count(&mut self) -> i32 {
        let live = self.keys.wrapping_sub(self.dead);
        if live > self.peak_live_nodes {
            self.peak_live_nodes = live;
        }
        self.peak_live_nodes as i32
    }

    /// Port of `Cudd_ReadNodeCount`: reports the number of live nodes in BDDs
    /// and ADDs. Clears the death row first; isolated projection functions
    /// and unused constants are not counted.
    #[doc(alias = "Cudd_ReadNodeCount")]
    pub fn read_node_count(&mut self) -> i64 {
        self.cudd_clear_death_row();

        let mut count = self.keys.wrapping_sub(self.dead) as i64;

        /* Count isolated projection functions. Their number is subtracted
        ** from the node count because they are not part of the BDDs.
        */
        for i in 0..self.size as usize {
            if self.node(self.vars[i]).ref_ == 1 {
                count -= 1;
            }
        }
        /* Subtract from the count the unused constants. */
        if self.node(self.zero).ref_ == 1 {
            count -= 1;
        }
        if self.node(self.plusinfinity).ref_ == 1 {
            count -= 1;
        }
        if self.node(self.minusinfinity).ref_ == 1 {
            count -= 1;
        }

        count
    }

    /// Port of `Cudd_zddReadNodeCount`: reports the number of nodes in ZDDs
    /// (including the two constants).
    #[doc(alias = "Cudd_zddReadNodeCount")]
    pub fn zdd_read_node_count(&self) -> i64 {
        self.keys_z.wrapping_sub(self.dead_z).wrapping_add(2) as i64
    }

    /// Port of `Cudd_AddHook`: adds a function to a hook. Returns 1 if
    /// successful; 2 if the function was already in the list; 0 otherwise.
    #[doc(alias = "Cudd_AddHook")]
    pub fn add_hook(&mut self, f: DdHfp, where_: CuddHookType) -> i32 {
        let hook = hook_list(self, where_);
        /* Scan the list and find whether the function is already there.
        ** If so, just return. */
        if hook.iter().any(|&h| std::ptr::fn_addr_eq(h, f)) {
            return 2;
        }
        /* The function was not in the list. Append it to the end. */
        hook.push(f);
        1
    }

    /// Port of `Cudd_RemoveHook`: removes a function from a hook. Returns 1
    /// if successful; 0 the function was not in the list.
    #[doc(alias = "Cudd_RemoveHook")]
    pub fn remove_hook(&mut self, f: DdHfp, where_: CuddHookType) -> i32 {
        let hook = hook_list(self, where_);
        match hook.iter().position(|&h| std::ptr::fn_addr_eq(h, f)) {
            Some(p) => {
                hook.remove(p);
                1
            }
            None => 0,
        }
    }

    /// Port of `Cudd_IsInHook`: checks whether a function is in a hook.
    /// Returns 1 if the function is found; 0 otherwise.
    #[doc(alias = "Cudd_IsInHook")]
    pub fn is_in_hook(&mut self, f: DdHfp, where_: CuddHookType) -> i32 {
        let hook = hook_list(self, where_);
        hook.iter().any(|&h| std::ptr::fn_addr_eq(h, f)) as i32
    }

    /// Port of `Cudd_EnableReorderingReporting`: enables reporting of
    /// reordering stats. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "Cudd_EnableReorderingReporting")]
    pub fn enable_reordering_reporting(&mut self) -> i32 {
        if self.add_hook(std_pre_reord_hook, CuddHookType::PreReorderingHook) == 0 {
            return 0;
        }
        if self.add_hook(std_post_reord_hook, CuddHookType::PostReorderingHook) == 0 {
            return 0;
        }
        1
    }

    /// Port of `Cudd_DisableReorderingReporting`: disables reporting of
    /// reordering stats. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "Cudd_DisableReorderingReporting")]
    pub fn disable_reordering_reporting(&mut self) -> i32 {
        if self.remove_hook(std_pre_reord_hook, CuddHookType::PreReorderingHook) == 0 {
            return 0;
        }
        if self.remove_hook(std_post_reord_hook, CuddHookType::PostReorderingHook) == 0 {
            return 0;
        }
        1
    }

    /// Port of `Cudd_ReorderingReporting`: returns 1 if reporting of
    /// reordering stats is enabled; 0 otherwise.
    #[doc(alias = "Cudd_ReorderingReporting")]
    pub fn reordering_reporting(&mut self) -> i32 {
        self.is_in_hook(std_pre_reord_hook, CuddHookType::PreReorderingHook)
    }

    /// Port of `Cudd_EnableOrderingMonitoring`: enables monitoring of
    /// ordering. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "Cudd_EnableOrderingMonitoring")]
    pub fn enable_ordering_monitoring(&mut self) -> i32 {
        if self.add_hook(print_grouped_order, CuddHookType::PreReorderingHook) == 0 {
            return 0;
        }
        if self.add_hook(std_pre_reord_hook, CuddHookType::PreReorderingHook) == 0 {
            return 0;
        }
        if self.add_hook(std_post_reord_hook, CuddHookType::PostReorderingHook) == 0 {
            return 0;
        }
        if self.add_hook(print_grouped_order, CuddHookType::PostReorderingHook) == 0 {
            return 0;
        }
        1
    }

    /// Port of `Cudd_DisableOrderingMonitoring`: disables monitoring of
    /// ordering. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "Cudd_DisableOrderingMonitoring")]
    pub fn disable_ordering_monitoring(&mut self) -> i32 {
        if self.remove_hook(std_pre_reord_hook, CuddHookType::PreReorderingHook) == 0 {
            return 0;
        }
        if self.remove_hook(print_grouped_order, CuddHookType::PreReorderingHook) == 0 {
            return 0;
        }
        if self.remove_hook(print_grouped_order, CuddHookType::PostReorderingHook) == 0 {
            return 0;
        }
        if self.remove_hook(std_post_reord_hook, CuddHookType::PostReorderingHook) == 0 {
            return 0;
        }
        1
    }

    /// Port of `Cudd_OrderingMonitoring`: returns 1 if monitoring of ordering
    /// is enabled; 0 otherwise.
    #[doc(alias = "Cudd_OrderingMonitoring")]
    pub fn ordering_monitoring(&mut self) -> i32 {
        self.is_in_hook(print_grouped_order, CuddHookType::PreReorderingHook)
    }

    /// Port of `Cudd_SetApplicationHook`: sets the application hook (an
    /// arbitrary value owned by the manager).
    #[doc(alias = "Cudd_SetApplicationHook")]
    pub fn set_application_hook(&mut self, value: Option<Box<dyn Any>>) {
        self.hooks = value;
    }

    /// Port of `Cudd_ReadApplicationHook`: reads the application hook.
    #[doc(alias = "Cudd_ReadApplicationHook")]
    pub fn read_application_hook(&mut self) -> Option<&mut (dyn Any + 'static)> {
        self.hooks.as_deref_mut()
    }

    /// Port of `Cudd_ReadErrorCode`: returns the code of the last error.
    #[doc(alias = "Cudd_ReadErrorCode")]
    pub fn read_error_code(&self) -> CuddErrorType {
        self.error_code
    }

    /// Port of `Cudd_ClearErrorCode`: clears the error code of a manager.
    #[doc(alias = "Cudd_ClearErrorCode")]
    pub fn clear_error_code(&mut self) {
        self.error_code = CuddErrorType::NoError;
    }

    /// Port of `Cudd_ReadStdout`: reads the stdout of a manager (the stream
    /// for regular output).
    #[doc(alias = "Cudd_ReadStdout")]
    pub fn read_stdout(&mut self) -> &mut dyn Write {
        &mut *self.out
    }

    /// Port of `Cudd_SetStdout`: sets the stdout of a manager. Returns the
    /// previous stream.
    #[doc(alias = "Cudd_SetStdout")]
    pub fn set_stdout(&mut self, fp: Box<dyn Write>) -> Box<dyn Write> {
        std::mem::replace(&mut self.out, fp)
    }

    /// Port of `Cudd_ReadStderr`: reads the stderr of a manager (the stream
    /// for error messages).
    #[doc(alias = "Cudd_ReadStderr")]
    pub fn read_stderr(&mut self) -> &mut dyn Write {
        &mut *self.err
    }

    /// Port of `Cudd_SetStderr`: sets the stderr of a manager. Returns the
    /// previous stream.
    #[doc(alias = "Cudd_SetStderr")]
    pub fn set_stderr(&mut self, fp: Box<dyn Write>) -> Box<dyn Write> {
        std::mem::replace(&mut self.err, fp)
    }

    /// Port of `Cudd_ReadNextReordering`: returns the threshold for the next
    /// dynamic reordering (in number of nodes).
    #[doc(alias = "Cudd_ReadNextReordering")]
    pub fn read_next_reordering(&self) -> u32 {
        self.next_dyn
    }

    /// Port of `Cudd_SetNextReordering`: sets the threshold for the next
    /// dynamic reordering.
    #[doc(alias = "Cudd_SetNextReordering")]
    pub fn set_next_reordering(&mut self, next: u32) {
        self.next_dyn = next;
    }

    /// Port of `Cudd_ReadSwapSteps`: -1 (the package is not compiled with
    /// `DD_COUNT`).
    #[doc(alias = "Cudd_ReadSwapSteps")]
    pub fn read_swap_steps(&self) -> f64 {
        -1.0
    }

    /// Port of `Cudd_ReadMaxLive`: reads the maximum allowed number of live
    /// nodes.
    #[doc(alias = "Cudd_ReadMaxLive")]
    pub fn read_max_live(&self) -> u32 {
        self.max_live
    }

    /// Port of `Cudd_SetMaxLive`: sets the maximum allowed number of live
    /// nodes.
    #[doc(alias = "Cudd_SetMaxLive")]
    pub fn set_max_live(&mut self, max_live: u32) {
        self.max_live = max_live;
    }

    /// Port of `Cudd_ReadMaxMemory`: reads the maximum allowed memory.
    #[doc(alias = "Cudd_ReadMaxMemory")]
    pub fn read_max_memory(&self) -> usize {
        self.maxmemhard
    }

    /// Port of `Cudd_SetMaxMemory`: sets the maximum allowed memory. Returns
    /// the old limit.
    #[doc(alias = "Cudd_SetMaxMemory")]
    pub fn set_max_memory(&mut self, max_memory: usize) -> usize {
        std::mem::replace(&mut self.maxmemhard, max_memory)
    }

    /// Port of `Cudd_bddBindVar`: prevents sifting of a variable. Returns 1
    /// if successful; 0 otherwise (i.e., invalid variable index).
    #[doc(alias = "Cudd_bddBindVar")]
    pub fn bdd_bind_var(&mut self, index: i32) -> i32 {
        if index >= self.size || index < 0 {
            return 0;
        }
        let l = self.perm[index as usize] as usize;
        self.subtables[l].bind_var = 1;
        1
    }

    /// Port of `Cudd_bddUnbindVar`: allows the sifting of a variable.
    #[doc(alias = "Cudd_bddUnbindVar")]
    pub fn bdd_unbind_var(&mut self, index: i32) -> i32 {
        if index >= self.size || index < 0 {
            return 0;
        }
        let l = self.perm[index as usize] as usize;
        self.subtables[l].bind_var = 0;
        1
    }

    /// Port of `Cudd_bddVarIsBound`: tells whether a variable can be sifted.
    #[doc(alias = "Cudd_bddVarIsBound")]
    pub fn bdd_var_is_bound(&self, index: i32) -> i32 {
        if index >= self.size || index < 0 {
            return 0;
        }
        self.subtables[self.perm[index as usize] as usize].bind_var
    }

    fn set_var_type(&mut self, index: i32, t: CuddVariableType) -> i32 {
        if index >= self.size || index < 0 {
            return 0;
        }
        let l = self.perm[index as usize] as usize;
        self.subtables[l].var_type = t;
        1
    }

    fn is_var_type(&self, index: i32, t: CuddVariableType) -> i32 {
        if index >= self.size || index < 0 {
            return -1;
        }
        (self.subtables[self.perm[index as usize] as usize].var_type == t) as i32
    }

    /// Port of `Cudd_bddSetPiVar`: sets a variable type to primary input.
    #[doc(alias = "Cudd_bddSetPiVar")]
    pub fn bdd_set_pi_var(&mut self, index: i32) -> i32 {
        self.set_var_type(index, CuddVariableType::PrimaryInput)
    }

    /// Port of `Cudd_bddSetPsVar`: sets a variable type to present state.
    #[doc(alias = "Cudd_bddSetPsVar")]
    pub fn bdd_set_ps_var(&mut self, index: i32) -> i32 {
        self.set_var_type(index, CuddVariableType::PresentState)
    }

    /// Port of `Cudd_bddSetNsVar`: sets a variable type to next state.
    #[doc(alias = "Cudd_bddSetNsVar")]
    pub fn bdd_set_ns_var(&mut self, index: i32) -> i32 {
        self.set_var_type(index, CuddVariableType::NextState)
    }

    /// Port of `Cudd_bddIsPiVar`: checks whether a variable is primary input.
    /// Returns 1 if yes, 0 if no, -1 for an invalid index.
    #[doc(alias = "Cudd_bddIsPiVar")]
    pub fn bdd_is_pi_var(&self, index: i32) -> i32 {
        self.is_var_type(index, CuddVariableType::PrimaryInput)
    }

    /// Port of `Cudd_bddIsPsVar`: checks whether a variable is present state.
    #[doc(alias = "Cudd_bddIsPsVar")]
    pub fn bdd_is_ps_var(&self, index: i32) -> i32 {
        self.is_var_type(index, CuddVariableType::PresentState)
    }

    /// Port of `Cudd_bddIsNsVar`: checks whether a variable is next state.
    #[doc(alias = "Cudd_bddIsNsVar")]
    pub fn bdd_is_ns_var(&self, index: i32) -> i32 {
        self.is_var_type(index, CuddVariableType::NextState)
    }

    /// Port of `Cudd_bddSetPairIndex`: sets a corresponding pair index for a
    /// given index (e.g., the next-state variable of a present-state one).
    #[doc(alias = "Cudd_bddSetPairIndex")]
    pub fn bdd_set_pair_index(&mut self, index: i32, pair_index: i32) -> i32 {
        if index >= self.size || index < 0 {
            return 0;
        }
        let l = self.perm[index as usize] as usize;
        self.subtables[l].pair_index = pair_index;
        1
    }

    /// Port of `Cudd_bddReadPairIndex`: reads a corresponding pair index for
    /// a given index.
    #[doc(alias = "Cudd_bddReadPairIndex")]
    pub fn bdd_read_pair_index(&self, index: i32) -> i32 {
        if index >= self.size || index < 0 {
            return -1;
        }
        self.subtables[self.perm[index as usize] as usize].pair_index
    }

    /// Port of `Cudd_bddSetVarToBeGrouped`: sets a variable to be grouped.
    #[doc(alias = "Cudd_bddSetVarToBeGrouped")]
    pub fn bdd_set_var_to_be_grouped(&mut self, index: i32) -> i32 {
        if index >= self.size || index < 0 {
            return 0;
        }
        let l = self.perm[index as usize] as usize;
        if self.subtables[l].var_to_be_grouped <= CuddLazyGroupType::LazySoftGroup {
            self.subtables[l].var_to_be_grouped = CuddLazyGroupType::LazySoftGroup;
        }
        1
    }

    /// Port of `Cudd_bddSetVarHardGroup`: sets a variable to be a hard group.
    #[doc(alias = "Cudd_bddSetVarHardGroup")]
    pub fn bdd_set_var_hard_group(&mut self, index: i32) -> i32 {
        if index >= self.size || index < 0 {
            return 0;
        }
        let l = self.perm[index as usize] as usize;
        self.subtables[l].var_to_be_grouped = CuddLazyGroupType::LazyHardGroup;
        1
    }

    /// Port of `Cudd_bddResetVarToBeGrouped`: resets a variable not to be
    /// grouped.
    #[doc(alias = "Cudd_bddResetVarToBeGrouped")]
    pub fn bdd_reset_var_to_be_grouped(&mut self, index: i32) -> i32 {
        if index >= self.size || index < 0 {
            return 0;
        }
        let l = self.perm[index as usize] as usize;
        if self.subtables[l].var_to_be_grouped <= CuddLazyGroupType::LazySoftGroup {
            self.subtables[l].var_to_be_grouped = CuddLazyGroupType::LazyNone;
        }
        1
    }

    /// Port of `Cudd_bddIsVarToBeGrouped`: checks whether a variable is set
    /// to be grouped (returns the group type, 0 for "ungroup").
    #[doc(alias = "Cudd_bddIsVarToBeGrouped")]
    pub fn bdd_is_var_to_be_grouped(&self, index: i32) -> i32 {
        if index >= self.size || index < 0 {
            return -1;
        }
        let g = self.subtables[self.perm[index as usize] as usize].var_to_be_grouped;
        if g == CuddLazyGroupType::LazyUngroup {
            0
        } else {
            g as i32
        }
    }

    /// Port of `Cudd_bddSetVarToBeUngrouped`: sets a variable to be
    /// ungrouped.
    #[doc(alias = "Cudd_bddSetVarToBeUngrouped")]
    pub fn bdd_set_var_to_be_ungrouped(&mut self, index: i32) -> i32 {
        if index >= self.size || index < 0 {
            return 0;
        }
        let l = self.perm[index as usize] as usize;
        self.subtables[l].var_to_be_grouped = CuddLazyGroupType::LazyUngroup;
        1
    }

    /// Port of `Cudd_bddIsVarToBeUngrouped`: checks whether a variable is set
    /// to be ungrouped.
    #[doc(alias = "Cudd_bddIsVarToBeUngrouped")]
    pub fn bdd_is_var_to_be_ungrouped(&self, index: i32) -> i32 {
        if index >= self.size || index < 0 {
            return -1;
        }
        (self.subtables[self.perm[index as usize] as usize].var_to_be_grouped == CuddLazyGroupType::LazyUngroup)
            as i32
    }

    /// Port of `Cudd_bddIsVarHardGroup`: checks whether a variable is set to
    /// be in a hard group.
    #[doc(alias = "Cudd_bddIsVarHardGroup")]
    pub fn bdd_is_var_hard_group(&self, index: i32) -> i32 {
        if index >= self.size || index < 0 {
            return -1;
        }
        (self.subtables[self.perm[index as usize] as usize].var_to_be_grouped == CuddLazyGroupType::LazyHardGroup)
            as i32
    }

    /// Exposes `cuddGarbageCollect(dd, 1)` (internal in C) so that tests and
    /// applications can force a garbage collection. Returns the number of
    /// nodes freed.
    pub fn garbage_collect(&mut self) -> i32 {
        self.cudd_garbage_collect(1)
    }
}

/// Port of `fixVarTree`: fixes a variable group tree (moves the variable
/// indices stored in `low` to `index` and stores their levels in `low`).
#[doc(alias = "fixVarTree")]
fn fix_var_tree(arena: &mut MtrArena, treenode: MtrNode, perm: &[i32], size: i32) {
    let t = &mut arena[treenode];
    t.index = t.low;
    t.low = if (t.index as i32) < size { perm[t.index as usize] as u32 } else { t.index };
    let (child, younger) = (t.child, t.younger);
    if let Some(c) = child {
        fix_var_tree(arena, c, perm, size);
    }
    if let Some(y) = younger {
        fix_var_tree(arena, y, perm, size);
    }
}

/// `MMout_of_memory` (util/safe_mem.c): flushes stdout, prints a message on
/// stderr and exits with status 1. The default `MMoutOfMemory` handler.
fn mm_out_of_memory(size: usize) {
    let _ = std::io::stdout().flush();
    eprint!("\nCUDD: out of memory allocating {} bytes\n", size);
    std::process::exit(1);
}

/// The global `MMoutOfMemory` handler of util/safe_mem.c.
static MM_OUT_OF_MEMORY: Mutex<DdOomfp> = Mutex::new(mm_out_of_memory);

/// The current global `MMoutOfMemory` handler (what `MMalloc` calls when an
/// allocation fails).
pub(crate) fn mm_out_of_memory_handler() -> DdOomfp {
    *MM_OUT_OF_MEMORY.lock().unwrap_or_else(|e| e.into_inner())
}

/// What `MMalloc` does when an allocation of `size` bytes fails: calls the
/// current `MMoutOfMemory` handler (the default one prints a message and
/// exits with status 1, as in C). The caller then fails as C does when
/// `ALLOC` returns `NULL` (a handler such as `Cudd_OutOfMemSilent` returns).
pub(crate) fn mm_alloc_failed(size: usize) {
    (mm_out_of_memory_handler())(size);
}

/// Port of `Cudd_InstallOutOfMemoryHandler`: installs a handler for failed
/// memory allocations and returns the previous one.
///
/// As in C, this is a process-wide setting. Rust allocations abort instead
/// of failing; the handler is invoked only when the node arena reaches its
/// size limit (`DD_MAX_ARENA_NODES`, see `cuddAllocNode`).
#[doc(alias = "Cudd_InstallOutOfMemoryHandler")]
pub fn install_out_of_memory_handler(new_handler: DdOomfp) -> DdOomfp {
    let mut h = MM_OUT_OF_MEMORY.lock().unwrap_or_else(|e| e.into_inner());
    std::mem::replace(&mut *h, new_handler)
}

