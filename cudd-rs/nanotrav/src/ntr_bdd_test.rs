//! Port of `nanotrav/ntrBddTest.c`: BDD test functions for nanotrav.

use cudd::util::cfmt::fmt_g6;
use cudd::{DdManager, DdNode, CUDD_OUT_OF_MEM};

use crate::bnet::*;
use crate::ntr::{ntr_build_tr, ntr_free_tr};
use crate::ntr_h::*;
use crate::pending::Pending;
use crate::printf;

/// `x = op; if (x == NULL) { printf(msg); return(0); }`
macro_rules! or_fail {
    ($e:expr, $msg:literal) => {
        match $e {
            Some(x) => x,
            None => {
                printf!($msg);
                return 0;
            }
        }
    };
}

/// `Cudd_PrintDebug` on a non-NULL node.
fn pdebug(dd: &mut DdManager, f: DdNode, n: i32, pr: i32) -> i32 {
    dd.print_debug(Some(f), n, pr)
}

/// The dump file name as C passes `option->dumpfile`.
fn dumpfile(option: &NtrOptions) -> String {
    option.dumpfile.clone().unwrap_or_default()
}

/// The names C loops over: all outputs of `net`, or just `option->node`.
fn target_names(net: &BnetNetwork, option: &NtrOptions) -> Vec<String> {
    match option.node.as_deref() {
        None => net.outputs[..net.noutputs as usize].to_vec(),
        Some(n) => vec![n.to_string()],
    }
}

/// The node of `net` whose BDD is largest among the outputs of `net` (the
/// "largest output of second network" loops of the C code). `None` means
/// C's `return(0)`.
///
/// Deviation: C dereferences a `NULL` second network and a `NULL` BDD; the
/// port fails instead.
fn largest_output(dd: &mut DdManager, net: Option<&mut BnetNetwork>) -> Option<(DdNode, String)> {
    let net = net?;
    let mut best: Option<(DdNode, String)> = None;
    let mut bsize = -1;
    for i in 0..net.noutputs as usize {
        let node = net.lookup(&net.outputs[i])?;
        let f = net.nodes[node].dd?;
        let nsize = dd.dag_size(f);
        if nsize > bsize {
            best = Some((f, net.nodes[node].name.clone()));
            bsize = nsize;
        }
    }
    best
}

/*---------------------------------------------------------------------------*/
/* Definition of exported functions                                          */
/*---------------------------------------------------------------------------*/

/// Port of `Ntr_TestMinimization`: tests BDD minimization functions,
/// including leaf-identifying compaction, squeezing, and restrict. This
/// function uses as constraint the largest output of `net2` and computes
/// positive and negative cofactors of all the outputs of `net1`. Returns 1 if
/// successful; 0 otherwise.
#[doc(alias = "Ntr_TestMinimization")]
pub fn ntr_test_minimization(
    dd: &mut DdManager,
    net1: &mut BnetNetwork,
    net2: Option<&mut BnetNetwork>,
    option: &NtrOptions,
) -> i32 {
    if option.second == FALSE {
        return 1;
    }

    printf!("Testing BDD minimization algorithms\n");
    // Use largest output of second network as constraint.
    let (c, cname) = match largest_output(dd, net2) {
        Some(x) => x,
        None => return 0,
    };
    let csize = dd.dag_size(c);
    printf!("TEST-MINI: Constrain ({}) {} nodes\n", cname, csize);

    for name in target_names(net1, option) {
        let node = match net1.lookup(&name) {
            Some(n) => n,
            None => return 0,
        };
        let f = match net1.nodes[node].dd {
            Some(f) => f,
            None => return 0,
        };
        if ntr_test_minimization_aux(dd, net1, f, &name, c, &cname, option) == 0 {
            return 0;
        }
    }
    1
}

/// Port of `Ntr_TestDensity`: tests BDD density-related functions. Returns 1
/// if successful; 0 otherwise.
#[doc(alias = "Ntr_TestDensity")]
pub fn ntr_test_density(dd: &mut DdManager, net1: &mut BnetNetwork, option: &NtrOptions) -> i32 {
    if option.density == FALSE {
        return 1;
    }
    printf!("Testing BDD density-related algorithms\n");
    for_each_target(dd, net1, option, ntr_test_density_aux)
}

/// Port of `Ntr_TestDecomp`: tests BDD decomposition functions. Returns 1 if
/// successful; 0 otherwise.
#[doc(alias = "Ntr_TestDecomp")]
pub fn ntr_test_decomp(dd: &mut DdManager, net1: &mut BnetNetwork, option: &NtrOptions) -> i32 {
    if option.decomp == FALSE {
        return 1;
    }
    printf!("Testing BDD decomposition algorithms\n");
    for_each_target(dd, net1, option, ntr_test_decomp_aux)
}

/// Port of `Ntr_TestCofactorEstimate`: tests BDD cofactor estimate
/// functions. Returns 1 if successful; 0 otherwise.
#[doc(alias = "Ntr_TestCofactorEstimate")]
pub fn ntr_test_cofactor_estimate(dd: &mut DdManager, net: &mut BnetNetwork, option: &NtrOptions) -> i32 {
    if option.cofest == FALSE {
        return 1;
    }
    printf!("Testing BDD cofactor estimation algorithms\n");
    for_each_target(dd, net, option, ntr_test_cof_est_aux)
}

/// The loop shared by `Ntr_TestDensity`, `Ntr_TestDecomp` and
/// `Ntr_TestCofactorEstimate`.
fn for_each_target(
    dd: &mut DdManager,
    net: &mut BnetNetwork,
    option: &NtrOptions,
    aux: fn(&mut DdManager, &BnetNetwork, DdNode, &str, &NtrOptions) -> i32,
) -> i32 {
    for name in target_names(net, option) {
        let node = match net.lookup(&name) {
            Some(n) => n,
            None => return 0,
        };
        let f = match net.nodes[node].dd {
            Some(f) => f,
            None => return 0,
        };
        if aux(dd, net, f, &name, option) == 0 {
            return 0;
        }
    }
    1
}

