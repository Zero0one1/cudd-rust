//! Port of `nanotrav/main.c`: main program for nanotrav, CUDD's test driver.
//!
//! Performs initialization. Reads command line options and network(s).
//! Builds BDDs with reordering, and optionally does reachability analysis.
//! Prints stats.
#![forbid(unsafe_code)]

mod bnet;
mod cio;
mod ntr;
mod ntr_bdd_test;
mod ntr_h;
mod ntr_heap;
mod ntr_mflow;
mod ntr_short;
mod ntr_zdd_test;
mod pending;

use std::fs::File;
use std::io::{BufRead, BufReader};


use ::cudd::util::{util_cpu_time, util_print_cpu_stats, util_print_time};
use ::cudd::{
    DdManager, CUDD_FALSE, CUDD_GROUP_CHECK, CUDD_GROUP_CHECK2, CUDD_GROUP_CHECK3, CUDD_GROUP_CHECK4,
    CUDD_GROUP_CHECK5, CUDD_GROUP_CHECK6, CUDD_GROUP_CHECK7, CUDD_GROUP_CHECK8, CUDD_GROUP_CHECK9,
    CUDD_NO_CHECK, CUDD_REORDER_ANNEALING, CUDD_REORDER_EXACT, CUDD_REORDER_GENETIC,
    CUDD_REORDER_GROUP_SIFT, CUDD_REORDER_GROUP_SIFT_CONV, CUDD_REORDER_LINEAR,
    CUDD_REORDER_LINEAR_CONVERGE, CUDD_REORDER_NONE, CUDD_REORDER_RANDOM, CUDD_REORDER_RANDOM_PIVOT,
    CUDD_REORDER_SIFT, CUDD_REORDER_SIFT_CONVERGE, CUDD_REORDER_SYMM_SIFT, CUDD_REORDER_SYMM_SIFT_CONV,
    CUDD_REORDER_WINDOW2, CUDD_REORDER_WINDOW2_CONV, CUDD_REORDER_WINDOW3, CUDD_REORDER_WINDOW3_CONV,
    CUDD_REORDER_WINDOW4, CUDD_REORDER_WINDOW4_CONV, CUDD_UNIQUE_SLOTS,
};
use ::cudd::CuddReorderingType;

use crate::bnet::*;
use crate::cio::{atof, atoi, fflush_stdout};
use crate::ntr::*;
use crate::ntr_bdd_test::*;
use crate::ntr_h::*;
use crate::ntr_short::ntr_shortest_paths;
use crate::ntr_zdd_test::{ntr_test_isop, ntr_test_zdd};
use crate::pending::Pending;

/*---------------------------------------------------------------------------*/
/* Constant declarations                                                     */
/*---------------------------------------------------------------------------*/

const NTR_VERSION: &str = "Nanotrav Version #0.13, Release date 2015/7/15";

/// Stack size of the thread that runs nanotrav. CUDD's algorithms are
/// recursive (depth bounded by the number of variables times a small
/// constant); unoptimized Rust frames are larger than C's.
const STACK_SIZE: usize = 1 << 30;

/// C `exit(code)`: flushes standard output and terminates the process.
pub fn c_exit(code: i32) -> ! {
    fflush_stdout();
    std::process::exit(code)
}

fn main() {
    let argv: Vec<String> = std::env::args_os()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let child = std::thread::Builder::new()
        .stack_size(STACK_SIZE)
        .spawn(move || nanotrav_main(argv))
        .expect("cannot spawn the nanotrav thread");
    let code = child.join().unwrap_or(101);
    c_exit(code)
}

