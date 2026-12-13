//! Port of `nanotrav/ntrShort.c`: symbolic shortest paths algorithms.
//!
//! C does not check most intermediate results for `NULL` (it would crash in
//! `Cudd_Ref`); the port fails cleanly instead (`return 0` / `None`).

use cudd::cudd::apa::{apa_add_in_place, apa_compare, apa_power_of_two, apa_print_decimal, apa_set_to_literal, new_apa_number};
use cudd::util::cfmt::fmt_g6;
use cudd::util::{util_cpu_time, util_print_time};
use cudd::{DdManager, DdNode};

use crate::bnet::*;
use crate::ntr::{ntr_build_tr, ntr_free_tr, ntr_init_state};
use crate::ntr_h::*;
use crate::pending::Pending;
use crate::printf;

/// `Cudd_Ref(x = op)` where `op` may fail: references and yields the node,
/// or makes the enclosing function return `$fail`.
macro_rules! refd {
    ($dd:expr, $e:expr, $fail:expr) => {
        match $e {
            Some(x) => {
                $dd.ref_(x);
                x
            }
            None => return $fail,
        }
    };
}

/// `util_print_time(util_cpu_time() - start_time)`.
fn since(start_time: i64) -> String {
    util_print_time((util_cpu_time() - start_time).max(0) as u64)
}

/// Port of `Ntr_ShortestPaths`: computes shortest paths in the state graph
/// of a network. Three methods are available: Bellman-Ford for
/// single-source shortest paths from the initial states, Floyd-Warshall for
/// all-pair shortest paths, and repeated squaring for all-pair shortest
/// paths. Returns 1 in case of success; 0 otherwise.
#[doc(alias = "Ntr_ShortestPaths")]
pub fn ntr_shortest_paths(dd: &mut DdManager, net: &mut BnetNetwork, option: &NtrOptions) -> i32 {
    let pr = option.verb;
    let algorithm = option.short_path;
    let selective_trace = option.selective_trace;
    let nvars = net.nlatches;

    // Set background to infinity for shortest paths.
    let inf = dd.read_plus_infinity();
    dd.set_background(inf);

    // Build the monolithic TR.
    let tr = match ntr_build_tr(dd, net, option, NTR_IMAGE_MONO) {
        Some(t) => t,
        None => return 0,
    };

    // Build the ADD variable vectors for x and y.
    let mut xadd: Vec<DdNode> = Vec::with_capacity(nvars as usize);
    let mut yadd: Vec<DdNode> = Vec::with_capacity(nvars as usize);
    for i in 0..nvars as usize {
        let xi = dd.node_read_index(tr.x[i]) as i32;
        let q = refd!(dd, dd.add_ith_var(xi), 0);
        xadd.push(q);
        let yi = dd.node_read_index(tr.y[i]) as i32;
        let q = refd!(dd, dd.add_ith_var(yi), 0);
        yadd.push(q);
    }

    // Convert the transition relation BDD into an ADD...
    let q = refd!(dd, dd.bdd_to_add(tr.part[0]), 0);
    // ...replacing zeroes with infinities...
    let (one, inf) = (dd.read_one(), dd.read_plus_infinity());
    let r = refd!(dd, dd.add_ite(q, one, inf), 0);
    dd.recursive_deref(q);
    // ...and zeroing the diagonal.
    let q = refd!(dd, dd.add_xeqy(&xadd, &yadd), 0);
    let zero = dd.read_zero();
    let edges = refd!(dd, dd.add_ite(q, zero, r), 0);
    dd.recursive_deref(r);
    dd.recursive_deref(q);

    let res = match algorithm {
        NTR_SHORT_BELLMAN => {
            let bdd_source = match ntr_init_state(dd, net, option) {
                Some(s) => s,
                None => return 0,
            };
            let source = refd!(dd, dd.bdd_to_add(bdd_source), 0);
            let res = match ntr_bellman(dd, edges, source, &xadd, &yadd, nvars, pr) {
                Some(r) => r,
                None => return 0,
            };
            dd.ref_(res);
            dd.recursive_deref(source);
            dd.recursive_deref(bdd_source);
            if pr >= 0 {
                printf!("Distance Matrix");
                dd.print_debug(Some(res), nvars, pr);
            }
            res
        }
        NTR_SHORT_FLOYD => {
            let res = match ntr_warshall(dd, edges, &xadd, &yadd, nvars, pr) {
                Some(r) => r,
                None => return 0,
            };
            dd.ref_(res);
            if pr >= 0 {
                printf!("Distance Matrix");
                dd.print_debug(Some(res), 2 * nvars, pr);
            }
            res
        }
        NTR_SHORT_SQUARE => {
            // Create a third set of ADD variables.
            let mut zadd: Vec<DdNode> = Vec::with_capacity(nvars as usize);
            for i in 0..nvars as usize {
                let index = dd.node_read_index(tr.x[i]) as i32;
                let level = dd.read_perm(index);
                let q = refd!(dd, dd.add_new_var_at_level(level), 0);
                zadd.push(q);
            }
            // Compute the shortest paths.
            let res = match ntr_square(dd, edges, &zadd, &yadd, &xadd, nvars, pr, selective_trace) {
                Some(r) => r,
                None => return 0,
            };
            dd.ref_(res);
            // Dispose of the extra variables.
            for z in zadd {
                dd.recursive_deref(z);
            }
            if pr >= 0 {
                printf!("Distance Matrix");
                dd.print_debug(Some(res), 2 * nvars, pr);
            }
            res
        }
        _ => {
            printf!("Unrecognized method. Try again.\n");
            return 0;
        }
    };

    // Here we should compute the paths.

    // Clean up.
    ntr_free_tr(dd, tr);
    dd.recursive_deref(edges);
    dd.recursive_deref(res);
    for i in 0..nvars as usize {
        dd.recursive_deref(xadd[i]);
        dd.recursive_deref(yadd[i]);
    }

    if option.auto_dyn & 1 != 0 {
        printf!("Order after short path computation\n");
        if bnet_print_order(net, dd) == 0 {
            return 0;
        }
    }

    1
}

