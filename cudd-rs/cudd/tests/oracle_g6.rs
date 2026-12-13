//! Oracle tests for dddmp (work package G6): round trips of BDDs, ADDs and
//! CNF formulas through the store and load functions, checked by truth
//! table (and by handle identity when loading into the same manager), the
//! variable matching modes, header loading, the conversion and debug
//! utilities, and the failure paths. `assert_invariants` runs after each
//! test step on every manager whose invariants C keeps (see the notes on
//! the replicated C reference-count bugs below).

mod common;

use common::*;
use cudd::dddmp::*;
use cudd::{DdManager, DdNode};

fn manager(n: usize) -> DdManager {
    DdManager::init(n as u32, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0).unwrap()
}

/// A random BDD over variables `0..n` (referenced).
fn random_bdd(dd: &mut DdManager, rng: &mut Rng, n: usize, depth: usize) -> DdNode {
    let f = if depth == 0 || rng.below(4) == 0 {
        let v = dd.bdd_ith_var(rng.below(n) as i32).unwrap();
        if rng.below(2) == 0 {
            v
        } else {
            v.not()
        }
    } else {
        let a = random_bdd(dd, rng, n, depth - 1);
        let b = random_bdd(dd, rng, n, depth - 1);
        let r = match rng.below(4) {
            0 => dd.bdd_and(a, b).unwrap(),
            1 => dd.bdd_or(a, b).unwrap(),
            2 => dd.bdd_xor(a, b).unwrap(),
            _ => {
                let c = random_bdd(dd, rng, n, depth - 1);
                let r = dd.bdd_ite(a, b, c).unwrap();
                dd.ref_(r);
                dd.recursive_deref(c);
                dd.recursive_deref(a);
                dd.recursive_deref(b);
                return r;
            }
        };
        dd.ref_(r);
        dd.recursive_deref(a);
        dd.recursive_deref(b);
        return r;
    };
    dd.ref_(f);
    f
}

fn names(n: usize) -> Vec<Option<String>> {
    (0..n).map(|i| Some(format!("x{}", i))).collect()
}

fn auxids(n: usize) -> Vec<i32> {
    (0..n as i32).map(|i| 100 + 3 * i).collect()
}

/// A binary load leaves the constant one with one reference less (C bug,
/// replicated: `DddmpCuddDdArrayLoad` dereferences `one` without having
/// referenced it). The tests compensate so that the invariants hold.
fn compensate_binary_load(dd: &mut DdManager, mode: i32) {
    if mode == DDDMP_MODE_BINARY {
        let one = dd.read_one();
        dd.ref_(one);
    }
}

fn store_array(
    dd: &mut DdManager,
    roots: &[DdNode],
    mode: i32,
    varinfo: DddmpVarInfoType,
    with_names: bool,
    with_aux: bool,
) -> Vec<u8> {
    let n = dd.read_size() as usize;
    let mut nm = if with_names { Some(names(n)) } else { None };
    let aux = if with_aux { Some(auxids(n)) } else { None };
    let mut rootnames: Vec<Option<String>> = (0..roots.len()).map(|i| Some(format!("f{}", i))).collect();
    let mut buf: Vec<u8> = Vec::new();
    let r = cudd_bdd_array_store(
        dd,
        Some("oracle"),
        roots.len() as i32,
        roots,
        Some(&mut rootnames),
        nm.as_deref_mut(),
        aux.as_deref(),
        mode,
        varinfo,
        None,
        Some(&mut buf),
    );
    assert_eq!(r, DDDMP_SUCCESS);
    buf
}

#[allow(clippy::too_many_arguments)]
fn load_array(
    dd: &mut DdManager,
    bytes: &[u8],
    rootmatch: DddmpRootMatchType,
    rootnames: Option<&[Option<String>]>,
    varmatch: DddmpVarMatchType,
    varnames: Option<&[Option<String>]>,
    aux: Option<&[i32]>,
    compose: Option<&[i32]>,
) -> Vec<DdNode> {
    let mut fp = DddmpFile::from_bytes(bytes.to_vec());
    let (n, roots) = cudd_bdd_array_load(
        dd,
        rootmatch,
        rootnames,
        varmatch,
        varnames,
        aux,
        compose,
        DDDMP_MODE_DEFAULT,
        None,
        Some(&mut fp),
    );
    assert!(n > 0, "load failed");
    roots.unwrap()[..n as usize].to_vec()
}

