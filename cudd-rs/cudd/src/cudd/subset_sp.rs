//! Short-path subsetting (port of `cuddSubsetSP.c`).
//!
//! C keeps the `NodeDist` records and the BFS queue in pages
//! (`ResizeNodeDistPages`, `ResizeQueuePages`); here they are growable
//! vectors (`SpGlobalInfo::node_dist`, `SpGlobalInfo::queue`) and the
//! `pathTable` maps a regular node to its record index. The memory-out
//! checks of C (`dd->errorCode == CUDD_MEMORY_OUT`, which also fire when
//! the error code was already set before the call) are kept at the same
//! places. The only iteration over a table is the final dereferencing of
//! the stored results (`stPathTableDdFree`), whose order does not affect
//! the outcome.

use std::io::Write;

use super::cudd_h::*;
use super::cudd_int::*;
use crate::st::{StRetval, StTable};

/// `MAXSHORTINT`: maximum distance of a node from the root or the
/// constant (`(DdHalfWord) ~0`).
const MAXSHORTINT: u32 = !0u32;

/// Port of `struct NodeDist`: subset results for each node and distances
/// with odd and even parity of the node from the root and sink.
#[doc(alias = "NodeDist_t")]
#[doc(alias = "ResizeNodeDistPages")]
#[doc(alias = "ResizeQueuePages")]
#[derive(Clone, Copy, Debug)]
struct NodeDist {
    odd_top_dist: u32,
    even_top_dist: u32,
    odd_bot_dist: u32,
    even_bot_dist: u32,
    reg_result: DdNode,
    comp_result: DdNode,
}

impl NodeDist {
    fn new() -> NodeDist {
        NodeDist {
            odd_top_dist: MAXSHORTINT,
            even_top_dist: MAXSHORTINT,
            even_bot_dist: MAXSHORTINT,
            odd_bot_dist: MAXSHORTINT,
            reg_result: DdNode::NULL,
            comp_result: DdNode::NULL,
        }
    }

    /// Shortest path length through this node and the bottom distance
    /// of the chosen parity (`(oddLen <= evenLen) ? ...`).
    fn odd_even_len(&self) -> (u32, u32) {
        let odd_len = if self.odd_top_dist != MAXSHORTINT && self.odd_bot_dist != MAXSHORTINT {
            self.odd_top_dist.wrapping_add(self.odd_bot_dist)
        } else {
            MAXSHORTINT
        };
        let even_len = if self.even_top_dist != MAXSHORTINT && self.even_bot_dist != MAXSHORTINT {
            self.even_top_dist.wrapping_add(self.even_bot_dist)
        } else {
            MAXSHORTINT
        };
        (odd_len, even_len)
    }
}

/// Port of `struct AssortedInfo`: assorted information needed by the
/// `BuildSubsetBdd` procedure.
#[doc(alias = "AssortedInfo")]
struct SpAssortedInfo {
    maxpath: u32,
    find_shortest_path: i32,
    threshold_reached: i32,
    maxpath_table: StTable<DdNode, ()>,
    threshold: i32,
}

/// Port of `GlobalInfo_t`: bookkeeping data structure for the subsetting
/// algorithm (pages replaced by vectors).
#[doc(alias = "GlobalInfo_t")]
struct SpGlobalInfo {
    /// all `NodeDist` records (C: `nodeDistPages`)
    node_dist: Vec<NodeDist>,
    /// the BFS queue (C: `queuePages`)
    queue: Vec<DdNode>,
}

/// `pathTable`: regular node -> index in `SpGlobalInfo::node_dist`.
type PathTable = StTable<DdNode, usize>;

impl DdManager {
    /// Port of `Cudd_SubsetShortPaths`: extracts a dense subset from a BDD
    /// with the shortest paths heuristic.
    ///
    /// This procedure tries to preserve the shortest paths of the input
    /// BDD, because they give many minterms and contribute few nodes. The
    /// threshold may not be strictly adhered to unless `hardlimit` is 1. If
    /// `num_vars` is 0, the value returned by `Cudd_ReadSize` is used.
    #[doc(alias = "Cudd_SubsetShortPaths")]
    pub fn subset_short_paths(&mut self, f: DdNode, num_vars: i32, threshold: i32, hardlimit: i32) -> Option<DdNode> {
        let mut subset;
        loop {
            self.reordered = 0;
            subset = self.cudd_subset_short_paths(f, num_vars, threshold, hardlimit);
            if self.reordered != 1 {
                break;
            }
        }
        subset
    }