/// Port of `main` (the body that C runs in `main`).
fn nanotrav_main(argv: Vec<String>) -> i32 {
    // Initialize.
    let mut option = main_init();
    ntr_read_options(argv, &mut option);
    let pr = option.verb;
    let reencoded = i32::from(
        option.reordering == CUDD_REORDER_LINEAR
            || option.reordering == CUDD_REORDER_LINEAR_CONVERGE
            || option.auto_method == CUDD_REORDER_LINEAR
            || option.auto_method == CUDD_REORDER_LINEAR_CONVERGE,
    );
    // Currently traversal requires global BDDs. Override whatever was
    // specified for locGlob.
    if option.traverse == TRUE || option.envelope == TRUE || option.scc == TRUE {
        option.loc_glob = BNET_GLOBAL_DD;
    }

    // Read the first network...
    let file1 = option.file1.clone();
    let net1 = {
        let mut fp1 = open_file(file1.as_deref());
        bnet_read_network(&mut *fp1, pr)
    };
    let mut net1 = match net1 {
        Some(n) => n,
        None => {
            eprintf!("Syntax error in {}.\n", file1.as_deref().unwrap_or("(null)"));
            c_exit(2);
        }
    };
    // ... and optionally echo it to the standard output.
    if pr > 2 {
        bnet_print_network(Some(&net1));
    }

    // Read the second network...
    let mut net2: Option<BnetNetwork> = None;
    if option.verify == TRUE || option.second == TRUE || option.clip > 0.0 || option.dontcares != 0 {
        let file2 = option.file2.clone();
        let n2 = {
            let mut fp2 = open_file(file2.as_deref());
            bnet_read_network(&mut *fp2, pr)
        };
        match n2 {
            Some(n) => net2 = Some(n),
            None => {
                eprintf!("Syntax error in {}.\n", file2.as_deref().unwrap_or("(null)"));
                c_exit(2);
            }
        }
        // ... and optionally echo it to the standard output.
        if pr > 2 {
            bnet_print_network(net2.as_ref());
        }
    }

    // Initialize manager. We start with 0 variables, because Ntr_buildDDs
    // will create new variables rather than using whatever already exists.
    let mut dd = match start_cudd(&option, net1.ninputs) {
        Some(dd) => dd,
        None => c_exit(2),
    };
    let dd = &mut dd;

    // Build the BDDs for the nodes of the first network.
    let result = ntr_build_dds(&mut net1, dd, &option, None);
    if result == 0 {
        c_exit(2);
    }

    // Build the BDDs for the nodes of the second network if requested.
    if option.verify == TRUE || option.second == TRUE || option.clip > 0.0 || option.dontcares == TRUE {
        let nodesave = option.node.take();
        let n2 = net2.as_mut().expect("second network was read");
        let result = ntr_build_dds(n2, dd, &option, Some(&net1));
        option.node = nodesave;
        if result == 0 {
            c_exit(2);
        }
    }

    if option.no_build == TRUE {
        bnet_free_network(net1);
        if let Some(n2) = net2 {
            bnet_free_network(n2);
        }
        c_exit(0);
    }
    if option.loc_glob != BNET_LOCAL_DD {
        // Print the order before the final reordering.
        printf!("Order before final reordering\n");
        let result = bnet_print_order(&net1, dd);
        if result == 0 {
            c_exit(2);
        }
    }

    // Perform final reordering
    if option.zddtest == FALSE {
        let result = reorder(&net1, dd, &option);
        if result == 0 {
            c_exit(2);
        }

        // Print final order.
        if (option.reordering != CUDD_REORDER_NONE || option.ga_on_off != 0)
            && option.loc_glob != BNET_LOCAL_DD
        {
            printf!("New order\n");
            let result = bnet_print_order(&net1, dd);
            if result == 0 {
                c_exit(2);
            }
        }

        // Print the re-encoded inputs.
        if pr >= 1 && reencoded == 1 {
            let names = net1.inputs[..net1.npis as usize]
                .iter()
                .chain(net1.latches.iter().map(|l| &l[1]));
            for name in names {
                let node = match net1.lookup(name) {
                    Some(n) => n,
                    None => c_exit(2),
                };
                printf!("{} ", net1.nodes[node].name);
                let size = dd.read_size();
                dd.print_debug(net1.nodes[node].dd, size, pr);
            }
            if pr >= 3 {
                let result = dd.print_linear();
                if result == 0 {
                    c_exit(2);
                }
            }
        }
    }

    // Verify (combinational) equivalence.
    if option.verify == TRUE {
        let n2 = net2.as_mut().expect("second network was read");
        let result = ntr_verify_equivalence(dd, &mut net1, n2, &option);
        if result == 0 {
            printf!("Verification abnormally terminated\n");
            c_exit(2);
        } else if result == -1 {
            printf!("Combinational verification failed\n");
        } else {
            printf!("Verification succeeded\n");
        }
    }

    // Traverse if requested and if the circuit is sequential.
    let result = ntr_trav(dd, &mut net1, &option);
    if result == 0 {
        c_exit(2);
    }

    // Traverse with trasitive closure.
    let result = ntr_closure_trav(dd, &mut net1, &option);
    if result == 0 {
        c_exit(2);
    }

    // Compute outer envelope if requested and if the circuit is sequential.
    if option.envelope == TRUE && net1.nlatches > 0 {
        let t = match ntr_build_tr(dd, &net1, &option, option.image) {
            Some(t) => t,
            None => c_exit(2),
        };
        let result = ntr_envelope(dd, &t, None, &option);
        if result == 0 {
            c_exit(2);
        }
        ntr_free_tr(dd, t);
    }

    // Compute SCCs if requested and if the circuit is sequential.
    let result = ntr_scc(dd, &mut net1, &option);
    if result == 0 {
        c_exit(2);
    }

    // Test Constrain Decomposition.
    if option.partition == TRUE && net1.nlatches > 0 {
        let t = match ntr_build_tr(dd, &net1, &option, NTR_IMAGE_MONO) {
            Some(t) => t,
            None => c_exit(2),
        };
        let decomp = match dd.bdd_constrain_decomp(t.part[0]) {
            Some(d) => d,
            None => c_exit(2),
        };
        let size = dd.read_size() as usize;
        let sharing_size = dd.sharing_size(&decomp[..size]);
        printf!("Decomposition Size: {} components {} nodes\n", dd.read_size(), sharing_size);
        let mut product = dd.read_one();
        dd.ref_(product);
        for &d in decomp.iter().take(size) {
            let intermediate = match dd.bdd_and(product, d) {
                Some(i) => i,
                None => c_exit(2),
            };
            dd.ref_(intermediate);
            dd.iter_deref_bdd(product);
            product = intermediate;
        }
        if product != t.part[0] {
            c_exit(2);
        }
        dd.iter_deref_bdd(product);
        for &d in decomp.iter().take(size) {
            dd.iter_deref_bdd(d);
        }
        ntr_free_tr(dd, t);
    }

    // Test char-to-vect conversion.
    let result = ntr_test_char_to_vect(dd, &mut net1, &option);
    if result == 0 {
        c_exit(2);
    }

    // Test extraction of two-literal clauses.
    let result = ntr_test_two_literal_clauses(dd, &mut net1, &option);
    if result == 0 {
        c_exit(2);
    }

    // Test BDD minimization functions.
    let result = ntr_test_minimization(dd, &mut net1, net2.as_mut(), &option);
    if result == 0 {
        c_exit(2);
    }

    // Test density-related functions.
    let result = ntr_test_density(dd, &mut net1, &option);
    if result == 0 {
        c_exit(2);
    }

    // Test decomposition functions.
    let result = ntr_test_decomp(dd, &mut net1, &option);
    if result == 0 {
        c_exit(2);
    }

    // Test cofactor estimation functions.
    let result = ntr_test_cofactor_estimate(dd, &mut net1, &option);
    if result == 0 {
        c_exit(2);
    }

    // Test BDD clipping functions.
    let result = ntr_test_clipping(dd, &mut net1, net2.as_mut(), &option);
    if result == 0 {
        c_exit(2);
    }

    // Test BDD equivalence and containment under DC functions.
    let result = ntr_test_equiv_and_contain(dd, &mut net1, net2.as_mut(), &option);
    if result == 0 {
        c_exit(2);
    }

    // Test BDD Cudd_bddClosestCube.
    let result = ntr_test_closest_cube(dd, &mut net1, &option);
    if result == 0 {
        c_exit(2);
    }

    // Test ZDDs if requested.
    if option.state_only == FALSE && option.zddtest == TRUE {
        let result = ntr_test_zdd(dd, &mut net1, &option);
        if result == 0 {
            printf!("ZDD test failed.\n");
        }
        let result = ntr_test_isop(dd, &mut net1, &option);
        if result == 0 {
            printf!("ISOP test failed.\n");
        }
    }

    // Compute maximum flow if requested and if the circuit is sequential.
    if option.maxflow == TRUE && net1.nlatches > 0 {
        let result = ntr_maxflow(dd, &mut net1, &option);
        if result == 0 {
            printf!("Maxflow computation failed.\n");
        }
    }

    // Compute shortest paths if requested and if the circuit is sequential.
    if option.short_path != NTR_SHORT_NONE && net1.nlatches > 0 {
        let result = ntr_shortest_paths(dd, &mut net1, &option);
        if result == 0 {
            printf!("Shortest paths computation failed.\n");
        }
    }

    // Compute output signatures if so requested.
    if option.signatures != 0 {
        printf!("Positive cofactor measures\n");
        for i in 0..net1.noutputs as usize {
            let node = match net1.lookup(&net1.outputs[i]) {
                Some(n) => n,
                None => c_exit(2),
            };
            let f = net1.nodes[node].dd;
            match f.and_then(|f| dd.cof_minterm(f)) {
                Some(signatures) => {
                    printf!("{}:\n", net1.nodes[node].name);
                    for j in 0..dd.read_size() as usize {
                        if j % 5 == 0 && i != 0 {
                            printf!("\n");
                        }
                        let g = ::cudd::util::cfmt::fmt_g(signatures[j], 4, true, false);
                        printf!("{:5}: {:<8} ", j, g);
                    }
                    printf!("\n");
                }
                None => {
                    printf!("Signature computation failed.\n");
                }
            }
        }
    }

    // Dump BDDs if so requested.
    if option.bdddump != 0
        && option.second == FALSE
        && option.density == FALSE
        && option.decomp == FALSE
        && option.cofest == FALSE
        && option.clip < 0.0
        && option.scc == FALSE
    {
        let dumpfile = option.dumpfile.clone().unwrap_or_default();
        printf!("Dumping BDDs to {}\n", dumpfile);
        let result = if let Some(nodename) = option.node.as_deref() {
            let node = match net1.lookup(nodename) {
                Some(n) => n,
                None => c_exit(2),
            };
            match net1.nodes[node].dd {
                Some(f) => {
                    let name = net1.nodes[node].name.clone();
                    bnet_bdd_array_dump(dd, &net1, &dumpfile, &[f], &[&name], option.dump_fmt)
                }
                None => 0,
            }
        } else {
            bnet_bdd_dump(dd, &net1, &dumpfile, option.dump_fmt, reencoded)
        };
        if result != 1 {
            printf!("BDD dump failed.\n");
        }
    }

    // Print stats and clean up.
    if pr >= 0 {
        let result = dd.print_info(&mut std::io::stdout());
        if result != 1 {
            printf!("Cudd_PrintInfo failed.\n");
        }
    }

    printf!("Final size: {}\n", dd.read_node_count());

    // Dispose of node BDDs.
    dispose_node_bdds(dd, &mut net1);
    // Dispose of network.
    bnet_free_network(net1);
    // Do the same cleanup for the second network if it was created.
    if option.verify == TRUE || option.second == TRUE || option.clip > 0.0 || option.dontcares == TRUE {
        let mut n2 = net2.take().expect("second network was read");
        dispose_node_bdds(dd, &mut n2);
        bnet_free_network(n2);
    }

    // Check reference counts: At this point we should have dereferenced
    // everything we had, except in the case of re-encoding.
    let ok;
    if reencoded == CUDD_FALSE {
        let exitval = dd.check_zero_ref();
        ok = i32::from(exitval != 0); // ok == 0 means O.K.
        if exitval != 0 {
            fflush_stdout();
            eprintf!("{} non-zero DD reference counts after dereferencing\n", exitval);
        }
    } else {
        ok = 0;
    }

    // Cudd_Quit
    let _ = dd;

    if pr >= 0 {
        let elapsed = util_cpu_time() - option.initial_time;
        printf!("total time = {}\n", util_print_time(elapsed.max(0) as u64));
    }
    if pr >= 0 {
        let _ = util_print_cpu_stats(&mut std::io::stdout());
    }

    ok
}