/// Store then load, in every mode, variable info and name/auxid choice:
/// the roots loaded into the same manager are the stored handles, and the
/// roots loaded into a fresh manager have the same truth tables.
#[test]
fn bdd_round_trip_all_formats() {
    let mut rounds = 0;
    for seed in 1..=25u64 {
        let mut rng = Rng(seed * 0x9E37_79B9 + 7);
        let n = 1 + rng.below(8);
        let mut dd = manager(n);
        let k = 1 + rng.below(4);
        let roots: Vec<DdNode> = (0..k).map(|_| random_bdd(&mut dd, &mut rng, n, 4)).collect();
        let tables: Vec<Vec<bool>> = roots.iter().map(|&f| truth_table(&dd, f, n)).collect();
        for mode in [DDDMP_MODE_TEXT, DDDMP_MODE_BINARY] {
            for (vi, varinfo) in
                [DDDMP_VARIDS, DDDMP_VARPERMIDS, DDDMP_VARAUXIDS, DDDMP_VARNAMES, DDDMP_VARDEFAULT].into_iter().enumerate()
            {
                for (with_names, with_aux) in [(false, false), (true, false), (false, true), (true, true)] {
                    if mode == DDDMP_MODE_TEXT && ((vi == 2 && !with_aux) || (vi == 3 && !with_names)) {
                        continue; /* see inconsistent_varinfo_text_files_fail */
                    }
                    let bytes = store_array(&mut dd, &roots, mode, varinfo, with_names, with_aux);
                    assert_invariants(&mut dd);

                    /* Same manager: canonical handles. */
                    let back = load_array(&mut dd, &bytes, DDDMP_ROOT_MATCHLIST, None, DDDMP_VAR_MATCHIDS, None, None, None);
                    assert_eq!(back, roots, "seed {} mode {} varinfo {}", seed, mode, vi);
                    for &f in &back {
                        dd.recursive_deref(f);
                    }
                    compensate_binary_load(&mut dd, mode);
                    assert_invariants(&mut dd);

                    /* Fresh manager. */
                    let mut d2 = manager(n);
                    let back = load_array(&mut d2, &bytes, DDDMP_ROOT_MATCHLIST, None, DDDMP_VAR_MATCHIDS, None, None, None);
                    for (i, &f) in back.iter().enumerate() {
                        assert_eq!(truth_table(&d2, f, n), tables[i]);
                        assert_eq!(d2.dag_size(f), dd.dag_size(roots[i]));
                        d2.recursive_deref(f);
                    }
                    compensate_binary_load(&mut d2, mode);
                    assert_invariants(&mut d2);
                    rounds += 1;
                }
            }
        }
        /* Single-root store/load. */
        for mode in [DDDMP_MODE_TEXT, DDDMP_MODE_BINARY] {
            let mut buf = Vec::new();
            let r = cudd_bdd_store(&mut dd, None, roots[0], None, None, mode, DDDMP_VARIDS, None, Some(&mut buf));
            assert_eq!(r, DDDMP_SUCCESS);
            let mut fp = DddmpFile::from_bytes(buf);
            let f = cudd_bdd_load(&mut dd, DDDMP_VAR_MATCHIDS, None, None, None, DDDMP_MODE_DEFAULT, None, Some(&mut fp));
            assert_eq!(f, Some(roots[0]));
            dd.recursive_deref(roots[0]);
            compensate_binary_load(&mut dd, mode);
            assert_invariants(&mut dd);
        }
        for f in roots {
            dd.recursive_deref(f);
        }
        assert_invariants(&mut dd);
    }
    assert!(rounds > 800);
}

