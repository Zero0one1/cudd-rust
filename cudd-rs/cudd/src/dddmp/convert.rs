//! Port of `dddmpConvert.c`: conversion between ASCII and binary formats.

use super::load::cudd_bdd_array_load;
use super::store_bdd::cudd_bdd_array_store;
use super::*;
use crate::cudd::cudd_h::{CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
use crate::cudd::cudd_int::DdManager;

/// The common body of `Dddmp_Text2Bin` and `Dddmp_Bin2Text`: loads a BDD
/// array in mode `mode_in` into a fresh manager and stores it in mode
/// `mode_out`.
fn convert(filein: &str, fileout: &str, mode_in: i32, mode_out: i32) -> i32 {
    let dd_mgr = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    let mut dd_mgr = match dd_mgr {
        Some(m) => m,
        None => return 0,
    };

    'failure: {
        let (n_roots, roots) = cudd_bdd_array_load(
            &mut dd_mgr,
            DDDMP_ROOT_MATCHLIST,
            None,
            DDDMP_VAR_MATCHIDS,
            None,
            None,
            None,
            mode_in,
            Some(filein),
            None,
        );
        if n_roots <= 0 {
            dddmp_fatal!("Negative Number of Roots.");
            break 'failure;
        }
        let roots = roots.unwrap_or_default();

        let ret_value = cudd_bdd_array_store(
            &mut dd_mgr,
            None,
            n_roots,
            &roots,
            None,
            None,
            None,
            mode_out,
            DDDMP_VARIDS,
            Some(fileout),
            None,
        );
        if ret_value <= 0 {
            dddmp_fatal!("Error code returned.");
            break 'failure;
        }

        dd_mgr.quit();
        return 1;
    }

    /* failure: */
    println!("error converting BDD format");
    dd_mgr.quit();
    0
}

/// Port of `Dddmp_Text2Bin`: converts from ASCII to binary format. A BDD
/// array is loaded and stored to the target file. Returns 1 on success, 0
/// otherwise.
#[doc(alias = "Dddmp_Text2Bin")]
pub fn text2_bin(filein: &str, fileout: &str) -> i32 {
    convert(filein, fileout, DDDMP_MODE_TEXT, DDDMP_MODE_BINARY)
}

/// Port of `Dddmp_Bin2Text`: converts from binary to ASCII format. A BDD
/// array is loaded and stored to the target file. Returns 1 on success, 0
/// otherwise.
#[doc(alias = "Dddmp_Bin2Text")]
pub fn bin2_text(filein: &str, fileout: &str) -> i32 {
    convert(filein, fileout, DDDMP_MODE_BINARY, DDDMP_MODE_TEXT)
}