    /// Port of `Cudd_SupersetShortPaths`: extracts a dense superset from a
    /// BDD with the shortest paths heuristic (subset of the complement).
    #[doc(alias = "Cudd_SupersetShortPaths")]
    pub fn superset_short_paths(&mut self, f: DdNode, num_vars: i32, threshold: i32, hardlimit: i32) -> Option<DdNode> {
        let g = f.not();
        let mut subset;
        loop {
            self.reordered = 0;
            subset = self.cudd_subset_short_paths(g, num_vars, threshold, hardlimit);
            if self.reordered != 1 {
                break;
            }
        }
        subset.map(|s| s.not())
    }

    /// Port of `cuddSubsetShortPaths`: the outermost procedure to return a
    /// subset of the given BDD with the shortest path lengths.
    ///
    /// The path lengths are calculated, the maximum allowable path length
    /// is determined and the number of nodes of this path length that can
    /// be used to build a subset. If the threshold is larger than the size
    /// of the original BDD, the original BDD is returned.
    #[doc(alias = "cuddSubsetShortPaths")]
    pub(crate) fn cudd_subset_short_paths(
        &mut self,
        f: DdNode,
        num_vars: i32,
        threshold: i32,
        hardlimit: i32,
    ) -> Option<DdNode> {
        let mut g_info = SpGlobalInfo { node_dist: Vec::new(), queue: Vec::new() };

        let num_vars = if num_vars == 0 {
            /* set default value */
            self.read_size()
        } else {
            num_vars
        };

        let threshold = if threshold > num_vars { threshold - num_vars } else { threshold };
        if f.is_null() {
            let _ = writeln!(self.err, "Cannot partition, nil object");
            self.error_code = CUDD_INVALID_ARG;
            return None;
        }
        if self.is_constant_int(f) {
            return Some(f);
        }

        let mut path_length_array = vec![0u32; (num_vars + 1).max(0) as usize];

        let path_table = self.create_path_table(&mut g_info, f, &mut path_length_array);

        let mut path_table = match path_table {
            Some(t) if self.error_code != CUDD_MEMORY_OUT => t,
            _ => return None,
        };

        let mut excess: u32 = 0;
        let maxpath = self.assess_path_length(&path_length_array, threshold, num_vars, &mut excess);

        let subset;
        if maxpath != (num_vars + 1) as u32 {
            let mut info = SpAssortedInfo {
                maxpath,
                find_shortest_path: 0,
                threshold_reached: excess as i32,
                maxpath_table: StTable::new_ptr(),
                threshold,
            };

            let n = f.regular();
            match path_table.lookup(&n) {
                None => {
                    let _ = writeln!(self.err, "Something wrong, root node must be in table");
                    self.error_code = CUDD_INTERNAL_ERROR;
                    return None;
                }
                Some(&ns) => {
                    let (odd_len, even_len) = g_info.node_dist[ns].odd_even_len();
                    let path_length = if odd_len <= even_len { odd_len } else { even_len };
                    if path_length > maxpath {
                        let _ = writeln!(
                            self.err,
                            "All computations are bogus, since root has path length greater than max path length within threshold {}, {}",
                            maxpath, path_length
                        );
                        self.error_code = CUDD_INTERNAL_ERROR;
                        return None;
                    }
                }
            }

            /* initialize a table to store computed nodes */
            let mut subset_node_table: Option<StTable<DdNode, ()>> =
                if hardlimit != 0 { Some(StTable::new_ptr()) } else { None };
            subset = self.sp_build_subset_bdd(&mut g_info, &path_table, f, &mut info, subset_node_table.as_mut());
            if let Some(s) = subset {
                self.cudd_ref(s);
            }
            /* record the number of times a computed result for a node is hit */

            drop(subset_node_table);
            drop(info);
            let node_dist = &g_info.node_dist;
            path_table.foreach(|_, &mut v| {
                let ns = node_dist[v];
                self.st_path_table_dd_free(&ns);
                StRetval::Continue
            });
        } else {
            /* if threshold larger than size of dd */
            subset = Some(f);
            self.cudd_ref(f);
        }
        drop(path_table);

        match subset {
            Some(s) => {
                self.cudd_deref(s);
                Some(s)
            }
            None => None,
        }
    }

