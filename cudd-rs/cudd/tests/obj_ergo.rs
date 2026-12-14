//! Tests of the Rust conveniences of `cudd::obj` that go beyond the C++ wrapper
//! (DESIGN_OBJ.md, "Rust conveniences beyond cuddObj"): dddmp store/load of
//! obj DDs, `from_referenced`, `DdManager::new`, `Cudd::with_vars`, `cudd()`,
//! `is_tautology`, `Zdd::count_u64`, `Zdd::leq`, `zdd_empty_set_family`.
//!
//! Random cases are checked against the existing functions (the C-style
//! dddmp functions, `count`/`count_double`, truth tables, ...), and every
//! manager is checked afterwards: `Cudd_CheckZeroRef`, `Cudd_DebugCheck` and
//! `Cudd_CheckKeys` clean.
//!
//! Seeds: `CUDD_DIFFTEST_SALT` (added to every seed, default 0) and
//! `CUDD_DIFFTEST_SCALE` (multiplies the number of cases, default 1).

use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

use cudd::dddmp::{
    cudd_add_array_store, cudd_bdd_array_load, cudd_bdd_array_store, DddmpFile, DddmpVarInfoType, DDDMP_MODE_BINARY,
    DDDMP_MODE_DEFAULT, DDDMP_MODE_TEXT, DDDMP_ROOT_MATCHLIST, DDDMP_SUCCESS, DDDMP_VARIDS, DDDMP_VAR_COMPOSEIDS,
    DDDMP_VAR_MATCHAUXIDS, DDDMP_VAR_MATCHIDS, DDDMP_VAR_MATCHNAMES,
};
use cudd::obj::{Add, Bdd, Cudd, DddmpError, DddmpMode, LoadOptions, StoreOptions, VarMatch, Zdd};
use cudd::{DdManager, DdNode, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};

fn env_u64(name: &str, default: u64) -> u64 {
    match std::env::var(name) {
        Err(_) => default,
        Ok(v) => v.trim().parse().unwrap_or_else(|_| panic!("environment variable {}={v:?} does not parse", name)),
    }
}

fn salt() -> u64 {
    env_u64("CUDD_DIFFTEST_SALT", 0)
}

fn scale() -> usize {
    env_u64("CUDD_DIFFTEST_SCALE", 1) as usize
}

/// xorshift64*.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_add(salt()).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

