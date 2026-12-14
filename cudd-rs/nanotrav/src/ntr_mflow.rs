//! Port of `nanotrav/ntrMflow.c`: symbolic maximum flow algorithm.
//!
//! The C file keeps `xcube`, `ycube` and `zcube` in static variables and
//! passes about ten parameters to every static function; the port keeps all
//! of them in a [`Flow`] context. C never checks intermediate results for
//! `NULL` (it would crash in `Cudd_Ref`); here a failed operation unwinds
//! through `Option` and [`ntr_maximum01_flow`] returns -1.

use cudd::util::cfmt::fmt_g6;
use cudd::util::{util_cpu_time, util_print_time};
use cudd::{DdManager, DdNode};

use crate::{eprintf, printf};

/*---------------------------------------------------------------------------*/
/* Constant declarations                                                     */
/*---------------------------------------------------------------------------*/

const MAXPHASE: i32 = 1000;
const MAXLAYER: usize = 1000;
const MAXFPIT: i32 = 100000;
const MANY_TIMES: f64 = 3.0;

/// `#define PRUNE`: enables pruning of E.
const PRUNE: bool = true;

/// `flowStats`: statistics.
struct FlowStats {
    /// level of verbosity
    pr: i32,
    /// cpu time when the covering started
    start_time: i64,
    /// number of phases
    phases: i32,
    /// number of layers
    layers: i32,
    /// number of fixed point iterations
    fpit: i32,
}

/// Which variable vector a swap or abstraction refers to.
#[derive(Clone, Copy)]
enum V {
    X,
    Y,
    Z,
}

/// The state shared by the static functions of ntrMflow.c.
struct Flow<'a> {
    bdd: &'a mut DdManager,
    x: &'a [DdNode],
    y: &'a [DdNode],
    z: &'a [DdNode],
    n: i32,
    xcube: DdNode,
    ycube: DdNode,
    zcube: DdNode,
    pryz: DdNode,
    prxz: DdNode,
    /// `*F`: the flow relation.
    f: DdNode,
    /// `neW`: just reached vertex sets.
    new: Vec<DdNode>,
    /// `U`: useful edge sets.
    u: Vec<DdNode>,
    stats: FlowStats,
}

impl<'a> Flow<'a> {
    fn vars(&self, v: V) -> &'a [DdNode] {
        match v {
            V::X => self.x,
            V::Y => self.y,
            V::Z => self.z,
        }
    }

    fn cube(&self, v: V) -> DdNode {
        match v {
            V::X => self.xcube,
            V::Y => self.ycube,
            V::Z => self.zcube,
        }
    }

    fn zero(&self) -> DdNode {
        self.bdd.read_one().not()
    }

    /// `Cudd_Ref(r = res)`.
    fn refd(&mut self, res: Option<DdNode>) -> Option<DdNode> {
        let r = res?;
        self.bdd.ref_(r);
        Some(r)
    }

    fn and(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let r = self.bdd.bdd_and(f, g);
        self.refd(r)
    }

    fn or(&mut self, f: DdNode, g: DdNode) -> Option<DdNode> {
        let r = self.bdd.bdd_or(f, g);
        self.refd(r)
    }

    /// `Cudd_bddSwapVariables(bdd, f, a, b, n)`.
    fn swap(&mut self, f: DdNode, a: V, b: V) -> Option<DdNode> {
        let (a, b) = (self.vars(a), self.vars(b));
        let r = self.bdd.bdd_swap_variables(f, a, b, self.n);
        self.refd(r)
    }

    /// `Cudd_bddExistAbstract(bdd, f, acube)`.
    fn exist(&mut self, f: DdNode, v: V) -> Option<DdNode> {
        let cube = self.cube(v);
        let r = self.bdd.bdd_exist_abstract(f, cube);
        self.refd(r)
    }

    /// `Cudd_bddAndAbstract(bdd, f, g, acube)`.
    fn and_abs(&mut self, f: DdNode, g: DdNode, v: V) -> Option<DdNode> {
        let cube = self.cube(v);
        let r = self.bdd.bdd_and_abstract(f, g, cube);
        self.refd(r)
    }

    fn deref(&mut self, f: DdNode) {
        self.bdd.recursive_deref(f);
    }

    /// `fprintf(stdout, label); Cudd_PrintDebug(bdd, f, nvars, pr)`.
    fn show(&mut self, label: &str, f: DdNode, nvars: i32) {
        printf!("{}", label);
        let pr = self.stats.pr;
        self.bdd.print_debug(Some(f), nvars, pr);
    }

    /// `p = new_m-1 \ ... ; U[m-1] = U[m-1] - Uin; new[m-1] = exists_y U[m-1]`
    /// (the epilogue shared by trellis, rhombus and hourglass).
    fn prune_left(&mut self, m: usize, uin: DdNode) -> Option<()> {
        if uin != self.zero() {
            // U^{m-1}(x,y) = U^{m-1}(x,y)-Uin(x,y)
            let p = self.and(self.u[m - 1], uin.not())?;
            self.deref(self.u[m - 1]);
            self.u[m - 1] = p;
            // new^{m-1}(x,y) = \esists_yU^{m-1}(x,y)
            self.deref(self.new[m - 1]);
            self.new[m - 1] = self.exist(self.u[m - 1], V::Y)?;
        }
        Some(())
    }

    /// `U^{m}(x,y) = U^{m}(x,y)-Uout(x,y)` (epilogue of the push functions).
    fn prune_right(&mut self, m: usize, uout: DdNode) -> Option<()> {
        if uout != self.zero() {
            let p = self.and(self.u[m], uout.not())?;
            self.deref(self.u[m]);
            self.u[m] = p;
        }
        Some(())
    }
}

/*---------------------------------------------------------------------------*/
/* Definition of exported functions                                          */
/*---------------------------------------------------------------------------*/

