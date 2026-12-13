//! [`OrderOps`] for the Rust port: one-to-one with the C adapter in `ops_order.rs`.

use cudd::{CuddHookType, CuddReorderingType};

use crate::hooks::R_HOOKS;
use crate::ops_order::OrderOps;
use crate::rimpl::RustImpl;

/// `Cudd_ReorderingType` from its enum index (cudd.h order).
pub fn method(m: usize) -> CuddReorderingType {
    use CuddReorderingType::*;
    const ALL: [CuddReorderingType; 22] = [
        Same,
        None,
        Random,
        RandomPivot,
        Sift,
        SiftConverge,
        SymmSift,
        SymmSiftConv,
        Window2,
        Window3,
        Window4,
        Window2Conv,
        Window3Conv,
        Window4Conv,
        GroupSift,
        GroupSiftConv,
        Annealing,
        Genetic,
        Linear,
        LinearConverge,
        LazySift,
        Exact,
    ];
    ALL[m]
}

/// `Cudd_HookType` from its enum index.
pub fn hook_type(w: usize) -> CuddHookType {
    [
        CuddHookType::PreGcHook,
        CuddHookType::PostGcHook,
        CuddHookType::PreReorderingHook,
        CuddHookType::PostReorderingHook,
    ][w]
}

fn ints(xs: &[usize]) -> Vec<i32> {
    xs.iter().map(|&x| x as i32).collect()
}

impl OrderOps for RustImpl {
    fn reduce_heap(&mut self, m: usize, minsize: i32) -> i32 {
        self.dd.get_mut().reduce_heap(method(m), minsize)
    }
    fn shuffle_heap(&mut self, perm: &[usize]) -> i32 {
        self.dd.get_mut().shuffle_heap(&ints(perm))
    }
    fn zdd_reduce_heap(&mut self, m: usize, minsize: i32) -> i32 {
        self.dd.get_mut().zdd_reduce_heap(method(m), minsize)
    }
    fn zdd_shuffle_heap(&mut self, perm: &[usize]) -> i32 {
        self.dd.get_mut().zdd_shuffle_heap(&ints(perm))
    }
    fn read_perm(&self, i: i64) -> i64 {
        self.dd.borrow().read_perm(i as i32) as i64
    }
    fn read_inv_perm(&self, l: i64) -> i64 {
        self.dd.borrow().read_inv_perm(l as i32) as i64
    }
    fn read_perm_zdd(&self, i: i64) -> i64 {
        self.dd.borrow().read_perm_zdd(i as i32) as i64
    }
    fn read_inv_perm_zdd(&self, l: i64) -> i64 {
        self.dd.borrow().read_inv_perm_zdd(l as i32) as i64
    }
    fn make_tree_node(&mut self, low: usize, size: usize, fixed: bool) -> bool {
        let t = if fixed { cudd::mtr::MTR_FIXED } else { cudd::mtr::MTR_DEFAULT };
        self.dd.get_mut().make_tree_node(low as u32, size as u32, t).is_some()
    }
    fn make_zdd_tree_node(&mut self, low: usize, size: usize, fixed: bool) -> bool {
        let t = if fixed { cudd::mtr::MTR_FIXED } else { cudd::mtr::MTR_DEFAULT };
        self.dd.get_mut().make_zdd_tree_node(low as u32, size as u32, t).is_some()
    }
    fn read_reorderings(&self) -> u32 {
        self.dd.borrow().read_reorderings()
    }
    fn autodyn_enable(&mut self, m: usize) {
        self.dd.get_mut().autodyn_enable(method(m))
    }
    fn autodyn_disable(&mut self) {
        self.dd.get_mut().autodyn_disable()
    }
    fn reordering_status(&self) -> (bool, usize) {
        let (e, m) = self.dd.borrow().reordering_status();
        (e != 0, m as usize)
    }
    fn autodyn_enable_zdd(&mut self, m: usize) {
        self.dd.get_mut().autodyn_enable_zdd(method(m))
    }
    fn autodyn_disable_zdd(&mut self) {
        self.dd.get_mut().autodyn_disable_zdd()
    }
    fn reordering_status_zdd(&self) -> (bool, usize) {
        let (e, m) = self.dd.borrow().reordering_status_zdd();
        (e != 0, m as usize)
    }
    fn set_next_reordering(&mut self, t: u32) {
        self.dd.get_mut().set_next_reordering(t)
    }
    fn read_next_reordering(&self) -> u32 {
        self.dd.borrow().read_next_reordering()
    }
    fn set_max_reorderings(&mut self, m: u32) {
        self.dd.get_mut().set_max_reorderings(m)
    }
    fn zdd_vars_from_bdd_vars(&mut self, m: i32) -> i32 {
        let r = self.dd.get_mut().zdd_vars_from_bdd_vars(m);
        let nz = self.dd.get_mut().read_zdd_size() as usize;
        self.set_nz(nz);
        r
    }
    fn zdd_realign_enable(&mut self) {
        self.dd.get_mut().zdd_realign_enable()
    }
    fn bdd_realign_enable(&mut self) {
        self.dd.get_mut().bdd_realign_enable()
    }
    fn add_hook(&mut self, id: usize, where_: usize) -> i32 {
        self.dd.get_mut().add_hook(R_HOOKS[id], hook_type(where_))
    }
    fn remove_hook(&mut self, id: usize, where_: usize) -> i32 {
        self.dd.get_mut().remove_hook(R_HOOKS[id], hook_type(where_))
    }
    fn is_in_hook(&mut self, id: usize, where_: usize) -> i32 {
        self.dd.get_mut().is_in_hook(R_HOOKS[id], hook_type(where_))
    }
    fn live_nodes(&self) -> u64 {
        let dd = self.dd.borrow();
        dd.read_keys() as u64 - dd.read_dead() as u64
    }
}