/// Loading by root names: C looks the names up but then takes the roots
/// in file order (`id = Hdr->rootids[i]` instead of `[j]`); the port
/// replicates it. An unknown name only gives a warning.
#[test]
fn root_matching_by_names() {
    let mut rng = Rng(42);
    let n = 5;
    let mut dd = manager(n);
    let roots: Vec<DdNode> = (0..3).map(|_| random_bdd(&mut dd, &mut rng, n, 3)).collect();
    let bytes = store_array(&mut dd, &roots, DDDMP_MODE_TEXT, DDDMP_VARIDS, false, false);
    let order: Vec<Option<String>> = ["f2", "f0", "nope"].iter().map(|s| Some(s.to_string())).collect();
    let back = load_array(&mut dd, &bytes, DDDMP_ROOT_MATCHNAMES, Some(&order), DDDMP_VAR_MATCHIDS, None, None, None);
    assert_eq!(back, roots);
    for f in back.into_iter().chain(roots) {
        dd.recursive_deref(f);
    }
    assert_invariants(&mut dd);
}

/// The variable matching modes: the loading manager has the variables in
/// reverse order (by name, auxid, compose id and level), so variable `j`
/// of the file becomes variable `n - 1 - j`.
///
/// Auxid matching builds its inverse table from `varmatchauxids[ids[i]]`
/// (the file support ids index the manager's auxid array, C bug,
/// replicated), which is right only when the file support contains every
/// target variable: that mode is checked on full-support functions only.
#[test]
fn variable_matching_modes() {
    let mut aux_checked = 0;
    for seed in 1..=20u64 {
        let mut rng = Rng(seed * 31 + 1);
        let n = 2 + rng.below(4);
        let mut dd = manager(n);
        let f = random_bdd(&mut dd, &mut rng, n, 4);
        let table = truth_table(&dd, f, n);
        let full_support = dd.support_indices(f).len() == n;
        /* Expected table after the variable reversal. */
        let reversed: Vec<bool> = (0..1usize << n)
            .map(|b| {
                let a = (0..n).fold(0, |acc, j| acc | (((b >> (n - 1 - j)) & 1) << j));
                table[a]
            })
            .collect();
        for mode in [DDDMP_MODE_TEXT, DDDMP_MODE_BINARY] {
            let bytes = store_array(&mut dd, &[f], mode, DDDMP_VARIDS, true, true);
            let rnames: Vec<Option<String>> = (0..n).map(|i| Some(format!("x{}", n - 1 - i))).collect();
            let raux: Vec<i32> = (0..n).map(|i| 100 + 3 * (n - 1 - i) as i32).collect();
            let compose: Vec<i32> = (0..n as i32).rev().collect();
            for vm in [DDDMP_VAR_MATCHNAMES, DDDMP_VAR_MATCHAUXIDS, DDDMP_VAR_COMPOSEIDS, DDDMP_VAR_MATCHPERMIDS] {
                if vm == DDDMP_VAR_MATCHAUXIDS && !full_support {
                    continue;
                }
                if vm == DDDMP_VAR_MATCHAUXIDS {
                    aux_checked += 1;
                }
                let mut d2 = if vm == DDDMP_VAR_MATCHPERMIDS {
                    /* Variable i at level n - 1 - i. */
                    let mut d = manager(0);
                    for _ in 0..n {
                        d.bdd_new_var_at_level(0).unwrap();
                    }
                    d
                } else {
                    manager(n)
                };
                let back = load_array(&mut d2, &bytes, DDDMP_ROOT_MATCHLIST, None, vm, Some(&rnames), Some(&raux), Some(&compose));
                assert_eq!(truth_table(&d2, back[0], n), reversed, "seed {} mode {} match {:?}", seed, mode, vm);
                d2.recursive_deref(back[0]);
                compensate_binary_load(&mut d2, mode);
                assert_invariants(&mut d2);
            }
        }
        dd.recursive_deref(f);
        assert_invariants(&mut dd);
    }
    assert!(aux_checked > 0);
}

