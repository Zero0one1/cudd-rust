//! Manager initialization and shutdown (port of `cuddInit.c`).

use super::cudd_int::*;
use super::port_util::get_soft_data_limit;

impl DdManager {
    /// Port of `Cudd_Init`: creates a new DD manager, initializes the table,
    /// the basic constants and the projection functions.
    ///
    /// If `max_memory` is 0, `Cudd_Init` decides suitable values for the
    /// maximum size of the cache and for the limit for fast unique table
    /// growth based on the available memory. Returns `None` only if the
    /// initialization fails (which cannot happen for lack of memory in Rust).
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::{DdManager, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
    ///
    /// // Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0): no variables yet,
    /// // default table sizes, memory limit taken from the system.
    /// let mut dd = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
    /// let x = dd.bdd_new_var().unwrap();
    /// assert_eq!(dd.read_size(), 1);
    /// assert_eq!(dd.node_read_index(x), 0);
    /// drop(dd); // Cudd_Quit
    /// ```
    #[doc(alias = "Cudd_Init")]
    pub fn init(
        num_vars: u32,
        num_vars_z: u32,
        num_slots: u32,
        cache_size: u32,
        max_memory: usize,
    ) -> Option<DdManager> {
        let max_memory = if max_memory == 0 { get_soft_data_limit() } else { max_memory };
        let loose_up_to = ((max_memory / SIZEOF_DDNODE) / DD_MAX_LOOSE_FRACTION) as u32;
        let mut unique = DdManager::cudd_init_table(num_vars, num_vars_z, num_slots, loose_up_to);
        unique.maxmem = max_memory / 10 * 9;
        let max_cache_size = ((max_memory / SIZEOF_DDCACHE) / DD_MAX_CACHE_FRACTION) as u32;
        let result = unique.cudd_init_cache(cache_size, max_cache_size);
        if result == 0 {
            return None;
        }

        /* The stash is a memory reserve (maxMemory / DD_STASH_FRACTION + 4
        ** bytes); only its existence matters for the table policies. */
        unique.tables.stash = true;
        let _ = DD_STASH_FRACTION;

        /* Initialize constants. */
        let one = unique.cudd_unique_const(1.0)?;
        unique.tables.one = one;
        unique.cudd_ref(one);
        let zero = unique.cudd_unique_const(0.0)?;
        unique.tables.zero = zero;
        unique.cudd_ref(zero);
        let pinf = unique.cudd_unique_const(DD_PLUS_INF_VAL)?;
        unique.tables.plusinfinity = pinf;
        unique.cudd_ref(pinf);
        let minf = unique.cudd_unique_const(DD_MINUS_INF_VAL)?;
        unique.tables.minusinfinity = minf;
        unique.cudd_ref(minf);
        unique.background = unique.zero;

        /* The logical zero is different from the CUDD_VALUE_TYPE zero! */
        let one = unique.one;
        let zero = one.not();
        /* Create the projection functions. */
        unique.tables.vars = vec![DdNode::NULL; unique.max_size as usize];
        for i in 0..unique.size {
            let v = unique.cudd_unique_inter(i, one, zero)?;
            unique.tables.vars[i as usize] = v;
            unique.cudd_ref(v);
        }

        if unique.size_z != 0 {
            let _ = unique.cudd_zdd_init_univ();
        }

        unique.memused += SIZEOF_PTR * unique.max_size as usize;

        Some(unique)
    }

    /// Port of `Cudd_Quit`: deletes resources associated with a DD manager.
    ///
    /// Dropping the manager has the same effect; this method exists for
    /// 1:1 correspondence with the C API.
    /// `cuddFreeTable` corresponds to the `Drop` impl.
    #[doc(alias = "Cudd_Quit")]
    #[doc(alias = "cuddFreeTable")]
    pub fn quit(self) {
        drop(self);
    }

    /// Port of `cuddZddInitUniv`: initializes the ZDD universe. Returns 1 if
    /// successful; 0 otherwise.
    #[doc(alias = "cuddZddInitUniv")]
    pub(crate) fn cudd_zdd_init_univ(&mut self) -> i32 {
        let mut univ = vec![DdNode::NULL; self.size_z as usize];

        let mut res = self.dd_one();
        self.cudd_ref(res);
        let mut i = self.size_z - 1;
        while i >= 0 {
            let index = self.invperm_z[i as usize];
            let p = res;
            match self.cudd_unique_inter_zdd(index, p, p) {
                Some(r) => res = r,
                None => {
                    self.recursive_deref_zdd(p);
                    return 0;
                }
            }
            self.cudd_ref(res);
            self.cudd_deref(p);
            univ[i as usize] = res;
            i -= 1;
        }
        self.tables.univ = Some(univ);

        1
    }

    /// Port of `cuddZddFreeUniv`: frees the ZDD universe.
    #[doc(alias = "cuddZddFreeUniv")]
    pub(crate) fn cudd_zdd_free_univ(&mut self) {
        if let Some(univ) = self.tables.univ.take() {
            if !univ.is_empty() {
                self.recursive_deref_zdd(univ[0]);
            }
        }
    }
}

/// Rust conveniences (not in C): constructors with CUDD's default parameters.
impl DdManager {
    /// A manager with CUDD's default parameters:
    /// `Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0)` (no variables,
    /// default table and cache sizes, memory limit taken from the system).
    ///
    /// Panics if [`DdManager::init`] fails, which does not happen for lack of
    /// memory in Rust. Same as `DdManager::default()`.
    ///
    /// # Examples
    ///
    /// ```
    /// use cudd::DdManager;
    ///
    /// let mut dd = DdManager::new();
    /// let x = dd.bdd_new_var().unwrap();
    /// assert_eq!(dd.read_size(), 1);
    /// assert_eq!(dd.read_cache_slots(), cudd::CUDD_CACHE_SLOTS);
    /// # let _ = x;
    /// ```
    pub fn new() -> DdManager {
        DdManager::with_vars(0, 0)
    }

    /// A manager with `num_vars` BDD and `num_vars_z` ZDD variables and CUDD's
    /// default sizes: `Cudd_Init(num_vars, num_vars_z, CUDD_UNIQUE_SLOTS,
    /// CUDD_CACHE_SLOTS, 0)`. Panics if [`DdManager::init`] fails.
    pub fn with_vars(num_vars: u32, num_vars_z: u32) -> DdManager {
        match DdManager::init(num_vars, num_vars_z, super::cudd_h::CUDD_UNIQUE_SLOTS, super::cudd_h::CUDD_CACHE_SLOTS, 0) {
            Some(dd) => dd,
            None => panic!("Cudd_Init failed"),
        }
    }
}

impl Default for DdManager {
    /// [`DdManager::new`]: `Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0)`.
    fn default() -> DdManager {
        DdManager::new()
    }
}

impl Drop for DdManager {
    /// Port of `cuddFreeTable` (called by `Cudd_Quit`). All memory is owned by
    /// Rust containers; only the output streams are flushed.
    fn drop(&mut self) {
        #[cfg(any(test, feature = "fault-injection"))]
        {
            self.fault_spec_point();
            self.fault_spec_log();
        }
        let _ = self.out.flush();
        let _ = self.err.flush();
    }
}

use std::io::Write;