/// Port of `Ntr_maximum01Flow`: symbolic BFS-based maximum (0-1) flow.
///
/// Implements Dinits's algorithm for (0-1) max flow, using BDDs and a
/// symbolic technique to trace multiple edge-disjoint augmenting paths to
/// complete a phase. `sx` / `ty` are the source and sink, `e` the edge
/// relation, `x` / `y` the variables encoding the from / to node of an edge,
/// and `z` another set of variables. Returns the maximum flow and sets the
/// flow relation `f` and the cutset relation `cut` as side effects; returns
/// -1 if an operation failed (C cannot fail here).
#[doc(alias = "Ntr_maximum01Flow")]
#[allow(clippy::too_many_arguments)]
pub fn ntr_maximum01_flow(
    bdd: &mut DdManager,
    sx: DdNode,
    ty: DdNode,
    e: DdNode,
    f: &mut Option<DdNode>,
    cut: &mut Option<DdNode>,
    x: &[DdNode],
    y: &[DdNode],
    z: &[DdNode],
    n: i32,
    pr: i32,
) -> f64 {
    let nu = n.max(0) as usize;
    let (x, y, z) = (&x[..nu], &y[..nu], &z[..nu]);
    let one = bdd.read_one();
    let mut fl = Flow {
        bdd,
        x,
        y,
        z,
        n,
        xcube: one,
        ycube: one,
        zcube: one,
        pryz: one,
        prxz: one,
        f: one,
        // Allocate arrays for new (just reached vertex sets) and U (useful
        // edge sets).
        new: vec![one; MAXLAYER + 1],
        u: vec![one; MAXLAYER + 1],
        // Initialize debugging structure.
        stats: FlowStats {
            pr,
            start_time: util_cpu_time(),
            phases: 0,
            layers: 0,
            fpit: 0,
        },
    };
    let ms = maximum01_flow(&mut fl, sx, ty, e, cut);
    *f = Some(fl.f);
    ms.unwrap_or(-1.0)
}

/// `util_print_time(util_cpu_time() - start_time)`.
fn since(start_time: i64) -> String {
    util_print_time((util_cpu_time() - start_time).max(0) as u64)
}

