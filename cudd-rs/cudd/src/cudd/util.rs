//! Utility functions (partial port of `cuddUtil.c`).
//!
//! Ported: `Cudd_PrintMinterm`, `Cudd_PrintDebug`, `Cudd_DagSize`,
//! `Cudd_SharingSize`, `Cudd_CountMinterm`, `Cudd_CountPath`,
//! `Cudd_CountPathsToNonZero`, `Cudd_SupportIndices`, `Cudd_Support`,
//! `Cudd_SupportIndex`, `Cudd_SupportSize`, `Cudd_VectorSupportIndices`,
//! `Cudd_VectorSupport`, `Cudd_VectorSupportIndex`, `Cudd_VectorSupportSize`,
//! `Cudd_ClassifySupport`, `Cudd_CountLeaves`, `Cudd_bddPickOneCube`,
//! `Cudd_FirstCube`, `Cudd_NextCube`, `Cudd_bddComputeCube`,
//! `Cudd_CubeArrayToBdd`, `Cudd_BddToCubeArray`, `Cudd_FirstNode`,
//! `Cudd_NextNode`, `Cudd_GenFree`, `Cudd_IsGenEmpty`, `Cudd_IndicesToCube`,
//! `Cudd_PrintVersion`, `Cudd_AverageDistance`, `Cudd_Random`,
//! `Cudd_Srandom`, `Cudd_Density`, `Cudd_OutOfMem`, `Cudd_OutOfMemSilent`,
//! `cuddP`, `cuddNodeArray` and the static helpers they use.
//!
//! Not ported yet (later packages): `Cudd_bddPrintCover`, `Cudd_PrintSummary`
//! (needs APA), `Cudd_EstimateCofactor(Simple)`, `Cudd_EpdCountMinterm`,
//! `Cudd_LdblCountMinterm`, `Cudd_EpdPrintMinterm`, `Cudd_bddPickOneMinterm`,
//! `Cudd_bddPickArbitraryMinterms`, `Cudd_SubsetWithMaskVars`,
//! `Cudd_FirstPrime`/`Cudd_NextPrime`, `Cudd_addComputeCube` (needs
//! `Cudd_addIte`), `cuddCollectNodes`, `cuddStCountfree`.
//!
//! The C code marks visited nodes by complementing their `next` field; this
//! port does the same, which is why functions such as [`DdManager::dag_size`]
//! take `&mut self`. Where C uses an `st_table` keyed by node pointer purely
//! as a memo table (`Cudd_CountPath`, `Cudd_CountPathsToNonZero`, `cuddP`), a
//! `HashMap`/`HashSet` is used; results do not depend on the table order.

use std::collections::{HashMap, HashSet};
use std::io::Write;

use super::cudd_h::*;
use super::cudd_int::*;
use super::lcache::DdHashTable;
use super::port_util::{fmt_g, fmt_g_left9, fmt_g_space};

/* Random generator constants. */
const MODULUS1: i32 = 2147483563;
const LEQA1: i32 = 40014;
const LEQQ1: i32 = 53668;
const LEQR1: i32 = 12211;
const MODULUS2: i32 = 2147483399;
const LEQA2: i32 = 40692;
const LEQQ2: i32 = 52774;
const LEQR2: i32 = 3791;
const STAB_DIV: i32 = 1 + (MODULUS1 - 1) / STAB_SIZE as i32;

/// `DBL_MIN_EXP`.
const DBL_MIN_EXP: i32 = f64::MIN_EXP;
/// `DBL_MAX_EXP`.
const DBL_MAX_EXP: i32 = f64::MAX_EXP;

/// `CUDD_VERSION` of the reference build.
pub const CUDD_VERSION: &str = "3.0.0";

/// `bang(f)`: `'!'` for complemented edges, `' '` otherwise.
#[inline]
fn bang(f: DdNode) -> char {
    if f.is_complement() {
        '!'
    } else {
        ' '
    }
}

/// Generator for cubes or nodes of a DD (`DdGen`).
///
/// Created by [`DdManager::first_cube`] or [`DdManager::first_node`] and
/// advanced with [`DdManager::next_cube`] / [`DdManager::next_node`]. The
/// generator does not borrow the manager; the DD must not be modified while
/// it is in use (as in C).
#[derive(Clone, Debug)]
pub struct DdGen {
    pub(crate) type_: i32,
    pub(crate) status: i32,
    /* gen.cubes / gen.primes */
    pub(crate) cube: Vec<i32>,
    pub(crate) value: CuddValueType,
    /* gen.nodes */
    pub(crate) size: i32,
    /* stack */
    pub(crate) sp: usize,
    pub(crate) stack: Vec<DdNode>,
    pub(crate) node: DdNode,
}

impl DdGen {
    /// The current cube (one entry per variable: 0, 1 or 2 for "don't care").
    pub fn cube(&self) -> &[i32] {
        &self.cube
    }

    /// The value of the current cube.
    pub fn value(&self) -> CuddValueType {
        self.value
    }

    /// The current node of a node generator.
    pub fn node(&self) -> DdNode {
        self.node
    }

    /// Port of `Cudd_IsGenEmpty`: returns 1 if the generator is empty; 0
    /// otherwise.
    #[doc(alias = "Cudd_IsGenEmpty")]
    pub fn is_gen_empty(&self) -> i32 {
        (self.status == CUDD_GEN_EMPTY) as i32
    }
}

/// Port of `Cudd_OutOfMem`: warns that a memory allocation failed.
#[doc(alias = "Cudd_OutOfMem")]
pub fn cudd_out_of_mem(size: usize) {
    let _ = std::io::stdout().flush();
    eprint!("\nCUDD: unable to allocate {} bytes\n", size);
}

/// Port of `Cudd_OutOfMemSilent`: doesn't print a message if memory
/// allocation fails.
#[doc(alias = "Cudd_OutOfMemSilent")]
pub fn out_of_mem_silent(size: usize) {
    let _ = size;
}

/// Port of `Cudd_PrintVersion`: prints the package version number.
#[doc(alias = "Cudd_PrintVersion")]
pub fn print_version(fp: &mut dyn Write) {
    let _ = writeln!(fp, "{}", CUDD_VERSION);
}

/// `cuddGetBranches` (from `cuddCof.c`): computes the children of g,
/// complemented if g is.
#[inline]
fn get_branches(dd: &DdManager, g: DdNode) -> (DdNode, DdNode) {
    let nd = dd.node(g);
    (nd.t.not_cond(g.is_complement()), nd.e.not_cond(g.is_complement()))
}

impl DdManager {
    /// Port of `Cudd_PrintMinterm`: prints a disjoint sum of products.
    ///
    /// Prints a disjoint sum of product cover for the function rooted at
    /// node. Each product corresponds to a path from node to a leaf node
    /// different from the logical zero, and different from the background
    /// value. Uses the package default output file. Returns 1 if successful;
    /// 0 otherwise.
    #[doc(alias = "Cudd_PrintMinterm")]
    pub fn print_minterm(&mut self, node: DdNode) -> i32 {
        let mut list = vec![2; self.size as usize];
        self.dd_print_minterm_aux(node, &mut list);
        1
    }