    /// Port of `CreateTopDist`: labels each node with its shortest distance
    /// from the root.
    ///
    /// This is done in a BFS search of the BDD. An entry is created for
    /// each node visited. The distance from the root to the node with the
    /// corresponding parity is updated. The procedure is called recursively
    /// each recursion level handling nodes at a given level from the root.
    /// `parent_index` is the queue position of the first parent (C: page
    /// and index).
    #[doc(alias = "CreateTopDist")]
    fn create_top_dist(
        &mut self,
        g_info: &mut SpGlobalInfo,
        path_table: &mut PathTable,
        mut parent_index: usize,
        mut top_len: i32,
        mut num_parents: i32,
    ) {
        /* number children added to queue is initialized , needed for
         * numParents in the next call
         */
        let mut children_count = 0;
        /* process all the nodes in this level */
        while num_parents != 0 {
            num_parents -= 1;
            /* a parent to process */
            let node = g_info.queue[parent_index];
            parent_index += 1;
            /* get its children */
            let n = node.regular();
            let nv = self.cudd_t(n).not_cond(node.is_complement());
            let nnv = self.cudd_e(n).not_cond(node.is_complement());

            let mut processing_done = 2;
            while processing_done != 0 {
                /* processing the THEN and the ELSE children, the THEN
                 * child first
                 */
                let child = if processing_done == 2 { nv } else { nnv };

                let reg_child = child.regular();
                /* dont process if the child is a constant */
                if !self.is_constant_int(child) {
                    /* check is already visited, if not add a new entry in
                     * the path Table
                     */
                    match path_table.lookup(&reg_child) {
                        None => {
                            /* if not in table, has never been visited */
                            /* create entry for table */
                            if self.error_code == CUDD_MEMORY_OUT {
                                return;
                            }
                            /* New entry for child in path Table is created here */
                            let mut node_stat = NodeDist::new();
                            /* update the table entry element, the distance keeps
                             * track of the parity of the path from the root
                             */
                            if child.is_complement() {
                                node_stat.odd_top_dist = (top_len as u32).wrapping_add(1);
                            } else {
                                node_stat.even_top_dist = (top_len as u32).wrapping_add(1);
                            }
                            g_info.node_dist.push(node_stat);

                            /* insert entry element for child in the table */
                            path_table.insert(reg_child, g_info.node_dist.len() - 1);

                            /* Create list element for this child to process its children.
                             * If this node has been processed already, then it appears
                             * in the path table and hence is never added to the list
                             * again.
                             */
                            if self.error_code == CUDD_MEMORY_OUT {
                                return;
                            }
                            g_info.queue.push(child);

                            children_count += 1;
                        }
                        Some(&ns) => {
                            /* if not been met in a path with this parity before */
                            /* put in list */
                            let stat = &g_info.node_dist[ns];
                            if (child.is_complement() && stat.odd_top_dist == MAXSHORTINT)
                                || (!child.is_complement() && stat.even_top_dist == MAXSHORTINT)
                            {
                                if self.error_code == CUDD_MEMORY_OUT {
                                    return;
                                }
                                g_info.queue.push(child);

                                /* update the distance with the appropriate parity */
                                let stat = &mut g_info.node_dist[ns];
                                if child.is_complement() {
                                    stat.odd_top_dist = (top_len as u32).wrapping_add(1);
                                } else {
                                    stat.even_top_dist = (top_len as u32).wrapping_add(1);
                                }
                                children_count += 1;
                            }
                        } /* end of else (not found in st_table) */
                    }
                } /*end of if Not constant child */
                processing_done -= 1;
            } /*end of while processing Nv, Nnv */
        } /*end of while numParents */

        if children_count != 0 {
            top_len += 1;
            self.create_top_dist(g_info, path_table, parent_index, top_len, children_count);
        }
    }