/// Dereferences the BDDs of the nodes of a network that are neither primary
/// inputs nor present state variables.
fn dispose_node_bdds(dd: &mut DdManager, net: &mut BnetNetwork) {
    for node in &mut net.nodes {
        if let Some(f) = node.dd {
            if node.type_ != BNET_INPUT_NODE && node.type_ != BNET_PRESENT_STATE_NODE {
                dd.iter_deref_bdd(f);
                node.dd = None;
            }
        }
    }
}

/*---------------------------------------------------------------------------*/
/* Definition of static functions                                            */
/*---------------------------------------------------------------------------*/

/// Port of `mainInit`: allocates the option structure and initializes it.
fn main_init() -> NtrOptions {
    NtrOptions {
        initial_time: util_cpu_time(),
        verify: FALSE,
        second: FALSE,
        file1: None,
        file2: None,
        traverse: FALSE,
        depend: FALSE,
        image: NTR_IMAGE_MONO,
        image_clip: 1.0,
        approx: NTR_UNDER_APPROX,
        threshold: -1,
        from: NTR_FROM_NEW,
        groupnsps: NTR_GROUP_NONE,
        closure: FALSE,
        closure_clip: 1.0,
        envelope: FALSE,
        scc: FALSE,
        maxflow: FALSE,
        short_path: NTR_SHORT_NONE,
        selective_trace: FALSE,
        zddtest: FALSE,
        printcover: FALSE,
        sinkfile: None,
        partition: FALSE,
        char2vect: FALSE,
        density: FALSE,
        quality: 1.0,
        decomp: FALSE,
        cofest: FALSE,
        clip: -1.0,
        dontcares: FALSE,
        closest_cube: FALSE,
        clauses: FALSE,
        no_build: FALSE,
        state_only: FALSE,
        node: None,
        loc_glob: BNET_GLOBAL_DD,
        progress: FALSE,
        cache_size: 32768,
        max_memory: 0,   // set automatically
        max_mem_hard: 0, // don't set
        max_live: !0u32, // very large number
        slots: CUDD_UNIQUE_SLOTS as i32,
        ordering: PI_PS_FROM_FILE,
        order_pi_ps: None,
        reordering: CUDD_REORDER_NONE,
        auto_method: CUDD_REORDER_SIFT,
        auto_dyn: 0,
        treefile: None,
        first_reorder: DD_FIRST_REORDER,
        count_dead: FALSE,
        max_growth: 20,
        groupcheck: CUDD_GROUP_CHECK7,
        arcviolation: 10,
        symmviolation: 10,
        recomb: DD_DEFAULT_RECOMB,
        nodrop: TRUE,
        signatures: FALSE,
        verb: 0,
        ga_on_off: 0,
        population_size: 0, // use default
        number_xovers: 0,   // use default
        bdddump: FALSE,
        dump_fmt: 0, // dot
        dumpfile: None,
        store: -1, // do not store
        storefile: None,
        load: FALSE,
        loadfile: None,
        seed: 1,
    }
}

