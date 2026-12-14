//! Port of `nanotrav/ntr.c`: a simple-minded package to do traversal.
//!
//! The file-scope statics of C (`signatures`, `staticNet`, `staticPart`, used
//! by the qsort comparison functions) become captured locals of the
//! comparison closures.

use std::io::Write;

use cudd::dddmp;
use cudd::util::{util_cpu_time, util_print_time, util_qsort};
use cudd::{DdManager, DdNode};

use crate::bnet::*;
use crate::cio::fflush_stdout;
use crate::ntr_h::*;
use crate::ntr_heap::NtrHeap;
use crate::{eprintf, printf};

const NTR_MAX_DEP_SIZE: i32 = 20;

/// Names of functions to be dumped by `Ntr_Envelope`.
const ONAMES: [&str; 2] = ["T", "R"];

/// Data structure for partitioned transition relation (`NtrPartTR`).
#[derive(Debug)]
pub struct NtrPartTR {
    /// Number of parts.
    pub nparts: i32,
    /// Array of parts.
    pub part: Vec<DdNode>,
    /// Quantification cubes for image.
    pub icube: Vec<DdNode>,
    /// Quantification cubes for preimage.
    pub pcube: Vec<DdNode>,
    /// Next state variables in each part.
    pub nscube: Vec<DdNode>,
    /// Present state vars and inputs in no part.
    pub preiabs: DdNode,
    /// Inputs in no part.
    pub prepabs: DdNode,
    /// Cube of all present states and PIs.
    pub xw: DdNode,
    /// Factors extracted from the image.
    pub factors: NtrHeap<DdNode>,
    /// Number of latches.
    pub nlatches: i32,
    /// Array of present state variables.
    pub x: Vec<DdNode>,
    /// Array of next state variables.
    pub y: Vec<DdNode>,
}

/// `util_print_time(util_cpu_time() - option->initialTime)`.
pub fn elapsed(option: &NtrOptions) -> String {
    util_print_time((util_cpu_time() - option.initial_time).max(0) as u64)
}

/// `Cudd_ReadIndex(dd, index)`: a macro for `Cudd_ReadPerm`.
fn read_index(dd: &DdManager, index: u32) -> i32 {
    dd.read_perm(index as i32)
}

/// `node->index` of a BDD node.
fn index_of(dd: &DdManager, f: DdNode) -> u32 {
    dd.node_read_index(f)
}

/*---------------------------------------------------------------------------*/
/* Definition of exported functions                                          */
/*---------------------------------------------------------------------------*/

/// Port of `Ntr_buildDDs`: builds DDs for a network outputs and next state
/// functions.
///
/// Some inputs to the network may be shared with another network (`net2`)
/// whose DDs have already been built; in this case the DDs are shared as
/// well. Returns 1 in case of success; 0 otherwise. Uses the count fields
/// of the nodes.
#[doc(alias = "Ntr_buildDDs")]
pub fn ntr_build_dds(
    net: &mut BnetNetwork,
    dd: &mut DdManager,
    option: &NtrOptions,
    net2: Option<&BnetNetwork>,
) -> i32 {
    let pr = option.verb;

    // If some inputs or present state variables are shared with another
    // network, we initialize their BDDs from that network.
    if let Some(net2) = net2 {
        let names: Vec<String> = net.inputs[..net.npis as usize]
            .iter()
            .chain(net.latches.iter().map(|l| &l[1]))
            .cloned()
            .collect();
        for name in &names {
            let node = match net.lookup(name) {
                Some(n) => n,
                None => return 0,
            };
            match net2.lookup(name) {
                None => {
                    // This input is not shared.
                    let result = bnet_build_node_bdd(dd, net, node, option.loc_glob, option.nodrop);
                    if result == 0 {
                        return 0;
                    }
                }
                Some(node2) => {
                    let n2 = &net2.nodes[node2];
                    let f = match n2.dd {
                        Some(f) => f,
                        None => return 0,
                    };
                    net.nodes[node].dd = Some(f);
                    dd.ref_(f);
                    net.nodes[node].var = n2.var;
                    net.nodes[node].active = n2.active;
                }
            }
        }
    } else {
        // First assign variables to inputs if the order is provided.
        // (Either in the .blif file or in an order file.)
        if option.ordering == PI_PS_FROM_FILE {
            // Follow order given in input file. First primary inputs and then
            // present state variables.
            let names: Vec<String> = net.inputs[..net.npis as usize]
                .iter()
                .chain(net.latches.iter().map(|l| &l[1]))
                .cloned()
                .collect();
            for name in &names {
                let node = match net.lookup(name) {
                    Some(n) => n,
                    None => return 0,
                };
                let result = bnet_build_node_bdd(dd, net, node, option.loc_glob, option.nodrop);
                if result == 0 {
                    return 0;
                }
            }
        } else if option.ordering == PI_PS_GIVEN {
            let result = bnet_read_order(
                dd,
                option.order_pi_ps.as_deref(),
                net,
                option.loc_glob,
                option.nodrop,
            );
            if result == 0 {
                return 0;
            }
        } else {
            let result = bnet_dfs_variable_order(dd, net);
            if result == 0 {
                return 0;
            }
        }
    }
    // At this point the BDDs of all primary inputs and present state
    // variables have been built.

    // Currently noBuild doesn't do much.
    if option.no_build == TRUE {
        return 1;
    }

    if option.loc_glob == BNET_LOCAL_DD {
        for node in 0..net.nodes.len() {
            let result = bnet_build_node_bdd(dd, net, node, BNET_LOCAL_DD, TRUE);
            if result == 0 {
                return 0;
            }
            if pr > 2 {
                printf!("{}", net.nodes[node].name);
                let size = dd.read_size();
                dd.print_debug(net.nodes[node].dd, size, pr);
            }
        }
    } else {
        // option->locGlob == BNET_GLOBAL_DD
        // Create BDDs with DFS from the primary outputs and the next state
        // functions. If the inputs had not been ordered yet, this would
        // result in a DFS order for the variables.

        ntr_initialize_count(net, option);

        if option.node.is_some() && option.closest_cube == FALSE && option.dontcares == FALSE {
            let node = match net.lookup(option.node.as_deref().unwrap_or_default()) {
                Some(n) => n,
                None => return 0,
            };
            let result = bnet_build_node_bdd(dd, net, node, BNET_GLOBAL_DD, option.nodrop);
            if result == 0 {
                return 0;
            }
        } else {
            if option.state_only == FALSE {
                for i in 0..net.npos as usize {
                    let node = match net.lookup(&net.outputs[i]) {
                        Some(n) => n,
                        None => continue,
                    };
                    let result = bnet_build_node_bdd(dd, net, node, BNET_GLOBAL_DD, option.nodrop);
                    if result == 0 {
                        return 0;
                    }
                    if option.progress != 0 {
                        printf!("{}\n", net.nodes[node].name);
                    }
                }
            }
            for i in 0..net.nlatches as usize {
                let node = match net.lookup(&net.latches[i][0]) {
                    Some(n) => n,
                    None => continue,
                };
                let result = bnet_build_node_bdd(dd, net, node, BNET_GLOBAL_DD, option.nodrop);
                if result == 0 {
                    return 0;
                }
                if option.progress != 0 {
                    printf!("{}\n", net.nodes[node].name);
                }
            }
        }
        // Make sure all inputs have a DD and dereference the DDs of the
        // nodes that are not reachable from the outputs.
        let names: Vec<String> = net.inputs[..net.npis as usize]
            .iter()
            .chain(net.latches.iter().map(|l| &l[1]))
            .cloned()
            .collect();
        for name in &names {
            let node = match net.lookup(name) {
                Some(n) => n,
                None => return 0,
            };
            let result = bnet_build_node_bdd(dd, net, node, BNET_GLOBAL_DD, option.nodrop);
            if result == 0 {
                return 0;
            }
            if net.nodes[node].count == -1 {
                if let Some(f) = net.nodes[node].dd {
                    dd.recursive_deref(f);
                }
            }
        }

        // Dispose of the BDDs of the internal nodes if they have not been
        // dropped already.
        if option.nodrop == TRUE {
            for node in &mut net.nodes {
                if let Some(f) = node.dd {
                    if node.count != -1
                        && (node.type_ == BNET_INTERNAL_NODE
                            || node.type_ == BNET_INPUT_NODE
                            || node.type_ == BNET_PRESENT_STATE_NODE)
                    {
                        dd.recursive_deref(f);
                        if node.type_ == BNET_INTERNAL_NODE {
                            node.dd = None;
                        }
                    }
                }
            }
        }
    }

    1
}