/// Port of `Ntr_VerifyEquivalence`: verifies equivalence of combinational
/// networks. The two networks are supposed to have the same names for inputs
/// and outputs. The only exception is that the second network may miss
/// output buffers that are present in the first network. Returns 1 if
/// successful and if the networks are equivalent; -1 if successful, but the
/// networks are not equivalent; 0 otherwise.
#[doc(alias = "Ntr_VerifyEquivalence")]
pub fn ntr_verify_equivalence(
    dd: &mut DdManager,
    net1: &mut BnetNetwork,
    net2: &mut BnetNetwork,
    option: &NtrOptions,
) -> i32 {
    printf!("Testing equivalence\n");
    if net2.noutputs != net1.noutputs {
        printf!("The two networks have different number of outputs\n");
        printf!(
            "  {} has {} outputs\n  {} has {} outputs\n",
            net1.name_str(),
            net1.noutputs,
            net2.name_str(),
            net2.noutputs
        );
        return -1;
    }
    if net2.nlatches != net1.nlatches {
        printf!("The two networks have different number of latches\n");
        printf!(
            "  {} has {} latches\n  {} has {} latches\n",
            net1.name_str(),
            net1.nlatches,
            net2.name_str(),
            net2.nlatches
        );
        return -1;
    }

    let pr = option.verb;
    for i in 0..net1.noutputs as usize {
        let oname = &net1.outputs[i];
        let node = match net1.lookup(oname) {
            Some(n) => n,
            None => return 0,
        };
        let odd1 = net1.nodes[node].dd;
        printf!("{}", oname);
        let size = dd.read_size();
        dd.print_debug(odd1, size, pr);
        let odd2 = match net2.lookup(oname) {
            Some(n2) => net2.nodes[n2].dd,
            None => {
                // C passes the (unchanged) net1 node on to ntrNodeIsBuffer.
                match ntr_node_is_buffer(net1, node) {
                    Some(inpnd) if net2.lookup(&net1.nodes[inpnd].name).is_some() => net1.nodes[inpnd].dd,
                    _ => {
                        printf!("Output {} missing from network {}\n", oname, net2.name_str());
                        return -1;
                    }
                }
            }
        };
        if odd1 != odd2 {
            printf!("Output {} is not equivalent\n", oname);
            return -1;
        }
    }
    1
}

/// Port of `Ntr_TestClipping`: tests BDD clipping functions, using as second
/// operand the largest output of `net2`. Returns 1 if successful; 0
/// otherwise.
#[doc(alias = "Ntr_TestClipping")]
pub fn ntr_test_clipping(
    dd: &mut DdManager,
    net1: &mut BnetNetwork,
    net2: Option<&mut BnetNetwork>,
    option: &NtrOptions,
) -> i32 {
    if option.clip < 0.0 {
        return 1;
    }

    printf!("Testing BDD clipping algorithms\n");
    // Use largest output of second network as second operand.
    let (g, gname) = match largest_output(dd, net2) {
        Some(x) => x,
        None => return 0,
    };
    let gsize = dd.dag_size(g);
    printf!("TEST-CLIP: Second operand ({}) {} nodes\n", gname, gsize);

    for name in target_names(net1, option) {
        let node = match net1.lookup(&name) {
            Some(n) => n,
            None => return 0,
        };
        let f = match net1.nodes[node].dd {
            Some(f) => f,
            None => return 0,
        };
        if ntr_test_clipping_aux(dd, net1, f, &name, g, &gname, option) == 0 {
            return 0;
        }
    }
    1
}

/// Port of `Ntr_TestEquivAndContain`: tests BDD equivalence and containment
/// with don't cares, including `Cudd_EquivDC` and `Cudd_bddLeqUnless`. This
/// function uses as care set the largest output of `net2` and checks
/// equivalence and containment for all the output pairs of `net1`. Returns
/// 1 if successful; 0 otherwise.
#[doc(alias = "Ntr_TestEquivAndContain")]
pub fn ntr_test_equiv_and_contain(
    dd: &mut DdManager,
    net1: &mut BnetNetwork,
    net2: Option<&mut BnetNetwork>,
    option: &NtrOptions,
) -> i32 {
    if option.dontcares == FALSE {
        return 1;
    }

    printf!("Testing BDD equivalence and containment algorithms\n");
    // Use largest output of second network as constraint.
    let (d, dname) = match largest_output(dd, net2) {
        Some(x) => x,
        None => return 0,
    };
    let dsize = dd.dag_size(d);
    printf!("TEST-DC: Don't care set ({}) {} nodes\n", dname, dsize);

    for name in target_names(net1, option) {
        let node1 = match net1.lookup(&name) {
            Some(n) => n,
            None => return 0,
        };
        let f = match net1.nodes[node1].dd {
            Some(f) => f,
            None => return 0,
        };
        for j in 0..net1.noutputs as usize {
            let node2 = match net1.lookup(&net1.outputs[j]) {
                Some(n) => n,
                None => return 0,
            };
            let g = match net1.nodes[node2].dd {
                Some(g) => g,
                None => return 0,
            };
            let gname = net1.nodes[node2].name.clone();
            if ntr_test_equiv_and_contain_aux(dd, net1, f, &name, g, &gname, d, &dname, option) == 0 {
                return 0;
            }
        }
    }
    1
}

/// Port of `Ntr_TestClosestCube`: tests the `Cudd_bddClosestCube` function.
/// Returns 1 if successful; 0 otherwise.
#[doc(alias = "Ntr_TestClosestCube")]
pub fn ntr_test_closest_cube(dd: &mut DdManager, net: &mut BnetNetwork, option: &NtrOptions) -> i32 {
    if option.closest_cube == FALSE {
        return 1;
    }

    printf!("Testing Cudd_bddClosestCube\n");
    let nvars = dd.read_size();
    let mut vars: Vec<DdNode> = Vec::with_capacity(nvars.max(0) as usize);
    for i in 0..nvars {
        match dd.bdd_ith_var(i) {
            Some(v) => vars.push(v),
            None => return 0,
        }
    }
    let calls = dd.read_recursive_calls();
    for name in target_names(net, option) {
        let node1 = match net.lookup(&name) {
            Some(n) => n,
            None => return 0,
        };
        let f = match net.nodes[node1].dd {
            Some(f) => f,
            None => return 0,
        };
        for j in 0..net.noutputs as usize {
            let node2 = match net.lookup(&net.outputs[j]) {
                Some(n) => n,
                None => return 0,
            };
            let g = match net.nodes[node2].dd {
                Some(g) => g,
                None => return 0,
            };
            let gname = net.nodes[node2].name.clone();
            if ntr_test_closest_cube_aux(dd, net, f, &name, g, &gname, &vars, option) == 0 {
                return 0;
            }
        }
    }
    printf!(
        "End of test.  Performed {:.0} recursive calls.\n",
        dd.read_recursive_calls() - calls
    );
    1
}