/// Maps a reordering method name of the command line to its value.
fn reordering_method(name: &str) -> Option<CuddReorderingType> {
    Some(match name {
        "none" => CUDD_REORDER_NONE,
        "random" => CUDD_REORDER_RANDOM,
        "bernard" | "pivot" => CUDD_REORDER_RANDOM_PIVOT,
        "sifting" => CUDD_REORDER_SIFT,
        "converge" => CUDD_REORDER_SIFT_CONVERGE,
        "symm" => CUDD_REORDER_SYMM_SIFT,
        "cosymm" => CUDD_REORDER_SYMM_SIFT_CONV,
        "tree" | "group" => CUDD_REORDER_GROUP_SIFT,
        "cotree" | "cogroup" => CUDD_REORDER_GROUP_SIFT_CONV,
        "win2" => CUDD_REORDER_WINDOW2,
        "win3" => CUDD_REORDER_WINDOW3,
        "win4" => CUDD_REORDER_WINDOW4,
        "win2conv" => CUDD_REORDER_WINDOW2_CONV,
        "win3conv" => CUDD_REORDER_WINDOW3_CONV,
        "win4conv" => CUDD_REORDER_WINDOW4_CONV,
        "annealing" => CUDD_REORDER_ANNEALING,
        "genetic" => CUDD_REORDER_GENETIC,
        "linear" => CUDD_REORDER_LINEAR,
        "linconv" => CUDD_REORDER_LINEAR_CONVERGE,
        "exact" => CUDD_REORDER_EXACT,
        _ => return None,
    })
}