/// Port of `Ntr_buildTR`: builds the transition relation for a network.
/// Returns the transition relation structure if successful; `None`
/// otherwise.
#[doc(alias = "Ntr_buildTR")]
pub fn ntr_build_tr(
    dd: &mut DdManager,
    net: &BnetNetwork,
    option: &NtrOptions,
    image: i32,
) -> Option<NtrPartTR> {
    let nlatches = net.nlatches as usize;
    // Initialize transition relation structure.
    let nparts = if image == NTR_IMAGE_MONO {
        1
    } else if image == NTR_IMAGE_PART || image == NTR_IMAGE_CLIP || image == NTR_IMAGE_DEPEND {
        net.nlatches
    } else {
        eprintf!("Unrecognized image method ({}). Using part.\n", image);
        net.nlatches
    };
    let factors = NtrHeap::init_heap(net.nlatches)?;
    let mut x: Vec<DdNode> = Vec::with_capacity(nlatches);
    let mut y: Vec<DdNode> = Vec::with_capacity(nlatches);
    let mut pi: Vec<DdNode> = Vec::with_capacity(net.npis as usize);
    let mut part: Vec<DdNode> = Vec::with_capacity(nlatches);
    let mut nscube: Vec<DdNode> = Vec::with_capacity(nlatches);
    // Array for quantification schedule.
    let mut schedule: Vec<i32> = vec![-1; dd.read_size() as usize];

    // Create partitioned transition relation from network.
    let mut xw = dd.read_one();
    dd.ref_(xw);
    for i in 0..nlatches {
        let node = net.lookup(&net.latches[i][1])?;
        let xi = net.nodes[node].dd?;
        x.push(xi);
        dd.ref_(xi);
        // Add present state variable to cube TR->xw.
        let tmp = dd.bdd_and(xw, xi)?;
        dd.ref_(tmp);
        dd.recursive_deref(xw);
        xw = tmp;
        // Create new y variable immediately above the x variable.
        let xlevel = dd.read_perm(index_of(dd, xi) as i32);
        let yi = dd.bdd_new_var_at_level(xlevel)?;
        y.push(yi);
        dd.ref_(yi);
        // Initialize cube of next state variables for this part.
        nscube.push(yi);
        dd.ref_(yi);
        // Group present and next state variable if so requested.
        if option.groupnsps != NTR_GROUP_NONE {
            let method = if option.groupnsps == NTR_GROUP_DEFAULT {
                cudd::mtr::MTR_DEFAULT
            } else {
                cudd::mtr::MTR_FIXED
            };
            dd.make_tree_node(index_of(dd, yi), 2, method)?;
        }
        // Get next state function and create transition relation part.
        let node = net.lookup(&net.latches[i][0])?;
        let delta = net.nodes[node].dd?;
        let p = if image != NTR_IMAGE_DEPEND { dd.bdd_xnor(delta, yi)? } else { delta };
        part.push(p);
        dd.ref_(p);
        // Collect scheduling info for this delta. At the end of this loop
        // schedule[i] == j means that the variable of index i does not
        // appear in any part with index greater than j, unless j == -1, in
        // which case the variable appears in no part.
        let support = dd.support(delta)?;
        dd.ref_(support);
        let mut scan = support;
        while dd.is_constant(scan) == 0 {
            schedule[index_of(dd, scan) as usize] = i as i32;
            scan = dd.t(scan);
        }
        dd.recursive_deref(support);
    }

    // Collect primary inputs.
    for i in 0..net.npis as usize {
        let node = net.lookup(&net.inputs[i])?;
        let p = net.nodes[node].dd?;
        pi.push(p);
        let tmp = dd.bdd_and(xw, p)?;
        dd.ref_(tmp);
        dd.recursive_deref(xw);
        xw = tmp;
    }

    // Build abstraction cubes. First primary input variables that go in the
    // abstraction cubes for both monolithic and partitioned transition
    // relations.
    let mut absicubes: Vec<DdNode> = Vec::with_capacity(nlatches);
    let mut abspcubes: Vec<DdNode> = Vec::with_capacity(nlatches);
    for _ in 0..nlatches {
        let one = dd.read_one();
        absicubes.push(one);
        dd.ref_(one);
    }
    let mut preiabs = dd.read_one();
    dd.ref_(preiabs);

    for &p in &pi {
        let j = index_of(dd, p) as usize;
        let k = schedule[j];
        if k >= 0 {
            let k = k as usize;
            let tmp = dd.bdd_and(absicubes[k], p)?;
            dd.ref_(tmp);
            dd.recursive_deref(absicubes[k]);
            absicubes[k] = tmp;
        } else {
            let tmp = dd.bdd_and(preiabs, p)?;
            dd.ref_(tmp);
            dd.recursive_deref(preiabs);
            preiabs = tmp;
        }
    }

    // Build preimage abstraction cubes from image abstraction cubes.
    for i in 0..nlatches {
        let c = dd.bdd_and(absicubes[i], nscube[i])?;
        abspcubes.push(c);
        dd.ref_(c);
    }
    let prepabs = preiabs;
    dd.ref_(prepabs);

    // For partitioned transition relations we add present state variables
    // to the image abstraction cubes.
    if image != NTR_IMAGE_MONO {
        for &xi in &x {
            let j = index_of(dd, xi) as usize;
            let k = schedule[j];
            if k >= 0 {
                let k = k as usize;
                let tmp = dd.bdd_and(absicubes[k], xi)?;
                dd.ref_(tmp);
                dd.recursive_deref(absicubes[k]);
                absicubes[k] = tmp;
            } else {
                let tmp = dd.bdd_and(preiabs, xi)?;
                dd.ref_(tmp);
                dd.recursive_deref(preiabs);
                preiabs = tmp;
            }
        }
    }

    if image != NTR_IMAGE_MONO {
        return Some(NtrPartTR {
            nparts,
            part,
            icube: absicubes,
            pcube: abspcubes,
            nscube,
            preiabs,
            prepabs,
            xw,
            factors,
            nlatches: net.nlatches,
            x,
            y,
        });
    }

    // Here we are building a monolithic TR.

    // Reinitialize the cube of variables to be quantified before image
    // computation.
    dd.recursive_deref(preiabs);
    preiabs = dd.read_one();
    dd.ref_(preiabs);

    let mut depth = 0;
    if option.image_clip != 1.0 {
        depth = (dd.read_size() as f64 * option.image_clip) as i32;
    }

    // Collapse transition relation.
    let mut t = dd.read_one();
    dd.ref_(t);
    let mut mnscube = dd.read_one();
    dd.ref_(mnscube);
    for i in 0..nlatches {
        // Eliminate the primary inputs that do not appear in other parts.
        let tmp = if depth != 0 {
            dd.bdd_clipping_and_abstract(t, part[i], absicubes[i], depth, option.approx)
        } else {
            dd.bdd_and_abstract(t, part[i], absicubes[i])
        };
        // C references the result without checking it for NULL.
        let tmp = tmp?;
        dd.ref_(tmp);
        dd.recursive_deref(t);
        dd.recursive_deref(part[i]);
        dd.recursive_deref(absicubes[i]);
        dd.recursive_deref(abspcubes[i]);
        let tnew = if option.threshold >= 0 {
            if option.approx != 0 {
                dd.remap_over_approx(tmp, 2 * net.nlatches, option.threshold, option.quality)
            } else {
                dd.remap_under_approx(tmp, 2 * net.nlatches, option.threshold, option.quality)
            }
        } else {
            Some(tmp)
        };
        t = tnew?;
        dd.ref_(t);
        dd.recursive_deref(tmp);
        // Add the next state variables of this part to the cube of all next
        // state variables.
        let tmp = dd.bdd_and(mnscube, nscube[i])?;
        dd.ref_(tmp);
        dd.recursive_deref(mnscube);
        mnscube = tmp;
        dd.recursive_deref(nscube[i]);
        printf!("@");
        fflush_stdout();
    }
    printf!("\n");

    // Build cube of x (present state) variables for abstraction.
    let icube0 = makecube(dd, &x)?;
    dd.ref_(icube0);
    // Build cube of y (next state) variables for abstraction.
    let pcube0 = makecube(dd, &y)?;
    dd.ref_(pcube0);

    Some(NtrPartTR {
        nparts,
        part: vec![t],
        icube: vec![icube0],
        pcube: vec![pcube0],
        nscube: vec![mnscube],
        preiabs,
        prepabs,
        xw,
        factors,
        nlatches: net.nlatches,
        x,
        y,
    })
}

/// Port of `Ntr_freeTR`: frees the transition relation for a network.
#[doc(alias = "Ntr_freeTR")]
pub fn ntr_free_tr(dd: &mut DdManager, tr: NtrPartTR) {
    for i in 0..tr.nlatches as usize {
        dd.recursive_deref(tr.x[i]);
        dd.recursive_deref(tr.y[i]);
    }
    for i in 0..tr.nparts as usize {
        dd.recursive_deref(tr.part[i]);
        dd.recursive_deref(tr.icube[i]);
        dd.recursive_deref(tr.pcube[i]);
        dd.recursive_deref(tr.nscube[i]);
    }
    dd.recursive_deref(tr.preiabs);
    dd.recursive_deref(tr.prepabs);
    dd.recursive_deref(tr.xw);
    tr.factors.heap_foreach(|e| ntr_decrease_ref(e, dd));
}

/// Port of `Ntr_cloneTR`: makes a copy of a transition relation. Returns
/// the copy if successful; `None` otherwise.
#[doc(alias = "Ntr_cloneTR")]
pub fn ntr_clone_tr(dd: &mut DdManager, tr: &NtrPartTR) -> Option<NtrPartTR> {
    let nparts = tr.nparts as usize;
    let nlatches = tr.nlatches as usize;
    let factors = tr.factors.heap_clone()?;
    factors.heap_foreach(|e| ntr_increase_ref(e, dd));
    let mut t = NtrPartTR {
        nparts: tr.nparts,
        part: Vec::with_capacity(nparts),
        icube: Vec::with_capacity(nparts),
        pcube: Vec::with_capacity(nparts),
        nscube: Vec::with_capacity(nparts),
        preiabs: tr.preiabs,
        prepabs: tr.prepabs,
        xw: tr.xw,
        factors,
        nlatches: tr.nlatches,
        x: Vec::with_capacity(nlatches),
        y: Vec::with_capacity(nlatches),
    };
    for i in 0..nparts {
        t.part.push(tr.part[i]);
        dd.ref_(tr.part[i]);
        t.icube.push(tr.icube[i]);
        dd.ref_(tr.icube[i]);
        t.pcube.push(tr.pcube[i]);
        dd.ref_(tr.pcube[i]);
        t.nscube.push(tr.nscube[i]);
        dd.ref_(tr.nscube[i]);
    }
    dd.ref_(t.preiabs);
    dd.ref_(t.prepabs);
    dd.ref_(t.xw);
    for i in 0..nlatches {
        t.x.push(tr.x[i]);
        dd.ref_(tr.x[i]);
        t.y.push(tr.y[i]);
        dd.ref_(tr.y[i]);
    }
    Some(t)
}