/// Header loading returns what was stored.
#[test]
fn header_load_fields() {
    let mut rng = Rng(7);
    let n = 6;
    let mut dd = manager(n);
    let f = random_bdd(&mut dd, &mut rng, n, 4);
    let g = random_bdd(&mut dd, &mut rng, n, 4);
    let support: Vec<i32> = dd.vector_support_index(&[f, g]).iter().enumerate().filter(|(_, &x)| x != 0).map(|(i, _)| i as i32).collect();
    let bytes = store_array(&mut dd, &[f, g], DDDMP_MODE_TEXT, DDDMP_VARIDS, true, true);
    let mut fp = DddmpFile::from_bytes(bytes);
    let h = cudd_header_load(None, Some(&mut fp)).unwrap();
    assert_eq!(h.dd_type, DDDMP_BDD);
    assert_eq!(h.n_vars, n as i32);
    assert_eq!(h.nsuppvars, support.len() as i32);
    assert_eq!(h.var_ids.as_deref(), Some(&support[..]));
    assert_eq!(h.var_compose_ids.as_deref(), Some(&support[..]));
    let aux: Vec<i32> = support.iter().map(|&i| 100 + 3 * i).collect();
    assert_eq!(h.var_aux_ids.as_deref(), Some(&aux[..]));
    let snames: Vec<String> = support.iter().map(|i| format!("x{}", i)).collect();
    assert_eq!(h.supp_var_names, Some(snames));
    assert_eq!(h.ordered_var_names, Some((0..n).map(|i| format!("x{}", i)).collect()));
    assert_eq!(h.n_roots, 2);
    dd.recursive_deref(f);
    dd.recursive_deref(g);
    assert_invariants(&mut dd);
}

/// A random ADD file: `(text, values on all 2^n assignments)`. Nodes are
/// listed bottom-up; internal node children have larger variable indices.
fn random_add_file(rng: &mut Rng, n: usize) -> (String, Vec<f64>) {
    let values = [0.0, 1.0, -2.5, 0.125, 7.0, 1e-3, 1234.5];
    let mut nodes: Vec<(Option<usize>, f64, usize, usize)> = Vec::new(); /* (var, value, T, E) */
    let nleaves = 1 + rng.below(4);
    for _ in 0..nleaves {
        nodes.push((None, values[rng.below(values.len())], 0, 0));
    }
    let ninternal = 1 + rng.below(3 * n);
    for _ in 0..ninternal {
        let v = rng.below(n);
        let ok: Vec<usize> = (0..nodes.len()).filter(|&i| nodes[i].0.is_none_or(|w| w > v)).collect();
        let t = ok[rng.below(ok.len())];
        let e = ok[rng.below(ok.len())];
        nodes.push((Some(v), 0.0, t, e));
    }
    let eval = |a: usize| {
        let mut i = nodes.len() - 1;
        loop {
            match nodes[i].0 {
                None => return nodes[i].1,
                Some(v) => i = if (a >> v) & 1 == 1 { nodes[i].2 } else { nodes[i].3 },
            }
        }
    };
    let table: Vec<f64> = (0..1usize << n).map(eval).collect();
    let ids: Vec<String> = (0..n).map(|i| i.to_string()).collect();
    let mut s = format!(
        ".ver DDDMP-2.0\n.add\n.mode A\n.varinfo 0\n.nnodes {}\n.nvars {}\n.nsuppvars {}\n.ids {}\n.permids {}\n.nroots 1\n.rootids {}\n.nodes\n",
        nodes.len(),
        n,
        n,
        ids.join(" "),
        ids.join(" "),
        nodes.len()
    );
    for (i, nd) in nodes.iter().enumerate() {
        match nd.0 {
            None => s += &format!("{} T {} 0 0\n", i + 1, nd.1),
            Some(v) => s += &format!("{} {} {} {} {}\n", i + 1, v, v, nd.2 + 1, nd.3 + 1),
        }
    }
    s += ".end\n";
    (s, table)
}