    /// Port of `Cudd_PrintDebug`: prints to the manager standard output a DD
    /// and its statistics.
    ///
    /// The statistics include the number of nodes, the number of leaves, and
    /// the number of minterms. (The number of minterms is the number of
    /// assignments to the variables that cause the function to be different
    /// from the logical zero (for BDDs) and from the background value (for
    /// ADDs.) The statistics are printed if pr > 0. Specifically:
    /// pr = 0 prints nothing; pr = 1 prints counts of nodes and minterms;
    /// pr = 2 prints counts + disjoint sum of product; pr = 3 prints counts +
    /// list of nodes; pr > 3 prints counts + disjoint sum of product + list
    /// of nodes. `f == None` corresponds to a NULL DD. Returns 1 if
    /// successful; 0 otherwise.
    #[doc(alias = "Cudd_PrintDebug")]
    pub fn print_debug(&mut self, f: Option<DdNode>, n: i32, pr: i32) -> i32 {
        let mut retval = 1;

        let f = match f {
            Some(f) => f,
            None => {
                let _ = writeln!(self.out, ": is the NULL DD");
                let _ = self.out.flush();
                self.error_code = CuddErrorType::InvalidArg;
                return 0;
            }
        };
        let azero = self.dd_zero();
        let bzero = self.dd_one().not();
        if (f == azero || f == bzero) && pr > 0 {
            let _ = writeln!(self.out, ": is the zero DD");
            let _ = self.out.flush();
            return 1;
        }
        if pr > 0 {
            let nodes = self.dag_size(f);
            if nodes == CUDD_OUT_OF_MEM {
                retval = 0;
            }
            let leaves = self.count_leaves(f);
            if leaves == CUDD_OUT_OF_MEM {
                retval = 0;
            }
            let minterms = self.count_minterm(f, n);
            if minterms == CUDD_OUT_OF_MEM as f64 {
                retval = 0;
                let _ = writeln!(self.out, ": {} nodes {} leaves unknown minterms", nodes, leaves);
            } else {
                let _ = writeln!(self.out, ": {} nodes {} leaves {} minterms", nodes, leaves, fmt_g(minterms));
            }
            if pr > 2 && self.cudd_p(f) == 0 {
                retval = 0;
            }
            if pr == 2 || pr > 3 {
                if self.print_minterm(f) == 0 {
                    retval = 0;
                }
                let _ = writeln!(self.out);
            }
            let _ = self.out.flush();
        }
        retval
    }

    /// Port of `Cudd_DagSize`: counts the number of nodes in a DD.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cudd::{DdManager, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
    /// # let mut dd = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
    /// let x = dd.bdd_ith_var(0).unwrap(); // projection functions need no ref_
    /// let y = dd.bdd_ith_var(1).unwrap();
    /// let f = dd.bdd_and(x, y).unwrap();
    /// dd.ref_(f);
    /// // Nodes for x and y plus the (single) constant node.
    /// assert_eq!(dd.dag_size(f), 3);
    /// assert_eq!(dd.dag_size(f.not()), 3); // complement edges share all nodes
    /// dd.recursive_deref(f);
    /// # assert_eq!(dd.check_zero_ref(), 0);
    /// ```
    #[doc(alias = "Cudd_DagSize")]
    pub fn dag_size(&mut self, node: DdNode) -> i32 {
        let i = self.dd_dag_int(node.regular());
        self.dd_clear_flag(node.regular());
        i
    }

    /// Port of `Cudd_EstimateCofactor`: estimates the number of nodes in a
    /// cofactor of a DD with respect to the variable of index `i` (`phase`
    /// 1: positive; 0: negative). Creates no new node.
    #[doc(alias = "Cudd_EstimateCofactor")]
    pub fn estimate_cofactor(&mut self, f: DdNode, i: i32, phase: i32) -> i32 {
        let mut table: HashMap<DdNode, DdNode> = HashMap::new();
        let mut ptr = DdNode::NULL;
        let val = self.cudd_estimate_cofactor(&mut table, f.regular(), i, phase, &mut ptr);
        self.dd_clear_flag(f.regular());
        if val == CUDD_OUT_OF_MEM {
            self.error_code = CuddErrorType::MemoryOut;
        }
        val
    }

    /// Port of `Cudd_SharingSize`: counts the number of nodes in an array of
    /// DDs. Shared nodes are counted only once.
    #[doc(alias = "Cudd_SharingSize")]
    pub fn sharing_size(&mut self, node_array: &[DdNode]) -> i32 {
        let mut i = 0;
        for &n in node_array {
            i += self.dd_dag_int(n.regular());
        }
        for &n in node_array {
            self.dd_clear_flag(n.regular());
        }
        i
    }

    /// Port of `Cudd_CountMinterm`: counts the minterms of an ADD or BDD.
    ///
    /// The function is assumed to depend on nvars variables. The minterm
    /// count is represented as a double; hence overflow is possible. For
    /// this reason, this function returns `+inf` if the count is too large,
    /// and `CUDD_OUT_OF_MEM` (-1) on failure.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cudd::{DdManager, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
    /// # let mut dd = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
    /// let x = dd.bdd_ith_var(0).unwrap(); // projection functions need no ref_
    /// let y = dd.bdd_ith_var(1).unwrap();
    /// let f = dd.bdd_or(x, y).unwrap();
    /// dd.ref_(f);
    /// assert_eq!(dd.count_minterm(f, 2), 3.0); // over x, y
    /// assert_eq!(dd.count_minterm(f, 3), 6.0); // over 3 variables
    /// dd.recursive_deref(f);
    /// # assert_eq!(dd.check_zero_ref(), 0);
    /// ```
    #[doc(alias = "Cudd_CountMinterm")]
    pub fn count_minterm(&mut self, node: DdNode, nvars: i32) -> f64 {
        /* Scale the maximum number of minterm.  This is done in an attempt
         * to deal with functions that depend on more than 1023, but less
         * than 2044 variables and don't have too many minterms.
         */
        let max = 2.0f64.powf((nvars + DBL_MIN_EXP) as f64);
        if max >= DD_PLUS_INF_VAL {
            return CUDD_OUT_OF_MEM as f64;
        }
        let mut table = match DdHashTable::cudd_hash_table_init(self, 1, 2) {
            Some(t) => t,
            None => return CUDD_OUT_OF_MEM as f64,
        };
        /* Temporarily set epsilon to 0 to avoid rounding errors. */
        let epsilon = self.read_epsilon();
        self.set_epsilon(0.0);
        let mut res = self.dd_count_minterm_aux(node, max, &mut table);
        table.cudd_hash_table_quit(self);
        self.set_epsilon(epsilon);
        if res == CUDD_OUT_OF_MEM as f64 {
            CUDD_OUT_OF_MEM as f64
        } else if res >= 2.0f64.powf((DBL_MAX_EXP + DBL_MIN_EXP) as f64) {
            /* Minterm count is too large to be scaled back. */
            DD_PLUS_INF_VAL
        } else {
            /* Undo the scaling. */
            res *= 2.0f64.powf((-DBL_MIN_EXP) as f64);
            res
        }
    }

    /// Port of `Cudd_CountPath`: counts the number of paths of a DD.
    ///
    /// Paths to all terminal nodes are counted. The path count is
    /// represented as a double; hence overflow is possible.
    #[doc(alias = "Cudd_CountPath")]
    pub fn count_path(&self, node: DdNode) -> f64 {
        let mut table: HashMap<DdNode, f64> = HashMap::new();
        self.dd_count_path_aux(node.regular(), &mut table)
    }

    /// Port of `Cudd_CountPathsToNonZero`: counts the paths to a non-zero
    /// terminal of a DD. The path count is represented as a double; hence
    /// overflow is possible.
    #[doc(alias = "Cudd_CountPathsToNonZero")]
    pub fn count_paths_to_non_zero(&self, node: DdNode) -> f64 {
        let mut table: HashMap<DdNode, f64> = HashMap::new();
        self.dd_count_paths_to_non_zero(node, &mut table)
    }

    /// Port of `Cudd_SupportIndices`: finds the variables on which a DD
    /// depends. Returns the sorted indices of the support variables.
    #[doc(alias = "Cudd_SupportIndices")]
    pub fn support_indices(&mut self, f: DdNode) -> Vec<i32> {
        let mut sp: usize = 0;

        self.dd_find_support(f.regular(), &mut sp);
        self.dd_clear_flag(f.regular());
        self.dd_clear_vars(sp);
        self.collect_support_indices(sp)
    }