/// The body of `Ntr_maximum01Flow`.
fn maximum01_flow(fl: &mut Flow, sx: DdNode, ty: DdNode, mut e: DdNode, cut: &mut Option<DdNode>) -> Option<f64> {
    let pr = fl.stats.pr;
    let n = fl.n;
    let zero = fl.zero();

    // Initialize xcube, ycube, and zcube (for abstractions).
    let r = fl.bdd.bdd_compute_cube(fl.x, None, n);
    fl.xcube = fl.refd(r)?;
    let r = fl.bdd.bdd_compute_cube(fl.y, None, n);
    fl.ycube = fl.refd(r)?;
    let r = fl.bdd.bdd_compute_cube(fl.z, None, n);
    fl.zcube = fl.refd(r)?;
    // Build the BDD for the priority functions.
    let r = fl.bdd.dxygtdxz(n, fl.x, fl.y, fl.z);
    fl.pryz = fl.refd(r)?;
    let r = fl.bdd.dxygtdyz(n, fl.x, fl.y, fl.z);
    fl.prxz = fl.refd(r)?;
    // Now "randomize" by shuffling the x variables in pryz and the y
    // variables in prxz.
    let r = fl.bdd.bdd_adj_permute_x(fl.pryz, fl.x, n);
    let p = fl.refd(r)?;
    fl.deref(fl.pryz);
    fl.pryz = p;
    if pr > 2 {
        fl.show("pryz", fl.pryz, n * 3);
    }
    let r = fl.bdd.bdd_adj_permute_x(fl.prxz, fl.y, n);
    let p = fl.refd(r)?;
    fl.deref(fl.prxz);
    fl.prxz = p;
    if pr > 2 {
        fl.show("prxz", fl.prxz, n * 3);
    }

    if PRUNE {
        // Build the edge don't care set and prune E. The edge don't care
        // set consists of the edges into the source(s), the edges out of the
        // sink(s), and the self-loops. These edges cannot contribute to the
        // maximum flow.
        let p = fl.swap(sx, V::X, V::Y)?;
        let q = fl.swap(ty, V::X, V::Y)?;
        let r = fl.or(p, q)?;
        fl.deref(p);
        fl.deref(q);
        let res = fl.bdd.xeqy(n, fl.x, fl.y);
        let p = fl.refd(res)?;
        let edc = fl.or(p, r)?;
        fl.deref(p);
        fl.deref(r);
        if pr > 2 {
            fl.show("EDC", edc, n << 1);
        }
        let p = fl.and(e, edc.not())?;
        fl.deref(edc);
        if pr > 0 {
            fl.show("Given  E", e, n << 1);
        }
        e = p;
        if pr > 0 {
            fl.show("Pruned E", e, n << 1);
        }
    }

    // Compute fanin of sink node t: it is an upper bound for the flow.
    let fit = fl.and(e, ty)?;
    if pr > 2 {
        // Compute fanout of source node s.
        let fos = fl.and(e, sx)?;
        fl.show("fos", fos, n << 1);
        fl.deref(fos);
        fl.show("fit", fit, n << 1);
    }
    // t(x) is used to check for termination of forward traversal.
    let tx = fl.swap(ty, V::X, V::Y)?;

    // \KW{Procedure}\ \ \PC{maximum\_flow}$(s,t,E(x,y))
    fl.f = zero;
    fl.bdd.ref_(zero);
    let mut i = 1;
    'phases: while i < MAXPHASE {
        fl.stats.phases += 1;
        if pr > 0 {
            printf!("## Starting Phase {} at time = {}\n", i, since(fl.stats.start_time));
        }
        // new[0](x) = s(x);U^0(x,y)=E(x,y)\cdot s(x) \cdot \overline{F(x,y)};
        // reached=s; new[1](x)=\exists_xU^0(x,y);
        fl.new[0] = sx;
        fl.bdd.ref_(sx);
        let p = fl.and(sx, fl.f.not())?;
        fl.u[0] = fl.and(p, e)?;
        fl.deref(p);
        let mut reached = sx;
        fl.bdd.ref_(reached);
        let r = fl.exist(fl.u[0], V::X)?;
        fl.deref(fl.u[0]);
        let q = fl.swap(r, V::X, V::Y)?;
        fl.deref(r);
        fl.new[1] = fl.and(q, reached.not())?;
        fl.deref(q);
        if pr > 0 {
            fl.show("neW[1]", fl.new[1], n);
        }
        let mut l = 1;
        // (The layer loop either leaves the phase loop -- flow is maximum --
        // or reaches the sink and goes on to endLayers.)
        loop {
            if l >= MAXLAYER {
                eprintf!("ERROR! MAXLAYER exceeded.\n");
                crate::c_exit(3);
            }
            if fl.new[l] == zero {
                // flow is maximum
                // cut=reached(x) \cdot E(x,y) \cdot \overline{reached(y)}
                let p = fl.and(reached, e)?;
                let q = fl.swap(reached, V::X, V::Y)?;
                *cut = Some(fl.and(p, q.not())?);
                fl.deref(p);
                fl.deref(q);
                fl.deref(reached);
                for j in 0..=l {
                    fl.deref(fl.new[j]);
                }
                break 'phases;
            }
            // As soon as we touch one sink node we stop traversal.
            // \KW{if} ($t\cdot new^{l} \neq 0$)
            if fl.bdd.bdd_leq(tx, fl.new[l].not()) == 0 {
                fl.deref(reached);
                maximal_pull(fl, l - 1, ty, e)?;
                break;
            }
            fl.stats.layers += 1;
            if pr > 2 {
                printf!("===== Layer {} =====\n", l);
            }
            // reached(x) = reached(x) + new^l(x)
            let w = fl.or(reached, fl.new[l])?;
            fl.deref(reached);
            reached = w;
            // I(y) = \exists_x((E(x,y) \cdot \overline{F(x,y)})
            //        \cdot new^l(x))
            let p = fl.and(e, fl.f.not())?;
            let ii = fl.and_abs(p, fl.new[l], V::X)?;
            if pr > 3 {
                fl.show("I", ii, n);
            }
            fl.deref(p);
            // rF(x)= I(x) \cdot \overline{reached(x)})
            let p = fl.swap(ii, V::X, V::Y)?;
            fl.deref(ii);
            let r_f = fl.and(p, reached.not())?;
            fl.deref(p);
            if pr > 2 {
                fl.show("rF", r_f, n);
            }
            // P(x) = \exists_{y}(F(x,y) \cdot new^l(y))
            let p = fl.swap(fl.new[l], V::X, V::Y)?;
            let pp = fl.and_abs(fl.f, p, V::Y)?;
            fl.deref(p);
            // rB(x) = P(x) \cdot \overline{reached(x)})
            let r_b = fl.and(pp, reached.not())?;
            fl.deref(pp);
            if pr > 2 {
                fl.show("rB", r_b, n);
            }
            // new^{l+1}(x) = rF(x) + rB(x)
            fl.new[l + 1] = fl.or(r_f, r_b)?;
            fl.deref(r_b);
            fl.deref(r_f);
            if pr > 0 {
                fl.show(&format!("new[{}]", l + 1), fl.new[l + 1], n);
            }
            l += 1;
        } // start next layer

        // endLayers:
        maximal_push(fl, l - 1)?;
        for j in 0..l {
            fl.deref(fl.u[j]);
            fl.deref(fl.new[j]);
        }
        fl.deref(fl.new[l]);
        if pr > 0 {
            let p = fl.and(sx, fl.f)?;
            let ms = fl.bdd.count_minterm(p, n << 1);
            printf!("# Flow out of s: {}\n", fmt_g6(ms));
            fl.deref(p);
        }
        if fl.bdd.bdd_leq(fit, fl.f) != 0 {
            *cut = Some(fit);
            fl.bdd.ref_(fit);
            break 'phases;
        }
        i += 1;
    } // start next phase
    if i == MAXPHASE {
        eprintf!("ERROR! MAXPHASE exceeded.\n");
    }

    // Last phase is completed --- print flow results.
    // endPhases:
    fl.deref(tx);
    let q = fl.and(fl.f, sx)?;
    let ms = fl.bdd.count_minterm(q, n << 1);
    fl.deref(q);
    let q = fl.and(fl.f, ty)?;
    let mt = fl.bdd.count_minterm(q, n << 1);
    fl.deref(q);

    if pr > 1 {
        printf!("Mt= {}, Ms= {} \n", fmt_g6(mt), fmt_g6(ms));
    }
    if pr > 3 {
        fl.show("pryz", fl.pryz, n * 3);
        fl.show("prxz", fl.prxz, n * 3);
    }
    if pr > 0 {
        printf!("#### Stats for maximum_flow ####\n");
        printf!("{} variables {} of which x[i]\n", fl.bdd.read_size(), n);
        printf!("time       = {}\n", since(fl.stats.start_time));
        printf!("phases     = {}\n", fl.stats.phases);
        printf!("layers     = {}\n", fl.stats.layers);
        printf!("FP iter.   = {}\n", fl.stats.fpit);
    }

    fl.deref(fit);
    fl.deref(fl.pryz);
    fl.deref(fl.prxz);
    fl.deref(fl.xcube);
    fl.deref(fl.ycube);
    fl.deref(fl.zcube);
    if PRUNE {
        fl.deref(e);
    }
    Some(ms)
}

/*---------------------------------------------------------------------------*/
/* Definition of static functions                                            */
/*---------------------------------------------------------------------------*/