#[derive(Clone, Default)]
struct Shared(Rc<RefCell<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// (`Cudd_DebugCheck`, `Cudd_CheckKeys`, what they printed).
fn checks(mgr: &Cudd) -> (i32, i32, String) {
    let err = Shared::default();
    let old_err = mgr.set_stderr(Box::new(err.clone()));
    let old_out = mgr.set_stdout(Box::new(std::io::sink()));
    let (dbg, keys) = {
        let mut dd = mgr.manager();
        (dd.debug_check(), dd.check_keys())
    };
    mgr.set_stderr(old_err);
    mgr.set_stdout(old_out);
    let msgs = String::from_utf8(err.0.borrow().clone()).unwrap();
    (dbg, keys, msgs)
}

/// All DDs of `mgr` must be dropped: no references left, and the manager's
/// invariants hold.
fn assert_clean(mgr: &Cudd) {
    // A cache hit can resurrect a dead node without referencing it (its
    // children are referenced again); collect such nodes first. Leaked
    // references survive the collection.
    mgr.manager().garbage_collect();
    assert_eq!(mgr.manager().check_zero_ref(), 0, "Cudd_CheckZeroRef: references left");
    let (dbg, keys, msgs) = checks(mgr);
    assert_eq!((dbg, keys), (0, 0), "DebugCheck/CheckKeys: {}", msgs);
    assert!(msgs.is_empty(), "invariant checks printed: {}", msgs);
}

const NV: usize = 6;

/// Truth table over the first NV variables.
fn tt(f: &Bdd) -> u64 {
    let n = f.cudd().read_size() as usize;
    let mut t = 0u64;
    for a in 0..64usize {
        let inputs: Vec<i32> = (0..n).map(|i| if i < NV { ((a >> i) & 1) as i32 } else { 0 }).collect();
        if f.eval(&inputs).unwrap().is_one() {
            t |= 1 << a;
        }
    }
    t
}

fn add_table(f: &Add) -> Vec<f64> {
    let n = f.cudd().read_size() as usize;
    (0..64usize)
        .map(|a| {
            let inputs: Vec<i32> = (0..n).map(|i| if i < NV { ((a >> i) & 1) as i32 } else { 0 }).collect();
            f.eval(&inputs).unwrap().value().unwrap()
        })
        .collect()
}

fn random_bdd(mgr: &Cudd, rng: &mut Rng, steps: usize) -> Bdd {
    let vars: Vec<Bdd> = (0..NV as i32).map(|i| mgr.bdd_var(i).unwrap()).collect();
    let mut f = vars[rng.below(NV)].clone();
    for _ in 0..steps {
        let v = &vars[rng.below(NV)];
        f = match rng.below(4) {
            0 => &f & v,
            1 => &f | v,
            2 => &f ^ v,
            _ => !&f & v | (&f & !v),
        };
        if rng.below(5) == 0 {
            f = !f;
        }
    }
    f
}

fn random_add(mgr: &Cudd, rng: &mut Rng) -> Add {
    // Small integers: text files hold values with 6 significant digits (`%g`).
    let mut f = mgr.constant((rng.below(7) as f64) - 3.0).unwrap();
    for _ in 0..4 {
        let v = mgr.add_var(rng.below(NV) as i32).unwrap();
        let c = mgr.constant(rng.below(20) as f64).unwrap();
        f = match rng.below(3) {
            0 => &f + &(&v * &c),
            1 => f.maximum(&(&v * &c)).unwrap(),
            _ => &f * &(&v + &c),
        };
    }
    f
}

fn raw(v: &[Bdd]) -> Vec<DdNode> {
    v.iter().map(|b| b.node()).collect()
}

/// C-style store of BDD roots in a scratch manager (where the C bugs may
/// leave the manager inconsistent).
fn c_style_bdd_store(roots: &[Bdd], mode: i32, varnames: Option<Vec<String>>, auxids: Option<&[i32]>) -> Vec<u8> {
    let scratch = Cudd::with_vars(roots[0].cudd().read_size() as u32, 0);
    let copies: Vec<Bdd> = roots.iter().map(|f| f.transfer(&scratch).unwrap()).collect();
    let mut names: Option<Vec<Option<String>>> = varnames.map(|v| v.into_iter().map(Some).collect());
    let mut buf = Vec::new();
    let r = cudd_bdd_array_store(
        &mut scratch.manager(),
        None,
        copies.len() as i32,
        &raw(&copies),
        None,
        names.as_deref_mut(),
        auxids,
        mode,
        DDDMP_VARIDS,
        None,
        Some(&mut buf),
    );
    assert_eq!(r, DDDMP_SUCCESS);
    buf
}

// ----------------------------------------------------------------------
// dddmp
// ----------------------------------------------------------------------

#[test]
fn bdd_store_load_round_trips() {
    for seed in 0..(20 * scale()) as u64 {
        let mut rng = Rng::new(seed);
        let src = Cudd::new();
        let roots: Vec<Bdd> = (0..1 + rng.below(4))
            .map(|_| {
                let steps = 3 + rng.below(12);
                random_bdd(&src, &mut rng, steps)
            })
            .collect();
        let tables: Vec<u64> = roots.iter().map(tt).collect();
        let one = src.bdd_one().node();
        for mode in [DddmpMode::Text, DddmpMode::Binary] {
            let cmode = if mode == DddmpMode::Text { DDDMP_MODE_TEXT } else { DDDMP_MODE_BINARY };
            let opts = StoreOptions { mode, ..Default::default() };
            // Store: the bytes are those of the C-style function.
            let mut buf = Vec::new();
            src.bdd_array_store_to(&roots, &mut buf, &opts).unwrap();
            assert_eq!(buf, c_style_bdd_store(&roots, cmode, None, None), "seed {} {:?}", seed, mode);
            let mut single = Vec::new();
            roots[0].store_to(&mut single, &opts).unwrap();
            assert_eq!(single, c_style_bdd_store(&roots[..1], cmode, None, None));

            // Load into the same manager (same nodes) and into a fresh one.
            let ones_before = src.manager().node_ref_count(one);
            let again = src.bdd_array_load_from(&mut &buf[..], &LoadOptions::default()).unwrap();
            assert_eq!(again, roots, "seed {} {:?}", seed, mode);
            assert!(src.bdd_load_from(&mut &single[..], &LoadOptions::default()).unwrap() == roots[0]);
            drop(again);
            assert_eq!(src.manager().node_ref_count(one), ones_before, "constant one's references");

            let dst = Cudd::new();
            let loaded = dst.bdd_array_load_from(&mut &buf[..], &LoadOptions::default()).unwrap();
            assert_eq!(loaded.iter().map(tt).collect::<Vec<_>>(), tables);
            for (l, r) in loaded.iter().zip(&roots) {
                assert!(l.transfer(&src).unwrap() == *r);
                assert_eq!(l.node_count(), r.node_count());
            }
            // The first root only, as Dddmp_cuddBddLoad.
            let first = dst.bdd_load_from(&mut &buf[..], &LoadOptions::default()).unwrap();
            assert!(first == loaded[0]);
            drop((loaded, first));
            assert_clean(&dst);
        }
        drop(roots);
        assert_clean(&src);
    }
}

#[test]
fn bdd_store_load_files() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("obj_ergo");
    std::fs::create_dir_all(&dir).unwrap();
    let mgr = Cudd::new();
    let mut rng = Rng::new(7);
    let roots: Vec<Bdd> = (0..3).map(|_| random_bdd(&mgr, &mut rng, 10)).collect();
    for (i, mode) in [DddmpMode::Text, DddmpMode::Binary].into_iter().enumerate() {
        let opts = StoreOptions {
            mode,
            dd_name: Some("roots".into()),
            root_names: Some(vec!["a".into(), "b".into(), "c".into()]),
            ..Default::default()
        };
        let path = dir.join(format!("roots{}.bdd", i));
        mgr.bdd_array_store(&roots, &path, &opts).unwrap();
        let path1 = dir.join(format!("root{}.bdd", i));
        roots[1].store(&path1, &StoreOptions { mode, ..Default::default() }).unwrap();
        let dst = Cudd::new();
        let loaded = dst.bdd_array_load(&path, &LoadOptions::default()).unwrap();
        assert_eq!(loaded.iter().map(tt).collect::<Vec<_>>(), roots.iter().map(tt).collect::<Vec<_>>());
        assert_eq!(tt(&dst.bdd_load(&path1, &LoadOptions::default()).unwrap()), tt(&roots[1]));
        // The file equals what the C-style function writes to `fname`.
        let cpath = dir.join(format!("roots{}_c.bdd", i));
        let mut rootnames: Vec<Option<String>> = vec![Some("a".into()), Some("b".into()), Some("c".into())];
        let r = cudd_bdd_array_store(
            &mut mgr.manager(),
            Some("roots"),
            3,
            &raw(&roots),
            Some(&mut rootnames),
            None,
            None,
            if mode == DddmpMode::Text { DDDMP_MODE_TEXT } else { DDDMP_MODE_BINARY },
            DDDMP_VARIDS,
            Some(cpath.to_str().unwrap()),
            None,
        );
        assert_eq!(r, DDDMP_SUCCESS);
        assert_eq!(std::fs::read(&path).unwrap(), std::fs::read(&cpath).unwrap());
        drop(loaded);
        assert_clean(&dst);
    }
    // A missing file is an I/O error.
    let err = mgr.bdd_load(dir.join("does-not-exist.bdd"), &LoadOptions::default()).unwrap_err();
    assert!(matches!(err, DddmpError::Io(_)), "{}", err);
    drop(roots);
    assert_clean(&mgr);
}