fn add_values(dd: &DdManager, f: DdNode, n: usize) -> Vec<f64> {
    let mut inputs = vec![0i32; (dd.read_size() as usize).max(n)];
    (0..1usize << n)
        .map(|a| {
            for (i, x) in inputs.iter_mut().enumerate().take(n) {
                *x = ((a >> i) & 1) as i32;
            }
            dd.v(dd.eval(f, &inputs))
        })
        .collect()
}

/// ADDs: load a random ADD file, check its values, store it and load the
/// stored file back (same handle; the second store is identical). The
/// invariants are checked only on a manager that never held an ADD.
#[test]
fn add_round_trip() {
    for seed in 1..=40u64 {
        let mut rng = Rng(seed * 977 + 3);
        let n = 1 + rng.below(6);
        let (text, table) = random_add_file(&mut rng, n);
        let mut dd = manager(n);
        let mut fp = DddmpFile::from_bytes(text.into_bytes());
        let f = cudd_add_load(&mut dd, DDDMP_VAR_MATCHIDS, None, None, None, DDDMP_MODE_DEFAULT, None, Some(&mut fp)).unwrap();
        assert_eq!(add_values(&dd, f, n), table, "seed {}", seed);
        /* No invariant check: after an ADD load C itself reports a wrong
        ** dead count in some subtables (e.g. `exp/1.add`: "Wrong number of
        ** dead found in unique table no. 4 (difference=1)"); the port
        ** reports the same, as the difftest and test5 of testdddmp check. */

        let mut s1 = Vec::new();
        assert_eq!(cudd_add_store(&mut dd, None, f, None, None, DDDMP_MODE_TEXT, DDDMP_VARIDS, None, Some(&mut s1)), DDDMP_SUCCESS);
        let mut fp = DddmpFile::from_bytes(s1.clone());
        let (k, g) = cudd_add_array_load(
            &mut dd,
            DDDMP_ROOT_MATCHLIST,
            None,
            DDDMP_VAR_MATCHIDS,
            None,
            None,
            None,
            DDDMP_MODE_DEFAULT,
            None,
            Some(&mut fp),
        );
        assert_eq!(k, 1);
        let g = g.unwrap()[0];
        assert_eq!(g, f);
        let mut s2 = Vec::new();
        let roots = [g];
        assert_eq!(
            cudd_add_array_store(&mut dd, None, 1, &roots, None, None, None, DDDMP_MODE_TEXT, DDDMP_VARIDS, None, Some(&mut s2)),
            DDDMP_SUCCESS
        );
        assert_eq!(s1, s2);
        /* Binary mode is not supported for ADDs. */
        let mut s3 = Vec::new();
        assert_eq!(cudd_add_store(&mut dd, None, f, None, None, DDDMP_MODE_BINARY, DDDMP_VARIDS, None, Some(&mut s3)), DDDMP_FAILURE);
        dd.recursive_deref(g);
        dd.recursive_deref(f);
        /* Storing an ADD unlinks and relinks the constants of the support
        ** with their `next` field cut (C bug, replicated), so the constant
        ** table invariants are not checked after the stores. */
    }
}