/// Port of `Ntr_Trav`: poor man's traversal procedure, based on the
/// monolithic transition relation. Returns 1 in case of success; 0
/// otherwise.
#[doc(alias = "Ntr_Trav")]
pub fn ntr_trav(dd: &mut DdManager, net: &mut BnetNetwork, option: &NtrOptions) -> i32 {
    let pr = option.verb;
    let init_reord = dd.read_reorderings();

    if option.traverse == FALSE || net.nlatches == 0 {
        return 1;
    }
    printf!("Building transition relation. Time = {}\n", elapsed(option));
    let one = dd.read_one();
    let zero = one.not();

    // Build transition relation and initial states.
    let tr = match ntr_build_tr(dd, net, option, option.image) {
        Some(tr) => tr,
        None => return 0,
    };
    let retval = dd.set_var_map(&tr.x, &tr.y, tr.nlatches);
    if retval == 0 {
        return 0;
    }
    let sharing = dd.sharing_size(&tr.part[..tr.nparts as usize]);
    printf!(
        "Transition relation: {} parts {} latches {} nodes\n",
        tr.nparts,
        tr.nlatches,
        sharing
    );
    printf!("Traversing. Time = {}\n", elapsed(option));
    let init = match ntr_init_state(dd, net, option) {
        Some(i) => i,
        None => return 0,
    };

    // Initialize From.
    let mut from = init;
    dd.ref_(from);
    printf!("S0");
    dd.print_debug(Some(from), tr.nlatches, pr);

    // Initialize Reached.
    let mut reached = from;
    dd.ref_(reached);

    // Start traversal.
    let mut depth = 0;
    let new;
    loop {
        // Image computation.
        let to = match ntr_image(dd, &tr, from, option) {
            Some(t) => t,
            None => {
                dd.recursive_deref(reached);
                dd.recursive_deref(from);
                return 0;
            }
        };
        dd.recursive_deref(from);

        // Find new states.
        let n = match dd.bdd_and(to, reached.not()) {
            Some(n) => n,
            None => {
                dd.recursive_deref(reached);
                dd.recursive_deref(to);
                return 0;
            }
        };
        dd.ref_(n);
        dd.recursive_deref(to);

        // Check for convergence.
        if n == zero {
            new = n;
            break;
        }

        // Dump current reached states if requested.
        if option.store == depth {
            let ok = dddmp::cudd_bdd_store(
                dd,
                None,
                reached,
                None,
                None,
                dddmp::DDDMP_MODE_TEXT,
                dddmp::DDDMP_VARIDS,
                option.storefile.as_deref(),
                None,
            );
            if ok == 0 {
                return 0;
            }
            printf!(
                "Storing reached in {} after {} iterations.\n",
                option.storefile.as_deref().unwrap_or("(null)"),
                depth
            );
            new = n;
            break;
        }

        // Update reached.
        reached = match ntr_update_reached(dd, reached, n) {
            Some(r) => r,
            None => {
                dd.recursive_deref(n);
                return 0;
            }
        };

        // Prepare for new iteration.
        from = match ntr_choose_from(dd, n, reached, option) {
            Some(f) => f,
            None => {
                dd.recursive_deref(reached);
                dd.recursive_deref(n);
                return 0;
            }
        };
        dd.recursive_deref(n);
        printf!("From[{}]", depth + 1);
        dd.print_debug(Some(from), tr.nlatches, pr);
        printf!("Reached[{}]", depth + 1);
        dd.print_debug(Some(reached), tr.nlatches, pr);
        if pr > 0 {
            if dd.apa_print_minterm(&mut std::io::stdout(), reached, tr.nlatches) == 0 {
                return 0;
            }
            if dd.apa_print_minterm_exp(&mut std::io::stdout(), reached, tr.nlatches, 6) == 0 {
                return 0;
            }
        } else {
            printf!("\n");
        }
        depth += 1;
    }

    // Print out result.
    printf!("depth = {}\n", depth);
    printf!("R");
    dd.print_debug(Some(reached), tr.nlatches, pr);

    // Dump to file if requested.
    if option.bdddump != 0 {
        let dfunc = [tr.part[0], reached];
        let onames = ["T", "R"];
        let dumpfile = option.dumpfile.clone().unwrap_or_default();
        let retval = bnet_bdd_array_dump(dd, net, &dumpfile, &dfunc, &onames, option.dump_fmt);
        if retval == 0 {
            return 0;
        }
    }

    if option.depend != 0 {
        let retval = ntr_latch_dependencies(dd, reached, net, option);
        if retval == -1 {
            return 0;
        }
        printf!("{} latches are redundant\n", retval);
    }
    // Clean up.
    dd.recursive_deref(reached);
    dd.recursive_deref(new);
    dd.recursive_deref(init);
    ntr_free_tr(dd, tr);

    if dd.read_reorderings() > init_reord {
        printf!("Order at the end of reachability analysis\n");
        let retval = bnet_print_order(net, dd);
        if retval == 0 {
            return 0;
        }
    }
    1
}

/// Port of `Ntr_SCC`: computes the strongly connected components of the
/// state transition graph. Only the first 10 SCCs are computed. Returns 1
/// in case of success; 0 otherwise.
#[doc(alias = "Ntr_SCC")]
pub fn ntr_scc(dd: &mut DdManager, net: &mut BnetNetwork, option: &NtrOptions) -> i32 {
    if option.scc == FALSE || net.nlatches == 0 {
        return 1;
    }
    // `None` is C's `return(0)` (C does not clean up on those paths).
    i32::from(ntr_scc_body(dd, net, option).is_some())
}

fn ntr_scc_body(dd: &mut DdManager, net: &BnetNetwork, option: &NtrOptions) -> Option<()> {
    let pr = option.verb;
    let mut sccs: Vec<DdNode> = Vec::with_capacity(10);
    let mut nscc = 0usize;

    printf!("Building transition relation. Time = {}\n", elapsed(option));
    let one = dd.read_one();
    let zero = one.not();

    // Build transition relation and initial states.
    let tr = ntr_build_tr(dd, net, option, option.image)?;
    if dd.set_var_map(&tr.x, &tr.y, tr.nlatches) == 0 {
        return None;
    }
    let sharing = dd.sharing_size(&tr.part[..tr.nparts as usize]);
    printf!(
        "Transition relation: {} parts {} latches {} nodes\n",
        tr.nparts,
        tr.nlatches,
        sharing
    );
    printf!("Computing SCCs. Time = {}\n", elapsed(option));

    // Consider all SCCs, including those not reachable.
    let mut states = one;
    dd.ref_(states);

    while states != zero {
        let init;
        if nscc == 0 {
            let tmp = ntr_init_state(dd, net, option)?;
            init = dd.bdd_pick_one_minterm(tmp, &tr.x, tr.nlatches)?;
            dd.ref_(init);
            dd.recursive_deref(tmp);
        } else {
            init = dd.bdd_pick_one_minterm(states, &tr.x, tr.nlatches)?;
            dd.ref_(init);
        }
        // Initialize From.
        let mut from = init;
        dd.ref_(from);
        printf!("S0");
        dd.print_debug(Some(from), tr.nlatches, pr);

        // Initialize Reached.
        let mut reached = from;
        dd.ref_(reached);

        // Start forward traversal.
        let mut depth = 0;
        let mut new;
        loop {
            // Image computation.
            let to = ntr_image(dd, &tr, from, option)?;
            dd.recursive_deref(from);

            // Find new states.
            let tmp = dd.bdd_and(to, states)?;
            dd.ref_(tmp);
            dd.recursive_deref(to);
            new = dd.bdd_and(tmp, reached.not())?;
            dd.ref_(new);
            dd.recursive_deref(tmp);

            // Check for convergence.
            if new == zero {
                break;
            }

            // Update reached.
            reached = ntr_update_reached(dd, reached, new)?;

            // Prepare for new iteration.
            from = ntr_choose_from(dd, new, reached, option)?;
            dd.recursive_deref(new);
            printf!("From[{}]", depth + 1);
            dd.print_debug(Some(from), tr.nlatches, pr);
            printf!("Reached[{}]", depth + 1);
            dd.print_debug(Some(reached), tr.nlatches, pr);
            if pr <= 0 {
                printf!("\n");
            }
            depth += 1;
        }
        dd.recursive_deref(new);

        // Express reached in terms of y variables. This allows us to
        // efficiently test for termination during the backward traversal.
        let tmp = dd.bdd_var_map(reached)?;
        dd.ref_(tmp);
        dd.recursive_deref(reached);
        reached = tmp;

        // Initialize from and reaching.
        // (C references the result of Cudd_bddVarMap without a NULL check.)
        from = dd.bdd_var_map(init)?;
        dd.ref_(from);
        printf!("S0");
        dd.print_debug(Some(from), tr.nlatches, pr);
        let mut reaching = from;
        dd.ref_(reaching);

        // Start backward traversal.
        depth = 0;
        loop {
            // Preimage computation.
            let to = ntr_preimage(dd, &tr, from)?;
            dd.recursive_deref(from);

            // Find new states.
            let tmp = dd.bdd_and(to, reached)?;
            dd.ref_(tmp);
            dd.recursive_deref(to);
            new = dd.bdd_and(tmp, reaching.not())?;
            dd.ref_(new);
            dd.recursive_deref(tmp);

            // Check for convergence.
            if new == zero {
                break;
            }

            // Update reaching.
            reaching = ntr_update_reached(dd, reaching, new)?;

            // Prepare for new iteration.
            from = ntr_choose_from(dd, new, reaching, option)?;
            dd.recursive_deref(new);
            printf!("From[{}]", depth + 1);
            dd.print_debug(Some(from), tr.nlatches, pr);
            printf!("Reaching[{}]", depth + 1);
            dd.print_debug(Some(reaching), tr.nlatches, pr);
            if pr <= 0 {
                printf!("\n");
            }
            depth += 1;
        }

        let scc = dd.bdd_and(reached, reaching)?;
        dd.ref_(scc);
        let s = dd.bdd_var_map(scc)?;
        sccs.push(s);
        dd.ref_(s);
        dd.recursive_deref(scc);
        // Print out result.
        printf!("SCC[{}]", nscc);
        dd.print_debug(Some(s), tr.nlatches, pr);
        let tmp = dd.bdd_and(states, s.not())?;
        dd.ref_(tmp);
        dd.recursive_deref(states);
        states = tmp;
        dd.recursive_deref(reached);
        dd.recursive_deref(reaching);
        dd.recursive_deref(new);
        dd.recursive_deref(init);
        nscc += 1;
        if nscc > 9 {
            break;
        }
    }

    if states != zero {
        printf!("More than 10 SCCs. Only the first 10 are computed.\n");
    }

    // Dump to file if requested.
    if option.bdddump != 0 {
        let sccnames = [
            "SCC0", "SCC1", "SCC2", "SCC3", "SCC4", "SCC5", "SCC6", "SCC7", "SCC8", "SCC9",
        ];
        let dumpfile = option.dumpfile.clone().unwrap_or_default();
        let retval = bnet_bdd_array_dump(dd, net, &dumpfile, &sccs, &sccnames[..nscc], option.dump_fmt);
        if retval == 0 {
            return None;
        }
    }

    // Verify that the SCCs form a partition of the universe.
    let mut scc = zero;
    dd.ref_(scc);
    for &s in &sccs {
        assert!(dd.bdd_leq(s, scc.not()) != 0);
        let tmp = dd.bdd_or(s, scc)?;
        dd.ref_(tmp);
        dd.recursive_deref(scc);
        scc = tmp;
        dd.recursive_deref(s);
    }
    assert!(scc == states.not());

    // Clean up.
    dd.recursive_deref(scc);
    dd.recursive_deref(states);
    ntr_free_tr(dd, tr);

    Some(())
}