/// Port of `ntrReadOptions`: reads the command line options.
///
/// Scans the command line one argument at a time and performs a switch on
/// each argument it hits. Some arguments also read in the following arg
/// from the list. Gives a usage message and exits if any unrecognized args
/// are found.
///
/// Where C would dereference the `NULL` that follows the last argument (an
/// option that needs a value given last), this reports the usage error
/// `option: (null) is not defined`.
fn ntr_read_options(argv: Vec<String>, option: &mut NtrOptions) {
    let mut argv = argv;

    // `goto usage` is `return Err(i)`.
    let parsed = (|| -> Result<(), usize> {
        if argv.len() < 2 {
            return Err(0);
        }
        if argv[1] == "-f" {
            argv = ntr_read_options_file(argv.get(2).map(String::as_str), &argv[0]);
        }
        let argc = argv.len();
        let mut i: usize = 1;
        while i < argc {
            let arg = argv[i].clone();
            // The value of an option, `argv[++i]`.
            macro_rules! next {
                () => {{
                    i += 1;
                    match argv.get(i) {
                        Some(v) => v.clone(),
                        None => return Err(i),
                    }
                }};
            }
            if !arg.starts_with('-') {
                if option.file1.is_none() {
                    option.file1 = Some(arg);
                } else {
                    return Err(i);
                }
            } else if arg == "-second" {
                option.file2 = Some(next!());
                option.second = TRUE;
            } else if arg == "-verify" {
                option.file2 = Some(next!());
                option.verify = TRUE;
            } else if arg == "-trav" {
                option.traverse = TRUE;
            } else if arg == "-depend" {
                option.traverse = TRUE;
                option.depend = TRUE;
            } else if arg == "-image" {
                option.image = match next!().as_str() {
                    "part" => NTR_IMAGE_PART,
                    "clip" => NTR_IMAGE_CLIP,
                    "depend" => NTR_IMAGE_DEPEND,
                    "mono" => NTR_IMAGE_MONO,
                    _ => return Err(i),
                };
            } else if arg == "-depth" {
                option.image_clip = atof(&next!());
            } else if arg == "-cdepth" {
                option.closure_clip = atof(&next!());
            } else if arg == "-approx" {
                option.approx = match next!().as_str() {
                    "under" => NTR_UNDER_APPROX,
                    "over" => NTR_OVER_APPROX,
                    _ => return Err(i),
                };
            } else if arg == "-threshold" {
                option.threshold = atoi(&next!());
            } else if arg == "-from" {
                option.from = match next!().as_str() {
                    "new" => NTR_FROM_NEW,
                    "reached" => NTR_FROM_REACHED,
                    "restrict" => NTR_FROM_RESTRICT,
                    "compact" => NTR_FROM_COMPACT,
                    "squeeze" => NTR_FROM_SQUEEZE,
                    "subset" => NTR_FROM_UNDERAPPROX,
                    "superset" => NTR_FROM_OVERAPPROX,
                    _ => return Err(i),
                };
            } else if arg == "-groupnsps" {
                option.groupnsps = match next!().as_str() {
                    "none" => NTR_GROUP_NONE,
                    "default" => NTR_GROUP_DEFAULT,
                    "fixed" => NTR_GROUP_FIXED,
                    _ => return Err(i),
                };
            } else if arg == "-closure" {
                option.closure = TRUE;
            } else if arg == "-envelope" {
                option.envelope = TRUE;
            } else if arg == "-scc" {
                option.scc = TRUE;
            } else if arg == "-maxflow" {
                option.maxflow = TRUE;
            } else if arg == "-shortpaths" {
                option.short_path = match next!().as_str() {
                    "none" => NTR_SHORT_NONE,
                    "bellman" => NTR_SHORT_BELLMAN,
                    "floyd" => NTR_SHORT_FLOYD,
                    "square" => NTR_SHORT_SQUARE,
                    _ => return Err(i),
                };
            } else if arg == "-selective" {
                option.selective_trace = TRUE;
            } else if arg == "-zdd" {
                option.zddtest = TRUE;
            } else if arg == "-cover" {
                option.zddtest = TRUE;
                option.printcover = TRUE;
            } else if arg == "-sink" {
                let v = next!();
                option.maxflow = TRUE;
                option.sinkfile = Some(v);
            } else if arg == "-part" {
                option.partition = TRUE;
            } else if arg == "-char2vect" {
                option.char2vect = TRUE;
            } else if arg == "-density" {
                option.density = TRUE;
            } else if arg == "-quality" {
                option.quality = atof(&next!());
            } else if arg == "-decomp" {
                option.decomp = TRUE;
            } else if arg == "-cofest" {
                option.cofest = TRUE;
            } else if arg == "-clip" {
                option.clip = atof(&next!());
                option.file2 = Some(next!());
            } else if arg == "-dctest" {
                option.dontcares = TRUE;
                option.file2 = Some(next!());
            } else if arg == "-closest" {
                option.closest_cube = TRUE;
            } else if arg == "-clauses" {
                option.clauses = TRUE;
            } else if arg == "-nobuild" {
                option.no_build = TRUE;
                option.reordering = CUDD_REORDER_NONE;
            } else if arg == "-delta" {
                option.state_only = TRUE;
            } else if arg == "-node" {
                option.node = Some(next!());
            } else if arg == "-local" {
                option.loc_glob = BNET_LOCAL_DD;
            } else if arg == "-progress" {
                option.progress = TRUE;
            } else if arg == "-cache" {
                option.cache_size = atoi(&next!());
            } else if arg == "-maxmem" {
                // int arithmetic, then conversion to size_t (as in C).
                option.max_memory = 1048576i32.wrapping_mul(atoi(&next!())) as isize as usize;
            } else if arg == "-memhard" {
                option.max_mem_hard = 1048576i32.wrapping_mul(atoi(&next!())) as isize as usize;
            } else if arg == "-maxlive" {
                option.max_live = atoi(&next!()) as u32;
            } else if arg == "-slots" {
                option.slots = atoi(&next!());
            } else if arg == "-ordering" {
                option.ordering = match next!().as_str() {
                    "dfs" => PI_PS_DFS,
                    "hw" => PI_PS_FROM_FILE,
                    _ => return Err(i),
                };
            } else if arg == "-order" {
                let v = next!();
                option.ordering = PI_PS_GIVEN;
                option.order_pi_ps = Some(v);
            } else if arg == "-reordering" {
                option.reordering = reordering_method(&next!()).ok_or(i)?;
            } else if arg == "-autodyn" {
                option.auto_dyn = 3;
            } else if arg == "-autodynB" {
                option.auto_dyn |= 1;
            } else if arg == "-autodynZ" {
                option.auto_dyn |= 2;
            } else if arg == "-automethod" {
                option.auto_method = reordering_method(&next!()).ok_or(i)?;
            } else if arg == "-tree" {
                option.treefile = Some(next!());
            } else if arg == "-first" {
                option.first_reorder = atoi(&next!());
            } else if arg == "-countdead" {
                option.count_dead = TRUE;
            } else if arg == "-growth" {
                option.max_growth = atoi(&next!());
            } else if arg == "-groupcheck" {
                option.groupcheck = match next!().as_str() {
                    "check" => CUDD_GROUP_CHECK,
                    "nocheck" => CUDD_NO_CHECK,
                    "check2" => CUDD_GROUP_CHECK2,
                    "check3" => CUDD_GROUP_CHECK3,
                    "check4" => CUDD_GROUP_CHECK4,
                    "check5" => CUDD_GROUP_CHECK5,
                    "check6" => CUDD_GROUP_CHECK6,
                    "check7" => CUDD_GROUP_CHECK7,
                    "check8" => CUDD_GROUP_CHECK8,
                    "check9" => CUDD_GROUP_CHECK9,
                    _ => return Err(i),
                };
            } else if arg == "-arcviolation" {
                option.arcviolation = atoi(&next!());
            } else if arg == "-symmviolation" {
                option.symmviolation = atoi(&next!());
            } else if arg == "-recomb" {
                option.recomb = atoi(&next!());
            } else if arg == "-drop" {
                option.nodrop = FALSE;
            } else if arg == "-sign" {
                option.signatures = TRUE;
            } else if arg == "-genetic" {
                option.ga_on_off = 1;
            } else if arg == "-genepop" {
                option.ga_on_off = 1;
                option.population_size = atoi(&next!());
            } else if arg == "-genexover" {
                option.ga_on_off = 1;
                option.number_xovers = atoi(&next!());
            } else if arg == "-seed" {
                option.seed = atoi(&next!());
            } else if arg == "-dumpfile" {
                let v = next!();
                option.bdddump = TRUE;
                option.dumpfile = Some(v);
            } else if arg == "-dumpblif" {
                option.dump_fmt = 1; // blif
            } else if arg == "-dumpdaVinci" {
                option.dump_fmt = 2; // daVinci
            } else if arg == "-dumpddcal" {
                option.dump_fmt = 3; // DDcal
            } else if arg == "-dumpfact" {
                option.dump_fmt = 4; // factored form
            } else if arg == "-dumpmv" {
                option.dump_fmt = 5; // blif-MV
            } else if arg == "-store" {
                option.store = atoi(&next!());
            } else if arg == "-storefile" {
                option.storefile = Some(next!());
            } else if arg == "-loadfile" {
                let v = next!();
                option.load = 1;
                option.loadfile = Some(v);
            } else if arg == "-p" {
                option.verb = atoi(&next!());
            } else {
                return Err(i);
            }
            i += 1;
        }
        Ok(())
    })();

    if let Err(i) = parsed {
        // usage: convenient goto
        printf!("Usage: please read man page\n");
        if i == 0 {
            printf!("too few arguments\n");
        } else {
            printf!(
                "option: {} is not defined\n",
                argv.get(i).map(String::as_str).unwrap_or("(null)")
            );
        }
        c_exit(-1);
    }

    if option.store >= 0 && option.storefile.is_none() {
        printf!("-storefile mandatory with -store\n");
        c_exit(-1);
    }

    if option.verb >= 0 {
        printf!("# {}\n", NTR_VERSION);
        // echo command line and arguments
        printf!("#");
        for a in &argv {
            printf!(" {}", a);
        }
        printf!("\n");
        printf!("# CUDD Version ");
        ::cudd::cudd::util::print_version(&mut std::io::stdout());
        fflush_stdout();
    }
}