/// The C-style binary load lowers the reference count of the constant one
/// (C bug, reproduced); the obj load does not.
#[test]
fn binary_load_keeps_the_constant_one_referenced() {
    let mgr = Cudd::new();
    let x = mgr.bdd_var(0).unwrap();
    let y = mgr.bdd_var(1).unwrap();
    let f = &x ^ &y;
    let mut buf = Vec::new();
    f.store_to(&mut buf, &StoreOptions { mode: DddmpMode::Binary, ..Default::default() }).unwrap();
    let one = mgr.bdd_one().node();
    let before = mgr.manager().node_ref_count(one);
    for _ in 0..5 {
        let g = mgr.bdd_load_from(&mut &buf[..], &LoadOptions::default()).unwrap();
        assert!(g == f);
    }
    assert_eq!(mgr.manager().node_ref_count(one), before);

    // The C-style function, for comparison: one reference less per load.
    let c = Cudd::new();
    let _vars = (c.bdd_var(0).unwrap(), c.bdd_var(1).unwrap());
    let before = c.manager().node_ref_count(one);
    let (n, roots) = cudd_bdd_array_load(
        &mut c.manager(),
        DDDMP_ROOT_MATCHLIST,
        None,
        DDDMP_VAR_MATCHIDS,
        None,
        None,
        None,
        DDDMP_MODE_DEFAULT,
        None,
        Some(&mut DddmpFile::from_bytes(buf.clone())),
    );
    assert_eq!(n, 1);
    c.manager().recursive_deref(roots.unwrap()[0]);
    assert_eq!(c.manager().node_ref_count(one), before - 1);
    c.manager().ref_(one); // restore, so the manager can be checked
    drop((x, y, f));
    assert_clean(&mgr);
}