/// Port of `maximal_pull`: selects set of edge-disjoint paths from layered
/// network. Called when the layered graph reaches a sink; the new sets are
/// used to compute the set of useful edges exiting each layer to the right.
/// In each layer, [`propagate_maximal_flow`] selects a maximal subset of
/// these useful edges, which is then used to prune new and U.
fn maximal_pull(fl: &mut Flow, l: usize, ty: DdNode, e: DdNode) -> Option<()> {
    let pr = fl.stats.pr;
    let n = fl.n;

    // The useful edges of the last layer are all the empty edges into the
    // sink(s) from new[l].
    // U^{l}(x,y) = t(y)\cdot \overline{F(x,y)}\cdot E(x,y)\cdot new^{l}(x)
    let p = fl.and(e, fl.f.not())?;
    let q = fl.and(fl.new[l], p)?;
    fl.deref(p);
    fl.u[l] = fl.and(ty, q)?;
    fl.deref(q);
    if pr > 1 {
        fl.show(&format!("U[{}]", l), fl.u[l], n << 1);
    }
    // Eliminate from new[l] the states with no paths to the sink(s).
    // new^{l}(x)=\exists_y U^{l}(x,y)
    fl.deref(fl.new[l]);
    fl.new[l] = fl.exist(fl.u[l], V::Y)?;

    for m in (1..=l).rev() {
        // Find usable backward edges from level m-1 to level m.
        // UB(x,y) = new^{m}(x) \cdot F(x,y) \cdot new^{m-1}(y)
        let r = fl.swap(fl.new[m - 1], V::X, V::Y)?;
        let q = fl.and(r, fl.f)?;
        fl.deref(r);
        let ub = fl.and(fl.new[m], q)?;
        fl.deref(q);
        if pr > 2 {
            fl.show("UB", ub, n << 1);
        }
        // Find usable forward edges.
        // UF(x,y) = new^{m}(y) \cdot \overline{F(x,y)} \cdot E(x,y)
        // \cdot new^{m-1}(x)
        let p = fl.and(e, fl.f.not())?;
        let q = fl.and(fl.new[m - 1], p)?;
        fl.deref(p);
        let r = fl.swap(fl.new[m], V::X, V::Y)?;
        let uf = fl.and(r, q)?;
        fl.deref(q);
        fl.deref(r);
        if pr > 2 {
            fl.show("UF", uf, n << 1);
        }
        // U^{m-1}(x,y) = UB(y,x) + UF(x,y)
        let r = fl.swap(ub, V::X, V::Y)?;
        fl.deref(ub);
        fl.u[m - 1] = fl.or(uf, r)?;
        fl.deref(uf);
        fl.deref(r);
        if pr > 2 {
            fl.show(&format!("U[{}]", m - 1), fl.u[m - 1], n << 1);
        }
        // new[m-1](x) = \exists_{y}U^{m-1}(x,y)
        fl.deref(fl.new[m - 1]);
        fl.new[m - 1] = fl.exist(fl.u[m - 1], V::Y)?;
        // Compute maximal disjoint interlayer edge set.
        propagate_maximal_flow(fl, m)?;
        if pr > 0 {
            fl.show(&format!("U[{}]", m - 1), fl.u[m - 1], n << 1);
        }
    } // prune next layer
    Some(())
}

/// Port of `propagate_maximal_flow`: pulls flow through a bilayer, pruning
/// `U[m-1]` (and `new[m-1]`) so that the edges in `U[m]` drain all the flow
/// supplied by the edges in `U[m-1]`. Chooses rhombus, hourglass or trellis
/// according to the "shape" of the layers.
fn propagate_maximal_flow(fl: &mut Flow, m: usize) -> Option<()> {
    let pr = fl.stats.pr;
    let n = fl.n;

    let mtl = fl.bdd.count_minterm(fl.new[m - 1], n);
    let mtc = fl.bdd.count_minterm(fl.new[m], n);

    // rN(y) = \exists_x U^{m}(x,y)
    let r_n = fl.exist(fl.u[m], V::X)?;
    let mtr = fl.bdd.count_minterm(r_n, n);
    fl.deref(r_n);

    if pr > 0 {
        printf!(
            "layer = {} mtl = {}  mtc = {}  mtr = {}",
            m,
            fmt_g6(mtl),
            fmt_g6(mtc),
            fmt_g6(mtr)
        );
    }
    if (mtc > MANY_TIMES * mtl) || (mtc > MANY_TIMES * mtr) {
        if pr > 0 {
            printf!(" R\n");
        }
        rhombus(fl, m)
    } else if mtr > MANY_TIMES * mtc {
        if pr > 0 {
            printf!(" H\n");
        }
        hourglass(fl, m)
    } else {
        if pr > 0 {
            printf!(" T\n");
        }
        trellis(fl, m)
    }
}

/// `Uout = U[m]; Uin = U[m-1]` (referenced), with their traces: the
/// prologue of all six bilayer functions. `lvl` is the verbosity above
/// which they are printed.
fn bilayer_start(fl: &mut Flow, m: usize, lvl: i32) -> (DdNode, DdNode) {
    let n = fl.n;
    // Uout(x,y)=U^m(x,y)
    let uout = fl.u[m];
    fl.bdd.ref_(uout);
    if fl.stats.pr > lvl {
        fl.show("Uout", uout, n << 1);
    }
    // Uin(x,y)=U^{m-1}(x,y)
    let uin = fl.u[m - 1];
    fl.bdd.ref_(uin);
    if fl.stats.pr > lvl {
        fl.show("Uin", uin, n << 1);
    }
    (uout, uin)
}

/// `X(x,y) = A(x,y) \cdot \overline{\exists_{z}(A'(.,.) \cdot \Pi)}`: the
/// "left-unique / right-unique" step, where `A'` is `A` with `s1` and `s2`
/// swapped and `pri` is the priority function.
fn unique(fl: &mut Flow, a: DdNode, s1: V, s2: V, pri: DdNode) -> Option<DdNode> {
    let p = fl.swap(a, s1, s2)?;
    let r = fl.and_abs(p, pri, V::Z)?;
    fl.deref(p);
    let res = fl.and(a, r.not())?;
    fl.deref(r);
    Some(res)
}

/// `Ml(y)=\exists_{x}A(x,y); P(x,y)=Ml(x)\cdot Uout(x,y)`.
fn matched_pairs(fl: &mut Flow, a: DdNode, uout: DdNode) -> Option<DdNode> {
    let pr = fl.stats.pr;
    let n = fl.n;
    // Ml(y)=\exists_{x}A(x,y)
    let ml = fl.exist(a, V::X)?;
    if pr > 3 {
        fl.show("Ml", ml, n);
    }
    // P(x,y)=Ml(x)\cdot Uout(x,y)
    let p = fl.swap(ml, V::X, V::Y)?;
    let pp = fl.and(p, uout)?;
    fl.deref(p);
    fl.deref(ml);
    if pr > 3 {
        fl.show("P", pp, n << 1);
    }
    Some(pp)
}