/// Port of `ntrReadOptionsFile`: reads the program options from a file.
///
/// Reads the first line of the options file (see [`read_line`]) and splits
/// it at spaces; each piece is an option. Returns the new argument vector.
/// C leaves `argv[0]` of the new vector uninitialized; here it is the
/// program name.
fn ntr_read_options_file(name: Option<&str>, argv0: &str) -> Vec<String> {
    let fp = name.and_then(|n| File::open(n).ok());
    let mut fp = match fp {
        Some(f) => BufReader::new(f),
        None => {
            eprintf!("Error: can not find cmd file {}\n", name.unwrap_or("(null)"));
            c_exit(-1);
        }
    };

    let mut slot = vec![argv0.to_string()];
    // C dereferences the NULL returned at end of file; treat it as an empty
    // line.
    let line = read_line(&mut fp).unwrap_or_default();
    if line.is_empty() {
        // The do-while loop of C records the empty string as one option.
        slot.push(String::new());
    } else {
        slot.extend(line.split(' ').filter(|s| !s.is_empty()).map(str::to_string));
    }
    slot
}

/// Port of `readLine`: reads a line from the option file.
///
/// Leading spaces are skipped; a backslash discards the rest of its line and
/// continues the option line on the next line. Returns `None` at end of file
/// before any character.
fn read_line(fp: &mut dyn BufRead) -> Option<String> {
    let mut getc = || -> Option<u8> {
        let mut b = [0u8; 1];
        match fp.read(&mut b) {
            Ok(1) => Some(b[0]),
            _ => None,
        }
    };
    let mut buffer: Vec<u8> = Vec::new();

    // Strip white space from beginning of line.
    let mut c;
    loop {
        c = getc();
        match c {
            None => return None,
            Some(b'\n') => return Some(String::new()), // got a blank line
            Some(b' ') => continue,
            Some(_) => break,
        }
    }
    loop {
        if c == Some(b'\\') {
            // if we have a continuation character, scan to end of line
            loop {
                c = getc();
                if c == Some(b'\n') || c.is_none() {
                    break;
                }
            }
            if c.is_some() {
                buffer.push(b' ');
            } else {
                return Some(String::from_utf8_lossy(&buffer).into_owned());
            }
            c = getc();
        } else {
            buffer.push(c.unwrap_or(0));
            c = getc();
        }
        if c == Some(b'\n') || c.is_none() {
            break;
        }
    }
    Some(String::from_utf8_lossy(&buffer).into_owned())
}