#[test]
fn add_store_load_round_trips() {
    for seed in 0..(20 * scale()) as u64 {
        // The same ADDs, built in two managers from the same seed.
        let gen = |m: &Cudd| -> Vec<Add> {
            let mut rng = Rng::new(100 + seed);
            (0..1 + rng.below(3)).map(|_| random_add(m, &mut rng)).collect()
        };
        let src = Cudd::new();
        let roots = gen(&src);
        let mut buf = Vec::new();
        src.add_array_store_to(&roots, &mut buf, &StoreOptions::default()).unwrap();
        // Same bytes as the C-style function (in a scratch manager, where the
        // C bug may cut the constant table).
        let scratch = Cudd::new();
        let scratch_roots = gen(&scratch);
        let mut cbuf = Vec::new();
        let r = cudd_add_array_store(
            &mut scratch.manager(),
            None,
            scratch_roots.len() as i32,
            &scratch_roots.iter().map(|a| a.node()).collect::<Vec<_>>(),
            None,
            None,
            None,
            DDDMP_MODE_TEXT,
            DDDMP_VARIDS,
            None,
            Some(&mut cbuf),
        );
        assert_eq!(r, DDDMP_SUCCESS);
        assert_eq!(buf, cbuf, "seed {}", seed);

        let again = src.add_array_load_from(&mut &buf[..], &LoadOptions::default()).unwrap();
        assert_eq!(again, roots, "seed {}", seed);
        let dst = Cudd::new();
        let loaded = dst.add_array_load_from(&mut &buf[..], &LoadOptions::default()).unwrap();
        for (l, r) in loaded.iter().zip(&roots) {
            assert_eq!(add_table(l), add_table(r), "seed {}", seed);
            assert_eq!(l.node_count(), r.node_count());
        }
        let mut single = Vec::new();
        roots[0].store_to(&mut single, &StoreOptions::default()).unwrap();
        assert!(dst.add_load_from(&mut &single[..], &LoadOptions::default()).unwrap() == loaded[0]);
        drop((again, roots, loaded));
        assert_clean(&src);
        assert_clean(&dst);
    }
}

/// Text files hold ADD values as `printf("%g")`: 6 significant digits (C).
#[test]
fn add_values_have_six_significant_digits_in_text_files() {
    let mgr = Cudd::new();
    let x = mgr.add_var(0).unwrap();
    let f = &x * &mgr.constant(1.0 / 3.0).unwrap();
    let mut buf = Vec::new();
    f.store_to(&mut buf, &StoreOptions::default()).unwrap();
    let g = mgr.add_load_from(&mut &buf[..], &LoadOptions::default()).unwrap();
    assert_eq!(g.eval(&[1]).unwrap().value(), Some(0.333333));
    drop((x, f, g));
    assert_clean(&mgr);
}

/// The C store relinks stored constants with `next = NULL`, cutting the
/// collision lists of the constant table. The obj store restores them.
#[test]
fn store_keeps_the_constant_table_intact() {
    let run = |obj: bool| -> (Vec<bool>, (i32, i32, String)) {
        let mgr = Cudd::new();
        // Many live constants, so that the collision lists are long.
        let consts: Vec<Add> = (0..4000).map(|i| mgr.constant(i as f64 * 0.5).unwrap()).collect();
        let x = mgr.add_var(0).unwrap();
        let mut f = mgr.add_zero();
        for c in consts.iter().step_by(97) {
            f = f.maximum(&(&x * c)).unwrap() + c.clone();
        }
        let b = mgr.bdd_var(1).unwrap();
        let mut buf = Vec::new();
        if obj {
            f.store_to(&mut buf, &StoreOptions::default()).unwrap();
            b.store_to(&mut buf, &StoreOptions::default()).unwrap();
        } else {
            let r = cudd_add_array_store(
                &mut mgr.manager(),
                None,
                1,
                &[f.node()],
                None,
                None,
                None,
                DDDMP_MODE_TEXT,
                DDDMP_VARIDS,
                None,
                Some(&mut buf),
            );
            assert_eq!(r, DDDMP_SUCCESS);
        }
        // Canonicity of constants: looking each one up again gives the same node.
        let same: Vec<bool> = consts.iter().enumerate().map(|(i, c)| mgr.constant(i as f64 * 0.5).unwrap() == *c).collect();
        let report = checks(&mgr);
        if obj {
            drop((consts, x, f, b));
            assert_clean(&mgr);
        }
        (same, report)
    };
    let (same, (dbg, keys, msgs)) = run(true);
    assert!(same.iter().all(|&s| s), "obj store: constants duplicated");
    assert_eq!((dbg, keys), (0, 0), "{}", msgs);
    // The C-style store reproduces the C bug (this is what the obj layer fixes).
    let (same_c, (dbg_c, keys_c, _)) = run(false);
    // (Observed: 9 of the 4000 constants duplicated, DebugCheck and CheckKeys fail.)
    assert!(same_c.iter().any(|&s| !s), "C-style store: no constant duplicated");
    assert!(dbg_c != 0 && keys_c != 0, "C-style store: the checks passed");
}