/// Port of `Ntr_ClosureTrav`: traversal procedure based on the transitive
/// closure of the transition relation. Returns 1 in case of success; 0
/// otherwise.
#[doc(alias = "Ntr_ClosureTrav")]
pub fn ntr_closure_trav(dd: &mut DdManager, net: &mut BnetNetwork, option: &NtrOptions) -> i32 {
    let pr = option.verb; // verbosity level

    // Traverse if requested and if the circuit is sequential.
    if option.closure == FALSE || net.nlatches == 0 {
        return 1;
    }

    let result = (|| -> Option<()> {
        let tr = ntr_build_tr(dd, net, option, NTR_IMAGE_MONO)?;
        printf!("TR");
        dd.print_debug(Some(tr.part[0]), 2 * tr.nlatches, pr);
        let t = ntr_transitive_closure(dd, &tr, option)?;
        dd.ref_(t);
        printf!("TC");
        dd.print_debug(Some(t), 2 * tr.nlatches, pr);

        let init = ntr_init_state(dd, net, option)?;
        printf!("S0");
        dd.print_debug(Some(init), tr.nlatches, pr);

        // Image computation.
        let reachedy = if option.closure_clip != 1.0 {
            let depth = (dd.read_size() as f64 * option.closure_clip) as i32;
            dd.bdd_clipping_and_abstract(t, init, tr.icube[0], depth, option.approx)
        } else {
            dd.bdd_and_abstract(t, init, tr.icube[0])
        }?;
        dd.ref_(reachedy);

        // Express in terms of present state variables.
        let reachedx = dd.bdd_swap_variables(reachedy, &tr.x, &tr.y, tr.nlatches)?;
        dd.ref_(reachedx);
        dd.recursive_deref(reachedy);

        // Add initial state.
        let reached = dd.bdd_or(reachedx, init)?;
        dd.ref_(reached);
        dd.recursive_deref(reachedx);

        // Print out result.
        printf!("R");
        dd.print_debug(Some(reached), tr.nlatches, pr);

        // Dump to file if requested.
        if option.bdddump != 0 {
            let dfunc = [t, reached];
            let onames = ["TC", "R"];
            let dumpfile = option.dumpfile.clone().unwrap_or_default();
            let retval = bnet_bdd_array_dump(dd, net, &dumpfile, &dfunc, &onames, option.dump_fmt);
            if retval == 0 {
                return None;
            }
        }

        // Clean up.
        dd.recursive_deref(reached);
        dd.recursive_deref(init);
        dd.recursive_deref(t);
        ntr_free_tr(dd, tr);
        Some(())
    })();
    i32::from(result.is_some())
}

/// Port of `Ntr_TransitiveClosure`: builds the transitive closure of a
/// transition relation with a simple squaring algorithm. Returns a BDD if
/// successful; `None` otherwise.
#[doc(alias = "Ntr_TransitiveClosure")]
pub fn ntr_transitive_closure(dd: &mut DdManager, tr: &NtrPartTR, option: &NtrOptions) -> Option<DdNode> {
    if option.image != NTR_IMAGE_MONO {
        return None;
    }

    // Create array of auxiliary variables.
    let mut z: Vec<DdNode> = Vec::with_capacity(tr.nlatches as usize);
    for i in 0..tr.nlatches as usize {
        let ylevel = read_index(dd, index_of(dd, tr.y[i]));
        z.push(dd.bdd_new_var_at_level(ylevel)?);
    }
    // Build cube of auxiliary variables.
    let zcube = makecube(dd, &z)?;
    dd.ref_(zcube);

    let mut depth = 0;
    if option.closure_clip != 1.0 {
        depth = (dd.read_size() as f64 * option.image_clip) as i32;
    }

    let mut t = tr.part[0];
    dd.ref_(t);
    loop {
        let tred = if option.threshold >= 0 {
            if option.approx != 0 {
                dd.remap_over_approx(t, tr.nlatches * 2, option.threshold, option.quality)
            } else {
                dd.remap_under_approx(t, tr.nlatches * 2, option.threshold, option.quality)
            }
        } else {
            Some(t)
        }?;
        dd.ref_(tred);
        // Express T in terms of z and y variables.
        let tzy = dd.bdd_swap_variables(tred, &tr.x, &z, tr.nlatches)?;
        dd.ref_(tzy);
        // Express T in terms of x and z variables.
        let txz = dd.bdd_swap_variables(tred, &tr.y, &z, tr.nlatches)?;
        dd.ref_(txz);
        dd.recursive_deref(tred);
        // Square
        let square = if depth == 0 {
            dd.bdd_and_abstract(txz, tzy, zcube)
        } else {
            dd.bdd_clipping_and_abstract(txz, tzy, zcube, depth, option.approx)
        }?;
        dd.ref_(square);
        dd.recursive_deref(tzy);
        dd.recursive_deref(txz);
        let old_t = t;
        t = dd.bdd_or(square, tr.part[0])?;
        dd.ref_(t);
        dd.recursive_deref(square);
        let done = t == old_t;
        dd.recursive_deref(old_t);
        if done {
            break;
        }
        printf!("@");
        fflush_stdout();
    }
    printf!("\n");

    dd.recursive_deref(zcube);
    dd.deref(t);
    Some(t)
}

/// Port of `Ntr_initState`: builds the BDD of the initial state(s).
/// Returns a BDD if successful; `None` otherwise.
#[doc(alias = "Ntr_initState")]
pub fn ntr_init_state(dd: &mut DdManager, net: &BnetNetwork, option: &NtrOptions) -> Option<DdNode> {
    let mut res;
    if option.load != 0 {
        res = dddmp::cudd_bdd_load(
            dd,
            dddmp::DDDMP_VAR_MATCHIDS,
            None,
            None,
            None,
            dddmp::DDDMP_MODE_DEFAULT,
            option.loadfile.as_deref(),
            None,
        )?;
    } else {
        let one = dd.read_one();
        res = one;
        dd.ref_(res);

        if net.nlatches == 0 {
            return Some(res);
        }

        for latch in &net.latches {
            let node = net.lookup(&latch[1])?;
            let x = net.nodes[node].dd?;
            let w = match latch[2].as_bytes().first() {
                Some(b'0') => dd.bdd_and(res, x.not()),
                Some(b'1') => dd.bdd_and(res, x),
                _ => Some(res), // don't care
            };
            let w = match w {
                Some(w) => w,
                None => {
                    dd.recursive_deref(res);
                    return None;
                }
            };
            dd.ref_(w);
            dd.recursive_deref(res);
            res = w;
        }
    }
    Some(res)
}

