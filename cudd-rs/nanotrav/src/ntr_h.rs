//! Port of `nanotrav/ntr.h`: constants and the option structure of nanotrav.

use cudd::{CuddAggregationType, CuddReorderingType};

pub const PI_PS_FROM_FILE: i32 = 0;
pub const PI_PS_DFS: i32 = 1;
pub const PI_PS_GIVEN: i32 = 2;

pub const NTR_IMAGE_MONO: i32 = 0;
pub const NTR_IMAGE_PART: i32 = 1;
pub const NTR_IMAGE_CLIP: i32 = 2;
pub const NTR_IMAGE_DEPEND: i32 = 3;

pub const NTR_UNDER_APPROX: i32 = 0;
pub const NTR_OVER_APPROX: i32 = 1;

pub const NTR_FROM_NEW: i32 = 0;
pub const NTR_FROM_REACHED: i32 = 1;
pub const NTR_FROM_RESTRICT: i32 = 2;
pub const NTR_FROM_COMPACT: i32 = 3;
pub const NTR_FROM_SQUEEZE: i32 = 4;
pub const NTR_FROM_UNDERAPPROX: i32 = 5;
pub const NTR_FROM_OVERAPPROX: i32 = 6;

pub const NTR_GROUP_NONE: i32 = 0;
pub const NTR_GROUP_DEFAULT: i32 = 1;
pub const NTR_GROUP_FIXED: i32 = 2;

pub const NTR_SHORT_NONE: i32 = 0;
pub const NTR_SHORT_BELLMAN: i32 = 1;
pub const NTR_SHORT_FLOYD: i32 = 2;
pub const NTR_SHORT_SQUARE: i32 = 3;

/// `DD_FIRST_REORDER` of cuddInt.h (first reordering threshold).
pub const DD_FIRST_REORDER: i32 = 4004;
/// `DD_DEFAULT_RECOMB` of cuddInt.h.
pub const DD_DEFAULT_RECOMB: i32 = 0;

/// Options for nanotrav (`NtrOptions`). Integer flags keep C's `int`
/// (`TRUE`/`FALSE`) and `char *` fields are `Option<String>`.
#[derive(Clone, Debug)]
pub struct NtrOptions {
    /// This is here for convenience.
    pub initial_time: i64,
    /// Read two networks and compare them.
    pub verify: i32,
    /// First network file name.
    pub file1: Option<String>,
    /// Second network file name.
    pub file2: Option<String>,
    /// A second network is given.
    pub second: i32,
    /// Do reachability analysis.
    pub traverse: i32,
    /// Do latch dependence analysis.
    pub depend: i32,
    /// Monolithic, partitioned, or clip.
    pub image: i32,
    /// Clipping depth in image computation.
    pub image_clip: f64,
    /// Under or over approximation.
    pub approx: i32,
    /// Approximation threshold.
    pub threshold: i32,
    /// Method to compute from states.
    pub from: i32,
    /// Group present state and next state vars.
    pub groupnsps: i32,
    /// Use transitive closure.
    pub closure: i32,
    /// Clipping depth in closure computation.
    pub closure_clip: f64,
    /// Compute outer envelope.
    pub envelope: i32,
    /// Compute strongly connected components.
    pub scc: i32,
    /// Do zdd test.
    pub zddtest: i32,
    /// Print ISOP covers when testing ZDDs.
    pub printcover: i32,
    /// Compute maximum flow in network.
    pub maxflow: i32,
    /// Compute shortest paths in network.
    pub short_path: i32,
    /// Use selective trace in shortest paths.
    pub selective_trace: i32,
    /// File for externally provided sink node.
    pub sinkfile: Option<String>,
    /// Test McMillan conjunctive partitioning.
    pub partition: i32,
    /// Test char-to-vect decomposition.
    pub char2vect: i32,
    /// Test density-related functions.
    pub density: i32,
    /// Quality parameter for density functions.
    pub quality: f64,
    /// Test decomposition functions.
    pub decomp: i32,
    /// Test cofactor estimation.
    pub cofest: i32,
    /// Test clipping functions.
    pub clip: f64,
    /// Test equivalence and containment with DCs.
    pub dontcares: i32,
    /// Test Cudd_bddClosestCube.
    pub closest_cube: i32,
    /// Test extraction of two-literal clauses.
    pub clauses: i32,
    /// Do not build BDDs; just echo order.
    pub no_build: i32,
    /// Ignore primary outputs.
    pub state_only: i32,
    /// Only node for which to build BDD.
    pub node: Option<String>,
    /// Build global or local BDDs.
    pub loc_glob: i32,
    /// Report output names while building BDDs.
    pub progress: i32,
    /// Computed table initial size.
    pub cache_size: i32,
    /// Target maximum memory.
    pub max_memory: usize,
    /// Maximum allowed memory.
    pub max_mem_hard: usize,
    /// Maximum number of nodes.
    pub max_live: u32,
    /// Unique subtable initial slots.
    pub slots: i32,
    /// FANIN DFS ...
    pub ordering: i32,
    /// File for externally provided order.
    pub order_pi_ps: Option<String>,
    /// NONE RANDOM PIVOT SIFTING ...
    pub reordering: CuddReorderingType,
    /// ON OFF.
    pub auto_dyn: i32,
    /// RANDOM PIVOT SIFTING CONVERGE ...
    pub auto_method: CuddReorderingType,
    /// File name for variable tree.
    pub treefile: Option<String>,
    /// When to do first reordering.
    pub first_reorder: i32,
    /// Count dead nodes toward triggering reordering.
    pub count_dead: i32,
    /// Maximum growth during reordering (%).
    pub max_growth: i32,
    /// Grouping function.
    pub groupcheck: CuddAggregationType,
    /// Percent violation of arcs in extended symmetry check.
    pub arcviolation: i32,
    /// Percent symm violation in extended symmetry check.
    pub symmviolation: i32,
    /// Recombination parameter for grouping.
    pub recomb: i32,
    /// Don't drop intermediate BDDs ASAP.
    pub nodrop: i32,
    /// Computation of signatures.
    pub signatures: i32,
    /// Whether to run GA at the end.
    pub ga_on_off: i32,
    /// Population size for GA.
    pub population_size: i32,
    /// Number of crossovers for GA.
    pub number_xovers: i32,
    /// ON OFF.
    pub bdddump: i32,
    /// 0 -> dot 1 -> blif 2 ->daVinci 3 -> DDcal 4 -> factored form.
    pub dump_fmt: i32,
    /// Filename for dump.
    pub dumpfile: Option<String>,
    /// Iteration at which to store Reached.
    pub store: i32,
    /// Filename for storing Reached.
    pub storefile: Option<String>,
    /// Load initial states from file.
    pub load: i32,
    /// Filename for loading states.
    pub loadfile: Option<String>,
    /// Level of verbosity.
    pub verb: i32,
    /// Seed for random number generator.
    pub seed: i32,
}
