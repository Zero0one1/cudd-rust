//! Port of `nanotrav/ntrZddTest.c`: ZDD test functions.

use cudd::{DdManager, DdNode, CUDD_REORDER_NONE, CUDD_REORDER_SAME, CUDD_REORDER_SYMM_SIFT, CUDD_REORDER_SYMM_SIFT_CONV};

use crate::bnet::*;
use crate::ntr_h::*;
use crate::pending::Pending;
use crate::{eprintf, printf};

/// Port of `Ntr_testZDD`: tests ZDDs. Returns 1 if successful; 0
/// otherwise. Creates ZDD variables in the manager.
#[doc(alias = "Ntr_testZDD")]
pub fn ntr_test_zdd(dd: &mut DdManager, net: &mut BnetNetwork, option: &NtrOptions) -> i32 {
    let pr = option.verb;
    // Array of converted outputs (C leaves failed conversions as NULL).
    let mut zdd: Vec<Option<DdNode>> = Vec::with_capacity(net.noutputs as usize);

    // Build an array of ZDDs for the output functions or for the specified
    // node.
    dd.autodyn_disable();
    dd.autodyn_disable_zdd();
    let result = dd.zdd_vars_from_bdd_vars(1);
    if result == 0 {
        return 0;
    }
    let names: Vec<String> = match option.node.as_deref() {
        None => net.outputs[..net.noutputs as usize].to_vec(),
        Some(n) => vec![n.to_string()],
    };
    for name in &names {
        let node = match net.lookup(name) {
            Some(n) => n,
            None => return 0,
        };
        let z = net.nodes[node].dd.and_then(|f| dd.zdd_port_from_bdd(f));
        zdd.push(z);
        match z {
            Some(z) => {
                dd.ref_(z);
                printf!("{}", net.nodes[node].name);
                let size = dd.read_zdd_size();
                if dd.zdd_print_debug(z, size, pr) == 0 {
                    return 0;
                }
            }
            None => {
                printf!("Conversion to ZDD failed.\n");
            }
        }
    }
    let nz = zdd.len();

    if option.auto_dyn & 1 != 0 {
        dd.autodyn_enable(CUDD_REORDER_SAME);
    }
    if option.auto_dyn & 2 != 0 {
        dd.autodyn_enable_zdd(CUDD_REORDER_SAME);
    }

    // Convert the ZDDs back to BDDs and check identity.
    for (i, z) in zdd.iter().enumerate() {
        // (C passes a NULL ZDD on to Cudd_zddPortToBdd.)
        let check_bdd = z.and_then(|z| dd.zdd_port_to_bdd(z));
        match check_bdd {
            Some(check_bdd) => {
                dd.ref_(check_bdd);
                let node = match net.lookup(&names[i]) {
                    Some(n) => n,
                    None => return 0,
                };
                if Some(check_bdd) != net.nodes[node].dd {
                    printf!("Equivalence failed at node {}", net.nodes[node].name);
                    let size = dd.read_zdd_size();
                    if dd.print_debug(Some(check_bdd), size, pr) == 0 {
                        return 0;
                    }
                }
                dd.recursive_deref(check_bdd);
            }
            None => {
                printf!("Conversion to BDD failed.\n");
            }
        }
    }

    // Play with the ZDDs a little.
    if nz > 2 {
        let (z0, z1, z2) = match (zdd[0], zdd[1], zdd[2]) {
            (Some(a), Some(b), Some(c)) => (a, b, c),
            _ => return 0, // C would pass NULL to Cudd_zddIte
        };
        let f = match dd.zdd_ite(z0, z1, z2) {
            Some(f) => f,
            None => return 0,
        };
        dd.ref_(f);
        let g1 = match dd.zdd_intersect(z0, z1) {
            Some(g) => g,
            None => {
                dd.recursive_deref_zdd(f);
                return 0;
            }
        };
        dd.ref_(g1);
        let g2 = match dd.zdd_diff(z2, z0) {
            Some(g) => g,
            None => {
                dd.recursive_deref_zdd(f);
                dd.recursive_deref_zdd(g1);
                return 0;
            }
        };
        dd.ref_(g2);
        let g = match dd.zdd_union(g1, g2) {
            Some(g) => g,
            None => {
                dd.recursive_deref_zdd(f);
                dd.recursive_deref_zdd(g1);
                dd.recursive_deref_zdd(g2);
                return 0;
            }
        };
        dd.ref_(g);
        dd.recursive_deref_zdd(g1);
        dd.recursive_deref_zdd(g2);
        if g != f {
            eprintf!("f != g!\n");
        }
        dd.recursive_deref_zdd(g);
        dd.recursive_deref_zdd(f);
    }

    // Perform ZDD reordering.
    let result = reorder_zdd(net, dd, option);
    if result == 0 {
        eprintf!("Error during ZDD reordering\n");
        return 0;
    }

    // Print final ZDD order.
    let nvars = dd.read_zdd_size() as usize;
    let mut level_names: Vec<Option<String>> = vec![None; nvars];
    if option.reordering != CUDD_REORDER_NONE {
        let all: Vec<String> = net.inputs[..net.npis as usize]
            .iter()
            .chain(net.latches.iter().map(|l| &l[1]))
            .cloned()
            .collect();
        for name in &all {
            let node = match net.lookup(name) {
                Some(n) => n,
                None => return 0,
            };
            let level = dd.read_perm_zdd(net.nodes[node].var);
            level_names[level as usize] = Some(net.nodes[node].name.clone());
        }
        printf!("New order\n");
        let mut j = 0;
        for name in level_names.iter().flatten() {
            if j % 8 == 0 && j != 0 {
                printf!("\n");
            }
            printf!("{} ", name);
            j += 1;
        }
        printf!("\n");
    }

    // Dispose of ZDDs.
    for z in zdd.into_iter().flatten() {
        dd.recursive_deref_zdd(z);
    }
    1
}