    /// Port of `CreateBotDist` (cuddSubsetSP.c): labels each node with the
    /// shortest distance from the constant.
    ///
    /// This is done in a DFS search of the BDD. Each node has an odd and
    /// even parity distance from the sink which is less than MAXSHORTINT.
    /// At each node these distances are updated using the minimum distance
    /// of its children from the constant. The minimum path length of the
    /// node is then used to update `pathLengthArray`.
    #[doc(alias = "CreateBotDist")]
    fn sp_create_bot_dist(
        &mut self,
        node: DdNode,
        g_info: &mut SpGlobalInfo,
        path_table: &PathTable,
        path_length_array: &mut [u32],
    ) -> i32 {
        if self.is_constant_int(node) {
            return 1;
        }
        let n = node.regular();
        /* each node has one table entry */
        /* update as you go down the min dist of each node from
        the root in each (odd and even) parity */
        let ns = match path_table.lookup(&n) {
            Some(&ns) => ns,
            None => {
                let _ = writeln!(self.err, "Something wrong, the entry doesn't exist");
                return 0;
            }
        };

        /* compute length of odd and even parity distances */
        let (odd_len, even_len) = g_info.node_dist[ns].odd_even_len();

        /* assign pathlength to minimum of the two */
        let mut path_length = if odd_len <= even_len { odd_len } else { even_len };

        let nv = self.cudd_t(n);
        let nnv = self.cudd_e(n);

        /* process each child */
        let mut processing_done = 0;
        while processing_done != 2 {
            let child = if processing_done == 0 { nv } else { nnv };

            let real_child = child.not_cond(node.is_complement());
            let reg_child = child.regular();
            if self.is_constant_int(real_child) {
                /* Found a minterm; count parity and shortest distance
                ** from the constant.
                */
                if child.is_complement() {
                    g_info.node_dist[ns].odd_bot_dist = 1;
                } else {
                    g_info.node_dist[ns].even_bot_dist = 1;
                }
            } else {
                /* If node not in table, recur. */
                let nsc = match path_table.lookup(&reg_child) {
                    Some(&x) => x,
                    None => {
                        let _ = writeln!(
                            self.err,
                            "Something wrong, node in table should have been created in top dist proc."
                        );
                        return 0;
                    }
                };

                if g_info.node_dist[nsc].odd_bot_dist == MAXSHORTINT {
                    if g_info.node_dist[nsc].even_bot_dist == MAXSHORTINT {
                        if self.sp_create_bot_dist(real_child, g_info, path_table, path_length_array) == 0 {
                            return 0;
                        }
                    } else {
                        let _ = writeln!(self.err, "Something wrong, both bot nodeStats should be there");
                        return 0;
                    }
                }

                /* Update shortest distance from the constant depending on
                **  parity. */
                let sc = g_info.node_dist[nsc];
                let stat = &mut g_info.node_dist[ns];
                if child.is_complement() {
                    /* If parity on the edge then add 1 to even distance
                    ** of child to get odd parity distance and add 1 to
                    ** odd distance of child to get even parity
                    ** distance. Change distance of current node only if
                    ** the calculated distance is less than existing
                    ** distance. */
                    let bot_dist = if sc.odd_bot_dist != MAXSHORTINT { sc.odd_bot_dist.wrapping_add(1) } else { MAXSHORTINT };
                    if stat.even_bot_dist > bot_dist {
                        stat.even_bot_dist = bot_dist;
                    }

                    let bot_dist =
                        if sc.even_bot_dist != MAXSHORTINT { sc.even_bot_dist.wrapping_add(1) } else { MAXSHORTINT };
                    if stat.odd_bot_dist > bot_dist {
                        stat.odd_bot_dist = bot_dist;
                    }
                } else {
                    /* If parity on the edge then add 1 to even distance
                    ** of child to get even parity distance and add 1 to
                    ** odd distance of child to get odd parity distance.
                    ** Change distance of current node only if the
                    ** calculated distance is lesser than existing
                    ** distance. */
                    let bot_dist =
                        if sc.even_bot_dist != MAXSHORTINT { sc.even_bot_dist.wrapping_add(1) } else { MAXSHORTINT };
                    if stat.even_bot_dist > bot_dist {
                        stat.even_bot_dist = bot_dist;
                    }

                    let bot_dist = if sc.odd_bot_dist != MAXSHORTINT { sc.odd_bot_dist.wrapping_add(1) } else { MAXSHORTINT };
                    if stat.odd_bot_dist > bot_dist {
                        stat.odd_bot_dist = bot_dist;
                    }
                }
            } /* end of else (if not constant child ) */
            processing_done += 1;
        } /* end of while processing Nv, Nnv */

        /* Compute shortest path length on the fly. */
        let (odd_len, even_len) = g_info.node_dist[ns].odd_even_len();

        /* Update path length array that has number of nodes of a particular
        ** path length. */
        if odd_len < path_length {
            if path_length != MAXSHORTINT {
                path_length_array[path_length as usize] = path_length_array[path_length as usize].wrapping_sub(1);
            }
            if odd_len != MAXSHORTINT {
                path_length_array[odd_len as usize] = path_length_array[odd_len as usize].wrapping_add(1);
            }
            path_length = odd_len;
        }
        if even_len < path_length {
            if path_length != MAXSHORTINT {
                path_length_array[path_length as usize] = path_length_array[path_length as usize].wrapping_sub(1);
            }
            if even_len != MAXSHORTINT {
                path_length_array[even_len as usize] = path_length_array[even_len as usize].wrapping_add(1);
            }
        }

        1
    }

