//! Port of `nanotrav/ntrBddTest.c` (in progress: entry points with their C
//! guards; bodies report an unimplemented feature).

use cudd::DdManager;

use crate::bnet::*;
use crate::ntr_h::*;
use crate::pending::unimplemented_feature;

macro_rules! guarded {
    ($name:ident, $cname:literal, |$o:ident| $guard:expr) => {
        #[doc = concat!("Port of `", $cname, "` (pending).")]
        pub fn $name(_dd: &mut DdManager, _net1: &mut BnetNetwork, $o: &NtrOptions) -> i32 {
            if $guard {
                return 1;
            }
            unimplemented_feature($cname);
            0
        }
    };
}

macro_rules! guarded2 {
    ($name:ident, $cname:literal, |$o:ident| $guard:expr) => {
        #[doc = concat!("Port of `", $cname, "` (pending).")]
        pub fn $name(
            _dd: &mut DdManager,
            _net1: &mut BnetNetwork,
            _net2: Option<&mut BnetNetwork>,
            $o: &NtrOptions,
        ) -> i32 {
            if $guard {
                return 1;
            }
            unimplemented_feature($cname);
            0
        }
    };
}

guarded!(ntr_test_char_to_vect, "Ntr_TestCharToVect", |o| o.char2vect == FALSE);
guarded!(ntr_test_two_literal_clauses, "Ntr_TestTwoLiteralClauses", |o| o.clauses == FALSE);
guarded!(ntr_test_density, "Ntr_TestDensity", |o| o.density == FALSE);
guarded!(ntr_test_decomp, "Ntr_TestDecomp", |o| o.decomp == FALSE);
guarded!(ntr_test_cofactor_estimate, "Ntr_TestCofactorEstimate", |o| o.cofest == FALSE);
guarded!(ntr_test_closest_cube, "Ntr_TestClosestCube", |o| o.closest_cube == FALSE);
guarded2!(ntr_test_minimization, "Ntr_TestMinimization", |o| o.second == FALSE);
guarded2!(ntr_test_clipping, "Ntr_TestClipping", |o| o.clip < 0.0);
guarded2!(ntr_test_equiv_and_contain, "Ntr_TestEquivAndContain", |o| o.dontcares == FALSE);

/// Port of `Ntr_VerifyEquivalence` (pending).
pub fn ntr_verify_equivalence(
    _dd: &mut DdManager,
    _net1: &mut BnetNetwork,
    _net2: &mut BnetNetwork,
    _option: &NtrOptions,
) -> i32 {
    unimplemented_feature("Ntr_VerifyEquivalence");
    0
}
