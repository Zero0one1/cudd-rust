//! The base lockstep runner (`difftest::run`) with salted seeds, and the
//! printable-group-tree guard (`difftest::skip_tree_print`).
//!
//! `Op::Tree(0, ..)` makes groups with `Mtr_MakeGroup` (index left at 0); a
//! later variable insertion patches them to `perm[0]` (`ddPatchTree`), and
//! `Cudd_PrintGroupedOrder` (`Op::Tree(1, ..)`) then aborts C on the
//! assertion at mtrGroup.c:648. The runners skip such prints on both sides.
//!
//! `CUDD_DIFFTEST_SALT` (added to every seed, default 0) and
//! `CUDD_DIFFTEST_SCALE` (multiplies the number of steps, default 1).

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

/// Runs `seeds` salted seeds with growing variable counts (so that groups
/// get patched); returns the number of skipped prints.
fn salted(first: u64, seeds: u64, small: bool) -> usize {
    let (salt, scale) = (env_u64("CUDD_DIFFTEST_SALT", 0), env_u64("CUDD_DIFFTEST_SCALE", 1) as usize);
    let mut skipped = 0;
    for seed in first..first + seeds {
        let mut cfg = difftest::RunConfig::new(seed + salt * 1000, 2000 * scale);
        if small {
            cfg.unique_slots = 8;
            cfg.cache_size = 64;
        }
        cfg.max_vars = 14;
        cfg.pool_max = 80;
        match difftest::run(&cfg) {
            Ok(st) => skipped += st.tree_print_skipped,
            Err(m) => panic!("{}", m),
        }
    }
    skipped
}

#[test]
fn lockstep_salted_small_tables() {
    let skipped = salted(900, 10, true);
    eprintln!("lockstep_salted_small_tables: {} group-tree prints skipped (mtrGroup.c:648)", skipped);
}

#[test]
fn lockstep_salted_default_tables() {
    let skipped = salted(1, 20, false);
    eprintln!("lockstep_salted_default_tables: {} group-tree prints skipped (mtrGroup.c:648)", skipped);
}

/// A group tree that trips mtrGroup.c:648: with variable 0 at level 3 of 7,
/// `Op::Tree(0, 0, 6)` makes a group over all 7 levels (index 0); inserting
/// a variable at level 0 patches it to low `perm[0]` = 4, size 7, beyond the
/// root's 8 levels. The guard must see this identically on both sides and
/// skip the print; a consistent tree must not be skipped.
#[test]
fn unprintable_tree_is_skipped() {
    use difftest::{skip_tree_print, CSide, Op, RSide};
    let mut c = CSide::new(4);
    let mut r = RSide::new(4);
    let apply = |c: &mut CSide, r: &mut RSide, op: Op| {
        c.apply(&op);
        r.apply(&op);
    };
    for _ in 0..3 {
        apply(&mut c, &mut r, Op::NewVarAtLevel(0));
    }
    assert_eq!(r.dd.read_perm(0), 3);
    apply(&mut c, &mut r, Op::Tree(0, 0, 6));
    assert_eq!(skip_tree_print(&c, &r, &Op::Tree(1, 0, 0)), Ok(false), "fresh group must be printable");
    apply(&mut c, &mut r, Op::Tree(1, 0, 0));
    apply(&mut c, &mut r, Op::NewVarAtLevel(0));
    assert_eq!(r.dd.read_perm(0), 4);
    let (ct, cok) = difftest::c_group_tree_printable(&c);
    let (rt, rok) = difftest::group_tree_printable(&r.dd);
    assert_eq!((&ct, cok), (&rt, rok));
    assert!(!cok, "patched tree should fail the mtrGroup.c:648 condition: {:?}", ct);
    assert_eq!(skip_tree_print(&c, &r, &Op::Tree(1, 0, 0)), Ok(true));
    // Other operations are never skipped.
    assert_eq!(skip_tree_print(&c, &r, &Op::Tree(0, 0, 0)), Ok(false));
}