/// CNF: every storing method, loaded back with existential quantification
/// of the auxiliary variables (mode 2), gives the stored function.
#[test]
fn cnf_round_trip() {
    let mut checked = 0;
    for seed in 1..=30u64 {
        let mut rng = Rng(seed * 4099 + 11);
        let n = 2 + rng.below(6);
        let mut dd = manager(n);
        let f = random_bdd(&mut dd, &mut rng, n, 4);
        if dd.is_constant(f) != 0 {
            dd.recursive_deref(f);
            continue;
        }
        let table = truth_table(&dd, f, n);
        let bdd_ids: Vec<i32> = (0..n as i32).collect();
        let cnf_ids: Vec<i32> = (0..n as i32).map(|i| i + 1).collect();
        for (mode, e, p) in [
            (DDDMP_CNF_MODE_NODE, -1, -1),
            (DDDMP_CNF_MODE_MAXTERM, -1, -1),
            (DDDMP_CNF_MODE_BEST, -1, 0),
            (DDDMP_CNF_MODE_BEST, 0, -1),
            (DDDMP_CNF_MODE_BEST, -1, -1),
            (DDDMP_CNF_MODE_BEST, 1, -1),
            (DDDMP_CNF_MODE_BEST, 1, 2),
        ] {
            let mut buf = Vec::new();
            let (r, clauses, new_vars) = cudd_bdd_store_cnf(
                &mut dd,
                f,
                mode,
                0,
                None,
                Some(&bdd_ids),
                None,
                Some(&cnf_ids),
                100,
                e,
                p,
                None,
                Some(&mut buf),
            );
            assert_eq!(r, DDDMP_SUCCESS);
            assert_invariants(&mut dd);
            let text = String::from_utf8(buf.clone()).unwrap();
            let pline: Vec<i32> = text
                .lines()
                .find(|l| l.starts_with("p cnf"))
                .unwrap()
                .split_whitespace()
                .skip(2)
                .map(|x| x.parse().unwrap())
                .collect();
            assert_eq!(pline[1], clauses, "clause count");
            let body_clauses = text.lines().filter(|l| !l.starts_with('c') && !l.starts_with('p') && l.ends_with(" 0")).count();
            assert_eq!(body_clauses as i32, clauses);
            if mode == DDDMP_CNF_MODE_MAXTERM {
                assert_eq!(new_vars, 0);
            }

            let mut d2 = manager(n);
            let mut fp = DddmpFile::from_bytes(buf);
            let (r, roots, k) = cudd_bdd_load_cnf(
                &mut d2,
                DDDMP_VAR_MATCHIDS,
                None,
                None,
                None,
                DDDMP_CNF_MODE_CONJ_QUANT as i32,
                None,
                Some(&mut fp),
            );
            assert_eq!((r, k), (DDDMP_SUCCESS, 1));
            let g = roots.unwrap()[0];
            assert_eq!(truth_table(&d2, g, n), table, "seed {} mode {:?} th {} {}", seed, mode, e, p);
            checked += 1;
            /* Mode 2 returns an unreferenced root and some clause BDDs are
            ** dereferenced twice (C bugs, replicated): d2's invariants are
            ** not checked. */
        }
        dd.recursive_deref(f);
        assert_invariants(&mut dd);
    }
    assert!(checked > 100);
}

/// CNF header loading.
#[test]
fn cnf_header_load() {
    let mut rng = Rng(5);
    let n = 5;
    let mut dd = manager(n);
    let f = loop {
        let f = random_bdd(&mut dd, &mut rng, n, 4);
        if dd.is_constant(f) == 0 {
            break f;
        }
        dd.recursive_deref(f);
    };
    let bdd_ids: Vec<i32> = (0..n as i32).collect();
    let cnf_ids: Vec<i32> = (0..n as i32).map(|i| i + 1).collect();
    let mut nm = names(n);
    let mut buf = Vec::new();
    let (r, _, _) = cudd_bdd_store_cnf(
        &mut dd,
        f,
        DDDMP_CNF_MODE_NODE,
        0,
        Some(&mut nm),
        Some(&bdd_ids),
        None,
        Some(&cnf_ids),
        100,
        -1,
        -1,
        None,
        Some(&mut buf),
    );
    assert_eq!(r, DDDMP_SUCCESS);
    let mut fp = DddmpFile::from_bytes(buf);
    let h = cudd_header_load_cnf(None, Some(&mut fp)).unwrap();
    let support = dd.support_indices(f);
    assert_eq!(h.n_vars, n as i32);
    assert_eq!(h.nsuppvars, support.len() as i32);
    assert_eq!(h.var_ids.as_deref(), Some(&support[..]));
    assert_eq!(h.ordered_var_names, Some((0..n).map(|i| format!("x{}", i)).collect()));
    assert_eq!(h.n_roots, 1);
    dd.recursive_deref(f);
    assert_invariants(&mut dd);
}