/// Port of `Ntr_TestTwoLiteralClauses`: tests extraction of two-literal
/// clauses. Returns 1 if successful; 0 otherwise.
#[doc(alias = "Ntr_TestTwoLiteralClauses")]
pub fn ntr_test_two_literal_clauses(dd: &mut DdManager, net1: &mut BnetNetwork, option: &NtrOptions) -> i32 {
    if option.clauses == FALSE {
        return 1;
    }

    // Initialize data structures. (C's NULL names print as "(null)".)
    let mut inames: Vec<&str> = vec!["(null)"; dd.read_size().max(0) as usize];

    // Find the input names.
    for i in 0..net1.ninputs as usize {
        let node = match net1.lookup(&net1.inputs[i]) {
            Some(n) => n,
            None => return 0,
        };
        inames[net1.nodes[node].var as usize] = &net1.inputs[i];
    }
    for latch in &net1.latches {
        let node = match net1.lookup(&latch[1]) {
            Some(n) => n,
            None => return 0,
        };
        inames[net1.nodes[node].var as usize] = &latch[1];
    }

    printf!("Testing extraction of two literal clauses\n");
    for name in target_names(net1, option) {
        let node = match net1.lookup(&name) {
            Some(n) => n,
            None => return 0,
        };
        let f = match net1.nodes[node].dd {
            Some(f) => f,
            None => return 0,
        };
        printf!("*** {} ***\n", name);
        if dd.print_two_literal_clauses(f, Some(&inames[..]), None) == 0 {
            return 0;
        }
    }
    1
}

/// Port of `Ntr_TestCharToVect`: tests the char-to-vect decomposition.
/// Returns 1 if successful; 0 otherwise.
#[doc(alias = "Ntr_TestCharToVect")]
pub fn ntr_test_char_to_vect(dd: &mut DdManager, net1: &mut BnetNetwork, option: &NtrOptions) -> i32 {
    if option.char2vect == FALSE {
        return 1;
    }

    printf!("Testing char-to-vect\n");
    if net1.nlatches > 0 {
        // Deviation: C dereferences a NULL transition relation.
        let t = match ntr_build_tr(dd, net1, option, NTR_IMAGE_MONO) {
            Some(t) => t,
            None => return 0,
        };
        let result = ntr_test_char_to_vect_one(dd, t.part[0], option);
        ntr_free_tr(dd, t);
        result
    } else if option.node.is_none() {
        let mut result = 1;
        for i in 0..net1.noutputs as usize {
            let node = match net1.lookup(&net1.outputs[i]) {
                Some(n) => n,
                None => return 0,
            };
            let f = match net1.nodes[node].dd {
                Some(f) => f,
                None => return 0,
            };
            printf!("*** {} ***\n", net1.outputs[i]);
            result = ntr_test_char_to_vect_one(dd, f, option);
            if result == 0 {
                return 0;
            }
        }
        result
    } else {
        let name = option.node.as_deref().unwrap_or_default();
        let node = match net1.lookup(name) {
            Some(n) => n,
            None => return 0,
        };
        let f = match net1.nodes[node].dd {
            Some(f) => f,
            None => return 0,
        };
        ntr_test_char_to_vect_one(dd, f, option)
    }
}

/*---------------------------------------------------------------------------*/
/* Definition of static functions                                            */
/*---------------------------------------------------------------------------*/