    /// Copies the indices left on `stack[0..sp]` by `ddFindSupport` and sorts
    /// them (`util_qsort(..., indexCompare)`).
    fn collect_support_indices(&self, sp: usize) -> Vec<i32> {
        let mut indices: Vec<i32> = self.stack[..sp].iter().map(|n| n.0 as i32).collect();
        crate::util::util_qsort(&mut indices, index_compare);
        indices
    }

    /// Transforms an array of support indices into a cube (common tail of
    /// `Cudd_Support` and `Cudd_VectorSupport`).
    fn support_cube(&mut self, support: &[i32]) -> Option<DdNode> {
        let mut res = self.dd_one();
        self.cudd_ref(res);

        for &index in support.iter().rev() {
            /* for each index bottom-up (almost) */
            let var = self.vars[index as usize];
            let tmp = match self.bdd_and(res, var) {
                Some(t) => t,
                None => {
                    self.recursive_deref(res);
                    return None;
                }
            };
            self.cudd_ref(tmp);
            self.recursive_deref(res);
            res = tmp;
        }

        self.cudd_deref(res);
        Some(res)
    }

    /// Port of `Cudd_Support`: finds the variables on which a DD depends.
    /// Returns a BDD consisting of the product of the variables if
    /// successful; `None` otherwise.
    #[doc(alias = "Cudd_Support")]
    pub fn support(&mut self, f: DdNode) -> Option<DdNode> {
        let support = self.support_indices(f);
        self.support_cube(&support)
    }

    /// Port of `Cudd_SupportIndex`: finds the variables on which a DD
    /// depends. Returns an array with one entry for each BDD variable: 1 if
    /// the variable is in the support, 0 otherwise.
    #[doc(alias = "Cudd_SupportIndex")]
    pub fn support_index(&mut self, f: DdNode) -> Vec<i32> {
        /* Allocate and initialize support array for ddSupportStep. */
        let size = std::cmp::max(self.size, self.size_z);
        let mut support = vec![0; size as usize];

        /* Compute support and clean up markers. */
        self.dd_support_step(f.regular(), &mut support);
        self.dd_clear_flag(f.regular());

        support
    }

    /// Port of `Cudd_SupportSize`: counts the variables on which a DD
    /// depends.
    #[doc(alias = "Cudd_SupportSize")]
    pub fn support_size(&mut self, f: DdNode) -> i32 {
        let mut sp: usize = 0;

        self.dd_find_support(f.regular(), &mut sp);
        self.dd_clear_flag(f.regular());
        self.dd_clear_vars(sp);

        sp as i32
    }

    /// Port of `Cudd_VectorSupportIndices`: finds the variables on which a
    /// set of DDs depends. Returns the sorted indices.
    #[doc(alias = "Cudd_VectorSupportIndices")]
    pub fn vector_support_indices(&mut self, f: &[DdNode]) -> Vec<i32> {
        let mut sp: usize = 0;

        /* Compute support and clean up markers. */
        for &fi in f {
            self.dd_find_support(fi.regular(), &mut sp);
        }
        for &fi in f {
            self.dd_clear_flag(fi.regular());
        }
        self.dd_clear_vars(sp);

        self.collect_support_indices(sp)
    }

    /// Port of `Cudd_VectorSupport`: finds the variables on which a set of
    /// DDs depends. Returns a BDD consisting of the product of the variables.
    #[doc(alias = "Cudd_VectorSupport")]
    pub fn vector_support(&mut self, f: &[DdNode]) -> Option<DdNode> {
        let support = self.vector_support_indices(f);
        self.support_cube(&support)
    }

    /// Port of `Cudd_VectorSupportIndex`: finds the variables on which a set
    /// of DDs depends. Returns an index array (1 = in the support).
    #[doc(alias = "Cudd_VectorSupportIndex")]
    pub fn vector_support_index(&mut self, f: &[DdNode]) -> Vec<i32> {
        /* Allocate and initialize support array for ddSupportStep. */
        let size = std::cmp::max(self.size, self.size_z);
        let mut support = vec![0; size as usize];

        /* Compute support and clean up markers. */
        for &fi in f {
            self.dd_support_step(fi.regular(), &mut support);
        }
        for &fi in f {
            self.dd_clear_flag(fi.regular());
        }

        support
    }

    /// Port of `Cudd_VectorSupportSize`: counts the variables on which a set
    /// of DDs depends.
    #[doc(alias = "Cudd_VectorSupportSize")]
    pub fn vector_support_size(&mut self, f: &[DdNode]) -> i32 {
        let mut sp: usize = 0;

        /* Compute support and clean up markers. */
        for &fi in f {
            self.dd_find_support(fi.regular(), &mut sp);
        }
        for &fi in f {
            self.dd_clear_flag(fi.regular());
        }
        self.dd_clear_vars(sp);

        sp as i32
    }

    /// Port of `Cudd_ClassifySupport`: classifies the variables in the
    /// support of two DDs f and g, depending on whether they appear in both
    /// DDs, only in f, or only in g. Returns `(common, onlyF, onlyG)`.
    #[doc(alias = "Cudd_ClassifySupport")]
    pub fn classify_support(&mut self, f: DdNode, g: DdNode) -> Option<(DdNode, DdNode, DdNode)> {
        let support_f = self.support_indices(f);
        let support_g = self.support_indices(g);

        /* Classify variables and create cubes. This part of the procedure
        ** relies on the sorting of the indices in the two support arrays.
        */
        let one = self.dd_one();
        let (mut common, mut only_f, mut only_g) = (one, one, one);
        self.cudd_ref(common);
        self.cudd_ref(only_f);
        self.cudd_ref(only_g);
        let mut fi = support_f.len() as i32 - 1;
        let mut gi = support_g.len() as i32 - 1;
        while fi >= 0 || gi >= 0 {
            let index_f = if fi >= 0 { support_f[fi as usize] } else { -1 };
            let index_g = if gi >= 0 { support_g[gi as usize] } else { -1 };
            let index = std::cmp::max(index_f, index_g);
            let var = self.vars[index as usize];
            let target = if index_f == index_g {
                &mut common
            } else if index == index_f {
                &mut only_f
            } else {
                /* index == indexG */
                &mut only_g
            };
            let cur = *target;
            match self.bdd_and(cur, var) {
                Some(tmp) => {
                    self.cudd_ref(tmp);
                    self.recursive_deref(cur);
                    if index_f == index_g {
                        common = tmp;
                        fi -= 1;
                        gi -= 1;
                    } else if index == index_f {
                        only_f = tmp;
                        fi -= 1;
                    } else {
                        only_g = tmp;
                        gi -= 1;
                    }
                }
                None => {
                    self.recursive_deref(common);
                    self.recursive_deref(only_f);
                    self.recursive_deref(only_g);
                    return None;
                }
            }
        }

        self.cudd_deref(common);
        self.cudd_deref(only_f);
        self.cudd_deref(only_g);
        Some((common, only_f, only_g))
    }

    /// Port of `Cudd_CountLeaves`: counts the number of leaves in a DD.
    #[doc(alias = "Cudd_CountLeaves")]
    pub fn count_leaves(&mut self, node: DdNode) -> i32 {
        let i = self.dd_leaves_int(node.regular());
        self.dd_clear_flag(node.regular());
        i
    }

