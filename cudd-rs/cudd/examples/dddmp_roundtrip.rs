//! Storing BDDs with `dddmp` and loading them into another manager.
//!
//! `cudd::dddmp` is the port of CUDD's `dddmp` package. Its functions work on
//! the C-style API ([`cudd::DdManager`] and raw [`cudd::DdNode`]s), so this
//! example borrows the manager from the object layer with `Cudd::manager()`.
//!
//! * `cudd_bdd_store` / `cudd_bdd_array_store` write to any `std::io::Write`
//!   (here a `Vec<u8>`) or, when no writer is given, create the named file;
//! * `cudd_bdd_load` / `cudd_bdd_array_load` read from a `DddmpFile` (an
//!   in-memory file) or open the named file. **Loaded roots are already
//!   referenced**, so they are wrapped with `Bdd::from_node` (which adds a
//!   reference) followed by one `deref`.
//!
//! The BDDs are stored in text and binary form, loaded into a second
//! manager, transferred back, and compared with the originals.
//!
//! ```text
//! cargo run --example dddmp_roundtrip
//! ```

use cudd::dddmp::{
    cudd_bdd_array_load, cudd_bdd_array_store, cudd_bdd_load, cudd_bdd_store, DddmpFile, DDDMP_MODE_BINARY,
    DDDMP_MODE_DEFAULT, DDDMP_MODE_TEXT, DDDMP_ROOT_MATCHLIST, DDDMP_SUCCESS, DDDMP_VARIDS, DDDMP_VAR_MATCHIDS,
};
use cudd::obj::{Bdd, Cudd};
use cudd::DdNode;

/// Wraps a node that a dddmp loader returned already referenced.
fn adopt(mgr: &Cudd, n: DdNode) -> Bdd {
    let f = Bdd::from_node(mgr, n);
    mgr.manager().deref(n);
    f
}

/// A binary load leaves the constant one with one reference less (a bug of
/// the C library that the port reproduces, see PROGRESS.md, G6-dddmp).
fn compensate_binary_load(mgr: &Cudd, mode: i32) {
    if mode == DDDMP_MODE_BINARY {
        let mut dd = mgr.manager();
        let one = dd.read_one();
        dd.ref_(one);
    }
}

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

    for mode in [DDDMP_MODE_TEXT, DDDMP_MODE_BINARY] {
        // ---- one root ----
        let mut buf: Vec<u8> = Vec::new();
        let r = cudd_bdd_store(&mut src.manager(), Some("less"), less.node(), None, None, mode, DDDMP_VARIDS, None, Some(&mut buf));
        assert_eq!(r, DDDMP_SUCCESS);
        if mode == DDDMP_MODE_TEXT {
            let text = String::from_utf8_lossy(&buf);
            let header: Vec<&str> = text.lines().take_while(|l| !l.starts_with(".nodes")).collect();
            println!("text dump of `less` ({} bytes), header:\n  {}", buf.len(), header.join("\n  "));
        } else {
            println!("binary dump of `less`: {} bytes", buf.len());
        }

        // Load into a fresh manager; variables are matched by index.
        let dst = Cudd::new();
        let mut file = DddmpFile::from_bytes(buf);
        let n = cudd_bdd_load(&mut dst.manager(), DDDMP_VAR_MATCHIDS, None, None, None, DDDMP_MODE_DEFAULT, None, Some(&mut file))
            .ok_or("load failed")?;
        compensate_binary_load(&dst, mode);
        let single = adopt(&dst, n);
        assert_eq!(single.node_count(), less.node_count());
        assert_eq!(single.count_minterm(nvars)?, less.count_minterm(nvars)?);
        // Back to the first manager: canonicity makes it the very same node.
        assert!(single.transfer(&src)? == less);

        // ---- several roots in one file ----
        let roots = [less.node(), equal.node(), (!&less).node()];
        let mut buf: Vec<u8> = Vec::new();
        let r = cudd_bdd_array_store(&mut src.manager(), None, 3, &roots, None, None, None, mode, DDDMP_VARIDS, None, Some(&mut buf));
        assert_eq!(r, DDDMP_SUCCESS);
        let mut file = DddmpFile::from_bytes(buf);
        let (count, nodes) = cudd_bdd_array_load(
            &mut dst.manager(),
            DDDMP_ROOT_MATCHLIST,
            None,
            DDDMP_VAR_MATCHIDS,
            None,
            None,
            None,
            DDDMP_MODE_DEFAULT,
            None,
            Some(&mut file),
        );
        assert_eq!(count, 3);
        compensate_binary_load(&dst, mode);
        let loaded: Vec<Bdd> = nodes.ok_or("array load failed")?.into_iter().map(|n| adopt(&dst, n)).collect();
        let back: Vec<Bdd> = loaded.iter().map(|f| f.transfer(&src)).collect::<Result<_, _>>()?;
        assert!(back[0] == less && back[1] == equal && back[2] == !&less);
        // Relations between the roots survive too: less and equal are disjoint.
        assert!((&loaded[0] & &loaded[1]).is_zero());

        drop((single, loaded));
        assert_eq!(dst.manager().check_zero_ref(), 0, "no references leaked");
        println!("mode {}: single and 3-root round trips ok", if mode == DDDMP_MODE_TEXT { "text" } else { "binary" });
    }
    Ok(())
}