#[test]
fn var_match_modes_agree_with_the_c_style_loader() {
    let names: Vec<String> = (0..NV).map(|i| format!("v{}", i)).collect();
    let aux: Vec<i32> = (0..NV as i32).map(|i| 100 + 3 * i).collect();
    for seed in 0..(10 * scale()) as u64 {
        let mut rng = Rng::new(200 + seed);
        let src = Cudd::new();
        let f = random_bdd(&src, &mut rng, 14);
        let opts = StoreOptions { var_names: Some(names.clone()), aux_ids: Some(aux.clone()), ..Default::default() };
        let mut buf = Vec::new();
        f.store_to(&mut buf, &opts).unwrap();
        assert_eq!(buf, c_style_bdd_store(&[f.clone()], DDDMP_MODE_TEXT, Some(names.clone()), Some(&aux)));

        // A permutation of the variables.
        let mut perm: Vec<i32> = (0..NV as i32).collect();
        for i in (1..NV).rev() {
            perm.swap(i, rng.below(i + 1));
        }
        // dest variable perm[i] is called names[i].
        let mut dest_names = vec![String::new(); NV];
        let mut dest_aux = vec![0; NV];
        for i in 0..NV {
            dest_names[perm[i] as usize] = names[i].clone();
            dest_aux[perm[i] as usize] = aux[i];
        }
        let expected = tt(&f.permute(&perm).unwrap());
        let full_support = f.support_size().unwrap() == NV as i32;
        let cases: Vec<(VarMatch, cudd::dddmp::DddmpVarMatchType)> = vec![
            (VarMatch::Ids, DDDMP_VAR_MATCHIDS),
            (VarMatch::Names(dest_names.clone()), DDDMP_VAR_MATCHNAMES),
            (VarMatch::AuxIds(dest_aux.clone()), DDDMP_VAR_MATCHAUXIDS),
            (VarMatch::ComposeIds(perm.clone()), DDDMP_VAR_COMPOSEIDS),
        ];
        for (vm, cvm) in cases {
            let dst = Cudd::with_vars(NV as u32, 0);
            let g = dst.bdd_load_from(&mut &buf[..], &LoadOptions { var_match: vm.clone() }).unwrap();
            // Oracle 1: the C-style loader in an identical manager.
            let c = Cudd::with_vars(NV as u32, 0);
            let cnames: Vec<Option<String>> = dest_names.iter().cloned().map(Some).collect();
            let (n, roots) = cudd_bdd_array_load(
                &mut c.manager(),
                DDDMP_ROOT_MATCHLIST,
                None,
                cvm,
                Some(&cnames),
                Some(&dest_aux),
                Some(&perm),
                DDDMP_MODE_DEFAULT,
                None,
                Some(&mut DddmpFile::from_bytes(buf.clone())),
            );
            assert_eq!(n, 1);
            let h = Bdd::from_referenced(&c, roots.unwrap()[0]);
            assert!(h.transfer(&dst).unwrap() == g, "seed {} {:?}", seed, vm);
            // Oracle 2: semantics.
            match vm {
                VarMatch::Ids => assert_eq!(tt(&g), tt(&f)),
                VarMatch::AuxIds(_) if !full_support => {} // C bug, see VarMatch::AuxIds
                _ => assert_eq!(tt(&g), expected, "seed {} {:?}", seed, vm),
            }
            drop((g, h));
            assert_clean(&dst);
        }

        // PermIds: by level. Load into a manager whose order is perm.
        let dst = Cudd::with_vars(NV as u32, 0);
        let order: Vec<i32> = perm.clone();
        dst.shuffle_heap(&order).unwrap();
        let g = dst.bdd_load_from(&mut &buf[..], &LoadOptions { var_match: VarMatch::PermIds }).unwrap();
        // File level i (= source variable i) becomes the dest variable at level i.
        let p: Vec<i32> = (0..NV as i32).map(|i| dst.read_inv_perm(i)).collect();
        assert_eq!(tt(&g), tt(&f.permute(&p).unwrap()), "seed {} PermIds", seed);
        drop(g);
        assert_clean(&dst);
        drop(f);
        assert_clean(&src);
    }
}