/// `A = A - B` with trace `label` at verbosity > 3; consumes the old `A`.
fn minus(fl: &mut Flow, a: DdNode, b: DdNode, label: &str, lvl: i32) -> Option<DdNode> {
    let p = fl.and(a, b.not())?;
    fl.deref(a);
    if fl.stats.pr > lvl {
        fl.show(label, p, fl.n << 1);
    }
    Some(p)
}

/// Port of `trellis`: selects edges from a trellis-type bilayer. Used to
/// pull flow. First a matching is found in the left layer. Then the paths
/// are extended (if possible) through the right layer. This process is
/// repeated until a maximal flow is found.
fn trellis(fl: &mut Flow, m: usize) -> Option<()> {
    let pr = fl.stats.pr;
    let n = fl.n;
    let zero = fl.zero();

    let (mut uout, mut uin) = bilayer_start(fl, m, 3);

    let mut k = 0;
    while k < MAXFPIT {
        fl.stats.fpit += 1;
        // LU(x,y)=Uin(x,y)\cdot\overline{\exists_{z}(Uin(z,y)\cdot\Pi(x,z))}
        let lu = unique(fl, uin, V::X, V::Z, fl.prxz)?;
        if pr > 3 {
            fl.show("LU", lu, n << 1);
        }
        // D(x,y)= LU(x,y)\cdot \overline{\exists_{z}(LU(x,z)\cdot \Pi(y,z))}
        let mut d = unique(fl, lu, V::Y, V::Z, fl.pryz)?;
        fl.deref(lu);
        if pr > 3 {
            fl.show("D", d, n << 1);
        }
        // Ml(y)=\exists_{x}D(x,y); P(x,y)=Ml(x)\cdot Uout(x,y)
        let pp = matched_pairs(fl, d, uout)?;
        // RU(x,y)= P(x,y)\cdot \overline{\exists_{z}(P(x,z)\cdot \Pi(y,z))}
        let ru = unique(fl, pp, V::Y, V::Z, fl.pryz)?;
        fl.deref(pp);
        if pr > 3 {
            fl.show("RU", ru, n << 1);
        }
        // Mr(x)=\exists_{y}RU(x,y)
        let mr = fl.exist(ru, V::Y)?;
        if pr > 3 {
            fl.show("Mr", mr, n);
        }
        // D(x,y)=D(x,y)\cdot Mr(y)
        let p = fl.swap(mr, V::X, V::Y)?;
        fl.deref(mr);
        let q = fl.and(d, p)?;
        fl.deref(p);
        fl.deref(d);
        d = q;
        if pr > 3 {
            fl.show("D", d, n << 1);
        }
        // Uin(x,y)=Uin(x,y)-D(x,y)
        uin = minus(fl, uin, d, "Uin", 3)?;
        // Uout(x,y)=Uout(x,y)-RU(x,y)
        let p = fl.and(uout, ru.not())?;
        fl.deref(uout);
        fl.deref(ru);
        uout = p;
        if pr > 3 {
            fl.show("Uout", uout, n << 1);
        }
        // \KW{if}(($D(x,y)=zero$)~~\KW{or}~~($Uin(x,y)=zero$)~~\KW{or}
        // ($Uout(x,y)=zero$))~~KW{break}
        if d == zero || uin == zero || uout == zero {
            fl.deref(d);
            break;
        }
        fl.deref(d);
        k += 1;
    } // Next least fixed point iteration with smaller Uin and Uout
    if k == MAXFPIT {
        eprintf!(
            "Trellis: WARNING! MAXFPIT ({}) exceeded processing Layer {}.\n",
            MAXFPIT,
            m
        );
    }

    fl.prune_left(m, uin)?;
    if pr > 2 {
        fl.show(&format!("U[{}]", m - 1), fl.u[m - 1], n << 1);
        fl.show(&format!("new[{}]", m - 1), fl.new[m - 1], n);
    }

    fl.deref(uin);
    fl.deref(uout);
    Some(())
}

/// Port of `rhombus`: selects edges from a rhombus-type bilayer. Used to
/// pull flow. Makes the left layer left-unique and the right layer
/// right-unique. Prunes and repeats until convergence to a maximal flow.
fn rhombus(fl: &mut Flow, m: usize) -> Option<()> {
    let pr = fl.stats.pr;
    let n = fl.n;
    let zero = fl.zero();

    let (mut uout, mut uin) = bilayer_start(fl, m, 3);

    let mut k = 0;
    while k < MAXFPIT {
        fl.stats.fpit += 1;
        // LU(x,y)=Uin(x,y)\cdot\overline{\exists_{z}(Uin(z,y)\cdot\Pi(x,z))}
        let mut lu = unique(fl, uin, V::X, V::Z, fl.prxz)?;
        if pr > 3 {
            fl.show("LU", lu, n << 1);
        }
        // Ml(y)=\exists_{x}LU(x,y); P(x,y)=Ml(x)\cdot Uout(x,y)
        let pp = matched_pairs(fl, lu, uout)?;
        // RU(x,y)= P(x,y)\cdot \overline{\exists_{z}(P(x,z)\cdot \Pi(y,z))}
        let ru = unique(fl, pp, V::Y, V::Z, fl.pryz)?;
        fl.deref(pp);
        if pr > 3 {
            fl.show("RU", ru, n << 1);
        }
        // Mr(x)=\exists_{y}RU(x,y)
        let mr = fl.exist(ru, V::Y)?;
        if pr > 3 {
            fl.show("Mr", mr, n);
        }
        // LU(x,y)=LU(x,y)\cdot Mr(y)
        let p = fl.swap(mr, V::X, V::Y)?;
        fl.deref(mr);
        let q = fl.and(lu, p)?;
        fl.deref(p);
        fl.deref(lu);
        lu = q;
        if pr > 3 {
            fl.show("LU", lu, n << 1);
        }
        // Uin(x,y)=Uin(x,y)-LU(x,y)
        uin = minus(fl, uin, lu, "Uin", 3)?;
        // Uout(x,y)=Uout(x,y)-RU(x,y)
        let p = fl.and(uout, ru.not())?;
        fl.deref(uout);
        fl.deref(ru);
        uout = p;
        if pr > 3 {
            fl.show("Uout", uout, n << 1);
        }
        // \KW{if}(($LU(x,y)=zero$)~~\KW{or}~~($Uin(x,y)=zero$)~~\KW{or}
        // ($Uout(x,y)=zero$))~~KW{break}
        if lu == zero || uin == zero || uout == zero {
            fl.deref(lu);
            break;
        }
        fl.deref(lu);
        k += 1;
    } // Next least fixed point iteration with smaller Uin and Uout
    if k == MAXFPIT {
        eprintf!(
            "Rhombus: WARNING! MAXFPIT ({}) exceeded processing Layer {}.\n",
            MAXFPIT,
            m
        );
    }

    fl.prune_left(m, uin)?;
    if pr > 2 {
        fl.show(&format!("U[{}]", m - 1), fl.u[m - 1], n << 1);
        fl.show(&format!("new[{}]", m - 1), fl.new[m - 1], n);
    }

    fl.deref(uin);
    fl.deref(uout);
    Some(())
}