    /// Port of `Cudd_bddPickOneCube`: picks one on-set cube randomly from
    /// the given DD.
    ///
    /// The cube is written into `string` (one entry per variable: 0, 1, or
    /// 2 for "don't care"); `string` must have at least `size` entries.
    /// Returns 1 if successful; 0 otherwise.
    #[doc(alias = "Cudd_bddPickOneCube")]
    pub fn bdd_pick_one_cube(&mut self, node: DdNode, string: &mut [i8]) -> i32 {
        let mut node = node;

        /* The constant 0 function has no on-set cubes. */
        let one = self.dd_one();
        let bzero = one.not();
        if node == bzero {
            self.error_code = CuddErrorType::InvalidArg;
            return 0;
        }

        for s in string[..self.size as usize].iter_mut() {
            *s = 2;
        }

        loop {
            if node == one {
                break;
            }

            let n = node.regular();

            let (t, e) = get_branches(self, node);
            let index = self.node(n).index as usize;
            if t == bzero {
                string[index] = 0;
                node = e;
            } else if e == bzero {
                string[index] = 1;
                node = t;
            } else {
                let dir = ((self.random() & 0x2000) >> 13) as i8;
                string[index] = dir;
                node = if dir != 0 { t } else { e };
            }
        }
        1
    }

    /// Port of `Cudd_FirstCube`: finds the first cube of a decision diagram.
    ///
    /// Defines an iterator on the onset of a decision diagram and finds its
    /// first cube. A cube is represented as an array of literals, which are
    /// integers in {0, 1, 2}; 0 represents a complemented literal, 1
    /// represents an uncomplemented literal, and 2 stands for don't care.
    /// The enumeration produces a disjoint cover of the function associated
    /// with the diagram. The size of the array equals the number of
    /// variables in the manager at the time `Cudd_FirstCube` is called.
    /// Check [`DdGen::is_gen_empty`] for the existence of a first cube.
    #[doc(alias = "Cudd_FirstCube")]
    pub fn first_cube(&self, f: DdNode) -> Option<DdGen> {
        let nvars = self.size as usize;
        let mut gen = DdGen {
            type_: CUDD_GEN_CUBES,
            status: CUDD_GEN_EMPTY,
            cube: vec![2; nvars],
            value: DD_ZERO_VAL,
            size: 0,
            sp: 0,
            /* The maximum stack depth is one plus the number of variables.
            ** because a path may have nodes at all levels, including the
            ** constant level.
            */
            stack: vec![DdNode::NULL; nvars + 1],
            node: DdNode::NULL,
        };

        /* Find the first cube of the onset. */
        gen.stack[gen.sp] = f;
        gen.sp += 1;

        self.cube_gen_descend(&mut gen);
        Some(gen)
    }

    /// Port of `Cudd_NextCube`: generates the next cube of a decision
    /// diagram onset. Returns 0 if the enumeration is completed; 1
    /// otherwise (the cube is then available from the generator).
    #[doc(alias = "Cudd_NextCube")]
    pub fn next_cube(&self, gen: &mut DdGen) -> i32 {
        /* Backtrack from previously reached terminal node. */
        loop {
            if gen.sp == 1 {
                /* The current node has no predecessor. */
                gen.status = CUDD_GEN_EMPTY;
                gen.sp -= 1;
                return 0;
            }
            let top = gen.stack[gen.sp - 1];
            let prev = gen.stack[gen.sp - 2];
            let preg = prev.regular();
            let nreg = self.cudd_t(preg);
            let next = if prev != preg { nreg.not() } else { nreg };
            if next != top {
                /* follow the then branch next */
                gen.cube[self.node(preg).index as usize] = 1;
                gen.stack[gen.sp - 1] = next;
                break;
            }
            /* Pop the stack and try again. */
            gen.cube[self.node(preg).index as usize] = 2;
            gen.sp -= 1;
        }

        self.cube_gen_descend(gen);
        if gen.status == CUDD_GEN_EMPTY {
            return 0;
        }
        1
    }

    /// The `while (1)` descent loop shared by `Cudd_FirstCube` and
    /// `Cudd_NextCube`: walks down (else branch first) to the next terminal
    /// different from the logical zero and the background, backtracking as
    /// needed. Sets `gen.status`.
    fn cube_gen_descend(&self, gen: &mut DdGen) {
        let lzero = self.dd_one().not();
        loop {
            let mut top = gen.stack[gen.sp - 1];
            let treg = top.regular();
            if !self.is_constant_int(treg) {
                /* Take the else branch first. */
                gen.cube[self.node(treg).index as usize] = 0;
                let mut next = self.cudd_e(treg);
                if top != treg {
                    next = next.not();
                }
                gen.stack[gen.sp] = next;
                gen.sp += 1;
            } else if top == lzero || top == self.background {
                /* Backtrack */
                loop {
                    if gen.sp == 1 {
                        /* The current node has no predecessor. */
                        gen.status = CUDD_GEN_EMPTY;
                        gen.sp -= 1;
                        return;
                    }
                    let prev = gen.stack[gen.sp - 2];
                    let preg = prev.regular();
                    let nreg = self.cudd_t(preg);
                    let next = if prev != preg { nreg.not() } else { nreg };
                    if next != top {
                        /* follow the then branch next */
                        gen.cube[self.node(preg).index as usize] = 1;
                        gen.stack[gen.sp - 1] = next;
                        break;
                    }
                    /* Pop the stack and try again. */
                    gen.cube[self.node(preg).index as usize] = 2;
                    gen.sp -= 1;
                    top = gen.stack[gen.sp - 1];
                }
            } else {
                gen.status = CUDD_GEN_NONEMPTY;
                gen.value = self.cudd_v(top);
                return;
            }
        }
    }

    /// Port of `Cudd_bddComputeCube`: computes the cube of an array of BDD
    /// variables. If non-null, the phase argument indicates which literal of
    /// each variable should appear in the cube. If `phase[i]` is nonzero,
    /// then the positive literal is used. If phase is `None`, the cube is
    /// positive unate.
    #[doc(alias = "Cudd_bddComputeCube")]
    pub fn bdd_compute_cube(&mut self, vars: &[DdNode], phase: Option<&[i32]>, n: i32) -> Option<DdNode> {
        let mut cube = self.dd_one();
        self.cudd_ref(cube);

        let mut i = n - 1;
        while i >= 0 {
            let v = vars[i as usize];
            let fun = match phase {
                Some(p) if p[i as usize] == 0 => self.bdd_and(v.not(), cube),
                _ => self.bdd_and(v, cube),
            };
            let fun = match fun {
                Some(x) => x,
                None => {
                    self.recursive_deref(cube);
                    return None;
                }
            };
            self.cudd_ref(fun);
            self.recursive_deref(cube);
            cube = fun;
            i -= 1;
        }
        self.cudd_deref(cube);

        Some(cube)
    }

    /// Port of `Cudd_CubeArrayToBdd`: builds the BDD of a cube from a
    /// positional array. The array must have one integer entry for each BDD
    /// variable. If the i-th entry is 1, the variable of index i appears in
    /// true form in the cube; if it is 0, the variable of index i appears
    /// complemented in the cube; otherwise the variable does not appear in
    /// the cube.
    #[doc(alias = "Cudd_CubeArrayToBdd")]
    pub fn cube_array_to_bdd(&mut self, array: &[i32]) -> Option<DdNode> {
        let size = self.read_size();

        let mut cube = self.dd_one();
        self.cudd_ref(cube);
        let mut i = size - 1;
        while i >= 0 {
            let a = array[i as usize];
            if (a & !1) == 0 {
                let tmp = match self.bdd_ith_var(i) {
                    Some(var) => self.bdd_and(cube, var.not_cond(a == 0)),
                    None => None,
                };
                let tmp = match tmp {
                    Some(t) => t,
                    None => {
                        self.recursive_deref(cube);
                        return None;
                    }
                };
                self.cudd_ref(tmp);
                self.recursive_deref(cube);
                cube = tmp;
            }
            i -= 1;
        }
        self.cudd_deref(cube);
        Some(cube)
    }