/// Port of `ntrTestMinimizationAux`: processes one BDD for
/// [`ntr_test_minimization`]. Returns 1 if successful; 0 otherwise.
fn ntr_test_minimization_aux(
    dd: &mut DdManager,
    net1: &BnetNetwork,
    f: DdNode,
    name: &str,
    c: DdNode,
    cname: &str,
    option: &NtrOptions,
) -> i32 {
    let pr = option.verb;
    let nvars = dd.vector_support_size(&[f, c]);
    if nvars == CUDD_OUT_OF_MEM {
        return 0;
    }
    printf!("TEST-MINI:: {}\n", name);
    printf!("T-M    ");
    pdebug(dd, f, nvars, pr);
    let size_f = dd.dag_size(f);

    // Compute positive generalized cofactor.
    let com1 = or_fail!(dd.bdd_li_compaction(f, c), "TEST-MINI: LI-compaction failed (1).\n");
    dd.ref_(com1);
    printf!("T-M L1 ");
    pdebug(dd, com1, nvars, pr);
    let size_com1 = dd.dag_size(com1);
    if size_com1 > size_f {
        printf!("TEST-MINI: LI-compaction not safe (1).\n");
        return 0;
    }
    let min1 = or_fail!(dd.bdd_minimize(f, c), "TEST-MINI: minimize failed (1).\n");
    dd.ref_(min1);
    printf!("T-M M1 ");
    pdebug(dd, min1, nvars, pr);
    let size_min1 = dd.dag_size(min1);
    if size_min1 > size_f {
        printf!("TEST-MINI: minimize not safe (1).\n");
        return 0;
    }
    let rs1 = or_fail!(dd.bdd_restrict(f, c), "TEST-MINI: restrict failed (1).\n");
    dd.ref_(rs1);
    printf!("T-M R1 ");
    pdebug(dd, rs1, nvars, pr);
    let size_rs1 = dd.dag_size(rs1);
    let cs1 = or_fail!(dd.bdd_constrain(f, c), "TEST-MINI: constrain failed (1).\n");
    dd.ref_(cs1);
    printf!("T-M C1 ");
    pdebug(dd, cs1, nvars, pr);
    let size_cs1 = dd.dag_size(cs1);
    let l1 = or_fail!(dd.bdd_and(f, c), "TEST-MINI: lower bound failed (1).\n");
    dd.ref_(l1);
    let u1 = or_fail!(dd.bdd_or(f, c.not()), "TEST-MINI: upper bound failed (1).\n");
    dd.ref_(u1);
    let (sl, su) = (dd.dag_size(l1), dd.dag_size(u1));
    printf!("TEST-MINI: (lb,ub) : ({},{}) nodes\n", sl, su);
    let mut sq1 = or_fail!(dd.bdd_squeeze(l1, u1), "TEST-MINI: squeezing failed (1).\n");
    dd.ref_(sq1);
    let mut size_sq1 = dd.dag_size(sq1);
    if size_sq1 > size_f {
        dd.recursive_deref(sq1);
        sq1 = f;
        dd.ref_(sq1);
        size_sq1 = size_f;
    }
    printf!("T-M S1 ");
    pdebug(dd, sq1, nvars, pr);
    let na1 = or_fail!(dd.bdd_np_and(f, c), "TEST-MINI: NPand failed (1).\n");
    dd.ref_(na1);
    printf!("T-M N1 ");
    pdebug(dd, na1, nvars, pr);
    let size_na1 = dd.dag_size(na1);
    let a1 = or_fail!(dd.bdd_and(f, c), "TEST-MINI: and failed (1).\n");
    dd.ref_(a1);
    printf!("T-M A1 ");
    pdebug(dd, a1, nvars, pr);
    let size_a1 = dd.dag_size(a1);
    printf!(
        "TEST-MINI: f {} comp {} mini {} rest {} cons {} sque {} na {} and {}\n",
        size_f,
        size_com1,
        size_min1,
        size_rs1,
        size_cs1,
        size_sq1,
        size_na1,
        size_a1
    );
    if option.bdddump != 0 {
        let onames = [name, cname, "cons", "rest", "comp", "mini", "sqee", "lb", "ub", "na", "and"];
        let outputs = [f, c, cs1, rs1, com1, min1, sq1, l1, u1, na1, a1];
        if bnet_bdd_array_dump(dd, net1, &dumpfile(option), &outputs, &onames, option.dump_fmt) == 0 {
            return 0;
        }
    }
    dd.recursive_deref(l1);
    dd.recursive_deref(u1);

    // Compute negative generalized cofactor.
    printf!("TEST-MINI:: {}\n", name);
    printf!("T-M    ");
    pdebug(dd, f, nvars, pr);
    let com0 = or_fail!(dd.bdd_li_compaction(f, c.not()), "TEST-MINI: LI-compaction failed (2).\n");
    dd.ref_(com0);
    printf!("T-M L0 ");
    pdebug(dd, com0, nvars, pr);
    let size_com0 = dd.dag_size(com0);
    if size_com0 > size_f {
        printf!("TEST-MINI: LI-compaction not safe (2).\n");
        return 0;
    }
    let min0 = or_fail!(dd.bdd_minimize(f, c.not()), "TEST-MINI: minimize failed (2).\n");
    dd.ref_(min0);
    printf!("T-M M0 ");
    pdebug(dd, min0, nvars, pr);
    let size_min0 = dd.dag_size(min0);
    if size_min0 > size_f {
        printf!("TEST-MINI: minimize not safe (2).\n");
        return 0;
    }
    let rs0 = or_fail!(dd.bdd_restrict(f, c.not()), "TEST-MINI: restrict failed (2).\n");
    dd.ref_(rs0);
    printf!("T-M R0 ");
    pdebug(dd, rs0, nvars, pr);
    let size_rs0 = dd.dag_size(rs0);
    let cs0 = or_fail!(dd.bdd_constrain(f, c.not()), "TEST-MINI: constrain failed (2).\n");
    dd.ref_(cs0);
    printf!("T-M C0 ");
    pdebug(dd, cs0, nvars, pr);
    let size_cs0 = dd.dag_size(cs0);

    let l0 = or_fail!(dd.bdd_and(f, c.not()), "TEST-MINI: lower bound failed (2).\n");
    dd.ref_(l0);
    let u0 = or_fail!(dd.bdd_or(f, c), "TEST-MINI: upper bound failed (2).\n");
    dd.ref_(u0);
    let (sl, su) = (dd.dag_size(l0), dd.dag_size(u0));
    printf!("TEST-MINI: (lb,ub) : ({},{}) nodes\n", sl, su);
    let mut sq0 = or_fail!(dd.bdd_squeeze(l0, u0), "TEST-MINI: squeezing failed (2).\n");
    dd.ref_(sq0);
    dd.recursive_deref(l0);
    dd.recursive_deref(u0);
    let mut size_sq0 = dd.dag_size(sq0);
    if size_sq0 > size_f {
        dd.recursive_deref(sq0);
        sq0 = f;
        dd.ref_(sq0);
        size_sq0 = size_f;
    }
    printf!("T-M S0 ");
    pdebug(dd, sq0, nvars, pr);
    let na0 = or_fail!(dd.bdd_np_and(f, c.not()), "TEST-MINI: NPand failed (2).\n");
    dd.ref_(na0);
    printf!("T-M N0 ");
    pdebug(dd, na0, nvars, pr);
    let size_na0 = dd.dag_size(na0);
    let a0 = or_fail!(dd.bdd_and(f, c.not()), "TEST-MINI: and failed (2).\n");
    dd.ref_(a0);
    printf!("T-M A0 ");
    pdebug(dd, a0, nvars, pr);
    let size_a0 = dd.dag_size(a0);
    printf!(
        "TEST-MINI: f {} comp {} mini {} rest {} cons {} sque {} na {}, and {}\n",
        size_f,
        size_com0,
        size_min0,
        size_rs0,
        size_cs0,
        size_sq0,
        size_na0,
        size_a0
    );

    // Check fundamental identity.
    let checks: [(DdNode, DdNode, &str); 6] = [
        (com1, com0, "LI-compaction"),
        (min1, min0, "minimize"),
        (sq1, sq0, "squeezing"),
        (rs1, rs0, "restrict"),
        (cs1, cs0, "constrain"),
        (na1, na0, "NPand"),
    ];
    for (r1, r0, what) in checks.into_iter().chain([(a1, a0, "and")]) {
        let g = match dd.bdd_ite(c, r1, r0) {
            Some(g) => g,
            None => {
                printf!("TEST-MINI: {} failed (3).\n", what);
                return 0;
            }
        };
        dd.ref_(g);
        if g != f {
            printf!("TEST-MINI: {} failed (4).\n", what);
            return 0;
        }
        dd.recursive_deref(r1);
        dd.recursive_deref(r0);
        dd.recursive_deref(g);
    }
    1
}

