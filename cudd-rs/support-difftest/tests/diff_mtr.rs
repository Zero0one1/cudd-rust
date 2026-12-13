//! Differential test of `mtr` against `mtr/mtrBasic.c` and `mtr/mtrGroup.c`:
//! random sequences of group operations (MakeGroup, FindGroup,
//! DissolveGroup, SwapGroups, ReorderGroups, CopyTree, PrintGroupedOrder,
//! ReadGroups, and the basic child/sibling constructors). After every
//! operation the two trees are serialised in DFS order with pointers replaced
//! by DFS ids and compared field by field, and returned nodes are compared by
//! their DFS ids.

use std::collections::HashMap;
use std::os::raw::{c_char, c_int, c_void};

use cudd::mtr::{MtrArena, MtrNode, MTR_DEFAULT, MTR_FIXED, MTR_NEWNODE, MTR_SOFT, MTR_TERMINAL};
use support_difftest::*;

/// A pointer field after serialisation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Id {
    Null,
    Node(usize),
    Outside,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Rec {
    flags: u32,
    low: u32,
    size: u32,
    index: u32,
    parent: Id,
    child: Id,
    elder: Id,
    younger: Id,
}

/// Serialisation of a C tree: records and DFS order of node pointers.
fn ser_c(root: *mut CMtrNode) -> (Vec<Rec>, Vec<*mut CMtrNode>) {
    let mut order: Vec<*mut CMtrNode> = Vec::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if n.is_null() {
            continue;
        }
        assert!(order.len() < 100_000, "cycle in C tree");
        order.push(n);
        unsafe {
            stack.push((*n).younger);
            stack.push((*n).child);
        }
    }
    let ids: HashMap<usize, usize> = order.iter().enumerate().map(|(i, p)| (*p as usize, i)).collect();
    let id = |p: *mut CMtrNode| {
        if p.is_null() {
            Id::Null
        } else {
            ids.get(&(p as usize)).map_or(Id::Outside, |&i| Id::Node(i))
        }
    };
    let recs = order
        .iter()
        .map(|&n| unsafe {
            Rec {
                flags: (*n).flags,
                low: (*n).low,
                size: (*n).size,
                index: (*n).index,
                parent: id((*n).parent),
                child: id((*n).child),
                elder: id((*n).elder),
                younger: id((*n).younger),
            }
        })
        .collect();
    (recs, order)
}

/// Serialisation of a Rust tree.
fn ser_r(a: &MtrArena, root: Option<MtrNode>) -> (Vec<Rec>, Vec<MtrNode>) {
    let mut order: Vec<MtrNode> = Vec::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        let Some(n) = n else { continue };
        assert!(order.len() < 100_000, "cycle in Rust tree");
        order.push(n);
        stack.push(a[n].younger);
        stack.push(a[n].child);
    }
    let ids: HashMap<MtrNode, usize> = order.iter().enumerate().map(|(i, p)| (*p, i)).collect();
    let id = |p: Option<MtrNode>| match p {
        None => Id::Null,
        Some(p) => ids.get(&p).map_or(Id::Outside, |&i| Id::Node(i)),
    };
    let recs = order
        .iter()
        .map(|&n| {
            let d = &a[n];
            Rec {
                flags: d.flags,
                low: d.low,
                size: d.size,
                index: d.index,
                parent: id(d.parent),
                child: id(d.child),
                elder: id(d.elder),
                younger: id(d.younger),
            }
        })
        .collect();
    (recs, order)
}

fn c_id(order: &[*mut CMtrNode], p: *mut CMtrNode) -> Id {
    if p.is_null() {
        Id::Null
    } else {
        order.iter().position(|&q| q == p).map_or(Id::Outside, Id::Node)
    }
}

fn r_id(order: &[MtrNode], p: Option<MtrNode>) -> Id {
    match p {
        None => Id::Null,
        Some(p) => order.iter().position(|&q| q == p).map_or(Id::Outside, Id::Node),
    }
}

/// Whether the tree satisfies the assertions of `Mtr_PrintGroupedOrder`.
fn printable(recs: &[Rec]) -> bool {
    for (i, r) in recs.iter().enumerate() {
        if r.flags & !(MTR_SOFT | MTR_FIXED | MTR_NEWNODE) != 0 {
            return false;
        }
        if let Id::Node(y) = r.younger {
            if recs[y].elder != Id::Node(i) {
                return false;
            }
        }
        if let Id::Node(e) = r.elder {
            if recs[e].younger != Id::Node(i) {
                return false;
            }
        }
        let mut c = r.child;
        while let Id::Node(ci) = c {
            let cr = &recs[ci];
            if cr.parent != Id::Node(i)
                || cr.low < r.low
                || cr.low.wrapping_add(cr.size) > r.low.wrapping_add(r.size)
            {
                return false;
            }
            c = cr.younger;
        }
    }
    true
}

