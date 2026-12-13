//! Port of `nanotrav/ntrZddTest.c` (in progress).

use cudd::DdManager;

use crate::bnet::*;
use crate::ntr_h::*;
use crate::pending::unimplemented_feature;

/// Port of `Ntr_testZDD` (pending).
pub fn ntr_test_zdd(_dd: &mut DdManager, _net: &mut BnetNetwork, _option: &NtrOptions) -> i32 {
    unimplemented_feature("Ntr_testZDD");
    0
}

/// Port of `Ntr_testISOP` (pending).
pub fn ntr_test_isop(_dd: &mut DdManager, _net: &mut BnetNetwork, _option: &NtrOptions) -> i32 {
    unimplemented_feature("Ntr_testISOP");
    0
}
