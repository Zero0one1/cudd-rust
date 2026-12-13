//! Storing BDDs with `dddmp` and loading them into another manager.
//!
//! The object layer stores and loads `Bdd`s and `Add`s directly:
//!
//! * `f.store(path, &opts)` / `f.store_to(&mut writer, &opts)` write one DD;
//!   `mgr.bdd_array_store(&roots, path, &opts)` / `bdd_array_store_to` write
//!   several roots in one file;
//! * `mgr.bdd_load(path, &opts)` / `bdd_load_from(&mut reader, &opts)` read
//!   the first root, `bdd_array_load` / `bdd_array_load_from` all of them.
//!   The format (text or binary) is read from the file.
//!
//! `StoreOptions::default()` writes text with variable ids; set `mode:
//! DddmpMode::Binary` for the compact format, and `var_names` to match
//! variables by name when loading (`VarMatch::Names`). Loaded DDs own their
//! references like any other DD. The C-style functions (`cudd::dddmp`,
//! `Dddmp_cuddBddStore` = `cudd_bdd_store`, ...) remain available.
//!
//! The BDDs are stored in text and binary form, loaded into a second
//! manager, transferred back, and compared with the originals.
//!
//! ```text
//! cargo run --example dddmp_roundtrip
//! ```

use cudd::obj::{Bdd, Cudd, DddmpMode, LoadOptions, StoreOptions, VarMatch};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    const BITS: usize = 6;
    let src = Cudd::new();
    let (mut a, mut b) = (Vec::new(), Vec::new());
    for _ in 0..BITS {
        a.push(src.bdd_new_var()?);
        b.push(src.bdd_new_var()?);
    }
    // less: a < b (unsigned, bit 0 least significant); equal: a == b.
    let mut less = src.bdd_zero();
    let mut equal = src.bdd_one();
    for i in 0..BITS {
        less = (!&a[i] & &b[i]) | (a[i].xnor(&b[i])? & less);
        equal &= a[i].xnor(&b[i])?;
    }
    let nvars = src.read_size();
    println!("a < b: {} nodes, {} minterms", less.node_count(), less.count_minterm(nvars)?);

    for mode in [DddmpMode::Text, DddmpMode::Binary] {
        let opts = StoreOptions { mode, dd_name: Some("less".into()), ..Default::default() };

        // ---- one root ----
        let mut buf: Vec<u8> = Vec::new();
        less.store_to(&mut buf, &opts)?;
        if mode == DddmpMode::Text {
            let text = String::from_utf8_lossy(&buf);
            let header: Vec<&str> = text.lines().take_while(|l| !l.starts_with(".nodes")).collect();
            println!("text dump of `less` ({} bytes), header:\n  {}", buf.len(), header.join("\n  "));
        } else {
            println!("binary dump of `less`: {} bytes", buf.len());
        }

        // Load into a fresh manager; variables are matched by index (the default).
        let dst = Cudd::new();
        let single = dst.bdd_load_from(&mut &buf[..], &LoadOptions::default())?;
        assert_eq!(single.node_count(), less.node_count());
        assert_eq!(single.count_minterm(nvars)?, less.count_minterm(nvars)?);
        // Back to the first manager: canonicity makes it the very same node.
        assert!(single.transfer(&src)? == less);

        // ---- several roots in one file ----
        let roots = [less.clone(), equal.clone(), !&less];
        let mut buf: Vec<u8> = Vec::new();
        src.bdd_array_store_to(&roots, &mut buf, &StoreOptions { mode, ..Default::default() })?;
        let loaded = dst.bdd_array_load_from(&mut &buf[..], &LoadOptions::default())?;
        let back: Vec<Bdd> = loaded.iter().map(|f| f.transfer(&src)).collect::<Result<_, _>>()?;
        assert!(back == roots);
        // Relations between the roots survive too: less and equal are disjoint.
        assert!((&loaded[0] & &loaded[1]).is_zero());

        drop((single, loaded));
        assert_eq!(dst.manager().check_zero_ref(), 0, "no references leaked");
        println!("mode {:?}: single and 3-root round trips ok", mode);
    }

    // ---- matching variables by name ----
    // Store with names a0 b0 a1 b1 ..., load into a manager that declares the
    // same names in another order (all a's first): the variables follow the names.
    let names: Vec<String> = (0..BITS).flat_map(|i| [format!("a{}", i), format!("b{}", i)]).collect();
    let mut buf = Vec::new();
    less.store_to(&mut buf, &StoreOptions { var_names: Some(names), ..Default::default() })?;
    let dst = Cudd::with_vars(nvars as u32, 0);
    let dst_names: Vec<String> = (0..BITS).map(|i| format!("a{}", i)).chain((0..BITS).map(|i| format!("b{}", i))).collect();
    let renamed = dst.bdd_load_from(&mut &buf[..], &LoadOptions { var_match: VarMatch::Names(dst_names) })?;
    // In dst, a_i is variable i and b_i is variable BITS + i.
    let permutation: Vec<i32> = (0..BITS as i32).flat_map(|i| [i, BITS as i32 + i]).collect();
    assert!(renamed.transfer(&src)? == less.permute(&permutation)?);
    println!("name matching ok: {} nodes", renamed.node_count());
    Ok(())
}