/// Port of `Ntr_getStateCube`: reads a state cube from a file or creates a
/// random one. Returns the BDD of the cube if successful; `None` otherwise.
#[doc(alias = "Ntr_getStateCube")]
pub fn ntr_get_state_cube(
    dd: &mut DdManager,
    net: &BnetNetwork,
    filename: Option<&str>,
    pr: i32,
) -> Option<DdNode> {
    let mut cube = dd.read_one();
    let nlatches = net.nlatches as usize;
    if nlatches == 0 {
        dd.ref_(cube);
        return Some(cube);
    }

    let mut state: Vec<u8> = vec![0; nlatches];

    match filename {
        None => {
            // Pick one random minterm.
            for s in state.iter_mut() {
                *s = if dd.random() & 0x2000 != 0 { b'1' } else { b'0' };
            }
        }
        Some(filename) => {
            // fopen fails only if the file cannot be opened; a later read
            // error (e.g. EISDIR on a directory) makes fscanf return EOF.
            let mut fp = match std::fs::File::open(filename) {
                Ok(f) => f,
                Err(_) => {
                    eprintf!("Unable to open {}\n", filename);
                    return None;
                }
            };
            let mut data = Vec::new();
            if std::io::Read::read_to_end(&mut fp, &mut data).is_err() {
                data.clear();
            }
            // Read string from file. Allow arbitrary amount of white space.
            // (fscanf "%1s": skip C isspace() white space, which includes
            // '\v', and read one character, possibly a NUL byte.)
            let mut chars = data.iter().copied().filter(|&c| !crate::cio::is_c_space(c));
            let mut last = 0u8;
            for i in 0..nlatches {
                match chars.next() {
                    None => {
                        // EOF: C stores the previous character again.
                        state[i] = last;
                        break;
                    }
                    Some(c) => {
                        state[i] = c;
                        last = c;
                        if i == nlatches - 1 {
                            break;
                        }
                        // strchr("012xX-", c) also finds the terminating
                        // NUL, so C accepts a NUL byte (as a don't care).
                        if !b"012xX-\0".contains(&c) {
                            return None;
                        }
                    }
                }
            }
        }
    }

    // Echo the chosen state(s).
    if pr > 0 {
        let end = state.iter().position(|&c| c == 0).unwrap_or(state.len());
        printf!("{}\n", String::from_utf8_lossy(&state[..end]));
    }

    dd.ref_(cube);
    for i in 0..nlatches {
        let node = match net.lookup(&net.latches[i][1]) {
            Some(n) => n,
            None => {
                dd.recursive_deref(cube);
                return None;
            }
        };
        let x = net.nodes[node].dd?;
        let w = match state[i] {
            b'0' => dd.bdd_and(cube, x.not()),
            b'1' => dd.bdd_and(cube, x),
            _ => Some(cube), // don't care
        };
        let w = match w {
            Some(w) => w,
            None => {
                dd.recursive_deref(cube);
                return None;
            }
        };
        dd.ref_(w);
        dd.recursive_deref(cube);
        cube = w;
    }
    Some(cube)
}

/// Port of `Ntr_Envelope`: poor man's outer envelope computation, based on
/// the monolithic transition relation. Returns 1 in case of success; 0
/// otherwise.
#[doc(alias = "Ntr_Envelope")]
pub fn ntr_envelope(
    dd: &mut DdManager,
    tr: &NtrPartTR,
    dfp: Option<&mut dyn Write>,
    option: &NtrOptions,
) -> i32 {
    let x = &tr.x;
    let y = &tr.y;
    let ns = tr.nlatches;
    let pr = option.verb;
    let dump_fmt = option.dump_fmt;

    let one = dd.read_one();
    let retval = dd.set_var_map(x, y, ns);
    if retval == 0 {
        return 0;
    }

    // Initialize From.
    let mut envelope = one;
    dd.ref_(envelope);
    printf!("S0");
    dd.print_debug(Some(envelope), ns, pr);

    // Start traversal.
    let mut depth = 0;
    let mut old_envelope;
    loop {
        old_envelope = envelope;
        // Image computation.
        envelope = match ntr_image(dd, tr, old_envelope, option) {
            Some(e) => e,
            None => {
                dd.recursive_deref(old_envelope);
                return 0;
            }
        };

        // Check for convergence.
        if envelope == old_envelope {
            break;
        }

        // Prepare for new iteration.
        dd.recursive_deref(old_envelope);
        printf!("Envelope[{}]{}", depth + 1, if pr > 0 { "" } else { "\n" });
        if pr > 0 {
            dd.print_summary(Some(envelope), ns, 1 /* exponential format */);
        }
        depth += 1;
    }
    // Clean up.
    dd.recursive_deref(old_envelope);

    // Print out result.
    printf!("depth = {}\n", depth);
    printf!("Envelope");
    dd.print_debug(Some(envelope), ns, pr);

    // Write dump file if requested.
    if let Some(dfp) = dfp {
        let dfunc = [tr.part[0], envelope];
        let retval = match dump_fmt {
            1 => dd.dump_blif(2, &dfunc, None, Some(&ONAMES), None, dfp, 0),
            2 => dd.dump_da_vinci(2, &dfunc, None, Some(&ONAMES), dfp),
            3 => dd.dump_ddcal(2, &dfunc, None, Some(&ONAMES), dfp),
            4 => dd.dump_factored_form(2, &dfunc, None, Some(&ONAMES), dfp),
            5 => dd.dump_blif(2, &dfunc, None, Some(&ONAMES), None, dfp, 1),
            _ => dd.dump_dot(2, &dfunc, None, Some(&ONAMES), dfp),
        };
        if retval != 1 {
            eprintf!("abnormal termination\n");
            return 0;
        }
        let _ = dfp.flush();
    }

    // Clean up.
    dd.recursive_deref(envelope);

    1
}

/// Port of `Ntr_maxflow`: maximum 0-1 flow between source and sink states.
/// Returns 1 in case of success; 0 otherwise. Creates two new sets of
/// variables.
#[doc(alias = "Ntr_maxflow")]
pub fn ntr_maxflow(dd: &mut DdManager, net: &mut BnetNetwork, option: &NtrOptions) -> i32 {
    let n = net.nlatches as usize;
    let pr = option.verb;
    let mut z: Vec<DdNode> = Vec::new();
    let mut f: Option<DdNode> = None;
    let mut cut: Option<DdNode> = None;
    let mut sx: Option<DdNode> = None;
    let mut ty: Option<DdNode> = None;
    let mut result = 0;

    let tr = ntr_build_tr(dd, net, option, NTR_IMAGE_MONO);
    'endgame: {
        let tr = match &tr {
            Some(tr) => tr,
            None => break 'endgame,
        };
        let e = tr.part[0];
        let x = &tr.x;
        let y = &tr.y;
        // Create array of auxiliary variables.
        for yi in y.iter().take(n) {
            let ylevel = read_index(dd, index_of(dd, *yi));
            match dd.bdd_new_var_at_level(ylevel) {
                Some(zi) => {
                    z.push(zi);
                    dd.ref_(zi);
                }
                None => break 'endgame,
            }
        }
        // Create BDDs for source and sink.
        sx = ntr_init_state(dd, net, option);
        let sxv = match sx {
            Some(s) => s,
            None => break 'endgame,
        };
        if pr > 0 {
            printf!("Sink(s): ");
        }
        let tx = match ntr_get_state_cube(dd, net, option.sinkfile.as_deref(), pr) {
            Some(t) => t,
            None => break 'endgame,
        };
        ty = dd.bdd_swap_variables(tx, x, y, n as i32);
        let tyv = match ty {
            Some(t) => t,
            None => break 'endgame,
        };
        dd.ref_(tyv);
        dd.recursive_deref(tx);

        let flow = crate::ntr_mflow::ntr_maximum01_flow(dd, sxv, tyv, e, &mut f, &mut cut, x, y, &z, n as i32, pr);
        if flow >= 0.0 {
            result = 1;
        }
        if pr >= 0 {
            printf!("Maximum flow = {}\n", cudd::util::cfmt::fmt_g6(flow));
            printf!("E");
            dd.print_debug(Some(e), 2 * n as i32, pr);
            printf!("F");
            dd.print_debug(f, 2 * n as i32, pr);
            printf!("cut");
            dd.print_debug(cut, 2 * n as i32, pr);
        }
    }
    // Clean up.
    if let Some(tr) = tr {
        ntr_free_tr(dd, tr);
    }
    for &zi in &z {
        dd.recursive_deref(zi);
    }
    for g in [f, cut, sx, ty].into_iter().flatten() {
        dd.recursive_deref(g);
    }
    result
}

/*---------------------------------------------------------------------------*/
/* Definition of static functions                                            */
/*---------------------------------------------------------------------------*/

/// Port of `makecube`: builds a positive cube of all the variables in x.
/// Returns the BDD of the cube (not referenced) if successful; `None`
/// otherwise.
fn makecube(dd: &mut DdManager, x: &[DdNode]) -> Option<DdNode> {
    let one = dd.read_one();
    let mut res = one;
    dd.ref_(res);

    for &xi in x.iter().rev() {
        let w = match dd.bdd_and(res, xi) {
            Some(w) => w,
            None => {
                dd.recursive_deref(res);
                return None;
            }
        };
        dd.ref_(w);
        dd.recursive_deref(res);
        res = w;
    }
    dd.deref(res);
    Some(res)
}