/// `przy`: the priority function built by `hourglass` and `hourglassPush`.
fn build_przy(fl: &mut Flow) -> Option<DdNode> {
    let p = fl.swap(fl.pryz, V::Y, V::Z)?;
    let r = fl.bdd.bdd_adj_permute_x(p, fl.x, fl.n);
    let przy = fl.refd(r)?;
    fl.deref(p);
    if fl.stats.pr > 2 {
        fl.show("przy", przy, fl.n * 3);
    }
    Some(przy)
}

/// One fixed-point iteration of `hourglass` / `hourglassPush` (identical in
/// C): returns the new `P` (referenced), updating `uin` and `uout`.
fn hourglass_step(fl: &mut Flow, przy: DdNode, uin: &mut DdNode, uout: &mut DdNode) -> Option<DdNode> {
    let pr = fl.stats.pr;
    let n = fl.n;

    // P(x,y,z)=Uin(x,y)\cdot Uout(y,z)
    let p = fl.swap(*uout, V::Y, V::Z)?;
    if pr > 2 {
        fl.show("p", p, n << 1);
    }
    let q = fl.swap(p, V::X, V::Y)?;
    fl.deref(p);
    if pr > 2 {
        fl.show("q", q, n << 1);
    }
    let mut pp = fl.and(*uin, q)?;
    fl.deref(q);
    if pr > 1 {
        fl.show("P", pp, n * 3);
    }
    // PA(x,z)=\exists_yP(x,y,z)
    let pa = fl.exist(pp, V::Y)?;
    if pr > 2 {
        fl.show("PA", pa, n << 1);
    }
    if pr > 3 {
        let p = fl.exist(pa, V::X)?;
        fl.show("p", p, n);
        fl.deref(p);
        let p = fl.exist(pa, V::Z)?;
        fl.show("p", p, n);
        fl.deref(p);
    }
    // Q(x,z)= PA(x,z)\cdot \overline{\exists_{y}(PA(x,y)\cdot \Pi(z,y))}
    let p = fl.swap(pa, V::Y, V::Z)?;
    let r = fl.and_abs(p, przy, V::Y)?;
    fl.deref(p);
    let qq = fl.and(pa, r.not())?;
    fl.deref(r);
    fl.deref(pa);
    if pr > 2 {
        fl.show("Q", qq, n << 1);
    }
    if pr > 3 {
        let p = fl.exist(qq, V::X)?;
        fl.show("p", p, n);
        fl.deref(p);
    }
    // D(x,z)= Q(x,z)\cdot \overline{\exists_{y}(Q(y,z)\cdot \Pi(x,y))}
    let p = fl.swap(qq, V::X, V::Y)?;
    let q = fl.swap(fl.prxz, V::Y, V::Z)?;
    let r = fl.and_abs(p, q, V::Y)?;
    fl.deref(p);
    fl.deref(q);
    let d = fl.and(qq, r.not())?;
    fl.deref(r);
    fl.deref(qq);
    if pr > 1 {
        fl.show("D", d, n << 1);
    }
    // P(x,y,z)=P(x,y,z)\cdot D(x,z)
    let p = fl.and(pp, d)?;
    fl.deref(d);
    fl.deref(pp);
    pp = p;
    if pr > 2 {
        fl.show("P", pp, n * 3);
    }
    // Uin(x,y)=Uin(x,y)-\exists_zP(x,y,z)
    let p = fl.exist(pp, V::Z)?;
    if pr > 3 {
        fl.show("p", p, n << 1);
    }
    let q = fl.and(*uin, p.not())?;
    fl.deref(p);
    fl.deref(*uin);
    *uin = q;
    if pr > 1 {
        fl.show("Uin", *uin, n << 1);
    }
    // Uout(x,y)=Uout(x,y)-\exists_zP(z,x,y)
    let p = fl.swap(pp, V::X, V::Y)?;
    if pr > 3 {
        fl.show("p", p, n * 3);
    }
    let r = fl.swap(p, V::Y, V::Z)?;
    fl.deref(p);
    if pr > 3 {
        fl.show("r", r, n * 3);
    }
    let p = fl.exist(r, V::Z)?;
    fl.deref(r);
    if pr > 3 {
        fl.show("p", p, n << 1);
    }
    let q = fl.and(*uout, p.not())?;
    fl.deref(p);
    fl.deref(*uout);
    *uout = q;
    if pr > 1 {
        fl.show("Uout", *uout, n << 1);
    }
    Some(pp)
}

