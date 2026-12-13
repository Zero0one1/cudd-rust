//! Calls into CUDD packages that the Rust port does not provide yet.
//!
//! nanotrav calls these through the method names the port will use
//! (`Cudd_xxx` -> `DdManager::xxx`, see `DESIGN.md` §4). Until the owning work
//! package lands, the extension trait [`Pending`] supplies a stand-in that
//! reports [`unimplemented_feature`] on standard error and returns C's failure
//! value (`NULL`, `0`, ...), so nanotrav fails exactly where C would fail on a
//! `NULL` result instead of panicking. Remove a stand-in as soon as the library
//! has the real method: an inherent method only takes precedence when its
//! receiver matches (a trait method taking `&mut self` wins over an inherent
//! `&self` method when called on a `&mut DdManager`).

use std::cell::RefCell;

thread_local! {
    static MISSING: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

/// Reports that a C function nanotrav needs is not ported yet.
///
/// Prints `nanotrav: unimplemented feature: Cudd_xxx (not ported yet)` on
/// standard error the first time each function is hit.
pub fn unimplemented_feature(name: &'static str) {
    MISSING.with(|m| {
        let mut m = m.borrow_mut();
        if !m.contains(&name) {
            m.push(name);
            let _ = crate::eprintf!("nanotrav: unimplemented feature: {} (not ported yet)\n", name);
        }
    });
}

/// [`unimplemented_feature`] for a C function that returns `void` (or whose
/// result nanotrav cannot do without): nanotrav cannot continue faithfully,
/// so it stops with exit status 2.
fn unimplemented_fatal(name: &'static str) -> ! {
    unimplemented_feature(name);
    crate::c_exit(2)
}

use cudd::DdManager;

/// Stand-ins for `Cudd_*` (and `Dddmp_*`) functions that the Rust port does
/// not have yet. Each method is named and shaped as DESIGN §4 prescribes for
/// the real one; it reports [`unimplemented_feature`] and returns C's
/// failure value.
pub trait Pending {
    /// `Cudd_zddSymmProfile` (G4, cuddZddSymm.c).
    fn zdd_symm_profile(&mut self, _lower: i32, _upper: i32) {
        unimplemented_fatal("Cudd_zddSymmProfile")
    }
}

impl Pending for DdManager {}