/// Port of `open_file`: opens a file, or fails with an error message and
/// exits. Allows '-' as a synonym for standard input.
///
/// C passes a `NULL` file name (no network given) to `strcmp` and crashes;
/// this reports the missing file name and exits with status 1.
fn open_file(filename: Option<&str>) -> Box<dyn BufRead> {
    let filename = match filename {
        Some(f) => f,
        None => {
            eprintf!("(null): no network file given\n");
            c_exit(1);
        }
    };
    if filename == "-" {
        Box::new(BufReader::new(std::io::stdin()))
    } else {
        match File::open(filename) {
            Ok(f) => Box::new(BufReader::new(f)),
            Err(e) => {
                // perror(filename): no prefix for an empty string.
                if filename.is_empty() {
                    eprintf!("{}\n", cio_error_text(&e));
                } else {
                    eprintf!("{}: {}\n", filename, cio_error_text(&e));
                }
                c_exit(1);
            }
        }
    }
}

/// The text `perror` prints for an I/O error (strerror without Rust's
/// "(os error N)" suffix).
fn cio_error_text(e: &std::io::Error) -> String {
    let s = e.to_string();
    match s.find(" (os error") {
        Some(p) => s[..p].to_string(),
        None => s,
    }
}

/// Port of `reorder`: explicitly applies reordering to the DDs. Returns 1 if
/// successful; 0 otherwise.
fn reorder(net: &BnetNetwork, dd: &mut DdManager, option: &NtrOptions) -> i32 {
    printf!("Number of inputs = {}\n", net.ninputs);

    // Perform the final reordering
    if option.reordering != CUDD_REORDER_NONE {
        dd.set_sift_max_var(1000000);
        dd.set_sift_max_swap(1000000000);
        let result = dd.reduce_heap(option.reordering, 1);
        if result == 0 {
            return 0;
        }

        // Print symmetry stats if pertinent
        if dd.read_tree().is_none()
            && (option.reordering == CUDD_REORDER_SYMM_SIFT
                || option.reordering == CUDD_REORDER_SYMM_SIFT_CONV)
        {
            let size = dd.read_size();
            dd.symm_profile(0, size - 1);
        }
    }

    if option.ga_on_off != 0 {
        let result = dd.reduce_heap(CUDD_REORDER_GENETIC, 1);
        if result == 0 {
            printf!("Something went wrong in cuddGa\n");
            return 0;
        }
    }

    1
}