#[test]
fn invalid_options_are_errors() {
    let mgr = Cudd::new();
    let x = mgr.bdd_var(0).unwrap();
    let y = mgr.bdd_var(1).unwrap();
    let f = &x & &y;
    let a = f.to_add().unwrap();
    let inv = |r: Result<(), DddmpError>| matches!(r, Err(DddmpError::InvalidOptions(_)));
    let mut sink = Vec::new();
    assert!(inv(a.store_to(&mut sink, &StoreOptions { mode: DddmpMode::Binary, ..Default::default() })));
    assert!(inv(f.store_to(&mut sink, &StoreOptions { var_names: Some(vec!["a".into()]), ..Default::default() })));
    assert!(inv(f.store_to(&mut sink, &StoreOptions { var_names: Some(vec!["a".into(), "b c".into()]), ..Default::default() })));
    assert!(inv(f.store_to(&mut sink, &StoreOptions { aux_ids: Some(vec![1]), ..Default::default() })));
    assert!(inv(f.store_to(&mut sink, &StoreOptions { root_names: Some(vec![]), ..Default::default() })));
    assert!(inv(f.store_to(&mut sink, &StoreOptions { var_info: DddmpVarInfoType::VarNames, ..Default::default() })));
    assert!(inv(f.store_to(&mut sink, &StoreOptions { var_info: DddmpVarInfoType::VarAuxIds, ..Default::default() })));
    assert!(sink.is_empty(), "nothing is written for invalid options");

    let mut buf = Vec::new();
    f.store_to(&mut buf, &StoreOptions::default()).unwrap();
    let lo = |vm: VarMatch| LoadOptions { var_match: vm };
    let e = mgr.bdd_load_from(&mut &buf[..], &lo(VarMatch::Names(vec!["a".into()]))).unwrap_err();
    assert!(matches!(e, DddmpError::InvalidOptions(_)), "{}", e);
    let e = mgr.bdd_load_from(&mut &buf[..], &lo(VarMatch::ComposeIds(vec![0]))).unwrap_err();
    assert!(matches!(e, DddmpError::InvalidOptions(_)), "{}", e);
    let e = mgr.bdd_load_from(&mut &buf[..], &lo(VarMatch::ComposeIds(vec![0, -1]))).unwrap_err();
    assert!(matches!(e, DddmpError::InvalidOptions(_)), "{}", e);
    let e = mgr.bdd_load_from(&mut &buf[..], &lo(VarMatch::AuxIds(vec![0]))).unwrap_err();
    assert!(matches!(e, DddmpError::InvalidOptions(_)), "{}", e);
    let e = Cudd::new().bdd_load_from(&mut &buf[..], &lo(VarMatch::PermIds)).unwrap_err();
    assert!(matches!(e, DddmpError::InvalidOptions(_)), "{}", e);
    // Wrong DD type, garbage.
    let e = mgr.add_load_from(&mut &buf[..], &LoadOptions::default()).unwrap_err();
    assert!(matches!(e, DddmpError::Failed(_)), "{}", e);
    let e = mgr.bdd_load_from(&mut &b"not a dddmp file"[..], &LoadOptions::default()).unwrap_err();
    assert!(matches!(e, DddmpError::Failed(_)), "{}", e);
    drop((x, y, f, a));
    assert_clean(&mgr);
}

// ----------------------------------------------------------------------
// from_referenced, constructors, cudd()
// ----------------------------------------------------------------------

#[test]
fn from_referenced_takes_over_the_reference() {
    for seed in 0..(20 * scale()) as u64 {
        let mut rng = Rng::new(300 + seed);
        let mgr = Cudd::with_vars(NV as u32, NV as u32);
        let f = random_bdd(&mgr, &mut rng, 8);
        let g = random_bdd(&mgr, &mut rng, 8);
        // BDD: the C-style result, referenced by hand, adopted.
        let n = {
            let mut dd = mgr.manager();
            let n = dd.bdd_and(f.node(), g.node()).unwrap();
            dd.ref_(n);
            n
        };
        let refs = mgr.manager().node_ref_count(n);
        let h = Bdd::from_referenced(&mgr, n);
        assert_eq!(mgr.manager().node_ref_count(n), refs, "no Cudd_Ref");
        assert!(h == &f & &g);
        // ADD.
        let (fa, ga) = (f.to_add().unwrap(), g.to_add().unwrap());
        let n = {
            let mut dd = mgr.manager();
            let n = dd.add_apply(cudd::DdAop::Plus, fa.node(), ga.node()).unwrap();
            dd.ref_(n);
            n
        };
        let s = Add::from_referenced(&mgr, n);
        assert!(s == &fa + &ga);
        // ZDD.
        let (zf, zg) = (mgr.zdd_var(rng.below(NV) as i32).unwrap(), mgr.zdd_var(rng.below(NV) as i32).unwrap());
        let n = {
            let mut dd = mgr.manager();
            let n = dd.zdd_union(zf.node(), zg.node()).unwrap();
            dd.ref_(n);
            n
        };
        let u = Zdd::from_referenced(&mgr, n);
        assert!(u == zf.union(&zg).unwrap());
        // Adopting while the manager is borrowed works (no borrow needed).
        let w = {
            let mut dd = mgr.manager();
            let n = dd.bdd_or(f.node(), g.node()).unwrap();
            dd.ref_(n);
            Bdd::from_referenced(&mgr, n)
        };
        assert!(w == &f | &g);
        drop((f, g, h, fa, ga, s, zf, zg, u, w));
        assert_clean(&mgr);
    }
}