    /// Port of `CreatePathTable`: the outer procedure to label each node
    /// with its shortest distance from the root and constant. Calls
    /// `CreateTopDist` and `CreateBotDist`.
    #[doc(alias = "CreatePathTable")]
    fn create_path_table(
        &mut self,
        g_info: &mut SpGlobalInfo,
        node: DdNode,
        path_length_array: &mut [u32],
    ) -> Option<PathTable> {
        /* Creating path table for storing data about nodes */
        let mut path_table: PathTable = StTable::new_ptr();

        /* Enter the root node into the queue to start with. */
        let parent_index = g_info.queue.len();
        let top_len: u32 = 0;
        g_info.queue.push(node);

        let n = node.regular();

        if self.error_code == CUDD_MEMORY_OUT {
            let _ = writeln!(self.err, "Out of Memory, cannot allocate pages");
            self.error_code = CUDD_MEMORY_OUT;
            return None;
        }

        let mut node_stat = NodeDist::new();
        if node.is_complement() {
            node_stat.odd_top_dist = 0;
        } else {
            node_stat.even_top_dist = 0;
        }
        g_info.node_dist.push(node_stat);
        let insert_value = path_table.insert(n, g_info.node_dist.len() - 1);
        if insert_value == 1 {
            let _ = writeln!(self.err, "Something wrong, the entry exists but didnt show up in st_lookup");
            return None;
        }

        let num_parents = 1;
        /* call the function that counts the distance of each node from the
         * root
         */
        self.create_top_dist(g_info, &mut path_table, parent_index, top_len as i32, num_parents);
        if self.error_code == CUDD_MEMORY_OUT {
            let _ = writeln!(self.err, "Out of Memory and cant count path lengths");
            let _ = writeln!(self.err, "Out of Memory, cannot allocate pages");
            self.error_code = CUDD_MEMORY_OUT;
            return None;
        }

        /* call the function that counts the distance of each node from the
         * constant
         */
        if self.sp_create_bot_dist(node, g_info, &path_table, path_length_array) == 0 {
            return None;
        }

        /* free BFS queue pages as no longer required */
        g_info.queue = Vec::new();
        Some(path_table)
    }