/// Port of `ntrTestDensityAux`: processes one BDD for [`ntr_test_density`].
/// Returns 1 if successful; 0 otherwise.
fn ntr_test_density_aux(dd: &mut DdManager, net: &BnetNetwork, f: DdNode, name: &str, option: &NtrOptions) -> i32 {
    let mut result = 1;
    let pr = option.verb;
    let nvars = dd.support_size(f);
    if nvars == CUDD_OUT_OF_MEM {
        return 0;
    }
    let density_f = dd.density(f, nvars);
    printf!("TEST-DENSITY:: {} ({} variables)\n", name, nvars);
    if pr > 0 {
        printf!("T-D    ({})", fmt_g6(density_f));
        pdebug(dd, f, nvars, pr);
        printf!("T-D APA ");
        if dd.apa_print_minterm(&mut std::io::stdout(), f, nvars) == 0 {
            result = 0;
        }
    }
    // Test remapping underapproximation.
    let s = or_fail!(
        dd.remap_under_approx(f, nvars, 0, option.quality),
        "TEST-DENSITY: computation failed\n"
    );
    dd.ref_(s);
    let size_s = dd.dag_size(s);
    let density_s = dd.density(s, nvars);
    if pr > 0 {
        printf!("T-D ID ({})", fmt_g6(density_s));
        pdebug(dd, s, nvars, pr);
    }
    if dd.bdd_leq(s, f) == 0 {
        printf!("TEST-DENSITY: result not a subset\n");
        result = 0;
    }
    if density_f > density_s {
        printf!("TEST-DENSITY: result less dense\n");
    }
    let size = size_s;
    // Test biased underapproximation.
    let b = or_fail!(
        dd.biased_under_approx(f, s.not(), nvars, 0, option.quality * 1.1, option.quality * 0.5),
        "TEST-DENSITY: computation failed\n"
    );
    dd.ref_(b);
    let density_b = dd.density(b, nvars);
    if pr > 0 {
        printf!("T-D BU ({})", fmt_g6(density_b));
        pdebug(dd, b, nvars, pr);
    }
    if dd.bdd_leq(b, f) == 0 {
        printf!("TEST-DENSITY: result not a subset\n");
        result = 0;
    }
    if density_f > density_b {
        printf!("TEST-DENSITY: result less dense\n");
    }
    // Test heavy-branch subsetting.
    let hb = match dd.subset_heavy_branch(f, nvars, size) {
        Some(x) => x,
        None => {
            printf!("TEST-DENSITY: HB computation failed\n");
            dd.recursive_deref(s);
            return 0;
        }
    };
    dd.ref_(hb);
    let density_hb = dd.density(hb, nvars);
    if pr > 0 {
        printf!("T-D HB ({})", fmt_g6(density_hb));
        pdebug(dd, hb, nvars, pr);
    }
    if dd.bdd_leq(hb, f) == 0 {
        printf!("TEST-DENSITY: HB not a subset\n");
        result = 0;
    }
    // Test short paths subsetting.
    let sp = match dd.subset_short_paths(f, nvars, size, 0) {
        Some(x) => x,
        None => {
            printf!("TEST-DENSITY: SP computation failed\n");
            dd.recursive_deref(s);
            dd.recursive_deref(hb);
            return 0;
        }
    };
    dd.ref_(sp);
    let density_sp = dd.density(sp, nvars);
    if pr > 0 {
        printf!("T-D SP ({})", fmt_g6(density_sp));
        pdebug(dd, sp, nvars, pr);
    }
    if dd.bdd_leq(sp, f) == 0 {
        printf!("TEST-DENSITY: SP not a subset\n");
        result = 0;
    }
    // Test underapproximation.
    let ua = match dd.under_approx(f, nvars, 0, FALSE, option.quality) {
        Some(x) => x,
        None => {
            printf!("TEST-DENSITY: computation failed\n");
            dd.recursive_deref(s);
            dd.recursive_deref(hb);
            dd.recursive_deref(sp);
            return 0;
        }
    };
    dd.ref_(ua);
    let density_ua = dd.density(ua, nvars);
    if pr > 0 {
        printf!("T-D UA ({})", fmt_g6(density_ua));
        pdebug(dd, ua, nvars, pr);
    }
    if dd.bdd_leq(ua, f) == 0 {
        printf!("TEST-DENSITY: result not a subset\n");
        result = 0;
    }
    if density_f > density_ua {
        printf!("TEST-DENSITY: result less dense\n");
    }
    // Test compress 2 method.
    let c1 = match ntr_compress2(dd, f, nvars, size) {
        Some(x) => x,
        None => {
            printf!("TEST-DENSITY: C1 computation failed\n");
            dd.recursive_deref(s);
            dd.recursive_deref(hb);
            dd.recursive_deref(sp);
            dd.recursive_deref(ua);
            return 0;
        }
    };
    let density_c1 = dd.density(c1, nvars);
    if pr > 0 {
        printf!("T-D C1 ({})", fmt_g6(density_c1));
        pdebug(dd, c1, nvars, pr);
    }
    if dd.bdd_leq(c1, f) == 0 {
        printf!("TEST-DENSITY: C1 not a subset\n");
        result = 0;
    }
    // Test compress subsetting.
    let c2 = match dd.subset_compress(f, nvars, size) {
        Some(x) => x,
        None => {
            printf!("TEST-DENSITY: C2 computation failed\n");
            dd.recursive_deref(s);
            dd.recursive_deref(hb);
            dd.recursive_deref(sp);
            dd.recursive_deref(ua);
            dd.recursive_deref(c1);
            return 0;
        }
    };
    dd.ref_(c2);
    let density_c2 = dd.density(c2, nvars);
    if pr > 0 {
        printf!("T-D C2 ({})", fmt_g6(density_c2));
        pdebug(dd, c2, nvars, pr);
    }
    if dd.bdd_leq(c2, f) == 0 {
        printf!("TEST-DENSITY: C2 not a subset\n");
        result = 0;
    }
    // Dump results if so requested.
    if option.bdddump != 0 {
        let onames = [name, "id", "bu", "hb", "sp", "ua", "c1", "c2"];
        let outputs = [f, s, b, hb, sp, ua, c1, c2];
        result &= bnet_bdd_array_dump(dd, net, &dumpfile(option), &outputs, &onames, option.dump_fmt);
    }

    for x in [s, b, hb, sp, ua, c1, c2] {
        dd.recursive_deref(x);
    }
    result
}

/// Port of `ntrTestDecompAux`: processes one BDD for [`ntr_test_decomp`].
/// Returns 1 if successful; 0 otherwise.
fn ntr_test_decomp_aux(dd: &mut DdManager, net: &BnetNetwork, f: DdNode, name: &str, option: &NtrOptions) -> i32 {
    type Decomp = fn(&mut DdManager, DdNode) -> Option<Vec<DdNode>>;
    let mut result = 1;
    let pr = option.verb;
    let nvars = dd.support_size(f);
    if nvars == CUDD_OUT_OF_MEM {
        return 0;
    }
    printf!("TEST-DECOMP:: {} ({} variables)\n", name, nvars);
    if pr > 0 {
        printf!("T-d    ");
        pdebug(dd, f, nvars, pr);
    }
    let one = dd.read_one();

    // Cudd_bddApproxConjDecomp, Cudd_bddIterConjDecomp,
    // Cudd_bddGenConjDecomp and Cudd_bddVarConjDecomp, with the labels C
    // prints for each.
    let methods: [(Decomp, &str, &str, &str); 4] = [
        (|dd, f| dd.bdd_approx_conj_decomp(f), "SS", "GS", "HS"),
        (|dd, f| dd.bdd_iter_conj_decomp(f), "SI", "GI", "HI"),
        (|dd, f| dd.bdd_gen_conj_decomp(f), "SD", "GD", "HD"),
        (|dd, f| dd.bdd_var_conj_decomp(f), "SQ", "GQ", "HQ"),
    ];
    let mut decomps: Vec<Vec<DdNode>> = Vec::with_capacity(4);
    for (method, slabel, glabel, hlabel) in methods {
        let a = match method(dd, f) {
            Some(a) if !a.is_empty() => a,
            _ => {
                printf!("TEST-DECOMP: computation failed\n");
                return 0;
            }
        };
        let g = a[0];
        let h = if a.len() == 2 { a[1] } else { one };
        let size_s = dd.sharing_size(&a);
        if pr > 0 {
            printf!("T-d {} : {} nodes\n", slabel, size_s);
            printf!("T-d {} ", glabel);
            pdebug(dd, g, nvars, pr);
            printf!("T-d {} ", hlabel);
            pdebug(dd, h, nvars, pr);
        }
        let product = or_fail!(dd.bdd_and(g, h), "TEST-DECOMP: computation failed\n");
        dd.ref_(product);
        if product != f {
            printf!("TEST-DECOMP: result not a decomposition\n");
            result = 0;
        }
        dd.recursive_deref(product);
        decomps.push(a);
    }

    // Dump to file if requested.
    if option.bdddump != 0 {
        let mut outputs = vec![f];
        for a in &decomps {
            outputs.push(a[0]);
            outputs.push(if a.len() == 2 { a[1] } else { one });
        }
        let onames = [name, "ga", "ha", "gi", "hi", "gg", "hg", "gv", "hv"];
        result &= bnet_bdd_array_dump(dd, net, &dumpfile(option), &outputs, &onames, option.dump_fmt);
    }

    // Clean up.
    for a in decomps {
        for x in a {
            dd.recursive_deref(x);
        }
    }
    result
}