    /// Port of `Cudd_BddToCubeArray`: builds a positional array from the BDD
    /// of a cube. Array must have one entry for each BDD variable. The
    /// positional array has 1 in i-th position if the variable of index i
    /// appears in true form in the cube; it has 0 in i-th position if the
    /// variable of index i appears in complemented form in the cube; finally,
    /// it has 2 in i-th position if the variable of index i does not appear
    /// in the cube. Returns 1 if successful (the BDD is indeed a cube); 0
    /// otherwise.
    #[doc(alias = "Cudd_BddToCubeArray")]
    pub fn bdd_to_cube_array(&self, cube: DdNode, array: &mut [i32]) -> i32 {
        let size = self.read_size();
        let lzero = self.dd_one().not();

        for a in array[..size as usize].iter_mut() {
            *a = 2;
        }
        let mut scan = cube;
        while !self.is_constant_int(scan) {
            let index = self.node(scan).index as usize;
            let (t, e) = get_branches(self, scan);
            if t == lzero {
                array[index] = 0;
                scan = e;
            } else if e == lzero {
                array[index] = 1;
                scan = t;
            } else {
                return 0; /* cube is not a cube */
            }
        }
        if scan == lzero {
            0
        } else {
            1
        }
    }

    /// Port of `Cudd_FirstNode`: finds the first node of a decision diagram.
    ///
    /// Defines an iterator on the nodes of a decision diagram and finds its
    /// first node. The nodes are enumerated in a reverse topological order,
    /// so that a node is always preceded in the enumeration by its
    /// descendants.
    #[doc(alias = "Cudd_FirstNode")]
    pub fn first_node(&mut self, f: DdNode) -> Option<DdGen> {
        /* Collect all the nodes on the generator stack for later perusal. */
        let stack = self.cudd_node_array(f.regular());
        let size = stack.len() as i32;
        let mut gen = DdGen {
            type_: CUDD_GEN_NODES,
            status: CUDD_GEN_EMPTY,
            cube: Vec::new(),
            value: DD_ZERO_VAL,
            size,
            sp: 0,
            stack,
            node: DdNode::NULL,
        };

        /* Find the first node. */
        if (gen.sp as i32) < gen.size {
            gen.status = CUDD_GEN_NONEMPTY;
            gen.node = gen.stack[gen.sp];
        }

        Some(gen)
    }

    /// Port of `Cudd_NextNode`: finds the next node of a decision diagram.
    /// Returns 0 if the enumeration is completed; 1 otherwise (the node is
    /// then available from [`DdGen::node`]).
    #[doc(alias = "Cudd_NextNode")]
    pub fn next_node(&self, gen: &mut DdGen) -> i32 {
        /* Find the next node. */
        gen.sp += 1;
        if (gen.sp as i32) < gen.size {
            gen.node = gen.stack[gen.sp];
            1
        } else {
            gen.status = CUDD_GEN_EMPTY;
            0
        }
    }

    /// Port of `Cudd_GenFree`: frees a CUDD generator. Always returns 0, so
    /// that it can be used in mis-like foreach constructs.
    #[doc(alias = "Cudd_GenFree")]
    pub fn gen_free(&mut self, gen: DdGen) -> i32 {
        if gen.type_ == CUDD_GEN_PRIMES {
            self.recursive_deref(gen.node);
        }
        0
    }

    /// Port of `Cudd_IndicesToCube`: builds a cube of BDD variables from an
    /// array of indices.
    #[doc(alias = "Cudd_IndicesToCube")]
    pub fn indices_to_cube(&mut self, array: &[i32]) -> Option<DdNode> {
        let mut cube = self.dd_one();
        self.cudd_ref(cube);
        for &idx in array.iter().rev() {
            let tmp = match self.bdd_ith_var(idx) {
                Some(v) => self.bdd_and(v, cube),
                None => None,
            };
            let tmp = match tmp {
                Some(t) => t,
                None => {
                    self.recursive_deref(cube);
                    return None;
                }
            };
            self.cudd_ref(tmp);
            self.recursive_deref(cube);
            cube = tmp;
        }

        self.cudd_deref(cube);
        Some(cube)
    }

    /// Port of `Cudd_AverageDistance`: computes the average distance between
    /// adjacent nodes in the manager. Adjacent nodes are node pairs such
    /// that the second node is the then child, else child, or next node in
    /// the collision list.
    ///
    /// Distances are measured on the pseudo addresses `arena index * 16`, so
    /// the value is not comparable with C.
    #[doc(alias = "Cudd_AverageDistance")]
    pub fn average_distance(&self) -> f64 {
        let nvars = self.size;
        if nvars == 0 {
            return 0.0;
        }
        let sentinel = DdNode::NULL;
        let addr = |n: DdNode| n.regular().ptr() as i64;

        /* Initialize totals. */
        let mut tetotal = 0.0;
        let mut nexttotal = 0.0;
        let mut temeasured = 0.0;
        let mut nextmeasured = 0.0;

        /* Scan the variable subtables. */
        for i in 0..nvars as usize {
            let mut tesubtotal = 0.0;
            let mut nextsubtotal = 0.0;
            let slots = self.subtables[i].slots;
            for j in 0..slots as usize {
                let mut scan = self.subtables[i].nodelist[j];
                while scan != sentinel {
                    let nd = self.node(scan);
                    tesubtotal += (addr(scan) - addr(nd.t)).abs() as f64;
                    tesubtotal += (addr(scan) - addr(nd.e)).abs() as f64;
                    temeasured += 2.0;
                    if nd.next != sentinel {
                        nextsubtotal += (addr(scan) - addr(nd.next)).abs() as f64;
                        nextmeasured += 1.0;
                    }
                    scan = nd.next;
                }
            }
            tetotal += tesubtotal;
            nexttotal += nextsubtotal;
        }

        /* Scan the constant table. */
        let mut nextsubtotal = 0.0;
        for j in 0..self.constants.slots as usize {
            let mut scan = self.constants.nodelist[j];
            while !scan.is_null() {
                let nd = self.node(scan);
                if !nd.next.is_null() {
                    nextsubtotal += (addr(scan) - addr(nd.next)).abs() as f64;
                    nextmeasured += 1.0;
                }
                scan = nd.next;
            }
        }
        nexttotal += nextsubtotal;

        (tetotal + nexttotal) / (temeasured + nextmeasured)
    }

    /// Port of `Cudd_Random`: portable random number generator.
    ///
    /// Based on ran2 from "Numerical Recipes in C." It is a long period (>
    /// 2 * 10^18) random number generator of L'Ecuyer with Bays-Durham
    /// shuffle. Returns a long integer uniformly distributed between 0 and
    /// 2147483561 (inclusive of the endpoint values). Bit-exact with C.
    #[doc(alias = "Cudd_Random")]
    pub fn random(&mut self) -> i32 {
        /* dd->cuddRand == 0 if the geneartor has not been initialized yet. */
        if self.cudd_rand == 0 {
            self.srandom(1);
        }

        /* Compute cuddRand = (cuddRand * LEQA1) % MODULUS1 avoiding
        ** overflows by Schrage's method.
        */
        let w = self.cudd_rand / LEQQ1;
        self.cudd_rand = LEQA1 * (self.cudd_rand - w * LEQQ1) - w * LEQR1;
        self.cudd_rand += (self.cudd_rand < 0) as i32 * MODULUS1;

        /* Compute dd->cuddRand2 = (dd->cuddRand2 * LEQA2) % MODULUS2 avoiding
        ** overflows by Schrage's method.
        */
        let w = self.cudd_rand2 / LEQQ2;
        self.cudd_rand2 = LEQA2 * (self.cudd_rand2 - w * LEQQ2) - w * LEQR2;
        self.cudd_rand2 += (self.cudd_rand2 < 0) as i32 * MODULUS2;

        /* dd->cuddRand is shuffled with the Bays-Durham algorithm.
        ** dd->shuffleSelect and cuddRand2 are combined to generate the output.
        */

        /* Pick one element from the shuffle table; "i" will be in the range
        ** from 0 to STAB_SIZE-1.
        */
        let i = (self.shuffle_select / STAB_DIV) as usize;
        /* Mix the element of the shuffle table with the current iterate of
        ** the second sub-generator, and replace the chosen element of the
        ** shuffle table with the current iterate of the first sub-generator.
        */
        self.shuffle_select = self.shuffle_table[i] - self.cudd_rand2;
        self.shuffle_table[i] = self.cudd_rand;
        self.shuffle_select += (self.shuffle_select < 1) as i32 * (MODULUS1 - 1);
        /* Since dd->shuffleSelect != 0, and we want to be able to return 0,
        ** here we subtract 1 before returning.
        */
        self.shuffle_select - 1
    }