    /// Port of `AssessPathLength`: chooses the maximum allowable path
    /// length of nodes under the threshold.
    ///
    /// The corner cases are when the threshold is larger than the number of
    /// nodes in the BDD itself, in which case `numVars + 1` is returned. If
    /// all nodes of a particular path length are needed, then the maxpath
    /// returned is the next one with excess nodes = 0.
    #[doc(alias = "AssessPathLength")]
    fn assess_path_length(&mut self, path_length_array: &[u32], threshold: i32, num_vars: i32, excess: &mut u32) -> u32 {
        let mut temp = threshold;
        let mut i: u32 = 0;
        let mut maxpath: u32 = 0;
        /* quit loop if i reaches max number of variables or if temp reaches
         * below zero
         */
        while i < (num_vars as u32).wrapping_add(1) && temp > 0 {
            if path_length_array[i as usize] > 0 {
                maxpath = i;
                temp = temp.wrapping_sub(path_length_array[i as usize] as i32);
            }
            i += 1;
        }
        /* if all nodes of max path are needed */
        if temp >= 0 {
            maxpath += 1; /* now maxpath  becomes the next maxppath or max number
                          of variables */
            *excess = 0;
        } else {
            /* normal case when subset required is less than size of
            original BDD */
            *excess = (temp as u32).wrapping_add(path_length_array[maxpath as usize]);
        }

        if maxpath == 0 {
            let _ = writeln!(self.err, "Path Length array seems to be all zeroes, check");
        }
        maxpath
    }