/// Prefix, BLIF and SMV: one multiplexer per internal node plus one line
/// per constant and per output.
#[test]
fn misc_formats() {
    let mut rng = Rng(99);
    let n = 5;
    let mut dd = manager(n);
    let f = random_bdd(&mut dd, &mut rng, n, 4);
    let g = random_bdd(&mut dd, &mut rng, n, 4);
    let roots = [f, g];
    let nodes = dd.sharing_size(&roots) as usize; /* internal nodes + the constant */
    let inames = names(n);
    let mut out = Vec::new();
    assert_eq!(cudd_bdd_array_store_blif(&mut dd, 2, &roots, Some(&inames), None, Some("m"), None, Some(&mut out)), 1);
    let blif = String::from_utf8(out).unwrap();
    assert!(blif.starts_with(".model m\n.inputs"));
    assert!(blif.ends_with(".end\n"));
    assert_eq!(blif.matches(".names").count(), nodes + 2);
    let mut out = Vec::new();
    assert_eq!(cudd_bdd_array_store_prefix(&mut dd, 2, &roots, None, None, None, None, Some(&mut out)), 1);
    let pre = String::from_utf8(out).unwrap();
    assert!(pre.starts_with("(COMMENT - model name: Unknown )\n"));
    assert_eq!(pre.matches("(BUF ").count(), 2);
    assert_eq!(pre.lines().count(), 3 + nodes + 2);
    let mut out = Vec::new();
    assert_eq!(cudd_bdd_array_store_smv(&mut dd, 2, &roots, Some(&inames), None, None, None, Some(&mut out)), 1);
    let smv = String::from_utf8(out).unwrap();
    assert!(smv.starts_with("MODULE main -- Unknown\nIVAR\n"));
    assert_eq!(smv.matches(":=").count(), nodes + 2);
    let mut out = Vec::new();
    assert_eq!(cudd_bdd_store_blif(&mut dd, 1, f, None, None, None, None, Some(&mut out)), 1);
    assert!(String::from_utf8(out).unwrap().contains("outNode0"));
    dd.recursive_deref(f);
    dd.recursive_deref(g);
    assert_invariants(&mut dd);
}

fn scratch(name: &str) -> String {
    let d = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("oracle_g6");
    std::fs::create_dir_all(&d).unwrap();
    d.join(name).to_str().unwrap().to_string()
}

/// Text -> binary -> text conversion preserves the functions, and the
/// binary display utility decodes the stored file.
#[test]
fn convert_and_display() {
    let mut rng = Rng(1234);
    let n = 6;
    let mut dd = manager(n);
    let roots: Vec<DdNode> = (0..3).map(|_| random_bdd(&mut dd, &mut rng, n, 4)).collect();
    let tables: Vec<Vec<bool>> = roots.iter().map(|&f| truth_table(&dd, f, n)).collect();
    let (a, b, c, d) = (scratch("conv.txt"), scratch("conv.bin"), scratch("conv2.txt"), scratch("conv.dbg"));
    let r = cudd_bdd_array_store(&mut dd, None, 3, &roots, None, None, None, DDDMP_MODE_TEXT, DDDMP_VARIDS, Some(&a), None);
    assert_eq!(r, DDDMP_SUCCESS);
    assert_eq!(text2_bin(&a, &b), 1);
    assert_eq!(bin2_text(&b, &c), 1);
    let mut d2 = manager(n);
    let (k, back) = cudd_bdd_array_load(
        &mut d2,
        DDDMP_ROOT_MATCHLIST,
        None,
        DDDMP_VAR_MATCHIDS,
        None,
        None,
        None,
        DDDMP_MODE_DEFAULT,
        Some(&c),
        None,
    );
    assert_eq!(k, 3);
    for (i, &f) in back.unwrap().iter().enumerate() {
        assert_eq!(truth_table(&d2, f, n), tables[i]);
        d2.recursive_deref(f);
    }
    assert_invariants(&mut d2);
    /* The display utility copies the header up to `.rootids` and then
    ** decodes the following bytes as node codes (C quirk: the `.nodes`
    ** line is decoded too), so it fails at the end; it must not panic. */
    let r = cudd_bdd_display_binary(&b, &d);
    assert!(r == 0 || r == 1);
    let shown = std::fs::read_to_string(&d).unwrap();
    assert!(shown.starts_with(".ver DDDMP-2.0\n.mode B\n"));
    assert!(shown.contains("c  : v "));
    for f in roots {
        dd.recursive_deref(f);
    }
    assert_invariants(&mut dd);
}