    /// Port of `Cudd_Srandom`: initializer for the portable random number
    /// generator. The seed should be positive; a negative seed is replaced
    /// by its absolute value and 0 by 1.
    #[doc(alias = "Cudd_Srandom")]
    pub fn srandom(&mut self, seed: i32) {
        if seed < 0 {
            self.cudd_rand = seed.wrapping_neg();
        } else if seed == 0 {
            self.cudd_rand = 1;
        } else {
            self.cudd_rand = seed;
        }
        self.cudd_rand2 = self.cudd_rand;
        /* Load the shuffle table (after 11 warm-ups). */
        for i in 0..STAB_SIZE + 11 {
            let w = self.cudd_rand / LEQQ1;
            self.cudd_rand = LEQA1 * (self.cudd_rand - w * LEQQ1) - w * LEQR1;
            self.cudd_rand += (self.cudd_rand < 0) as i32 * MODULUS1;
            self.shuffle_table[i % STAB_SIZE] = self.cudd_rand;
        }
        self.shuffle_select = self.shuffle_table[1 % STAB_SIZE];
    }

    /// Port of `Cudd_Density`: computes the density of a BDD or ADD (the
    /// ratio of the number of minterms to the number of nodes). If 0 is
    /// passed as number of variables, the number of variables existing in
    /// the manager is used.
    #[doc(alias = "Cudd_Density")]
    pub fn density(&mut self, f: DdNode, nvars: i32) -> f64 {
        let nvars = if nvars == 0 { self.size } else { nvars };
        let minterms = self.count_minterm(f, nvars);
        if minterms == CUDD_OUT_OF_MEM as f64 {
            return minterms;
        }
        let nodes = self.dag_size(f);
        minterms / nodes as f64
    }

    /*-----------------------------------------------------------------------*/
    /* Internal functions                                                    */
    /*-----------------------------------------------------------------------*/

    /// Port of `cuddP`: prints a DD to the standard output. One line per
    /// node is printed. Returns 1 if successful; 0 otherwise.
    ///
    /// Node IDs are arena indices (C prints the address divided by
    /// `sizeof(DdNode)`).
    pub(crate) fn cudd_p(&mut self, f: DdNode) -> i32 {
        let mut table: HashSet<DdNode> = HashSet::new();
        let retval = self.dp2(f, &mut table);
        let _ = write!(self.out, "\n");
        retval
    }

    /// Port of `cuddNodeArray`: recursively collects all the nodes of a DD
    /// in an array, in reverse topological order (children before parents).
    pub(crate) fn cudd_node_array(&mut self, f: DdNode) -> Vec<DdNode> {
        let size = self.dd_dag_int(f.regular());
        let mut table = vec![DdNode::NULL; size as usize];
        let retval = self.cudd_node_array_recur(f, &mut table, 0);
        assert_eq!(retval, size);
        table
    }