/// Prints the paths of a ZDD cover with the path iterator, then the cover
/// itself (the `option->printcover` block of `Ntr_testISOP`). Returns false
/// where C returns 0.
fn print_cover_paths(dd: &mut DdManager, z: DdNode) -> bool {
    printf!("Testing iterator on ZDD paths:\n");
    // Cudd_zddForeachPath(dd, z, gen, path)
    let mut gen = match dd.zdd_first_path(z) {
        Some(g) => g,
        None => return false,
    };
    loop {
        if gen.is_gen_empty() != 0 {
            dd.gen_free(gen);
            break;
        }
        // (C prints a NULL string as "(null)".)
        let s = dd.zdd_cover_path_to_string(gen.cube());
        printf!("{} 1\n", s.as_deref().unwrap_or("(null)"));
        let _ = dd.zdd_next_path(&mut gen);
    }
    printf!("\n");
    dd.zdd_print_cover(z) != 0
}

/// Port of `Ntr_testISOP`: builds ZDD covers. Returns 1 if successful; 0
/// otherwise. Creates ZDD variables in the manager.
#[doc(alias = "Ntr_testISOP")]
pub fn ntr_test_isop(dd: &mut DdManager, net: &mut BnetNetwork, option: &NtrOptions) -> i32 {
    let pr = option.verb;
    let mut zdd: Vec<DdNode> = Vec::with_capacity(net.noutputs as usize);

    // Build an array of ZDDs for the output functions or the specified node.
    dd.zdd_realign_enable();
    dd.autodyn_disable_zdd();
    let result = dd.zdd_vars_from_bdd_vars(2);
    if result == 0 {
        return 0;
    }
    let names: Vec<String> = match option.node.as_deref() {
        None => net.outputs[..net.noutputs as usize].to_vec(),
        Some(n) => vec![n.to_string()],
    };
    for name in &names {
        let node = match net.lookup(name) {
            Some(n) => n,
            None => return 0,
        };
        let f = match net.nodes[node].dd {
            Some(f) => f,
            None => return 0,
        };
        // Cudd_zddIsop(dd, L, U, &zdd_I): the cover is an out-parameter.
        let (bdd, zi) = match dd.zdd_isop(f, f) {
            Some((b, z)) => (b, Some(z)),
            None => return 0,
        };
        if bdd != f {
            return 0;
        }
        dd.ref_(bdd);
        dd.recursive_deref(bdd);
        match zi {
            Some(z) => {
                zdd.push(z);
                dd.ref_(z);
                printf!("{}", net.nodes[node].name);
                let size = dd.read_zdd_size();
                if dd.zdd_print_debug(z, size, pr) == 0 {
                    return 0;
                }
                if option.printcover != 0 && !print_cover_paths(dd, z) {
                    return 0;
                }
            }
            None => {
                printf!("Conversion to ISOP failed.\n");
                return 0;
            }
        }
    }

    if option.auto_dyn != 0 {
        dd.autodyn_enable_zdd(CUDD_REORDER_SAME);
    }

    // Perform ZDD reordering.
    let result = reorder_zdd(net, dd, option);
    if result == 0 {
        return 0;
    }

    // Dispose of ZDDs.
    for z in zdd {
        dd.recursive_deref_zdd(z);
    }
    1
}

/// Port of `reorderZdd`: explicitly applies reordering to the ZDDs. Returns
/// 1 if successful; 0 otherwise.
fn reorder_zdd(net: &BnetNetwork, dd: &mut DdManager, option: &NtrOptions) -> i32 {
    // Perform the final reordering.
    if option.reordering != CUDD_REORDER_NONE {
        printf!("Number of inputs = {}\n", net.ninputs);
        dd.set_sift_max_var(1000000);
        let result = dd.zdd_reduce_heap(option.reordering, 1);
        if result == 0 {
            return 0;
        }
        // Print symmetry stats if pertinent
        if option.reordering == CUDD_REORDER_SYMM_SIFT || option.reordering == CUDD_REORDER_SYMM_SIFT_CONV {
            let size_z = dd.read_zdd_size();
            dd.zdd_symm_profile(0, size_z - 1);
        }
    }
    1
}