    /// Port of `BuildSubsetBdd` (cuddSubsetSP.c): builds the BDD with nodes
    /// labeled with path length less than or equal to maxpath.
    ///
    /// Builds the BDD with nodes labeled with path length under maxpath and
    /// as many nodes labeled maxpath as determined by the threshold. The
    /// subsetNodeTable is `None` when there is no hard limit on the number
    /// of nodes.
    #[doc(alias = "BuildSubsetBdd")]
    fn sp_build_subset_bdd(
        &mut self,
        g_info: &mut SpGlobalInfo,
        path_table: &PathTable,
        node: DdNode,
        info: &mut SpAssortedInfo,
        mut subset_node_table: Option<&mut StTable<DdNode, ()>>,
    ) -> Option<DdNode> {
        let zero = self.dd_one().not();
        if self.is_constant_int(node) {
            return Some(node);
        }

        let n = node.regular();
        /* Find node in table. */
        let ns = match path_table.lookup(&n) {
            Some(&x) => x,
            None => {
                let _ = writeln!(self.err, "Something wrong, node must be in table ");
                self.error_code = CUDD_INTERNAL_ERROR;
                return None;
            }
        };
        /* If the node in the table has been visited, then return the corresponding
        ** Dd. Since a node can become a subset of itself, its
        ** complement (that is te same node reached by a different parity) will
        ** become a superset of the original node and result in some minterms
        ** that were not in the original set. Hence two different results are
        ** maintained, corresponding to the odd and even parities.
        */

        /* If this node is reached with an odd parity, get odd parity results. */
        if node.is_complement() {
            if !g_info.node_dist[ns].comp_result.is_null() {
                return Some(g_info.node_dist[ns].comp_result);
            }
        } else {
            /* if this node is reached with an even parity, get even parity
             * results
             */
            if !g_info.node_dist[ns].reg_result.is_null() {
                return Some(g_info.node_dist[ns].reg_result);
            }
        }

        /* get children */
        let nv = self.cudd_t(n).not_cond(node.is_complement());
        let nnv = self.cudd_e(n).not_cond(node.is_complement());

        /* no child processed */
        let mut processing_done = 0;
        /* then child not processed */
        let mut then_done = 0;
        let mut then_branch = DdNode::NULL;
        /* else child not processed */
        let mut else_branch = DdNode::NULL;
        let mut reg_nv = DdNode::NULL;
        let mut reg_nnv = DdNode::NULL;
        let mut nv_path_length: u32 = 0;
        let mut nnv_path_length: u32 = 0;
        let nv_bot_dist: u32;
        let nnv_bot_dist: u32;
        /* if then child constant, branch is the child */
        if self.is_constant_int(nv) {
            /*shortest path found */
            if nv == self.dd_one() && info.find_shortest_path != 0 {
                info.find_shortest_path = 0;
            }

            then_branch = nv;
            self.cudd_ref(then_branch);

            then_done += 1;
            processing_done += 1;
            nv_bot_dist = MAXSHORTINT;
        } else {
            /* Derive regular child for table lookup. */
            reg_nv = nv.regular();
            /* Get node data for shortest path length. */
            let x = match path_table.lookup(&reg_nv) {
                Some(&x) => x,
                None => {
                    let _ = writeln!(self.err, "Something wrong, node must be in table");
                    self.error_code = CUDD_INTERNAL_ERROR;
                    return None;
                }
            };
            /* Derive shortest path length for child. */
            let s = g_info.node_dist[x];
            let (odd_len, even_len) = s.odd_even_len();
            nv_path_length = if odd_len <= even_len { odd_len } else { even_len };
            nv_bot_dist = if odd_len <= even_len { s.odd_bot_dist } else { s.even_bot_dist };
        }
        /* if else child constant, branch is the child */
        if self.is_constant_int(nnv) {
            /*shortest path found */
            if nnv == self.dd_one() && info.find_shortest_path != 0 {
                info.find_shortest_path = 0;
            }

            else_branch = nnv;
            self.cudd_ref(else_branch);

            processing_done += 1;
            nnv_bot_dist = MAXSHORTINT;
        } else {
            /* Derive regular child for table lookup. */
            reg_nnv = nnv.regular();
            /* Get node data for shortest path length. */
            let x = match path_table.lookup(&reg_nnv) {
                Some(&x) => x,
                None => {
                    let _ = writeln!(self.err, "Something wrong, node must be in table");
                    self.error_code = CUDD_INTERNAL_ERROR;
                    return None;
                }
            };
            /* Derive shortest path length for child. */
            let s = g_info.node_dist[x];
            let (odd_len, even_len) = s.odd_even_len();
            nnv_path_length = if odd_len <= even_len { odd_len } else { even_len };
            nnv_bot_dist = if odd_len <= even_len { s.odd_bot_dist } else { s.even_bot_dist };
        }

        let tiebreak_child = if nv_bot_dist <= nnv_bot_dist { 1 } else { 0 };
        /* while both children not processed */
        while processing_done != 2 {
            let child;
            let reg_child;
            let child_path_length;
            if processing_done == 0 {
                /* if no child processed */
                /* pick the child with shortest path length and record which one
                 * picked
                 */
                if nv_path_length < nnv_path_length || (nv_path_length == nnv_path_length && tiebreak_child == 1) {
                    child = nv;
                    reg_child = reg_nv;
                    then_done = 1;
                    child_path_length = nv_path_length;
                } else {
                    child = nnv;
                    reg_child = reg_nnv;
                    child_path_length = nnv_path_length;
                } /* then path length less than else path length */
            } else {
                /* if one child processed, process the other */
                if then_done != 0 {
                    child = nnv;
                    reg_child = reg_nnv;
                    child_path_length = nnv_path_length;
                } else {
                    child = nv;
                    reg_child = reg_nv;
                    then_done = 1;
                    child_path_length = nv_path_length;
                } /* end of else pick the Then child if ELSE child processed */
            } /* end of else one child has been processed */

            /* ignore (replace with constant 0) all nodes which lie on paths larger
             * than the maximum length of the path required
             */
            let child_branch: Option<DdNode>;
            if child_path_length > info.maxpath {
                /* record nodes visited */
                child_branch = Some(zero);
            } else if child_path_length < info.maxpath {
                if info.find_shortest_path != 0 {
                    info.find_shortest_path = 0;
                }
                child_branch = self.sp_build_subset_bdd(g_info, path_table, child, info, subset_node_table.as_deref_mut());
            } else {
                /* Case: path length of node = maxpath */
                /* If the node labeled with maxpath is found in the
                ** maxpathTable, use it to build the subset BDD.  */
                if info.maxpath_table.is_member(&reg_child) {
                    /* When a node that is already been chosen is hit,
                    ** the quest for a complete path is over.  */
                    if info.find_shortest_path != 0 {
                        info.find_shortest_path = 0;
                    }
                    child_branch =
                        self.sp_build_subset_bdd(g_info, path_table, child, info, subset_node_table.as_deref_mut());
                } else {
                    /* If node is not found in the maxpathTable and
                    ** the threshold has been reached, then if the
                    ** path needs to be completed, continue. Else
                    ** replace the node with a zero.  */
                    if info.threshold_reached <= 0 {
                        if info.find_shortest_path != 0 {
                            info.maxpath_table.insert(reg_child, ());
                            info.threshold_reached -= 1;
                            child_branch = self.sp_build_subset_bdd(
                                g_info,
                                path_table,
                                child,
                                info,
                                subset_node_table.as_deref_mut(),
                            );
                        } else {
                            /* not find shortest path, we dont need this
                            node */
                            child_branch = Some(zero);
                        }
                    } else {
                        /* Threshold hasn't been reached,
                         ** need the node. */
                        info.maxpath_table.insert(reg_child, ());
                        info.threshold_reached -= 1;
                        if info.threshold_reached <= 0 {
                            info.find_shortest_path = 1;
                        }
                        child_branch =
                            self.sp_build_subset_bdd(g_info, path_table, child, info, subset_node_table.as_deref_mut());
                    } /* end of threshold hasnt been reached yet */
                } /* end of else node not found in maxpath table */
            } /* end of if (path length of node = maxpath) */
            let child_branch = match child_branch {
                Some(c) => c,
                None => {
                    /* deref other stuff incase reordering has taken place */
                    if !then_branch.is_null() {
                        self.recursive_deref(then_branch);
                    }
                    if !else_branch.is_null() {
                        self.recursive_deref(else_branch);
                    }
                    return None;
                }
            };

            self.cudd_ref(child_branch);

            if child == nv {
                then_branch = child_branch;
            } else {
                else_branch = child_branch;
            }
            processing_done += 1;
        } /*end of while processing Nv, Nnv */

        info.find_shortest_path = 0;
        let topid = self.node_read_index(n);
        let topv = self.read_vars(topid as i32).expect("Cudd_ReadVars");
        self.cudd_ref(topv);
        let new = self.cudd_bdd_ite_recur(topv, then_branch, else_branch);
        if let Some(nw) = new {
            self.cudd_ref(nw);
        }
        self.recursive_deref(topv);
        self.recursive_deref(then_branch);
        self.recursive_deref(else_branch);

        let new = new?;
        /* Hard Limit of threshold has been imposed */
        if let Some(snt) = subset_node_table {
            /* check if a new node is created */
            let reg_new = new.regular();
            /* subset node table keeps all new nodes that have been created to
             * keep a running count of how many nodes have been built in the
             * subset.
             */
            if !snt.is_member(&reg_new) && !self.is_constant_int(reg_new) {
                snt.insert(reg_new, ());
                if snt.count() > info.threshold {
                    info.threshold_reached = 0;
                }
            }
        }

        /*store computed result in regular form*/
        if node.is_complement() {
            g_info.node_dist[ns].comp_result = new;
            self.cudd_ref(new);
            /* if the new node is the same as the corresponding node in the
             * original bdd then its complement need not be computed as it
             * cannot be larger than the node itself
             */
            if new == node {
                /* if a result for the node has already been computed, then
                 * it can only be smaller than teh node itself. hence store
                 * the node result in order not to break recombination
                 */
                let rr = g_info.node_dist[ns].reg_result;
                if !rr.is_null() {
                    self.recursive_deref(rr);
                }
                g_info.node_dist[ns].reg_result = new.not();
                self.cudd_ref(new.not());
            }
        } else {
            g_info.node_dist[ns].reg_result = new;
            self.cudd_ref(new);
            if new == node {
                let cr = g_info.node_dist[ns].comp_result;
                if !cr.is_null() {
                    self.recursive_deref(cr);
                }
                g_info.node_dist[ns].comp_result = new.not();
                self.cudd_ref(new.not());
            }
        }

        self.cudd_deref(new);
        Some(new)
    }

    /// Port of `stPathTableDdFree`: frees the result DDs stored in a
    /// `NodeDist` record.
    #[doc(alias = "stPathTableDdFree")]
    fn st_path_table_dd_free(&mut self, node_stat: &NodeDist) {
        if !node_stat.reg_result.is_null() {
            self.recursive_deref(node_stat.reg_result);
        }
        if !node_stat.comp_result.is_null() {
            self.recursive_deref(node_stat.comp_result);
        }
    }
}