    /*-----------------------------------------------------------------------*/
    /* Static functions                                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `dp2`: performs the recursive step of `cuddP`.
    fn dp2(&mut self, f: DdNode, t: &mut HashSet<DdNode>) -> i32 {
        if f.is_null() {
            return 0;
        }
        let g = f.regular();
        let gid = g.idx();
        if self.is_constant_int(g) {
            let v = self.cudd_v(g);
            let _ = writeln!(self.out, "ID = {}0x{:x}\tvalue = {}", bang(f), gid, fmt_g_left9(v));
            return 1;
        }
        if t.contains(&g) {
            return 1;
        }
        t.insert(g);
        let index = self.node(g).index;
        let _ = write!(self.out, "ID = {}0x{:x}\tindex = {}\t", bang(f), gid, index);
        let n = self.cudd_t(g);
        let tt = if self.is_constant_int(n) {
            let v = self.cudd_v(n);
            let _ = write!(self.out, "T = {}\t", fmt_g_left9(v));
            1
        } else {
            let _ = write!(self.out, "T = 0x{:x}\t", n.idx());
            0
        };

        let n = self.cudd_e(g);
        let nn = n.regular();
        let e = if self.is_constant_int(nn) {
            let v = self.cudd_v(nn);
            let _ = writeln!(self.out, "E = {}{}", bang(n), fmt_g_left9(v));
            1
        } else {
            let _ = writeln!(self.out, "E = {}0x{:x}", bang(n), nn.idx());
            0
        };
        if e == 0 && self.dp2(nn, t) == 0 {
            return 0;
        }
        if tt == 0 {
            let gt = self.cudd_t(g);
            if self.dp2(gt, t) == 0 {
                return 0;
            }
        }
        1
    }

    /// Port of `ddPrintMintermAux`: performs the recursive step of
    /// `Cudd_PrintMinterm`.
    fn dd_print_minterm_aux(&mut self, node: DdNode, list: &mut [i32]) {
        let n = node.regular();

        if self.is_constant_int(n) {
            /* Terminal case: Print one cube based on the current recursion
            ** path, unless we have reached the background value (ADDs) or
            ** the logical zero (BDDs).
            */
            if node != self.background && node != self.one.not() {
                let mut line = String::with_capacity(self.size as usize + 16);
                for &v in list[..self.size as usize].iter() {
                    line.push(match v {
                        0 => '0',
                        1 => '1',
                        _ => '-',
                    });
                }
                let v = self.cudd_v(node);
                let _ = writeln!(self.out, "{} {}", line, fmt_g_space(v));
            }
        } else {
            let (nv, nnv) = get_branches(self, node);
            let index = self.node(n).index as usize;
            list[index] = 0;
            self.dd_print_minterm_aux(nnv, list);
            list[index] = 1;
            self.dd_print_minterm_aux(nv, list);
            list[index] = 2;
        }
    }

    /// Port of `cuddEstimateCofactor`: performs the recursive step of
    /// `Cudd_EstimateCofactor`. Uses the complement bit of `next` as visited
    /// flag; `node` must be regular. The C `st_table` (pointer keys) is a
    /// `HashMap`; `st_add_direct` followed by `st_lookup` returns the most
    /// recent entry, which `HashMap::insert` reproduces.
    #[doc(alias = "cuddEstimateCofactor")]
    fn cudd_estimate_cofactor(
        &mut self,
        table: &mut HashMap<DdNode, DdNode>,
        node: DdNode,
        i: i32,
        phase: i32,
        ptr: &mut DdNode,
    ) -> i32 {
        debug_assert!(!node.is_complement());
        if self.nodes[node.idx()].next.is_complement() {
            match table.get(&node) {
                Some(&p) => *ptr = p,
                None => {
                    table.insert(node, node);
                    *ptr = node;
                }
            }
            return 0;
        }
        let nd = &mut self.nodes[node.idx()];
        nd.next = nd.next.not();
        let (nindex, nref, t, e) = (nd.index, nd.ref_, nd.t, nd.e);
        if nindex == CUDD_CONST_INDEX {
            *ptr = node;
            table.insert(node, node);
            return 1;
        }
        if nindex as i32 == i {
            let val;
            if phase == 1 {
                *ptr = t;
                val = self.dd_dag_int(t);
            } else {
                *ptr = e;
                val = self.dd_dag_int(e.regular());
            }
            if nref > 1 {
                table.insert(node, *ptr);
            }
            return val;
        }
        if self.perm[nindex as usize] > self.perm[i as usize] {
            *ptr = node;
            if nref > 1 {
                table.insert(node, node);
            }
            return 1 + self.dd_dag_int(t) + self.dd_dag_int(e.regular());
        }
        let mut ptr_t = DdNode::NULL;
        let mut ptr_e = DdNode::NULL;
        let tval = self.cudd_estimate_cofactor(table, t, i, phase, &mut ptr_t);
        if tval == CUDD_OUT_OF_MEM {
            return CUDD_OUT_OF_MEM;
        }
        let eval = self.cudd_estimate_cofactor(table, e.regular(), i, phase, &mut ptr_e);
        if eval == CUDD_OUT_OF_MEM {
            return CUDD_OUT_OF_MEM;
        }
        ptr_e = ptr_e.not_cond(e.is_complement());
        let val;
        if ptr_t == ptr_e {
            /* recombination */
            *ptr = ptr_t;
            val = tval;
            if nref > 1 {
                table.insert(node, *ptr);
            }
        } else {
            let complement = ptr_t.is_complement();
            if complement {
                /* Cudd_Complement sets the complement bit (it does not
                 * toggle it); kept as in C. */
                ptr_t = ptr_t.regular();
                ptr_e = ptr_e.complement();
            }
            let found = if ptr_t != t || ptr_e != e {
                self.cudd_unique_lookup(nindex as i32, ptr_t, ptr_e)
            } else {
                None
            };
            if let Some(p) = found {
                *ptr = p;
                if self.nodes[p.idx()].next.is_complement() {
                    val = 0;
                } else {
                    val = 1 + tval + eval;
                }
                if nref > 1 {
                    table.insert(node, *ptr);
                }
                if complement {
                    *ptr = ptr.complement();
                }
            } else {
                *ptr = node;
                val = 1 + tval + eval;
            }
        }
        val
    }

    /// Port of `cuddUniqueLookup`: checks the unique table for the existence
    /// of an internal node. Returns the node if it is in the table; `None`
    /// otherwise. Tolerates visited flags (complemented `next` fields).
    #[doc(alias = "cuddUniqueLookup")]
    fn cudd_unique_lookup(&self, index: i32, t: DdNode, e: DdNode) -> Option<DdNode> {
        if index >= self.size {
            return None;
        }
        let level = self.perm[index as usize] as usize;
        let subtable = &self.subtables[level];
        let posn = dd_hash(uptr(t.ptr()), uptr(e.ptr()), subtable.shift) as usize;
        let nodes = &self.nodes;
        let mut looking = subtable.nodelist[posn];
        while t < nodes[looking.idx()].t {
            looking = nodes[looking.idx()].next.regular();
        }
        while t == nodes[looking.idx()].t && e < nodes[looking.idx()].e {
            looking = nodes[looking.idx()].next.regular();
        }
        if nodes[looking.idx()].t == t && nodes[looking.idx()].e == e {
            return Some(looking);
        }
        None
    }

    /// Port of `cuddCollectNodes`: recursively collects all the nodes of a
    /// DD in a symbol table. `f` must be regular. C stores `NULL` records;
    /// here the record is `V::default()`. Returns 1 if successful; 0
    /// otherwise.
    ///
    /// The table hashes the handle's pseudo-address, so iterating it later
    /// visits nodes in a different order than C (see PROGRESS.md).
    #[doc(alias = "cuddCollectNodes")]
    pub(crate) fn cudd_collect_nodes<V: Default>(
        &self,
        f: DdNode,
        visited: &mut crate::st::StTable<DdNode, V>,
    ) -> i32 {
        debug_assert!(!f.is_complement());

        /* If already visited, nothing to do. */
        if visited.is_member(&f) {
            return 1;
        }

        /* Check for abnormal condition that should never happen. */
        if f.is_null() {
            return 0;
        }

        /* Mark node as visited. */
        if visited.add_direct(f, V::default()) == crate::st::ST_OUT_OF_MEM {
            return 0;
        }

        /* Check terminal case. */
        let nd = &self.nodes[f.idx()];
        if nd.index == CUDD_CONST_INDEX {
            return 1;
        }

        /* Recursive calls. */
        let (t, e) = (nd.t, nd.e.regular());
        let retval = self.cudd_collect_nodes(t, visited);
        if retval != 1 {
            return retval;
        }
        self.cudd_collect_nodes(e, visited)
    }

    /// Port of `ddDagInt`: performs the recursive step of `Cudd_DagSize`.
    /// Marks visited nodes by complementing their `next` field.
    #[doc(alias = "ddDagInt")]
    fn dd_dag_int(&mut self, n: DdNode) -> i32 {
        dag_int(&mut self.nodes, n)
    }

    /// Port of `cuddNodeArrayRecur`: performs the recursive step of
    /// `cuddNodeArray`. Clears the visited flags set by `ddDagInt`.
    fn cudd_node_array_recur(&mut self, f: DdNode, table: &mut [DdNode], index: i32) -> i32 {
        let nd = &mut self.nodes[f.idx()];
        if !nd.next.is_complement() {
            return index;
        }
        /* Clear visited flag. */
        nd.next = nd.next.regular();
        if nd.index == CUDD_CONST_INDEX {
            table[index as usize] = f;
            return index + 1;
        }
        let (t, e) = (nd.t, nd.e);
        let tindex = self.cudd_node_array_recur(t, table, index);
        let eindex = self.cudd_node_array_recur(e.regular(), table, tindex);
        table[eindex as usize] = f;
        eindex + 1
    }

    /// Port of `ddCountMintermAux`: performs the recursive step of
    /// `Cudd_CountMinterm`.
    ///
    /// It is based on the following identity. Let |f| be the number of
    /// minterms of f. Then: |f| = (|f0|+|f1|)/2 where f0 and f1 are the two
    /// cofactors of f. Does not use the identity |f'| = max - |f|, to
    /// minimize loss of accuracy due to roundoff. Intermediate results are
    /// stored as constant nodes in a local hash table, as in C.
    fn dd_count_minterm_aux(&mut self, node: DdNode, max: f64, table: &mut DdHashTable) -> f64 {
        let n = node.regular();

        if self.is_constant_int(n) {
            if node == self.background || node == self.one.not() {
                return 0.0;
            } else {
                return max;
            }
        }
        if self.node(n).ref_ != 1 {
            if let Some(res) = table.cudd_hash_table_lookup1(self, node) {
                let min = self.cudd_v(res);
                if self.node(res).ref_ == 0 {
                    self.dead = self.dead.wrapping_add(1);
                    self.constants.dead = self.constants.dead.wrapping_add(1);
                }
                return min;
            }
        }

        let (nt, ne) = get_branches(self, node);

        let mut min_t = self.dd_count_minterm_aux(nt, max, table);
        if min_t == CUDD_OUT_OF_MEM as f64 {
            return CUDD_OUT_OF_MEM as f64;
        }
        min_t *= 0.5;
        let mut min_e = self.dd_count_minterm_aux(ne, max, table);
        if min_e == CUDD_OUT_OF_MEM as f64 {
            return CUDD_OUT_OF_MEM as f64;
        }
        min_e *= 0.5;
        let min = min_t + min_e;

        let nref = self.node(n).ref_;
        if nref != 1 {
            let fanout = (nref as isize).wrapping_sub(1); /* cuddSatDec */
            let res = match self.cudd_unique_const(min) {
                Some(r) => r,
                None => return CUDD_OUT_OF_MEM as f64,
            };
            if table.cudd_hash_table_insert1(self, node, res, fanout) == 0 {
                self.cudd_ref(res);
                self.recursive_deref(res);
                return CUDD_OUT_OF_MEM as f64;
            }
        }

        min
    }

    /// Port of `ddCountPathAux`: performs the recursive step of
    /// `Cudd_CountPath`. Uses the identity |f| = |f0|+|f1| where f0 and f1
    /// are the two cofactors of f.
    fn dd_count_path_aux(&self, node: DdNode, table: &mut HashMap<DdNode, f64>) -> f64 {
        if self.is_constant_int(node) {
            return 1.0;
        }
        if let Some(&paths) = table.get(&node) {
            return paths;
        }

        let nv = self.cudd_t(node);
        let nnv = self.cudd_e(node);

        let paths1 = self.dd_count_path_aux(nv, table);
        if paths1 == CUDD_OUT_OF_MEM as f64 {
            return CUDD_OUT_OF_MEM as f64;
        }
        let paths2 = self.dd_count_path_aux(nnv.regular(), table);
        if paths2 == CUDD_OUT_OF_MEM as f64 {
            return CUDD_OUT_OF_MEM as f64;
        }
        let paths = paths1 + paths2;

        table.insert(node, paths);
        paths
    }

    /// Port of `ddCountPathsToNonZero`: performs the recursive step of
    /// `Cudd_CountPathsToNonZero`.
    fn dd_count_paths_to_non_zero(&self, n: DdNode, table: &mut HashMap<DdNode, f64>) -> f64 {
        let node = n.regular();
        if self.is_constant_int(node) {
            return (!(n.is_complement() || self.cudd_v(node) == DD_ZERO_VAL)) as i32 as f64;
        }
        if let Some(&paths) = table.get(&n) {
            return paths;
        }

        let (nt, ne) = get_branches(self, n);

        let paths1 = self.dd_count_paths_to_non_zero(nt, table);
        if paths1 == CUDD_OUT_OF_MEM as f64 {
            return CUDD_OUT_OF_MEM as f64;
        }
        let paths2 = self.dd_count_paths_to_non_zero(ne, table);
        if paths2 == CUDD_OUT_OF_MEM as f64 {
            return CUDD_OUT_OF_MEM as f64;
        }
        let paths = paths1 + paths2;

        table.insert(n, paths);
        paths
    }

    /// Port of `ddSupportStep`: performs the recursive step of
    /// `Cudd_SupportIndex`. Performs a DFS from f. The support is accumulated
    /// in support as a side effect. Uses the complement bit of `next` as
    /// visited flag.
    fn dd_support_step(&mut self, f: DdNode, support: &mut [i32]) {
        let nd = &self.nodes[f.idx()];
        if nd.index == CUDD_CONST_INDEX || nd.next.is_complement() {
            return;
        }

        support[nd.index as usize] = 1;
        let (t, e) = (nd.t, nd.e);
        self.dd_support_step(t, support);
        self.dd_support_step(e.regular(), support);
        /* Mark as visited. */
        let nd = &mut self.nodes[f.idx()];
        nd.next = nd.next.complement();
    }

    /// Port of `ddClearFlag`: performs a DFS from f, clearing the visited
    /// flag (the complement bit of `next`) of the nodes.
    #[doc(alias = "ddClearFlag")]
    pub(crate) fn dd_clear_flag(&mut self, f: DdNode) {
        clear_flag(&mut self.nodes, f)
    }

    /// Port of `ddLeavesInt`: performs the recursive step of
    /// `Cudd_CountLeaves`.
    fn dd_leaves_int(&mut self, n: DdNode) -> i32 {
        let nd = &mut self.nodes[n.idx()];
        if nd.next.is_complement() {
            return 0;
        }
        nd.next = nd.next.not();
        if nd.index == CUDD_CONST_INDEX {
            return 1;
        }
        let (t, e) = (nd.t, nd.e);
        let tval = self.dd_leaves_int(t);
        let eval = self.dd_leaves_int(e.regular());
        tval + eval
    }

    /// Port of `ddFindSupport`: recursive step of `Cudd_SupportIndices`.
    ///
    /// Performs a DFS from f. The support is accumulated in `stack[0..SP]`
    /// (each entry holds a variable index, as in C) as a side effect. Uses
    /// the complement bit of `next` as visited flag, both for the nodes of
    /// f and for the projection functions in `vars`.
    #[doc(alias = "ddFindSupport")]
    fn dd_find_support(&mut self, f: DdNode, sp: &mut usize) {
        let nd = &self.nodes[f.idx()];
        if nd.index == CUDD_CONST_INDEX || nd.next.is_complement() {
            return;
        }

        let index = nd.index;
        let (t, e) = (nd.t, nd.e);
        let var = self.vars[index as usize];
        /* It is possible that var is embedded in f.  That causes no problem,
        ** though, because if we see it after encountering another node with
        ** the same index, nothing is supposed to happen.
        */
        let vn = &mut self.nodes[var.idx()];
        if !vn.next.is_complement() {
            vn.next = vn.next.complement();
            self.stack[*sp] = DdNode(index);
            *sp += 1;
        }
        self.dd_find_support(t, sp);
        self.dd_find_support(e.regular(), sp);
        /* Mark as visited. */
        let nd = &mut self.nodes[f.idx()];
        nd.next = nd.next.complement();
    }

    /// Port of `ddClearVars`: clears visited flags for variables.
    #[doc(alias = "ddClearVars")]
    fn dd_clear_vars(&mut self, sp: usize) {
        for i in 0..sp {
            let index = self.stack[i].0 as usize;
            let var = self.vars[index];
            let vn = &mut self.nodes[var.idx()];
            vn.next = vn.next.regular();
        }
    }
}