fn random_flags(rng: &mut Rng, allow_terminal: bool) -> u32 {
    let mut f = MTR_DEFAULT;
    if rng.chance(1, 3) {
        f |= MTR_FIXED;
    }
    if rng.chance(1, 8) {
        f |= MTR_SOFT;
    }
    if rng.chance(1, 10) {
        f |= MTR_NEWNODE;
    }
    if allow_terminal && rng.chance(1, 15) {
        f |= MTR_TERMINAL;
    }
    f
}

fn run_groups(seed: u64, ops: usize) -> usize {
    let mut rng = Rng::seeded(seed);
    let n = rng.range(1, 40) as u32;
    let allow_terminal = rng.chance(1, 4);
    let mut a = MtrArena::new();
    let mut rroot = a.init_group_tree(0, n as i32);
    let mut croot = unsafe { Mtr_InitGroupTree(0, n as c_int) };
    let mut checks = 0;
    let mut skipped_find = 0;
    for step in 0..ops {
        let ctx = format!("seed {} step {} (n = {})", seed, step, n);
        let (crec, corder) = ser_c(croot);
        let (rrec, rorder) = ser_r(&a, Some(rroot));
        assert_eq!(crec, rrec, "trees differ before {}", ctx);
        let k = rng.below(corder.len() as u64) as usize;
        let (cn, rn) = (corder[k], rorder[k]);
        let low = rng.below(n as u64 + 2) as u32;
        let size = rng.below(n as u64 + 1) as u32;
        let flags = random_flags(&mut rng, allow_terminal);
        enum Ret {
            Node(*mut CMtrNode, Option<MtrNode>),
            Int(c_int, i32),
            None,
        }
        let ret = match rng.below(100) {
            0..=39 => {
                let target = rng.chance(3, 4);
                let (ct, rt) = if target { (croot, rroot) } else { (cn, rn) };
                let c = unsafe { Mtr_MakeGroup(ct, low, size, flags) };
                let r = a.make_group(rt, low, size, flags);
                Ret::Node(c, r)
            }
            40..=54 => {
                // C walks off the sibling list when the range follows the
                // last child (NULL dereference); such requests are only run
                // on the Rust side, which returns None.
                let r = a.find_group(rroot, low, size);
                if c_find_group_would_crash(croot, low, size) {
                    assert_eq!(r, None, "find_group past last child {}", ctx);
                    skipped_find += 1;
                    Ret::None
                } else {
                    let c = unsafe { Mtr_FindGroup(croot, low, size) };
                    Ret::Node(c, r)
                }
            }
            55..=64 => {
                let c = unsafe { Mtr_DissolveGroup(cn) };
                let r = a.dissolve_group(rn);
                Ret::Node(c, r)
            }
            65..=79 => {
                // Swap with the younger sibling, the elder, or a random node.
                let (c2, r2) = match rng.below(3) {
                    0 => unsafe { ((*cn).younger, a[rn].younger) },
                    1 => unsafe { ((*cn).elder, a[rn].elder) },
                    _ => {
                        let j = rng.below(corder.len() as u64) as usize;
                        (corder[j], Some(rorder[j]))
                    }
                };
                match r2 {
                    Some(r2) => {
                        assert!(!c2.is_null());
                        let c = unsafe { Mtr_SwapGroups(cn, c2) };
                        let r = a.swap_groups(rn, r2);
                        Ret::Int(c, r)
                    }
                    None => Ret::None,
                }
            }
            80..=86 => {
                // Set index = low everywhere, then reorder the children of a
                // random internal node with a random permutation.
                for (cp, rp) in corder.iter().zip(&rorder) {
                    unsafe { (**cp).index = (**cp).low };
                    a[*rp].index = a[*rp].low;
                }
                let mut perm: Vec<c_int> = (0..n as c_int).collect();
                for i in (1..perm.len()).rev() {
                    let j = rng.below(i as u64 + 1) as usize;
                    perm.swap(i, j);
                }
                let ok = corder.iter().all(|&p| unsafe { (*p).index < n });
                let cchild = unsafe { (*cn).child };
                if ok && !cchild.is_null() {
                    unsafe { Mtr_ReorderGroups(cchild, perm.as_mut_ptr()) };
                    let rchild = a[rn].child.unwrap();
                    a.reorder_groups(rchild, &perm);
                }
                Ret::None
            }
            87..=91 => {
                let expansion = rng.range(0, 3) as c_int;
                let c = unsafe { Mtr_CopyTree(croot, expansion) };
                let r = a.copy_tree(Some(rroot), expansion);
                assert_eq!(c.is_null(), r.is_none(), "copy {}", ctx);
                if !c.is_null() {
                    assert_eq!(ser_c(c).0, ser_r(&a, r).0, "copy {}", ctx);
                    if expansion == 1 && rng.chance(1, 2) {
                        unsafe { Mtr_FreeTree(croot) };
                        a.free_tree(Some(rroot));
                        croot = c;
                        rroot = r.unwrap();
                    } else {
                        unsafe { Mtr_FreeTree(c) };
                        a.free_tree(r);
                    }
                }
                Ret::None
            }
            _ => {
                if printable(&crec) {
                    let mut invperm: Vec<c_int> = (0..n as c_int).collect();
                    for i in (1..invperm.len()).rev() {
                        let j = rng.below(i as u64 + 1) as usize;
                        invperm.swap(i, j);
                    }
                    let (cr, cs) = capture(|fp| unsafe { Mtr_PrintGroupedOrder(croot, invperm.as_ptr(), fp) });
                    let mut out = Vec::new();
                    let rr = a.print_grouped_order(rroot, &invperm, &mut out);
                    assert_eq!((cr, cs), (rr, String::from_utf8(out).unwrap()), "print {}", ctx);
                }
                Ret::None
            }
        };
        let (crec, corder) = ser_c(croot);
        let (rrec, rorder) = ser_r(&a, Some(rroot));
        assert_eq!(crec, rrec, "trees differ after {}", ctx);
        match ret {
            Ret::Node(c, r) => assert_eq!(c_id(&corder, c), r_id(&rorder, r), "returned node {}", ctx),
            Ret::Int(c, r) => assert_eq!(c, r, "return value {}", ctx),
            Ret::None => {}
        }
        checks += 1;
    }
    unsafe { Mtr_FreeTree(croot) };
    a.free_tree(Some(rroot));
    if !allow_terminal {
        assert_eq!(a.live_nodes(), 0, "leak in seed {}", seed);
    }
    SKIPPED_FIND.with(|s| s.set(s.get() + skipped_find));
    checks
}