#[test]
fn default_constructors_match_cudd_init() {
    let check = |a: &DdManager, b: &DdManager| {
        assert_eq!(a.read_size(), b.read_size());
        assert_eq!(a.read_zdd_size(), b.read_zdd_size());
        assert_eq!(a.read_slots(), b.read_slots());
        assert_eq!(a.read_cache_slots(), b.read_cache_slots());
        assert_eq!(a.read_max_cache_hard(), b.read_max_cache_hard());
        assert_eq!(a.read_max_memory(), b.read_max_memory());
        assert_eq!(a.read_keys(), b.read_keys());
        assert_eq!(a.read_loose_up_to(), b.read_loose_up_to());
    };
    let reference = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
    check(&DdManager::new(), &reference);
    check(&DdManager::default(), &reference);
    let mut rng = Rng::new(400);
    for _ in 0..5 {
        let (n, z) = (rng.below(20) as u32, rng.below(20) as u32);
        let reference = DdManager::init(n, z, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
        check(&DdManager::with_vars(n, z), &reference);
        let a = Cudd::with_vars(n, z);
        let b = Cudd::with_params(n, z, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
        check(&a.manager(), &b.manager());
        check(&a.manager(), &reference);
    }
}

#[test]
fn cudd_is_the_owning_manager() {
    let mgr = Cudd::new();
    let other = Cudd::new();
    let x = mgr.bdd_var(0).unwrap();
    let a = mgr.add_var(0).unwrap();
    let z = other.zdd_one(0).unwrap();
    assert!(std::ptr::eq(x.cudd(), x.manager()));
    assert!(std::ptr::eq(a.cudd(), a.manager()));
    assert!(std::ptr::eq(z.cudd(), z.manager()));
    // Usable as a manager handle: creates in the same manager.
    let y = x.cudd().bdd_var(1).unwrap();
    let _ = &x & &y; // would panic for different managers
    assert_eq!(x.cudd().read_size(), 2);
    assert_eq!(z.cudd().read_size(), 0);
}

// ----------------------------------------------------------------------
// is_tautology, leq, Zdd counting and inclusion, {{}}
// ----------------------------------------------------------------------

#[test]
fn is_tautology_and_leq_match_truth_tables() {
    for seed in 0..(30 * scale()) as u64 {
        let mut rng = Rng::new(500 + seed);
        let mgr = Cudd::new();
        let steps = 2 + rng.below(10);
        let f = random_bdd(&mgr, &mut rng, steps);
        let steps = 2 + rng.below(10);
        let g = random_bdd(&mgr, &mut rng, steps);
        for h in [f.clone(), &f | !&f, &f | &g, !&f | &g] {
            assert_eq!(h.is_tautology(), tt(&h) == u64::MAX);
            assert_eq!(h.is_tautology(), mgr.bdd_one().leq(&h));
        }
        assert_eq!(f.leq(&g), tt(&f) & !tt(&g) == 0);
        assert_eq!(f.leq(&g), (&f - &g).is_zero());
    }
}

/// A random family of subsets of {0..NV-1}, and its members as bitmasks.
fn random_family(mgr: &Cudd, rng: &mut Rng) -> (Zdd, Vec<bool>) {
    let mut z = mgr.zdd_zero();
    let mut members = vec![false; 1 << NV];
    for _ in 0..rng.below(12) {
        let m = rng.below(1 << NV);
        let mut s = mgr.zdd_empty_set_family();
        for v in 0..NV {
            if (m >> v) & 1 == 1 {
                s = s.change(v as i32).unwrap();
            }
        }
        z = z.union(&s).unwrap();
        members[m] = true;
    }
    (z, members)
}

#[test]
fn zdd_count_u64_matches_count_and_count_double() {
    for seed in 0..(30 * scale()) as u64 {
        let mut rng = Rng::new(600 + seed);
        let mgr = Cudd::with_vars(0, NV as u32);
        let (z, members) = random_family(&mgr, &mut rng);
        let n = members.iter().filter(|&&b| b).count() as u64;
        assert_eq!(z.count_u64(), Some(n));
        assert_eq!(z.count().unwrap() as u64, n);
        assert_eq!(z.count_double().unwrap(), n as f64);
        for i in 0..=NV as i32 {
            let u = mgr.zdd_one(i).unwrap();
            assert_eq!(u.count_u64().map(|c| c as f64), Some(u.count_double().unwrap()));
        }
        drop((z, members));
        assert_clean(&mgr);
    }
    // Beyond i32 and f64 precision, and overflow.
    for (nz, expect) in [(31u32, Some(1u64 << 31)), (40, Some(1 << 40)), (63, Some(1 << 63)), (64, None), (70, None)] {
        let mgr = Cudd::with_vars(0, nz);
        let all = mgr.zdd_one(0).unwrap();
        assert_eq!(all.count_u64(), expect, "{} variables", nz);
        assert_eq!(all.count_double().unwrap(), 2f64.powi(nz as i32));
        // 2^k - 1 sets: exact in u64 although not in f64 for k > 53.
        let minus = all.diff(&mgr.zdd_empty_set_family()).unwrap();
        let exact = (1u128 << nz) - 1;
        assert_eq!(minus.count_u64(), u64::try_from(exact).ok(), "{} variables", nz);
    }
}

#[test]
fn zdd_leq_and_empty_set_family() {
    for seed in 0..(30 * scale()) as u64 {
        let mut rng = Rng::new(700 + seed);
        let mgr = Cudd::with_vars(0, NV as u32);
        let (a, ma) = random_family(&mgr, &mut rng);
        let (b, mb) = random_family(&mgr, &mut rng);
        let subset = ma.iter().zip(&mb).all(|(&x, &y)| !x || y);
        assert_eq!(a.leq(&b), subset, "seed {}", seed);
        assert_eq!(a.leq(&b), a.diff(&b).unwrap() == mgr.zdd_zero());
        assert_eq!(a.leq(&b), a <= b);
        // {{}}: adding it adds the empty set and nothing else.
        let base = mgr.zdd_empty_set_family();
        let with = a.union(&base).unwrap();
        assert_eq!(with.count_u64().unwrap(), a.count_u64().unwrap() + if ma[0] { 0 } else { 1 });
        assert!(base.leq(&with));
        drop((a, b, base, with));
        assert_clean(&mgr);
    }
    // Independent of the number of ZDD variables: zdd_one(i) is not.
    let mgr = Cudd::with_vars(0, 2);
    let base = mgr.zdd_empty_set_family();
    assert!(base == mgr.zdd_one(2).unwrap());
    let one0 = mgr.zdd_one(0).unwrap(); // all subsets of {0, 1}
    assert_eq!(one0.count_u64(), Some(4));
    let _v5 = mgr.zdd_var(5).unwrap(); // grows the ZDD variables to 6
    assert_eq!(mgr.read_zdd_size(), 6);
    assert!(mgr.zdd_empty_set_family() == base);
    assert!(base == mgr.zdd_one(6).unwrap());
    assert_eq!(base.count_u64(), Some(1));
    assert_eq!(base.count().unwrap(), 1);
}

/// `Cudd_zddDiffConst` can revive a dead `Cudd_zddDiff` result from the cache
/// without referencing it; in C the next garbage collection aborts (checked
/// with libcudd). `Zdd::leq` (and `<=`) leave the manager consistent.
#[test]
fn zdd_leq_after_diff_survives_garbage_collection() {
    for seed in 0..(30 * scale()) as u64 {
        let mut rng = Rng::new(800 + seed);
        let mgr = Cudd::with_vars(0, NV as u32);
        let (a, _) = random_family(&mgr, &mut rng);
        let (b, _) = random_family(&mgr, &mut rng);
        let d = a.diff(&b).unwrap();
        let empty = d == mgr.zdd_zero();
        drop(d); // dead, still in the cache
        assert_eq!(a.leq(&b), empty);
        assert_eq!(a <= b, empty);
        let (dbg, keys, msgs) = checks(&mgr);
        assert_eq!((dbg, keys), (0, 0), "seed {}: {}", seed, msgs);
        mgr.manager().garbage_collect(); // C: "dead count != deleted", abort
        drop((a, b));
        assert_clean(&mgr);
    }
}

/// An ADD file holding a projection node `(v, 1, 0)`: the C loader kills and
/// revives that node without fixing the dead counts when nothing else
/// references it (in C the next garbage collection aborts; checked with
/// libcudd). The obj loads hold the projection nodes during the load.
#[test]
fn add_load_of_a_projection_node_keeps_dead_counts() {
    let file = b".ver DDDMP-2.0\n.add\n.mode A\n.varinfo 0\n.nnodes 3\n.nvars 5\n.nsuppvars 1\n.ids 4\n.permids 4\n.nroots 1\n.rootids 3\n.nodes\n1 T 1 0 0\n2 T 0 0 0\n3 4 0 1 2\n.end\n";
    for vm in [VarMatch::Ids, VarMatch::ComposeIds(vec![0, 1, 2, 3, 2])] {
        let target = if vm == VarMatch::Ids { 4 } else { 2 };
        let mgr = Cudd::new();
        let f = mgr.add_load_from(&mut &file[..], &LoadOptions { var_match: vm.clone() }).unwrap();
        assert!(f == mgr.add_var(target).unwrap(), "{:?}", vm);
        let (dbg, keys, msgs) = checks(&mgr);
        assert_eq!((dbg, keys), (0, 0), "{:?}: {}", vm, msgs);
        drop(f);
        assert_clean(&mgr); // garbage-collects
    }
    // The C-style loader, for comparison: DebugCheck reports the wrong dead count.
    let c = Cudd::new();
    let (n, roots) = cudd::dddmp::cudd_add_array_load(
        &mut c.manager(),
        DDDMP_ROOT_MATCHLIST,
        None,
        DDDMP_VAR_MATCHIDS,
        None,
        None,
        None,
        DDDMP_MODE_DEFAULT,
        None,
        Some(&mut DddmpFile::from_bytes(file.to_vec())),
    );
    assert_eq!(n, 1);
    let (dbg, _, msgs) = checks(&c);
    assert_ne!(dbg, 0);
    assert!(msgs.contains("wrong number of dead"), "{}", msgs);
    let _ = roots; // not released: a garbage collection would panic (C aborts)
}