/// Port of `hourglass`: selects edges from a hourglass-type bilayer. Used
/// to pull flow. Method described in paper. More general, but more
/// expensive than the others.
fn hourglass(fl: &mut Flow, m: usize) -> Option<()> {
    let pr = fl.stats.pr;
    let n = fl.n;
    let zero = fl.zero();

    // Build priority function.
    let przy = build_przy(fl)?;

    let (mut uout, mut uin) = bilayer_start(fl, m, 1);

    let mut k = 0;
    while k < MAXFPIT {
        fl.stats.fpit += 1;
        let pp = hourglass_step(fl, przy, &mut uin, &mut uout)?;
        // \KW{if}(($P(x,y,z)=zero$)~~\KW{or}~~($Uin(x,y)=zero$)~~\KW{or}
        // ($Uout(x,y)=zero$))~~KW{break}
        if pp == zero || uin == zero || uout == zero {
            fl.deref(pp);
            break;
        }
        fl.deref(pp);
        k += 1;
    } // Next least fixed point iteration with smaller P
    if k == MAXFPIT {
        eprintf!(
            "Hourglass: WARNING! MAXFPIT ({}) exceeded processing Layer {}.\n",
            MAXFPIT,
            m
        );
    }

    fl.prune_left(m, uin)?;
    if pr > 1 {
        fl.show(&format!("U[{}]", m - 1), fl.u[m - 1], n << 1);
        fl.show(&format!("new[{}]", m - 1), fl.new[m - 1], n);
    }

    fl.deref(uin);
    fl.deref(uout);
    fl.deref(przy);
    Some(())
}

/// `F(x,y) = F(x,y) + A(x,y) \cdot \overline{F(y,x)}` followed by
/// `F(x,y) = F(x,y) - A(y,x)`, with traces at verbosity > `lvl1` / `lvl2`.
fn push_layer(fl: &mut Flow, a: DdNode, lvl1: i32, lvl2: i32) -> Option<()> {
    let pr = fl.stats.pr;
    let n = fl.n;
    let p = fl.swap(fl.f, V::X, V::Y)?;
    let q = fl.and(p.not(), a)?;
    fl.deref(p);
    let r = fl.or(fl.f, q)?;
    fl.deref(q);
    fl.deref(fl.f);
    fl.f = r;
    if pr > lvl1 {
        fl.show("F", fl.f, n << 1);
    }
    let r = fl.swap(a, V::X, V::Y)?;
    let q = fl.and(fl.f, r.not())?;
    fl.deref(r);
    fl.deref(fl.f);
    fl.f = q;
    if pr > lvl2 {
        fl.show("F", fl.f, n << 1);
    }
    Some(())
}

/// Port of `maximal_push`: pushes flow through useful edges.
#[allow(clippy::neg_cmp_op_on_partial_ord)] // C: !(mtr > MANY_TIMES * mtl)
fn maximal_push(fl: &mut Flow, l: usize) -> Option<()> {
    let pr = fl.stats.pr;
    let n = fl.n;

    if l == 0 {
        // F(x,y) = F(x,y) + U^{0}(x,y)
        let q = fl.or(fl.f, fl.u[0])?;
        fl.deref(fl.f);
        fl.f = q;
        if pr > 3 {
            fl.show("F", fl.f, n << 1);
        }
        return Some(());
    }

    for m in 1..l {
        // lN(x) = \exists_y U^{m-1}(x,y)
        let l_n = fl.exist(fl.u[m - 1], V::Y)?;
        let mtl = fl.bdd.count_minterm(l_n, n);
        fl.deref(l_n);

        // cN(y) = \exists_x U^{m-1}(x,y)
        let c_n = fl.exist(fl.u[m - 1], V::X)?;
        let mtc = fl.bdd.count_minterm(c_n, n);
        fl.deref(c_n);

        // rN(y) = \exists_x U^{m}(x,y)
        let r_n = fl.exist(fl.u[m], V::X)?;
        let mtr = fl.bdd.count_minterm(r_n, n);
        fl.deref(r_n);

        if pr > 0 {
            printf!(
                "layer = {} mtl = {}  mtc = {}  mtr = {}",
                m,
                fmt_g6(mtl),
                fmt_g6(mtc),
                fmt_g6(mtr)
            );
        }
        if (mtc > MANY_TIMES * mtl) && !(mtr > MANY_TIMES * mtl) {
            if pr > 0 {
                printf!(" R\n");
            }
            rhombus_push(fl, m)?;
        } else if mtl > MANY_TIMES * mtc {
            if pr > 0 {
                printf!(" H\n");
            }
            hourglass_push(fl, m)?;
        } else {
            if pr > 0 {
                printf!(" T\n");
            }
            trellis_push(fl, m)?;
        }

        // F(x,y) = F(x,y) + U^{m-1}(x,y) \cdot \overline{F(y,x)}
        // F(x,y) = F(x,y) - U^{m-1}(y,x)
        push_layer(fl, fl.u[m - 1], 3, 3)?;
    } // Push maximal flow to next layer

    // F(x,y)=F(x,y)+U^{l-1}(x,y)\cdot\overline{F(y,x)}
    // F(y,x)=F(y,x)-U^{l-1}(x,y)
    push_layer(fl, fl.u[l - 1], 3, 1)?;

    // UT(x,y)=\exists_y(U^{l-1}(y,x))\cdot U^{l}(x,y)
    let p = fl.exist(fl.u[l - 1], V::X)?;
    if pr > 4 {
        fl.show("p", p, n);
    }
    let q = fl.swap(p, V::X, V::Y)?;
    fl.deref(p);
    if pr > 4 {
        fl.show("q", q, n);
    }
    let ut = fl.and(fl.u[l], q)?;
    fl.deref(q);
    if pr > 2 {
        fl.show("UT", ut, n << 1);
    }

    // F(x,y)=F(x,y)+UT(x,y)\cdot\overline{F(y,x)}
    // F(y,x)=F(y,x)-UT(x,y)
    let p = fl.swap(fl.f, V::X, V::Y)?;
    let q = fl.and(p.not(), ut)?;
    fl.deref(p);
    let r = fl.or(fl.f, q)?;
    fl.deref(q);
    fl.deref(fl.f);
    fl.f = r;
    if pr > 3 {
        fl.show("F", fl.f, n << 1);
    }
    let r = fl.swap(ut, V::X, V::Y)?;
    fl.deref(ut);
    let q = fl.and(fl.f, r.not())?;
    fl.deref(r);
    fl.deref(fl.f);
    fl.f = q;
    if pr > 1 {
        fl.show("F", fl.f, n << 1);
    }
    Some(())
}