/// Port of `ntrBellman`: Bellman-Ford algorithm for single-source shortest
/// paths. Returns the vector of the distances of all states from the initial
/// states (unreferenced), or `None` in case of failure. Negative-weight
/// cycles are detected only in the naive way (lack of convergence after
/// `nodes - 1` iterations); in that case the constant minus infinity is
/// returned.
fn ntr_bellman(
    dd: &mut DdManager,
    d: DdNode,
    source: DdNode,
    x: &[DdNode],
    y: &[DdNode],
    vars: i32,
    pr: i32,
) -> Option<DdNode> {
    let digits = vars + 1;

    // To avoid overflow when there are many variables, use APA.
    let mut nodes = new_apa_number(digits);
    apa_power_of_two(digits, &mut nodes, vars);
    let mut i = new_apa_number(digits);
    let mut one = new_apa_number(digits);
    apa_set_to_literal(digits, &mut one, 1);

    // The initial states are at distance 0. The other states are initially
    // at infinite distance.
    let (zero, inf) = (dd.read_zero(), dd.read_plus_infinity());
    let mut v = refd!(dd, dd.add_ite(source, zero, inf), None);

    // Selective trace algorithm. For the next update, only consider the
    // nodes whose distance has changed in the last update.
    let mut diff = v;
    dd.ref_(diff);

    apa_set_to_literal(digits, &mut i, 1);
    while apa_compare(digits, &i, digits, &nodes) < 0 {
        if pr > 2 {
            printf!("V");
            dd.print_debug(Some(v), vars, pr);
        }
        // Compute the distances via triangulation as a function of x.
        let w = refd!(dd, dd.add_triangle(diff, d, &x[..vars as usize]), None);
        dd.recursive_deref(diff);
        let u = refd!(dd, dd.add_swap_variables(w, &x[..vars as usize], &y[..vars as usize]), None);
        dd.recursive_deref(w);
        if pr > 2 {
            printf!("u");
            dd.print_debug(Some(u), vars, pr);
        }

        // Take the minimum of the previous distances and those just
        // computed.
        let min = refd!(dd, dd.add_apply(DdManager::add_minimum, v, u), None);
        dd.recursive_deref(u);
        if pr > 2 {
            printf!("min");
            dd.print_debug(Some(min), vars, pr);
        }

        if v == min {
            // convergence
            dd.recursive_deref(min);
            if pr > 0 {
                printf!("Terminating after ");
                apa_print_decimal(&mut std::io::stdout(), digits, &i);
                printf!(" iterations\n");
            }
            break;
        }
        // Find the distances that decreased.
        diff = refd!(dd, dd.add_apply(DdManager::add_diff, v, min), None);
        if pr > 2 {
            printf!("diff");
            dd.print_debug(Some(diff), vars, pr);
        }
        dd.recursive_deref(v);
        v = min;
        apa_add_in_place(digits, &one, &mut i);
    }
    // Negative cycle detection.
    if apa_compare(digits, &i, digits, &nodes) == 0 && diff != dd.read_plus_infinity() {
        printf!("Negative cycle\n");
        dd.recursive_deref(diff);
        dd.recursive_deref(v);
        v = dd.read_minus_infinity();
        dd.ref_(v);
    }

    dd.deref(v);
    Some(v)
}