/// Port of `ntrInitializeCount`: initializes the count fields used to drop
/// DDs.
///
/// Before actually building the BDDs, we perform a DFS from the outputs to
/// initialize the count fields of the nodes. For primary outputs and next
/// state functions we add 1, so that we will never try to free their DDs.
/// The count fields of the nodes that are not reachable from the outputs
/// are set to -1.
fn ntr_initialize_count(net: &mut BnetNetwork, option: &NtrOptions) {
    if let (Some(name), FALSE, FALSE) = (option.node.as_deref(), option.closest_cube, option.dontcares) {
        match net.lookup(name) {
            None => {
                printf!("Warning: node {} not found!\n", name);
            }
            Some(node) => {
                ntr_count_dfs(net, node);
                net.nodes[node].count += 1;
            }
        }
    } else {
        if option.state_only == FALSE {
            for i in 0..net.npos as usize {
                match net.lookup(&net.outputs[i]) {
                    None => {
                        printf!("Warning: output {} is not driven!\n", net.outputs[i]);
                        continue;
                    }
                    Some(node) => {
                        ntr_count_dfs(net, node);
                        net.nodes[node].count += 1;
                    }
                }
            }
        }
        for i in 0..net.nlatches as usize {
            match net.lookup(&net.latches[i][0]) {
                None => {
                    // (C prints net->outputs[i] here.)
                    printf!(
                        "Warning: latch input {} is not driven!\n",
                        net.outputs.get(i).map(String::as_str).unwrap_or("(null)")
                    );
                    continue;
                }
                Some(node) => {
                    ntr_count_dfs(net, node);
                    net.nodes[node].count += 1;
                }
            }
        }
    }

    // Clear visited flags.
    for node in &mut net.nodes {
        if node.visited == 0 {
            node.count = -1;
        } else {
            node.visited = 0;
        }
    }
}

/// Port of `ntrCountDFS`: does a DFS from a node setting the count field.
fn ntr_count_dfs(net: &mut BnetNetwork, node: usize) {
    net.nodes[node].count += 1;

    if net.nodes[node].visited == 1 {
        return;
    }
    net.nodes[node].visited = 1;

    for i in 0..net.nodes[node].ninp {
        let auxnd = match net.lookup(&net.nodes[node].inputs[i]) {
            Some(a) => a,
            None => crate::c_exit(2),
        };
        ntr_count_dfs(net, auxnd);
    }
}

/// Port of `ntrImage`: computes the image of a set given a transition
/// relation. The image is returned in terms of the present state variables;
/// its reference count is already increased.
fn ntr_image(dd: &mut DdManager, tr: &NtrPartTR, from: DdNode, option: &NtrOptions) -> Option<DdNode> {
    let mut depth = 0;
    if option.image == NTR_IMAGE_CLIP {
        depth = (dd.read_size() as f64 * option.image_clip) as i32;
    }

    // Existentially quantify the present state variables that are not in
    // the support of any next state function.
    let mut image = dd.bdd_exist_abstract(from, tr.preiabs)?;
    dd.ref_(image);
    // For NTR_IMAGE_DEPEND, C's T is a simplified copy of TR; otherwise T is
    // TR itself.
    let mut owned: Option<NtrPartTR> = None;
    if option.image == NTR_IMAGE_DEPEND {
        // Simplify the transition relation based on dependencies and build
        // the conjuncts from the deltas.
        owned = Some(ntr_eliminate_dependencies(dd, tr, &mut image, option)?);
    }
    let nparts = owned.as_ref().map_or(tr.nparts, |t| t.nparts) as usize;
    for i in 0..nparts {
        let t: &NtrPartTR = owned.as_ref().unwrap_or(tr);
        let (part_i, icube_i, xw, nscube_i, nlatches) = (t.part[i], t.icube[i], t.xw, t.nscube[i], t.nlatches);
        let mut to = if option.image == NTR_IMAGE_CLIP {
            dd.bdd_clipping_and_abstract(part_i, image, icube_i, depth, option.approx)
        } else {
            dd.bdd_and_abstract(part_i, image, icube_i)
        }?;
        dd.ref_(to);
        if option.image == NTR_IMAGE_DEPEND {
            // Extract dependencies from intermediate product.
            let abs = dd.bdd_exist_abstract(to, xw)?;
            dd.ref_(abs);
            if dd.bdd_var_is_dependent(abs, nscube_i) != 0
                && dd.estimate_cofactor(abs, index_of(dd, nscube_i) as i32, 1) <= nlatches
            {
                let positive = dd.cofactor(abs, nscube_i)?;
                dd.ref_(positive);
                let absabs = dd.bdd_exist_abstract(abs, nscube_i)?;
                dd.ref_(absabs);
                dd.recursive_deref(abs);
                let phi = dd.bdd_li_compaction(positive, absabs)?;
                dd.ref_(phi);
                dd.recursive_deref(positive);
                dd.recursive_deref(absabs);
                let exnor = dd.bdd_xnor(nscube_i, phi)?;
                dd.ref_(exnor);
                dd.recursive_deref(phi);
                let sizex = dd.dag_size(exnor);
                printf!("new factor of {} nodes\n", sizex);
                let o = owned.as_mut().expect("DEPEND image uses a copy of TR");
                if o.factors.heap_insert(exnor, sizex) == 0 {
                    return None;
                }
                let tmp = dd.bdd_exist_abstract(to, nscube_i)?;
                dd.ref_(tmp);
                dd.recursive_deref(to);
                to = tmp;
            } else {
                dd.recursive_deref(abs);
            }
        }
        dd.recursive_deref(image);
        image = to;
    }
    if option.image == NTR_IMAGE_DEPEND {
        let mut t = owned.take().expect("DEPEND image uses a copy of TR");
        let size1 = dd.dag_size(image);
        if t.factors.heap_insert(image, size1) == 0 {
            return None;
        }
        printf!(
            "Merging {} factors. Independent image: {} nodes\n",
            t.factors.heap_count(),
            size1
        );
        while t.factors.heap_count() > 1 {
            let (factor1, _) = t.factors.heap_extract_min()?;
            let (factor2, _) = t.factors.heap_extract_min()?;
            let tmp = dd.bdd_and(factor1, factor2)?;
            dd.ref_(tmp);
            let size1 = dd.dag_size(tmp);
            printf!("new factor {} nodes\n", size1);
            dd.recursive_deref(factor1);
            dd.recursive_deref(factor2);
            if t.factors.heap_insert(tmp, size1) == 0 {
                return None;
            }
        }
        let (img, _) = t.factors.heap_extract_min()?;
        image = img;
        ntr_free_tr(dd, t);
    }

    // Express image in terms of x variables.
    let to = match dd.bdd_var_map(image) {
        Some(t) => t,
        None => {
            dd.recursive_deref(image);
            return None;
        }
    };
    dd.ref_(to);
    dd.recursive_deref(image);
    Some(to)
}

/// Port of `ntrPreimage`: computes the preimage of a set given a transition
/// relation. The preimage is returned in terms of the next state variables;
/// its reference count is already increased.
fn ntr_preimage(dd: &mut DdManager, t: &NtrPartTR, from: DdNode) -> Option<DdNode> {
    // Existentially quantify the present state variables that are not in
    // the support of any next state function.
    let mut preimage = dd.bdd_exist_abstract(from, t.prepabs)?;
    dd.ref_(preimage);
    for i in 0..t.nparts as usize {
        let to = dd.bdd_and_abstract(t.part[i], preimage, t.pcube[i])?;
        dd.ref_(to);
        dd.recursive_deref(preimage);
        preimage = to;
    }

    // Express preimage in terms of x variables.
    let to = match dd.bdd_var_map(preimage) {
        Some(t) => t,
        None => {
            dd.recursive_deref(preimage);
            return None;
        }
    };
    dd.ref_(to);
    dd.recursive_deref(preimage);
    Some(to)
}

/// Port of `ntrChooseFrom`: chooses the initial states for a BFS step. The
/// reference count of the result is already incremented.
fn ntr_choose_from(dd: &mut DdManager, new: DdNode, reached: DdNode, option: &NtrOptions) -> Option<DdNode> {
    match option.from {
        NTR_FROM_NEW => {
            dd.ref_(new);
            Some(new)
        }
        NTR_FROM_REACHED => {
            dd.ref_(reached);
            Some(reached)
        }
        NTR_FROM_RESTRICT | NTR_FROM_COMPACT => {
            let c = dd.bdd_or(new, reached.not())?;
            dd.ref_(c);
            let min = if option.from == NTR_FROM_RESTRICT {
                dd.bdd_restrict(new, c)
            } else {
                dd.bdd_li_compaction(new, c)
            };
            let min = match min {
                Some(m) => m,
                None => {
                    dd.recursive_deref(c);
                    return None;
                }
            };
            dd.ref_(min);
            dd.recursive_deref(c);
            Some(min)
        }
        NTR_FROM_SQUEEZE => {
            let min = dd.bdd_squeeze(new, reached)?;
            dd.ref_(min);
            Some(min)
        }
        NTR_FROM_UNDERAPPROX | NTR_FROM_OVERAPPROX => {
            let threshold = if option.threshold < 0 { 0 } else { option.threshold };
            let nvars = dd.support_size(new);
            let min = if option.from == NTR_FROM_UNDERAPPROX {
                dd.remap_under_approx(new, nvars, threshold, option.quality)
            } else {
                dd.remap_over_approx(new, nvars, threshold, option.quality)
            }?;
            dd.ref_(min);
            Some(min)
        }
        _ => None,
    }
}

/// Port of `ntrUpdateReached`: updates the reached states after a traversal
/// step. The reference count of the result is already incremented; the old
/// reached set is dereferenced.
fn ntr_update_reached(dd: &mut DdManager, oldreached: DdNode, to: DdNode) -> Option<DdNode> {
    let reached = match dd.bdd_or(oldreached, to) {
        Some(r) => r,
        None => {
            dd.recursive_deref(oldreached);
            return None;
        }
    };
    dd.ref_(reached);
    dd.recursive_deref(oldreached);
    Some(reached)
}