/// Port of `indexCompare`: compares indices for `util_qsort` (the indices
/// are non-negative, so `ia - ib` cannot overflow).
#[doc(alias = "indexCompare")]
fn index_compare(a: &i32, b: &i32) -> i32 {
    a - b
}

/// Port of `cuddStCountfree`: the `st_foreach` callback that frees the
/// minterm counts (`double *`) recorded in a visited table. Records are owned
/// values here and are dropped with the table, so it only continues.
#[doc(alias = "cuddStCountfree")]
pub(crate) fn cudd_st_countfree<K, V>(_key: &K, _value: &mut V) -> crate::st::StRetval {
    crate::st::StRetval::Continue
}

/* `ddDagInt` and `ddClearFlag` as loops with an explicit stack: the else
** child is pushed and the walk continues with the then child, so there is
** no call per edge. The stack is local (not the manager's `stack`, which
** callers such as `Cudd_SupportIndices` use while clearing flags). They
** mark and unmark exactly the nodes the C recursion visits; only the order
** differs, which nothing observes (the count is a sum). */

/// `ddDagInt` (see [`DdManager::dd_dag_int`]).
fn dag_int(nodes: &mut [DdNodeData], n: DdNode) -> i32 {
    let mut count = 0;
    let mut stack: Vec<DdNode> = Vec::new();
    let mut n = n;
    loop {
        let nd = &mut nodes[n.idx()];
        if !nd.next.is_complement() {
            nd.next = nd.next.not();
            count += 1;
            if nd.index != CUDD_CONST_INDEX {
                stack.push(nd.e.regular());
                n = nd.t;
                continue;
            }
        }
        match stack.pop() {
            Some(e) => n = e,
            None => return count,
        }
    }
}

/// `ddClearFlag` (see [`DdManager::dd_clear_flag`]).
fn clear_flag(nodes: &mut [DdNodeData], f: DdNode) {
    let mut stack: Vec<DdNode> = Vec::new();
    let mut f = f;
    loop {
        let nd = &mut nodes[f.idx()];
        if nd.next.is_complement() {
            /* Clear visited flag. */
            nd.next = nd.next.regular();
            if nd.index != CUDD_CONST_INDEX {
                stack.push(nd.e.regular());
                f = nd.t;
                continue;
            }
        }
        match stack.pop() {
            Some(e) => f = e,
            None => return,
        }
    }
}