/// Port of `ntrTestCofEstAux`: processes one BDD for
/// [`ntr_test_cofactor_estimate`]. Returns 1 if successful; 0 otherwise.
fn ntr_test_cof_est_aux(dd: &mut DdManager, net: &BnetNetwork, f: DdNode, name: &str, option: &NtrOptions) -> i32 {
    let pr = option.verb;
    let mut total_exact_size = 0;
    let mut total_estimate = 0;
    let mut total_estimate_s = 0;
    let mut largest_error = -1;
    let mut largest_error_s = -1;
    let mut error_var: Option<DdNode> = None;

    let support = match dd.support(f) {
        Some(s) => s,
        None => return 0,
    };
    dd.ref_(support);
    let nvars = dd.dag_size(support) - 1;
    let mut scan = support;
    while dd.is_constant(scan) == 0 {
        let index = dd.node_read_index(scan) as i32;
        let var = match dd.bdd_ith_var(index) {
            Some(v) => v,
            None => return 0,
        };
        let cof = match dd.cofactor(f, var) {
            Some(c) => c,
            None => return 0,
        };
        dd.ref_(cof);
        let exact_size = dd.dag_size(cof);
        total_exact_size += exact_size;
        let estimate = dd.estimate_cofactor(f, index, 1);
        total_estimate += estimate;
        if estimate < exact_size {
            printf!("Optimistic estimate!\n");
        }
        if estimate - exact_size > largest_error {
            largest_error = estimate - exact_size;
            error_var = Some(var);
        }
        let estimate_s = dd.estimate_cofactor_simple(f, index);
        total_estimate_s += estimate_s;
        if estimate_s < exact_size {
            printf!("Optimistic estimateS!\n");
        }
        if estimate_s - exact_size > largest_error_s {
            largest_error_s = estimate_s - exact_size;
        }
        dd.recursive_deref(cof);
        scan = dd.t(scan);
    }
    dd.recursive_deref(support);

    printf!("TEST-COF:: {} ({} vars)", name, nvars);
    pdebug(dd, f, nvars, pr);
    printf!("T-c   : {}\n", total_exact_size);
    printf!("T-c E : {} {}\n", total_estimate, largest_error);
    printf!("T-c S : {} {}\n", total_estimate_s, largest_error_s);

    // Dump to file if requested.
    if option.bdddump != 0 {
        // Deviation: C passes a NULL errorVar (constant f) to Cudd_Cofactor.
        let error_var = match error_var {
            Some(v) => v,
            None => return 0,
        };
        let cof = match dd.cofactor(f, error_var) {
            Some(c) => c,
            None => return 0,
        };
        dd.ref_(cof);
        let onames = [name, "var", "cof"];
        let outputs = [f, error_var, cof];
        let result = bnet_bdd_array_dump(dd, net, &dumpfile(option), &outputs, &onames, option.dump_fmt);
        dd.recursive_deref(cof);
        if result == 0 {
            return 0;
        }
    }
    1
}