/// Port of `ntrLatchDependencies`: analyzes the reached states after
/// traversal to find dependent latches. The algorithm is greedy and
/// determines a local optimum, not a global one. Returns the number of
/// latches that can be eliminated because they are stuck at a constant value
/// or are dependent on others if successful; -1 otherwise.
fn ntr_latch_dependencies(dd: &mut DdManager, reached: DdNode, net: &BnetNetwork, option: &NtrOptions) -> i32 {
    let nlatches = net.nlatches as usize;
    let mut how_many_small = 0usize;

    printf!("Analyzing latch dependencies\n");
    let mut roots: Vec<DdNode> = Vec::with_capacity(nlatches);
    let mut onames: Vec<String> = Vec::with_capacity(nlatches);
    let mut candidates: Vec<i32> = (0..nlatches as i32).collect();

    macro_rules! tryf {
        ($e:expr) => {
            match $e {
                Some(v) => v,
                None => return -1,
            }
        };
    }

    // The signatures of the variables in a function are the number of
    // minterms of the positive cofactors with respect to the variables
    // themselves.
    let mut newreached = reached;
    dd.ref_(newreached);
    let mut signatures = tryf!(dd.cof_minterm(newreached));
    // We now extract a positive quantity which is higher for those
    // variables that are closer to being essential.
    let total_vars = dd.read_size() as usize;
    let min_states = signatures[total_vars];
    for s in signatures.iter_mut().take(total_vars) {
        let z = *s / min_states - 1.0;
        *s = if z >= 0.0 { z } else { -z }; // make positive
    }
    {
        // ntrSignatureCompare2
        let netr = net;
        let ddr: &DdManager = dd;
        let sig = &signatures;
        let index_of_latch = |j: i32| -> Option<usize> {
            let node = netr.lookup(&netr.latches[j as usize][1])?;
            Some(ddr.node_read_index(netr.nodes[node].dd?) as usize)
        };
        util_qsort(&mut candidates, |&px, &py| {
            let x = match index_of_latch(px) {
                Some(x) => x,
                None => return 0,
            };
            let y = match index_of_latch(py) {
                Some(y) => y,
                None => return 0,
            };
            if sig[x] < sig[y] {
                return 1;
            }
            if sig[x] > sig[y] {
                return -1;
            }
            0
        });
    }

    // Extract simple dependencies.
    for i in 0..nlatches {
        let j = candidates[i] as usize;
        let node = tryf!(net.lookup(&net.latches[j][1]));
        let var = tryf!(net.nodes[node].dd);
        let name = net.nodes[node].name.clone();
        if dd.bdd_var_is_dependent(newreached, var) != 0 {
            let positive = tryf!(dd.cofactor(newreached, var));
            dd.ref_(positive);
            let abs = tryf!(dd.bdd_exist_abstract(newreached, var));
            dd.ref_(abs);
            let phi = tryf!(dd.bdd_li_compaction(positive, abs));
            dd.ref_(phi);
            dd.recursive_deref(positive);
            if dd.dag_size(phi) < NTR_MAX_DEP_SIZE {
                if dd.bdd_leq(newreached, var) != 0 {
                    printf!("{} is stuck at 1\n", name);
                } else if dd.bdd_leq(newreached, var.not()) != 0 {
                    printf!("{} is stuck at 0\n", name);
                } else {
                    printf!("{} depends on the other variables\n", name);
                }
                roots.push(phi);
                onames.push(name);
                dd.recursive_deref(newreached);
                newreached = abs;
                how_many_small += 1;
                candidates[i] = -1; // do not reconsider
            } else {
                dd.recursive_deref(abs);
                dd.recursive_deref(phi);
            }
        } else {
            candidates[i] = -1; // do not reconsider
        }
    }
    // Now remove remaining dependent variables.
    let mut how_many = how_many_small as i32;
    for i in 0..nlatches {
        let j = candidates[i];
        if j == -1 {
            continue;
        }
        let node = tryf!(net.lookup(&net.latches[j as usize][1]));
        let var = tryf!(net.nodes[node].dd);
        let name = &net.nodes[node].name;
        if dd.bdd_var_is_dependent(newreached, var) != 0 {
            if dd.bdd_leq(newreached, var) != 0 {
                printf!("{} is stuck at 1\n", name);
            } else if dd.bdd_leq(newreached, var.not()) != 0 {
                printf!("{} is stuck at 0\n", name);
            } else {
                printf!("{} depends on the other variables\n", name);
            }
            let abs = tryf!(dd.bdd_exist_abstract(newreached, var));
            dd.ref_(abs);
            dd.recursive_deref(newreached);
            newreached = abs;
            how_many += 1;
        }
    }
    if how_many_small > 0 && option.verb > 1 {
        let onames_ref: Vec<&str> = onames.iter().map(String::as_str).collect();
        if bnet_bdd_array_dump(dd, net, "-", &roots, &onames_ref, 1) == 0 {
            return -1;
        }
    }
    for &r in &roots {
        dd.recursive_deref(r);
    }

    let init_vars = net.nlatches;
    let init_states = dd.count_minterm(reached, init_vars);
    let final_vars = init_vars - how_many;
    let final_states = dd.count_minterm(newreached, final_vars);
    if init_states != final_states {
        printf!(
            "Error: the number of states changed from {} to {}\n",
            cudd::util::cfmt::fmt_g6(init_states),
            cudd::util::cfmt::fmt_g6(final_states)
        );
        return -1;
    }
    printf!("new reached");
    dd.print_debug(Some(newreached), final_vars, option.verb);
    dd.recursive_deref(newreached);
    how_many
}

/// Port of `ntrEliminateDependencies`: eliminates dependent variables from a
/// transition relation. Returns a simplified copy of the given transition
/// relation if successful; `None` otherwise. The modified set of states is
/// returned through `states`.
fn ntr_eliminate_dependencies(
    dd: &mut DdManager,
    tr: &NtrPartTR,
    states: &mut DdNode,
    option: &NtrOptions,
) -> Option<NtrPartTR> {
    let pr = option.verb;
    let mut how_many = 0; // number of latches that can be eliminated

    // Initialize the new transition relation by copying the old one.
    let mut t = ntr_clone_tr(dd, tr)?;

    // Find and rank the candidate variables.
    let mut newstates = *states;
    dd.ref_(newstates);
    let support = match dd.support(newstates) {
        Some(s) => s,
        None => {
            dd.recursive_deref(newstates);
            ntr_free_tr(dd, t);
            return None;
        }
    };
    dd.ref_(support);
    let nvars = (dd.dag_size(support) - 1).max(0) as usize;
    let mut candidates: Vec<i32> = Vec::with_capacity(nvars);
    let mut scan = support;
    for _ in 0..nvars {
        candidates.push(index_of(dd, scan) as i32);
        scan = dd.t(scan);
    }
    dd.recursive_deref(support);
    // The signatures of the variables in a function are the number of
    // minterms of the positive cofactors with respect to the variables
    // themselves.
    let mut signatures = match dd.cof_minterm(newstates) {
        Some(s) => s,
        None => {
            dd.recursive_deref(newstates);
            ntr_free_tr(dd, t);
            return None;
        }
    };
    // We now extract a positive quantity which is higher for those
    // variables that are closer to being essential.
    let total_vars = dd.read_size() as usize;
    let min_states = signatures[total_vars];
    for s in signatures.iter_mut().take(total_vars) {
        let z = *s / min_states - 1.0;
        *s = if z < 0.0 { -z } else { z }; // make positive
    }
    // Sort candidates in decreasing order of signature (ntrSignatureCompare).
    util_qsort(&mut candidates, |&px, &py| {
        let (sx, sy) = (signatures[px as usize], signatures[py as usize]);
        if sy > sx {
            return 1;
        }
        if sy < sx {
            return -1;
        }
        0
    });

    // Now process the candidates in the given order.
    for &cand in &candidates {
        let var = dd.bdd_ith_var(cand)?;
        if dd.bdd_var_is_dependent(newstates, var) != 0 {
            let abs = dd.bdd_exist_abstract(newstates, var)?;
            dd.ref_(abs);
            let positive = dd.cofactor(newstates, var)?;
            dd.ref_(positive);
            let phi = dd.bdd_li_compaction(positive, abs)?;
            dd.ref_(phi);
            dd.recursive_deref(positive);
            if dd.dag_size(phi) < NTR_MAX_DEP_SIZE {
                how_many += 1;
                for j in 0..t.nparts as usize {
                    let tmp = dd.bdd_compose(t.part[j], phi, cand)?;
                    dd.ref_(tmp);
                    dd.recursive_deref(t.part[j]);
                    t.part[j] = tmp;
                }
                dd.recursive_deref(newstates);
                newstates = abs;
            } else {
                dd.recursive_deref(abs);
            }
            dd.recursive_deref(phi);
        }
    }

    if pr > 0 {
        let final_size = dd.sharing_size(&t.part[..t.nparts as usize]);
        printf!("Eliminated {} vars. Transition function {} nodes.\n", how_many, final_size);
    }

    if ntr_update_quantification_schedule(dd, &mut t) == 0 {
        return None;
    }

    // Quantify out of states variables that no longer appear in any part.
    dd.recursive_deref(*states);
    *states = match dd.bdd_exist_abstract(newstates, t.preiabs) {
        Some(s) => s,
        None => {
            dd.recursive_deref(newstates);
            return None;
        }
    };
    dd.ref_(*states);
    dd.recursive_deref(newstates);
    Some(t)
}

