//! [`MgrOps`] for the Rust port: one-to-one with the C adapter in `ops_mgr.rs`.

use cudd::{CuddAggregationType, DdNode};
use spec::mgr::Param;

use crate::imp::DdImpl;
use crate::ops_mgr::{rust_term_callback, FlagAnswers, FlagOp, MgrOps};
use crate::rimpl::RustImpl;

fn groupcheck(v: f64) -> CuddAggregationType {
    use CuddAggregationType::*;
    [NoCheck, GroupCheck, GroupCheck2, GroupCheck3, GroupCheck4, GroupCheck5, GroupCheck6, GroupCheck7, GroupCheck8, GroupCheck9]
        [v as usize]
}

impl MgrOps for RustImpl {
    fn read_error_code(&self) -> i32 {
        self.m().read_error_code() as i32
    }
    fn clear_error_code(&mut self) {
        self.dd.get_mut().clear_error_code();
    }
    fn bdd_and_limit(&mut self, f: DdNode, g: DdNode, limit: u32) -> Option<DdNode> {
        let r = self.dd.get_mut().bdd_and_limit(f, g, limit);
        self.keep(r)
    }
    fn read_memory_in_use(&self) -> usize {
        self.m().read_memory_in_use()
    }
    fn termination_callback(&mut self, on: bool) {
        let dd = self.dd.get_mut();
        if on {
            dd.register_termination_callback(rust_term_callback());
        } else {
            dd.unregister_termination_callback();
        }
    }
    fn reset_start_time(&mut self) {
        self.dd.get_mut().reset_start_time();
    }
    fn time_limited(&self) -> bool {
        self.m().time_limited() != 0
    }
    fn increase_time_limit(&mut self, inc: u64) {
        self.dd.get_mut().increase_time_limit(inc);
    }
    fn unset_time_limit(&mut self) {
        self.dd.get_mut().unset_time_limit();
    }
    fn garbage_collect(&mut self) -> i32 {
        self.dd.get_mut().garbage_collect()
    }
    fn set_param(&mut self, p: Param, v: f64) -> Option<f64> {
        let dd = self.dd.get_mut();
        match p {
            Param::MinHit => dd.set_min_hit(v as u32),
            Param::LooseUpTo => dd.set_loose_up_to(v as u32),
            Param::MaxCacheHard => dd.set_max_cache_hard(v as u32),
            Param::SiftMaxVar => dd.set_sift_max_var(v as i32),
            Param::SiftMaxSwap => dd.set_sift_max_swap(v as i32),
            Param::MaxGrowth => dd.set_max_growth(v),
            Param::MaxGrowthAlternate => dd.set_max_growth_alternate(v),
            Param::ReorderingCycle => dd.set_reordering_cycle(v as i32),
            Param::Epsilon => dd.set_epsilon(v),
            Param::Groupcheck => dd.set_groupcheck(groupcheck(v)),
            Param::Recomb => dd.set_recomb(v as i32),
            Param::Symmviolation => dd.set_symmviolation(v as i32),
            Param::Arcviolation => dd.set_arcviolation(v as i32),
            Param::PopulationSize => dd.set_population_size(v as i32),
            Param::NumberXovers => dd.set_number_xovers(v as i32),
            Param::OrderRandomization => dd.set_order_randomization(v as u32),
            Param::MaxReorderings => dd.set_max_reorderings(v as u32),
            Param::NextReordering => dd.set_next_reordering(v as u32),
            Param::MaxLive => dd.set_max_live(v as u32),
            Param::MaxMemory => return Some(dd.set_max_memory(v as usize) as f64),
            Param::TimeLimit => return Some(dd.set_time_limit(v as u64) as f64),
        }
        None
    }
    fn read_param(&self, p: Param) -> f64 {
        let dd = self.m();
        match p {
            Param::MinHit => dd.read_min_hit() as f64,
            Param::LooseUpTo => dd.read_loose_up_to() as f64,
            Param::MaxCacheHard => dd.read_max_cache_hard() as f64,
            Param::SiftMaxVar => dd.read_sift_max_var() as f64,
            Param::SiftMaxSwap => dd.read_sift_max_swap() as f64,
            Param::MaxGrowth => dd.read_max_growth(),
            Param::MaxGrowthAlternate => dd.read_max_growth_alternate(),
            Param::ReorderingCycle => dd.read_reordering_cycle() as f64,
            Param::Epsilon => dd.read_epsilon(),
            Param::Groupcheck => dd.read_groupcheck() as i32 as f64,
            Param::Recomb => dd.read_recomb() as f64,
            Param::Symmviolation => dd.read_symmviolation() as f64,
            Param::Arcviolation => dd.read_arcviolation() as f64,
            Param::PopulationSize => dd.read_population_size() as f64,
            Param::NumberXovers => dd.read_number_xovers() as f64,
            Param::OrderRandomization => dd.read_order_randomization() as f64,
            Param::MaxReorderings => dd.read_max_reorderings() as f64,
            Param::NextReordering => dd.read_next_reordering() as f64,
            Param::MaxLive => dd.read_max_live() as f64,
            Param::MaxMemory => dd.read_max_memory() as f64,
            Param::TimeLimit => dd.read_time_limit() as f64,
        }
    }
    fn set_background(&mut self, v: f64) {
        let c = self.add_const(v);
        self.dd.get_mut().set_background(c);
    }
    fn read_background(&mut self) -> DdNode {
        let b = self.dd.get_mut().read_background();
        self.keep(Some(b)).expect("background is never NULL")
    }
    fn flag_op(&mut self, op: FlagOp, i: i32) -> i32 {
        let dd = self.dd.get_mut();
        match op {
            FlagOp::Bind => dd.bdd_bind_var(i),
            FlagOp::Unbind => dd.bdd_unbind_var(i),
            FlagOp::SetPi => dd.bdd_set_pi_var(i),
            FlagOp::SetPs => dd.bdd_set_ps_var(i),
            FlagOp::SetNs => dd.bdd_set_ns_var(i),
            FlagOp::SetPair(p) => dd.bdd_set_pair_index(i, p),
            FlagOp::SetGrouped => dd.bdd_set_var_to_be_grouped(i),
            FlagOp::SetHard => dd.bdd_set_var_hard_group(i),
            FlagOp::ResetGrouped => dd.bdd_reset_var_to_be_grouped(i),
            FlagOp::SetUngrouped => dd.bdd_set_var_to_be_ungrouped(i),
        }
    }
    fn flags(&self, i: i32) -> FlagAnswers {
        let dd = self.m();
        [
            dd.bdd_var_is_bound(i),
            dd.bdd_is_pi_var(i),
            dd.bdd_is_ps_var(i),
            dd.bdd_is_ns_var(i),
            dd.bdd_read_pair_index(i),
            dd.bdd_is_var_to_be_grouped(i),
            dd.bdd_is_var_hard_group(i),
            dd.bdd_is_var_to_be_ungrouped(i),
        ]
    }
}