/// Port of `ntrTestClippingAux`: processes one BDD for
/// [`ntr_test_clipping`]. Returns 1 if successful; 0 otherwise.
fn ntr_test_clipping_aux(
    dd: &mut DdManager,
    net1: &BnetNetwork,
    f: DdNode,
    name: &str,
    g: DdNode,
    gname: &str,
    option: &NtrOptions,
) -> i32 {
    let mut retval = 1;
    let threshold = if option.threshold < 0 { 0 } else { option.threshold };
    let pr = option.verb;
    let nvars = dd.vector_support_size(&[f, g]);
    if nvars == CUDD_OUT_OF_MEM {
        return 0;
    }
    let depth = (nvars as f64 * option.clip) as i32;
    printf!("TEST-CLIP:: {} depth = {}\n", name, depth);
    printf!("T-C    ");
    pdebug(dd, f, nvars, pr);

    // Compute product.
    let prod = or_fail!(dd.bdd_and(f, g), "TEST-CLIP: product failed.\n");
    dd.ref_(prod);
    printf!("T-C P= ");
    pdebug(dd, prod, nvars, pr);
    let size_prod = dd.dag_size(prod);

    // Compute subset of product.
    let sub = or_fail!(
        dd.bdd_clipping_and(f, g, depth, 0),
        "TEST-CLIP: subsetting product failed.\n"
    );
    dd.ref_(sub);
    printf!("T-C P- ");
    pdebug(dd, sub, nvars, pr);
    let size_sub = dd.dag_size(sub);
    if size_sub > size_prod {
        printf!("TEST-CLIP: subsetting product not safe.\n");
    }

    // Compute product of subsets.
    let sub_f = or_fail!(
        dd.remap_under_approx(f, nvars, threshold, option.quality),
        "TEST-CLIP: subsetting of f failed.\n"
    );
    dd.ref_(sub_f);
    // (C tests subF again here, so a NULL subG would crash in Cudd_Ref.)
    let sub_g = or_fail!(
        dd.remap_under_approx(g, nvars, threshold, option.quality),
        "TEST-CLIP: subsetting of g failed.\n"
    );
    dd.ref_(sub_g);
    let psub = or_fail!(dd.bdd_and(sub_f, sub_g), "TEST-CLIP: product of subsets failed.\n");
    dd.ref_(psub);
    dd.recursive_deref(sub_f);
    dd.recursive_deref(sub_g);
    printf!("T-C P< ");
    pdebug(dd, psub, nvars, pr);

    // Compute superset of product.
    let sup = or_fail!(
        dd.bdd_clipping_and(f, g, depth, 1),
        "TEST-CLIP: supersetting product failed.\n"
    );
    dd.ref_(sup);
    printf!("T-C P+ ");
    pdebug(dd, sup, nvars, pr);
    let size_sup = dd.dag_size(sup);
    if size_sup > size_prod {
        printf!("TEST-CLIP: supersetting product not safe.\n");
    }

    // Compute product of supersets.
    let sup_f = or_fail!(
        dd.remap_over_approx(f, nvars, threshold, option.quality),
        "TEST-CLIP: supersetting of f failed.\n"
    );
    dd.ref_(sup_f);
    // (Same C slip as above: supF is tested instead of supG.)
    let sup_g = or_fail!(
        dd.remap_over_approx(g, nvars, threshold, option.quality),
        "TEST-CLIP: supersetting of g failed.\n"
    );
    dd.ref_(sup_g);
    let psup = or_fail!(dd.bdd_and(sup_f, sup_g), "TEST-CLIP: product of supersets failed.\n");
    dd.ref_(psup);
    dd.recursive_deref(sup_f);
    dd.recursive_deref(sup_g);
    printf!("T-C P> ");
    pdebug(dd, psup, nvars, pr);

    if option.bdddump != 0 {
        let onames = [name, gname, "prod", "sub", "sup", "psub", "psup"];
        let outputs = [f, g, prod, sub, sup, psub, psup];
        retval &= bnet_bdd_array_dump(dd, net1, &dumpfile(option), &outputs, &onames, option.dump_fmt);
    }

    // Check correctness.
    if dd.bdd_leq(sub, prod) == 0 {
        printf!("TEST-CLIP: subsetting product not a subset.\n");
        return 0;
    }
    if dd.bdd_leq(prod, sup) == 0 {
        printf!("TEST-CLIP: supersetting product not a superset.\n");
        return 0;
    }
    if dd.bdd_leq(psub, prod) == 0 {
        printf!("TEST-CLIP: product of subsets not a subset.\n");
        return 0;
    }
    if dd.bdd_leq(prod, psup) == 0 {
        printf!("TEST-CLIP: product of supersets not a superset.\n");
        return 0;
    }

    for x in [prod, sub, sup, psub, psup] {
        dd.recursive_deref(x);
    }
    retval
}

/// Port of `ntrTestEquivAndContainAux`: processes one triplet of BDDs for
/// [`ntr_test_equiv_and_contain`]. Returns 1 if successful; 0 otherwise.
#[allow(clippy::too_many_arguments)]
fn ntr_test_equiv_and_contain_aux(
    dd: &mut DdManager,
    net1: &BnetNetwork,
    f: DdNode,
    fname: &str,
    g: DdNode,
    gname: &str,
    d: DdNode,
    dname: &str,
    option: &NtrOptions,
) -> i32 {
    let pr = option.verb;
    let nvars = dd.vector_support_size(&[f, g, d]);
    if nvars == CUDD_OUT_OF_MEM {
        return 0;
    }
    printf!("TEST-DC:: {} [=<]= {} unless {}\n", fname, gname, dname);
    printf!("T-F    ");
    pdebug(dd, f, nvars, pr);
    printf!("T-G    ");
    pdebug(dd, g, nvars, pr);
    printf!("T-D    ");
    pdebug(dd, d, nvars, pr);

    let equiv_str = |e: i32| if e != 0 { "equivalent" } else { "not equivalent" };
    let implies_str = |e: i32| if e != 0 { "implies" } else { "does not imply" };

    // Check equivalence unless don't cares.
    let xor = or_fail!(dd.bdd_xor(f, g), "TEST-DC: XOR computation failed (1).\n");
    dd.ref_(xor);
    // (test number, G, D, the xor to print, Leq operands, "and" / "and not")
    let equiv_cases: [(i32, DdNode, DdNode, DdNode, DdNode, DdNode, &str); 4] = [
        (1, g, d, xor, xor, d, "and"),
        (2, g, d.not(), xor, xor, d.not(), "and"),
        (3, g.not(), d, xor.not(), xor.not(), d, "and not"),
        (4, g.not(), d.not(), xor.not(), d, xor, "and not"),
    ];
    for (k, gg, dd_, px, la, lb, conj) in equiv_cases {
        let equiv = dd.equiv_dc(f, gg, dd_);
        if equiv != dd.bdd_leq(la, lb) {
            printf!("TEST-DC: EquivDC computation incorrect ({}).\n", k);
            printf!("  EquivDC states that {} {} {} are {}\n", fname, conj, gname, equiv_str(equiv));
            printf!("T-X    ");
            pdebug(dd, px, nvars, pr);
            return 0;
        }
    }

    // Check containment unless don't cares.
    let diff = or_fail!(dd.bdd_and(f, g.not()), "TEST-DC: AND/NOT computation failed (1).\n");
    dd.ref_(diff);
    for (k, dd_) in [(1, d), (2, d.not())] {
        let implies = dd.bdd_leq_unless(f, g, dd_);
        if implies != dd.bdd_leq(diff, dd_) {
            printf!("TEST-DC: LeqUnless computation incorrect ({}).\n", k);
            printf!("  LeqUnless states that {} {} {}\n", fname, implies_str(implies), gname);
            printf!("T-I    ");
            pdebug(dd, diff, nvars, pr);
            return 0;
        }
    }
    let ndiff = or_fail!(dd.bdd_and(f, g), "TEST-DC: AND computation failed (3).\n");
    dd.ref_(ndiff);
    // (C numbers both of the following checks 3.)
    for dd_ in [d, d.not()] {
        let implies = dd.bdd_leq_unless(f, g.not(), dd_);
        if implies != dd.bdd_leq(ndiff, dd_) {
            printf!("TEST-DC: LeqUnless computation incorrect (3).\n");
            printf!("  LeqUnless states that {} {} not({})\n", fname, implies_str(implies), gname);
            printf!("T-I    ");
            pdebug(dd, ndiff, nvars, pr);
            return 0;
        }
    }

    if option.bdddump != 0 {
        let onames = [fname, gname, dname, "xor", "diff", "ndiff"];
        let outputs = [f, g, d, xor, diff, ndiff];
        if bnet_bdd_array_dump(dd, net1, &dumpfile(option), &outputs, &onames, option.dump_fmt) == 0 {
            return 0;
        }
    }

    dd.recursive_deref(xor);
    dd.recursive_deref(diff);
    dd.recursive_deref(ndiff);
    1
}