/// Port of `ntrUpdateQuantificationSchedule`: updates the quantification
/// schedule of a transition relation. Returns 1 if successful; 0 otherwise.
fn ntr_update_quantification_schedule(dd: &mut DdManager, t: &mut NtrPartTR) -> i32 {
    let mut nparts = t.nparts as usize;
    let nvars = dd.read_size() as usize;
    let one = dd.read_one();

    macro_rules! try0 {
        ($e:expr) => {
            match $e {
                Some(v) => v,
                None => return 0,
            }
        };
    }

    // Reinitialize the abstraction cubes.
    dd.recursive_deref(t.preiabs);
    t.preiabs = one;
    dd.ref_(one);
    for i in 0..nparts {
        dd.recursive_deref(t.icube[i]);
        t.icube[i] = one;
        dd.ref_(one);
    }

    // Initialize row permutations to the identity.
    let mut position: Vec<i32> = (0..nparts as i32).collect();
    // Sort parts so that parts that differ only in the index of the next
    // state variable are contiguous (ntrPartCompare: by BDD "address").
    {
        let static_part = &t.part;
        util_qsort(&mut position, |&px, &py| {
            let (x, y) = (static_part[px as usize], static_part[py as usize]);
            if y > x {
                return 1;
            }
            if y < x {
                return -1;
            }
            0
        });
    }
    // Extract repeated parts. (`removed[k]` is C's `T->part[k] == NULL`.)
    let static_part: Vec<DdNode> = t.part.clone();
    let mut removed = vec![false; nparts];
    let mut extracted = 0usize;
    let mut i = 0usize;
    while i + 1 < nparts {
        let mut j = 1usize;
        let pi = position[i] as usize;
        let mut eq = one;
        dd.ref_(eq);
        let mut pij = position[i + j] as usize;
        while static_part[pij].regular() == static_part[pi].regular() {
            let comple = static_part[pij] != static_part[pi];
            let xnor = try0!(dd.bdd_xnor(t.nscube[pi], t.nscube[pij].not_cond(comple)));
            dd.ref_(xnor);
            let tmp = try0!(dd.bdd_and(xnor, eq));
            dd.ref_(tmp);
            dd.recursive_deref(xnor);
            dd.recursive_deref(eq);
            eq = tmp;
            dd.recursive_deref(t.part[pij]);
            dd.recursive_deref(t.icube[pij]);
            dd.recursive_deref(t.pcube[pij]);
            dd.recursive_deref(t.nscube[pij]);
            removed[pij] = true;
            j += 1;
            if i + j == nparts {
                break;
            }
            pij = position[i + j] as usize;
        }
        if eq != one {
            let size = dd.dag_size(eq);
            if t.factors.heap_insert(eq, size) == 0 {
                return 0;
            }
            extracted += j - 1;
        } else {
            dd.recursive_deref(eq);
        }
        i += j;
    }
    // Compact the part array by removing extracted parts.
    let mut j = 0usize;
    for i in 0..nparts {
        if !removed[i] {
            t.part[j] = t.part[i];
            t.icube[j] = t.icube[i];
            t.pcube[j] = t.pcube[i];
            t.nscube[j] = t.nscube[i];
            j += 1;
        }
    }
    t.nparts -= extracted as i32;
    nparts = t.nparts as usize;
    printf!(
        "Extracted {} repeated parts in {} factors.\n",
        extracted,
        t.factors.heap_count()
    );

    // Build the support matrix. Each row corresponds to a part of the
    // transition relation; each column corresponds to a variable in the
    // manager. A 1 in position (i,j) means that Part i depends on Variable j.
    let mut matrix = ntr_alloc_matrix(nparts, nvars);

    // Allocate array for quantification schedule and initialize it.
    let mut schedule: Vec<i32> = vec![-1; nvars];
    // Collect scheduling info for this part. At the end of this loop
    // schedule[i] == j means that the variable of index i does not appear
    // in any part with index greater than j, unless j == -1, in which case
    // the variable appears in no part.
    for i in 0..nparts {
        let support = try0!(dd.support(t.part[i]));
        dd.ref_(support);
        let mut scan = support;
        while dd.is_constant(scan) == 0 {
            let index = index_of(dd, scan) as usize;
            schedule[index] = i as i32;
            matrix[i][index] = 1;
            scan = dd.t(scan);
        }
        dd.recursive_deref(support);
    }

    // Initialize direct and inverse row permutations to the identity
    // permutation.
    let mut row: Vec<i32> = (0..nparts as i32).collect();
    for (i, p) in position.iter_mut().enumerate().take(nparts) {
        *p = i as i32;
    }

    // Sift the matrix.
    let mut flags: Vec<i8> = vec![0; nvars];
    for i in 0..nparts {
        let mut cost: i32 = 0; // cost of moving the row
        let mut bestcost: i32 = 0;
        let posn = position[i];
        let mut bestposn = posn;
        // Sift up.
        // Initialize the flags to one is for the variables that are
        // currently scheduled to be quantified after this part gets
        // multiplied. When we cross a row of a part that depends on a
        // variable whose flag is 1, we know that the row being sifted is no
        // longer responsible for that variable.
        for k in 0..nvars {
            flags[k] = i8::from(schedule[k] == i as i32);
        }
        let mut jj = posn - 1;
        while jj >= 0 {
            let rj = row[jj as usize];
            for k in 0..nvars {
                if schedule[k] == rj {
                    cost += 1;
                } else {
                    flags[k] &= i8::from(matrix[rj as usize][k] == 0);
                    cost -= i32::from(flags[k]);
                }
            }
            if cost < bestcost {
                bestposn = jj;
                bestcost = cost;
            }
            jj -= 1;
        }
        // Sift down.
        // Reinitialize the flags. (We are implicitly undoing the sift down
        // step.)
        for k in 0..nvars {
            flags[k] = i8::from(schedule[k] == i as i32);
        }
        let mut jj = posn + 1;
        while (jj as usize) < nparts {
            let rj = row[jj as usize];
            for k in 0..nvars {
                if schedule[k] == rj {
                    flags[k] |= i8::from(matrix[i][k] == 1);
                    cost -= i32::from(flags[k] == 0);
                } else {
                    cost += i32::from(flags[k]);
                }
            }
            if cost < bestcost {
                bestposn = jj;
                bestcost = cost;
            }
            jj += 1;
        }
        // Move to best position.
        if bestposn < posn {
            let mut jj = posn;
            while jj >= bestposn {
                let k = row[jj as usize];
                if jj > 0 {
                    row[jj as usize] = row[jj as usize - 1];
                }
                position[k as usize] += 1;
                jj -= 1;
            }
        } else {
            let mut jj = posn;
            while jj <= bestposn {
                let k = row[jj as usize];
                if (jj as usize) < nparts - 1 {
                    row[jj as usize] = row[jj as usize + 1];
                }
                position[k as usize] -= 1;
                jj += 1;
            }
        }
        position[i] = bestposn;
        row[bestposn as usize] = i as i32;
        // Fix the schedule.
        for k in 0..nvars {
            if matrix[i][k] == 1 {
                if position[schedule[k] as usize] < bestposn {
                    schedule[k] = i as i32;
                } else {
                    let mut jj = nparts as i32 - 1;
                    while jj >= position[i] {
                        if matrix[row[jj as usize] as usize][k] == 1 {
                            break;
                        }
                        jj -= 1;
                    }
                    schedule[k] = row[jj as usize];
                }
            }
        }
    }

    // Update schedule to account for the permutation.
    for s in schedule.iter_mut() {
        if *s >= 0 {
            *s = position[*s as usize];
        }
    }
    // Sort parts.
    ntr_permute_parts(&mut t.part, &mut t.nscube, &mut row, &mut position, nparts);

    // Mark the next state variables so that they do not go in the
    // abstraction cubes.
    for i in 0..t.nlatches as usize {
        schedule[index_of(dd, t.y[i]) as usize] = -2;
    }

    // Rebuild the cubes from the schedule.
    for (i, &k) in schedule.iter().enumerate() {
        let var = try0!(dd.bdd_ith_var(i as i32));
        if k >= 0 {
            let k = k as usize;
            let tmp = try0!(dd.bdd_and(t.icube[k], var));
            dd.ref_(tmp);
            dd.recursive_deref(t.icube[k]);
            t.icube[k] = tmp;
        } else if k != -2 {
            let tmp = try0!(dd.bdd_and(t.preiabs, var));
            dd.ref_(tmp);
            dd.recursive_deref(t.preiabs);
            t.preiabs = tmp;
        }
    }

    // Build the conjuncts.
    for i in 0..nparts {
        let tmp = try0!(dd.bdd_xnor(t.nscube[i], t.part[i]));
        dd.ref_(tmp);
        dd.recursive_deref(t.part[i]);
        t.part[i] = tmp;
    }

    1
}

/// Port of `ntrAllocMatrix`: allocates a zeroed matrix of chars.
fn ntr_alloc_matrix(nrows: usize, ncols: usize) -> Vec<Vec<i8>> {
    vec![vec![0i8; ncols]; nrows]
}

/// Port of `ntrPermuteParts`: sorts parts according to the given
/// permutation. The permutation arrays are turned into the identity
/// permutations.
fn ntr_permute_parts(a: &mut [DdNode], b: &mut [DdNode], comes_from: &mut [i32], goes_to: &mut [i32], size: usize) {
    for i in 0..size {
        if comes_from[i] == i as i32 {
            continue;
        }
        let j = comes_from[i] as usize;
        a.swap(i, j);
        b.swap(i, j);
        comes_from[goes_to[i] as usize] = j as i32;
        comes_from[i] = i as i32;
        goes_to[j] = goes_to[i];
        goes_to[i] = i as i32;
    }
}

/// Port of `ntrIncreaseRef`: calls Cudd_Ref on its argument.
fn ntr_increase_ref(e: DdNode, dd: &mut DdManager) {
    dd.ref_(e);
}

/// Port of `ntrDecreaseRef`: calls Cudd_RecursiveDeref on its argument.
fn ntr_decrease_ref(e: DdNode, dd: &mut DdManager) {
    dd.recursive_deref(e);
}