/// Failure paths return failure (no panic, no partial result).
#[test]
fn failures() {
    let mut dd = manager(3);
    let missing = scratch("does-not-exist.bdd");
    assert!(cudd_bdd_load(&mut dd, DDDMP_VAR_MATCHIDS, None, None, None, DDDMP_MODE_DEFAULT, Some(&missing), None).is_none());
    assert!(cudd_header_load(Some(&missing), None).is_none());
    assert!(cudd_header_load_cnf(Some(&missing), None).is_none());
    let (r, _, _) =
        cudd_bdd_load_cnf(&mut dd, DDDMP_VAR_MATCHIDS, None, None, None, 2, Some(&missing), None);
    assert_eq!(r, DDDMP_FAILURE);
    assert_eq!(text2_bin(&missing, &scratch("x.bin")), 0);
    assert_eq!(cudd_bdd_display_binary(&missing, &scratch("x.dbg")), 0);
    /* No file name and no stream. */
    let one = dd.read_one();
    assert_eq!(cudd_bdd_store(&mut dd, None, one, None, None, DDDMP_MODE_TEXT, DDDMP_VARIDS, None, None), DDDMP_FAILURE);
    /* Wrong DD type: a BDD file loaded as an ADD and conversely. */
    let mut buf = Vec::new();
    let x = dd.bdd_ith_var(1).unwrap();
    assert_eq!(cudd_bdd_store(&mut dd, None, x, None, None, DDDMP_MODE_TEXT, DDDMP_VARIDS, None, Some(&mut buf)), DDDMP_SUCCESS);
    let mut fp = DddmpFile::from_bytes(buf);
    assert!(cudd_add_load(&mut dd, DDDMP_VAR_MATCHIDS, None, None, None, DDDMP_MODE_DEFAULT, None, Some(&mut fp)).is_none());
    /* Truncated file. */
    let mut buf = Vec::new();
    assert_eq!(cudd_bdd_store(&mut dd, None, x, None, None, DDDMP_MODE_TEXT, DDDMP_VARIDS, None, Some(&mut buf)), DDDMP_SUCCESS);
    buf.truncate(buf.len() - 12);
    let mut fp = DddmpFile::from_bytes(buf);
    assert!(cudd_bdd_load(&mut dd, DDDMP_VAR_MATCHIDS, None, None, None, DDDMP_MODE_DEFAULT, None, Some(&mut fp)).is_none());
}

/// Text files whose `.varinfo` announces auxids or names that were not
/// given to the store function: C misreads the node lines and reads
/// `convertids` out of bounds (it then crashes in `cuddRef(NULL)`); the
/// port fails cleanly.
#[test]
fn inconsistent_varinfo_text_files_fail() {
    let mut rng = Rng(77);
    let n = 4;
    let mut dd = manager(n);
    let f = loop {
        let f = random_bdd(&mut dd, &mut rng, n, 3);
        if dd.is_constant(f) == 0 {
            break f;
        }
        dd.recursive_deref(f);
    };
    for varinfo in [DDDMP_VARAUXIDS, DDDMP_VARNAMES] {
        let bytes = store_array(&mut dd, &[f], DDDMP_MODE_TEXT, varinfo, false, false);
        let mut fp = DddmpFile::from_bytes(bytes);
        let (k, _) = cudd_bdd_array_load(
            &mut dd,
            DDDMP_ROOT_MATCHLIST,
            None,
            DDDMP_VAR_MATCHIDS,
            None,
            None,
            None,
            DDDMP_MODE_DEFAULT,
            None,
            Some(&mut fp),
        );
        assert!(k <= 0, "varinfo {:?}: load should fail", varinfo);
    }
    dd.recursive_deref(f);
}
