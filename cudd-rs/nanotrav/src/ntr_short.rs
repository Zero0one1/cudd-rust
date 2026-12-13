//! Port of `nanotrav/ntrShort.c` (in progress).

use cudd::DdManager;

use crate::bnet::*;
use crate::ntr_h::*;
use crate::pending::unimplemented_feature;

/// Port of `Ntr_ShortestPaths` (pending).
pub fn ntr_shortest_paths(_dd: &mut DdManager, _net: &mut BnetNetwork, _option: &NtrOptions) -> i32 {
    unimplemented_feature("Ntr_ShortestPaths");
    0
}