/// The ADD minterm of `vars` (most significant first) encoding `k`, built as
/// in `ntrWarshall` (referenced).
fn add_minterm(dd: &mut DdManager, vars: &[DdNode], k: i32) -> Option<DdNode> {
    let (one, zero) = (dd.read_one(), dd.read_zero());
    let mut xminterm = one;
    dd.ref_(xminterm);
    let mut u = k;
    for &var in vars.iter().rev() {
        let w = if u & 1 != 0 {
            refd!(dd, dd.add_ite(var, xminterm, zero), None)
        } else {
            refd!(dd, dd.add_ite(var, zero, xminterm), None)
        };
        dd.recursive_deref(xminterm);
        xminterm = w;
        u >>= 1;
    }
    Some(xminterm)
}

/// Port of `ntrWarshall`: Floyd-Warshall algorithm for all-pair shortest
/// paths. Returns the (unreferenced) distance matrix, or `None` on failure.
fn ntr_warshall(dd: &mut DdManager, d: DdNode, x: &[DdNode], y: &[DdNode], vars: i32, pr: i32) -> Option<DdNode> {
    let nodes: i32 = if vars > 30 { 1000000000 } else { 1 << vars };
    let x = &x[..vars as usize];
    let y = &y[..vars as usize];

    let mut r = d;
    dd.ref_(r); // make copy of original matrix

    // Extract pivot row and column from D.
    let start_time = util_cpu_time();
    for k in 0..nodes {
        if k % 10000 == 0 {
            printf!("Starting iteration  {}  at time {}\n", k, since(start_time));
        }
        let xminterm = add_minterm(dd, x, k)?;
        let v = refd!(dd, dd.cofactor(r, xminterm), None);
        dd.recursive_deref(xminterm);
        if pr > 2 {
            printf!("V");
            dd.print_debug(Some(v), vars, pr);
        }

        let xminterm = add_minterm(dd, y, k)?;
        let v2 = refd!(dd, dd.cofactor(r, xminterm), None);
        dd.recursive_deref(xminterm);
        if pr > 2 {
            printf!("V2");
            dd.print_debug(Some(v2), vars, pr);
        }

        let p = refd!(dd, dd.add_outer_sum(r, v, v2), None);
        dd.recursive_deref(v);
        dd.recursive_deref(v2);
        dd.recursive_deref(r);
        r = p;
        if pr > 2 {
            printf!("R");
            dd.print_debug(Some(r), vars, pr);
        }
    }

    dd.deref(r);
    Some(r)
}