/// Port of `trellisPush`: pushes flow through a trellis.
fn trellis_push(fl: &mut Flow, m: usize) -> Option<()> {
    let pr = fl.stats.pr;
    let n = fl.n;
    let zero = fl.zero();

    let (mut uout, mut uin) = bilayer_start(fl, m, 3);

    let mut i = 0;
    while i < MAXFPIT {
        fl.stats.fpit += 1;
        // LU(x,y)=Uin(x,y)\cdot\overline{\exists_{z}(Uin(z,y)\cdot\Pi(x,z))}
        let lu = unique(fl, uin, V::X, V::Z, fl.prxz)?;
        if pr > 3 {
            fl.show("LU", lu, n << 1);
        }
        // Ml(y)=\exists_{x}LU(x,y); P(x,y)=Ml(x)\cdot Uout(x,y)
        let pp = matched_pairs(fl, lu, uout)?;
        // RU(x,y)= P(x,y)\cdot \overline{\exists_{z}(P(x,z)\cdot \Pi(y,z))}
        let ru = unique(fl, pp, V::Y, V::Z, fl.pryz)?;
        fl.deref(pp);
        if pr > 3 {
            fl.show("RU", ru, n << 1);
        }
        // Uin(x,y)=Uin(x,y)-LU(x,y)
        uin = minus(fl, uin, lu, "Uin", 3)?;
        // Uout(x,y)=Uout(x,y)-RU(x,y)
        let p = fl.and(uout, ru.not())?;
        fl.deref(uout);
        fl.deref(ru);
        uout = p;
        if pr > 3 {
            fl.show("Uout", uout, n << 1);
        }
        // \KW{if}(($LU(x,y)=zero$)~~\KW{or}~~($Uin(x,y)=zero$))~~KW{break}
        if lu == zero || uin == zero {
            fl.deref(lu);
            break;
        }
        fl.deref(lu);
        i += 1;
    } // Next least fixed point iteration with smaller Uin and Uout
    if i == MAXFPIT {
        eprintf!("TrellisPush: ERROR! MAXFPIT ({}) exceeded at layer {}.\n", MAXFPIT, m);
    }

    // U^{m}(x,y) = U^{m}(x,y)-Uout(x,y)
    if uout != zero {
        fl.prune_right(m, uout)?;
        if pr > 3 {
            fl.show(&format!("U[{}]", m), fl.u[m], n << 1);
        }
    }

    fl.deref(uin);
    fl.deref(uout);
    Some(())
}

/// Port of `rhombusPush`: pushes flow through a rhombus.
fn rhombus_push(fl: &mut Flow, m: usize) -> Option<()> {
    let pr = fl.stats.pr;
    let n = fl.n;
    let zero = fl.zero();

    let (mut uout, mut uin) = bilayer_start(fl, m, 3);

    let mut i = 0;
    while i < MAXFPIT {
        fl.stats.fpit += 1;
        // RU(x,y)=Uin(x,y)\cdot\overline{\exists_{z}(Uin(x,z)\cdot\Pi(y,z))}
        let ru = unique(fl, uin, V::Y, V::Z, fl.pryz)?;
        if pr > 3 {
            fl.show("RU", ru, n << 1);
        }
        // Ml(y)=\exists_{x}RU(x,y); P(x,y)=Ml(x)\cdot Uout(x,y)
        let pp = matched_pairs(fl, ru, uout)?;
        // LU(x,y)= P(x,y)\cdot \overline{\exists_{z}(P(z,y)\cdot \Pi(x,z))}
        let lu = unique(fl, pp, V::X, V::Z, fl.prxz)?;
        fl.deref(pp);
        if pr > 3 {
            fl.show("LU", lu, n << 1);
        }
        // Uin(x,y)=Uin(x,y)-RU(x,y)
        uin = minus(fl, uin, ru, "Uin", 3)?;
        // Uout(x,y)=Uout(x,y)-LU(x,y)
        let p = fl.and(uout, lu.not())?;
        fl.deref(uout);
        fl.deref(lu);
        uout = p;
        if pr > 3 {
            fl.show("Uout", uout, n << 1);
        }
        // \KW{if}(($RU(x,y)=zero$)~~\KW{or}~~($Uin(x,y)=zero$))~~KW{break}
        if ru == zero || uin == zero {
            fl.deref(ru);
            break;
        }
        fl.deref(ru);
        i += 1;
    } // Next least fixed point iteration with smaller Uin and Uout
    if i == MAXFPIT {
        eprintf!("RhombusPush: ERROR! MAXFPIT ({}) exceeded at layer {}.\n", MAXFPIT, m);
    }

    // U^{m}(x,y) = U^{m}(x,y)-Uout(x,y)
    if uout != zero {
        fl.prune_right(m, uout)?;
        if pr > 3 {
            fl.show(&format!("U[{}]", m), fl.u[m], n << 1);
        }
    }

    fl.deref(uin);
    fl.deref(uout);
    Some(())
}

/// Port of `hourglassPush`: pushes flow through an hourglass.
fn hourglass_push(fl: &mut Flow, m: usize) -> Option<()> {
    let pr = fl.stats.pr;
    let n = fl.n;
    let zero = fl.zero();

    // Build priority function.
    let przy = build_przy(fl)?;

    let (mut uout, mut uin) = bilayer_start(fl, m, 3);

    let mut i = 0;
    while i < MAXFPIT {
        fl.stats.fpit += 1;
        let pp = hourglass_step(fl, przy, &mut uin, &mut uout)?;
        // \KW{if}(($P(x,y,z)=zero$)~~\KW{or}~~($Uin(x,y)=zero$)~~\KW{or}
        // ($Uout(x,y)=zero$))~~KW{break}
        if pp == zero || uin == zero || uout == zero {
            fl.deref(pp);
            break;
        }
        fl.deref(pp);
        i += 1;
    } // Next least fixed point iteration with smaller P
    if i == MAXFPIT {
        eprintf!("HourglassPush: ERROR! MAXFPIT ({}) exceeded at layer {}.\n", MAXFPIT, m);
    }

    // U^{m}(x,y) = U^{m}(x,y)-Uout(x,y)
    fl.prune_right(m, uout)?;
    if pr > 1 {
        fl.show(&format!("U[{}]", m), fl.u[m], n << 1);
    }

    fl.deref(uin);
    fl.deref(uout);
    fl.deref(przy);
    Some(())
}