/// Port of `ntrTestClosestCubeAux`: processes one pair of BDDs for
/// [`ntr_test_closest_cube`]. Returns 1 if successful; 0 otherwise.
#[allow(clippy::too_many_arguments)]
fn ntr_test_closest_cube_aux(
    dd: &mut DdManager,
    net: &BnetNetwork,
    f: DdNode,
    fname: &str,
    g: DdNode,
    gname: &str,
    vars: &[DdNode],
    option: &NtrOptions,
) -> i32 {
    let pr = option.verb;
    let nvars = dd.vector_support_size(&[f, g]);
    if nvars == CUDD_OUT_OF_MEM {
        return 0;
    }
    printf!("TEST-CC:: H({}, {})\n", fname, gname);
    printf!("T-F    ");
    pdebug(dd, f, nvars, pr);
    printf!("T-G    ");
    pdebug(dd, g, nvars, pr);

    let (cube, distance) = or_fail!(dd.bdd_closest_cube(f, g), "TEST-CC: computation failed (1).\n");
    dd.ref_(cube);
    printf!("T-C ({}) ", distance);
    pdebug(dd, cube, nvars, pr);
    if distance == 0 && dd.bdd_leq(cube, g) == 0 {
        printf!("TEST-CC: distance-0 cube not in g (2).\n");
        return 0;
    }

    printf!("T-GN   ");
    pdebug(dd, g.not(), nvars, pr);
    let (cube_n, distance) = or_fail!(dd.bdd_closest_cube(f, g.not()), "TEST-CC: computation failed (3).\n");
    dd.ref_(cube_n);
    printf!("T-N ({}) ", distance);
    pdebug(dd, cube_n, nvars, pr);
    if distance == 0 {
        if dd.bdd_leq(cube_n, g.not()) == 0 {
            printf!("TEST-CC: distance-0 cube not in not(g) (4).\n");
            return 0;
        }
    } else {
        let numvars = dd.read_size();
        let min_bdd = or_fail!(
            dd.bdd_pick_one_minterm(cube_n, &vars[..(numvars.max(0) as usize).min(vars.len())]),
            "TEST-CC: minterm selection failed (5).\n"
        );
        dd.ref_(min_bdd);
        let mut minterm = vec![0i32; numvars as usize];
        let mut scan = min_bdd;
        let zero = dd.read_one().not();
        while dd.is_constant(scan) == 0 {
            let r = scan.regular();
            let mut t = dd.t(r);
            let mut e = dd.e(r);
            if r != scan {
                t = t.not();
                e = e.not();
            }
            let index = dd.node_read_index(r) as usize;
            if t == zero {
                minterm[index] = 0;
                scan = e;
            } else {
                minterm[index] = 1;
                scan = t;
            }
        }
        dd.recursive_deref(min_bdd);
        let d = dd.min_hamming_dist(g.not(), &minterm, numvars);
        if d != distance {
            printf!("TEST-CC: distance disagreement (7).\n");
            return 0;
        }
    }

    if option.bdddump != 0 {
        let onames = [fname, gname, "cube", "cubeN"];
        let outputs = [f, g, cube, cube_n];
        if bnet_bdd_array_dump(dd, net, &dumpfile(option), &outputs, &onames, option.dump_fmt) == 0 {
            return 0;
        }
    }

    dd.recursive_deref(cube);
    dd.recursive_deref(cube_n);
    1
}

/// Port of `ntrTestCharToVect`: processes one BDD for
/// [`ntr_test_char_to_vect`]. Returns 1 if successful; 0 otherwise.
fn ntr_test_char_to_vect_one(dd: &mut DdManager, f: DdNode, option: &NtrOptions) -> i32 {
    let pr = option.verb;
    printf!("f");
    let size = dd.read_size();
    pdebug(dd, f, size, 1);
    if pr > 1 {
        dd.bdd_print_cover(f, f);
    }
    let vector = match dd.bdd_char_to_vect(f) {
        Some(v) => v,
        None => return 0,
    };
    let size = dd.read_size();
    let sharing_size = dd.sharing_size(&vector[..size as usize]);
    printf!("Vector Size: {} components {} nodes\n", size, sharing_size);
    for (i, &v) in vector.iter().enumerate().take(size as usize) {
        printf!("v[{}]", i);
        pdebug(dd, v, size, 1);
        if pr > 1 {
            dd.bdd_print_cover(v, v);
        }
    }
    let verify = dd.bdd_vector_compose(f, &vector);
    let verify = match verify {
        Some(v) if v == dd.read_one() => v,
        _ => {
            printf!("Verification failed!\n");
            return 0;
        }
    };
    dd.ref_(verify);
    dd.iter_deref_bdd(verify);
    for &v in vector.iter().take(size as usize) {
        dd.iter_deref_bdd(v);
    }
    1
}

/// Port of `ntrCompress2`: bounded variable abstraction followed by
/// subsetting. Returns the referenced result, or `None` on failure.
fn ntr_compress2(dd: &mut DdManager, f: DdNode, nvars: i32, threshold: i32) -> Option<DdNode> {
    let tmp1 = dd.remap_under_approx(f, nvars, 0, 1.0)?;
    dd.ref_(tmp1);
    let size_i = dd.dag_size(tmp1);
    let tmp2 = if size_i > threshold {
        let tmp2 = match dd.subset_short_paths(tmp1, nvars, threshold, 0) {
            Some(t) => t,
            None => {
                dd.recursive_deref(tmp1);
                return None;
            }
        };
        dd.ref_(tmp2);
        dd.recursive_deref(tmp1);
        tmp2
    } else {
        tmp1
    };
    let res = match dd.bdd_squeeze(tmp2, f) {
        Some(r) => r,
        None => {
            dd.recursive_deref(tmp2);
            return None;
        }
    };
    dd.ref_(res);
    if dd.density(res, nvars) < dd.density(tmp2, nvars) {
        dd.recursive_deref(res);
        Some(tmp2)
    } else {
        dd.recursive_deref(tmp2);
        Some(res)
    }
}

/// Port of `ntrNodeIsBuffer`: if `nd` (in `net`) is a buffer whose BDD is
/// the same as that of its input, returns the input node.
fn ntr_node_is_buffer(net: &BnetNetwork, nd: usize) -> Option<usize> {
    let node = &net.nodes[nd];
    if node.ninp != 1 {
        return None;
    }
    let inpnd = net.lookup(&node.inputs[0])?;
    if node.dd == net.nodes[inpnd].dd {
        Some(inpnd)
    } else {
        None
    }
}