/// Port of `ntrSquare`: repeated squaring algorithm for all-pairs shortest
/// paths. `d` is the distance matrix `D(z,y)`; `st` selects the selective
/// trace algorithm. Returns the (unreferenced) distance matrix, or `None`
/// on failure.
#[allow(clippy::too_many_arguments)]
fn ntr_square(
    dd: &mut DdManager,
    d: DdNode,
    x: &[DdNode],
    y: &[DdNode],
    z: &[DdNode],
    vars: i32,
    pr: i32,
    st: i32,
) -> Option<DdNode> {
    let (x, y, z) = (&x[..vars as usize], &y[..vars as usize], &z[..vars as usize]);
    let zero = dd.read_zero();

    // Make a working copy of the original matrix.
    let mut r = d;
    dd.ref_(r);
    let id = refd!(dd, dd.add_xeqy(z, y), None); // identity matrix

    // Make a copy of the matrix for the selective trace algorithm.
    let mut diff = r;
    dd.ref_(diff);

    let start_time = util_cpu_time();
    let mut n = vars;
    while n >= 0 {
        printf!("Starting iteration {} at time {}\n", vars - n, since(start_time));

        // Check for negative cycles: They are identified by negative
        // elements on the diagonal.

        // Extract values from the diagonal.
        let w = refd!(dd, dd.add_ite(id, r, zero), None);
        let min_diag = dd.add_find_min(w)?; // no need to ref
        let neg = dd.v(min_diag) < 0.0;
        dd.recursive_deref(w);
        if neg {
            dd.recursive_deref(diff);
            printf!("Negative cycle after {} iterations!\n", vars - n);
            break;
        }

        // Prepare the first operand of matrix multiplication:
        //   diff(z,y) -> RT(x,y) -> V(x,z)

        // RT(x,y)
        let rt = refd!(dd, dd.add_swap_variables(diff, x, z), None);
        dd.recursive_deref(diff);
        // V(x,z)
        let v = refd!(dd, dd.add_swap_variables(rt, y, z), None);
        dd.recursive_deref(rt);
        if pr > 0 {
            printf!("V");
            dd.print_debug(Some(v), 2 * vars, pr);
            let pathcount = dd.count_path(v);
            printf!("Path count = {}\n", fmt_g6(pathcount));
        }

        // V(x,z) * R(z,y) -> P(x,y)
        let p = refd!(dd, dd.add_triangle(v, r, z), None);
        dd.recursive_deref(v);
        // P(x,y) => M(z,y)
        let m = refd!(dd, dd.add_swap_variables(p, x, z), None);
        dd.recursive_deref(p);
        if pr > 0 {
            printf!("M");
            dd.print_debug(Some(m), 2 * vars, pr);
        }

        // min(z,y)
        let min = refd!(dd, dd.add_apply(DdManager::add_minimum, r, m), None);
        dd.recursive_deref(m);

        if r == min {
            dd.recursive_deref(min);
            if pr > 0 {
                printf!("Done after {} iterations\n", vars - n + 1);
            }
            break;
        }
        // diff(z,y)
        if st != 0 {
            diff = refd!(dd, dd.add_apply(DdManager::add_diff, min, r), None);
        } else {
            diff = min;
            dd.ref_(diff);
        }
        dd.recursive_deref(r);
        r = min; // keep a copy of matrix at current iter.
        if pr > 0 {
            printf!("R");
            dd.print_debug(Some(r), 2 * vars, pr);
            let pathcount = dd.count_path(r);
            printf!("Path count = {}\n", fmt_g6(pathcount));
        }

        if n == 0 {
            printf!("Negative cycle!\n");
            break;
        }
        n -= 1;
    }

    dd.recursive_deref(id);
    dd.deref(r);
    Some(r)
}