thread_local! {
    static SKIPPED_FIND: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Replays the walk of `Mtr_FindGroup` on the C tree (read only) and tells
/// whether C would dereference a NULL sibling pointer.
fn c_find_group_would_crash(root: *mut CMtrNode, low: u32, size: u32) -> bool {
    unsafe {
        if size < 1 {
            return false;
        }
        let r = &*root;
        if low < r.low || low.wrapping_add(size) > r.low.wrapping_add(r.size) {
            return false;
        }
        if r.size == size && r.low == low {
            return false;
        }
        let mut node = r.child;
        if node.is_null() {
            return false;
        }
        while low >= (*node).low.wrapping_add((*node).size) {
            node = (*node).younger;
            if node.is_null() {
                return true;
            }
        }
        if low.wrapping_add(size) <= (*node).low.wrapping_add((*node).size) {
            c_find_group_would_crash(node, low, size)
        } else {
            false
        }
    }
}

#[test]
fn mtr_group_sequences_match_c() {
    let mut checks = 0;
    for seed in 0..scaled(300) as u64 {
        checks += run_groups(seed * 104729 + 1, 150);
    }
    eprintln!(
        "mtr difftest (salt {}): {} trees x 150 ops, {} tree comparisons, {} FindGroup requests skipped on the C side",
        salt(),
        scaled(300),
        checks,
        SKIPPED_FIND.with(|s| s.get())
    );
}

/// Basic constructors: AllocNode, CreateFirstChild, CreateLastChild,
/// MakeFirstChild, MakeLastChild, MakeNextSibling, CopyTree, FreeTree.
#[test]
fn mtr_basic_constructors_match_c() {
    for seed in 0..scaled(200) as u64 {
        let mut rng = Rng::seeded(seed);
        let mut a = MtrArena::new();
        let rroot = a.init_tree();
        let croot = unsafe { Mtr_InitTree() };
        unsafe {
            (*croot).flags = 0;
        }
        for step in 0..60 {
            let (_, corder) = ser_c(croot);
            let (_, rorder) = ser_r(&a, Some(rroot));
            let k = rng.below(corder.len() as u64) as usize;
            let (cn, rn) = (corder[k], rorder[k]);
            let flags = rng.below(16) as u32 & !MTR_TERMINAL;
            let low = rng.below(50) as u32;
            match rng.below(5) {
                0 => {
                    let c = unsafe { Mtr_CreateFirstChild(cn) };
                    let r = a.create_first_child(rn);
                    unsafe { (*c).flags = flags; (*c).low = low };
                    a[r].flags = flags;
                    a[r].low = low;
                }
                1 => {
                    let c = unsafe { Mtr_CreateLastChild(cn) };
                    let r = a.create_last_child(rn);
                    unsafe { (*c).flags = flags; (*c).low = low };
                    a[r].flags = flags;
                    a[r].low = low;
                }
                2 | 3 if k != 0 => {
                    let c = unsafe { Mtr_AllocNode() };
                    let r = a.alloc_node();
                    unsafe { (*c).child = std::ptr::null_mut(); (*c).flags = flags };
                    a[r].flags = flags;
                    unsafe { Mtr_MakeNextSibling(cn, c) };
                    a.make_next_sibling(rn, r);
                }
                _ => {
                    let c = unsafe { Mtr_AllocNode() };
                    let r = a.alloc_node();
                    unsafe { (*c).child = std::ptr::null_mut(); (*c).size = low };
                    a[r].size = low;
                    if rng.chance(1, 2) {
                        unsafe { Mtr_MakeFirstChild(cn, c) };
                        a.make_first_child(rn, r);
                    } else {
                        unsafe { Mtr_MakeLastChild(cn, c) };
                        a.make_last_child(rn, r);
                    }
                }
            }
            assert_eq!(ser_c(croot).0, ser_r(&a, Some(rroot)).0, "seed {} step {}", seed, step);
        }
        let c = unsafe { Mtr_CopyTree(croot, 2) };
        let r = a.copy_tree(Some(rroot), 2);
        assert_eq!(ser_c(c).0, ser_r(&a, r).0);
        unsafe {
            Mtr_FreeTree(c);
            Mtr_FreeTree(croot);
        }
        a.free_tree(r);
        a.free_tree(Some(rroot));
        assert_eq!(a.live_nodes(), 0);
    }
}

/// `Mtr_ReadGroups` on random (often malformed) group files.
#[test]
fn mtr_read_groups_match_c() {
    let mut rng = Rng::seeded(4242);
    let mut accepted = 0;
    let mut skipped_long = 0;
    for case in 0..scaled(3000) {
        let nleaves = rng.range(1, 30) as c_int;
        let mut text = String::new();
        for _ in 0..rng.below(8) {
            let low = rng.range(-2, nleaves as i64 + 1);
            let size = rng.range(-1, nleaves as i64 + 1);
            let flags: String = (0..rng.range(0, 4))
                .map(|_| ['D', 'F', 'N', 'S', 'T', 'D', 'F', 'x'][rng.below(8) as usize])
                .collect();
            let flags = if flags.is_empty() && rng.chance(9, 10) { "D".to_string() } else { flags };
            let sep = [" ", "\n", "\t", "  "][rng.below(4) as usize];
            match rng.below(30) {
                0 => text.push_str(&format!("{}{}", low, sep)),
                1 => text.push_str(&format!("{} abc{}", low, sep)),
                _ => text.push_str(&format!("{} {} {}{}", low, size, flags, sep)),
            }
        }
        if rng.chance(1, 4) {
            text.push_str(&"F".repeat(rng.range(30, 34) as usize));
        }
        // Undefined behaviour in C: `fscanf("%s")` writes tokens longer
        // than 32 characters past `char attrib[33]`, and gcc -O2 then drops
        // the `strlen(attrib) > 32` check, so the compiled library accepts
        // some over-long flag strings that the C source rejects. The Rust
        // port follows the source; such inputs are not compared.
        if text.split_ascii_whitespace().any(|t| t.len() > 32) {
            skipped_long += 1;
            continue;
        }
        let mut bytes = text.clone().into_bytes();
        let c = unsafe {
            let fp = fmemopen(bytes.as_mut_ptr() as *mut c_void, bytes.len(), c"r".as_ptr() as *const c_char);
            assert!(!fp.is_null() || bytes.is_empty());
            if fp.is_null() {
                continue;
            }
            let root = Mtr_ReadGroups(fp, nleaves);
            fclose(fp);
            root
        };
        let mut a = MtrArena::new();
        let r = a.read_groups(&mut text.as_bytes(), nleaves);
        assert_eq!(c.is_null(), r.is_none(), "case {}: {:?}", case, text);
        if !c.is_null() {
            accepted += 1;
            assert_eq!(ser_c(c).0, ser_r(&a, r).0, "case {}: {:?}", case, text);
            unsafe { Mtr_FreeTree(c) };
        }
    }
    eprintln!(
        "mtr ReadGroups difftest: {} inputs, {} accepted, {} skipped (token longer than 32)",
        scaled(3000),
        accepted,
        skipped_long
    );
    assert!(accepted > 300);
}