/// Port of `startCudd`: starts the CUDD manager with the desired options.
///
/// Starts with 0 variables, because Ntr_buildDDs will create new variables
/// rather than using whatever already exists.
fn start_cudd(option: &NtrOptions, nvars: i32) -> Option<DdManager> {
    let mut dd = DdManager::init(
        0,
        0,
        option.slots as u32,
        option.cache_size as u32,
        option.max_memory,
    )?;

    dd.srandom(option.seed);
    if option.max_mem_hard != 0 {
        dd.set_max_memory(option.max_mem_hard);
    }
    dd.set_max_live(option.max_live);
    dd.set_groupcheck(option.groupcheck);
    if option.auto_dyn & 1 != 0 {
        dd.autodyn_enable(option.auto_method);
    }
    dd.set_next_reordering(option.first_reorder as u32);
    if option.count_dead == FALSE {
        dd.turn_off_count_dead();
    } else {
        dd.turn_on_count_dead();
    }
    dd.set_max_growth(1.0 + (option.max_growth as f32 as f64 / 100.0));
    dd.set_recomb(option.recomb);
    dd.set_arcviolation(option.arcviolation);
    dd.set_symmviolation(option.symmviolation);
    dd.set_population_size(option.population_size);
    dd.set_number_xovers(option.number_xovers);
    let result = ntr_read_tree(&mut dd, option.treefile.as_deref(), nvars);
    if result == 0 {
        return None;
    }
    let result = dd.enable_reordering_reporting();
    if result == 0 {
        eprintf!("Error reported by Cudd_EnableReorderingReporting\n");
        return None;
    }

    Some(dd)
}

/// Port of `ntrReadTree`: reads the variable group tree from a file.
/// Returns 1 if successful; 0 otherwise.
fn ntr_read_tree(dd: &mut DdManager, treefile: Option<&str>, nvars: i32) -> i32 {
    let treefile = match treefile {
        Some(t) => t,
        None => return 1,
    };
    let mut fp = match File::open(treefile) {
        Ok(f) => f,
        Err(_) => {
            eprintf!("Unable to open {}\n", treefile);
            return 0;
        }
    };
    // The tree must live in the manager's arena (see CORE_API.md).
    let n = dd.read_size().max(nvars);
    let group = match dd.mtr_mut().read_groups(&mut fp, n) {
        Some(r) => r,
        None => return 0,
    };
    dd.set_tree(Some(group));
    1
}
