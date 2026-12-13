//! Port of `mtr/testmtr.c`, run as `mtr/test_mtr.test` does: `testmtr -p 2
//! test.groups`, then both the output and `mtr/test.out` are filtered with
//! `sed -r -e 2d -e 's/0x[0-9a-f][0-9a-f]*//g' -e '/modifiable/,$d'` and
//! compared with `diff -b`.

use std::io::Write;

use cudd::mtr::{MtrArena, MTR_DEFAULT, MTR_FIXED};

const TESTMTR_VERSION: &str = "TestMtr Version #0.6, Release date 2/6/12";

fn src_c() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src_c")
}

/// Prints the header of the program output.
fn print_header(out: &mut Vec<u8>, argv: &[&str]) {
    writeln!(out, "# {}", TESTMTR_VERSION).unwrap();
    write!(out, "#").unwrap();
    for a in argv {
        write!(out, " {}", a).unwrap();
    }
    writeln!(out).unwrap();
}

/// Main program of testmtr (the option parsing is reduced to `-p n file`).
fn testmtr_main(argv: &[&str]) -> (i32, Vec<u8>) {
    let mut out: Vec<u8> = Vec::new();
    let mut pr = 0;
    let mut file = "-";
    let mut i = 1;
    while i < argv.len() {
        if argv[i] == "-M" {
        } else if argv[i] == "-p" {
            i += 1;
            pr = argv[i].parse().unwrap();
        } else if i == argv.len() - 1 {
            file = argv[i];
        } else {
            panic!("usage");
        }
        i += 1;
    }
    if pr > 0 {
        print_header(&mut out, argv);
    }
    let silent = (pr == 0) as i32;
    let mut mtr = MtrArena::new();

    // Create and print a simple tree.
    let root = mtr.init_tree();
    mtr[root].flags = 0;
    let node = mtr.create_first_child(root);
    mtr[node].flags = 1;
    let node = mtr.create_last_child(root);
    mtr[node].flags = 2;
    let node = mtr.create_first_child(root);
    mtr[node].flags = 3;
    let node = mtr.alloc_node();
    mtr[node].child = None;
    mtr[node].flags = 4;
    let first = mtr[root].child.unwrap();
    mtr.make_next_sibling(first, node);
    if pr > 0 {
        mtr.print_tree(Some(root), &mut out).unwrap();
        writeln!(out, "#------------------------").unwrap();
    }
    mtr.free_tree(Some(root));

    // Create an initial tree in which all variables belong to one group.
    let root = mtr.init_group_tree(0, 12);
    if pr > 0 {
        mtr.print_tree(Some(root), &mut out).unwrap();
        write!(out, "#  ").unwrap();
        mtr.print_groups(root, silent, &mut out).unwrap();
        writeln!(out).unwrap();
    }
    let _ = mtr.make_group(root, 0, 6, MTR_DEFAULT);
    let _ = mtr.make_group(root, 6, 6, MTR_DEFAULT);
    if pr > 0 {
        mtr.print_tree(Some(root), &mut out).unwrap();
        write!(out, "#  ").unwrap();
        mtr.print_groups(root, silent, &mut out).unwrap();
        writeln!(out).unwrap();
    }
    for i in (0..6).step_by(2) {
        let _ = mtr.make_group(root, i, 2, MTR_DEFAULT);
    }
    let _ = mtr.make_group(root, 0, 12, MTR_FIXED);
    if pr > 0 {
        mtr.print_tree(Some(root), &mut out).unwrap();
        write!(out, "#  ").unwrap();
        mtr.print_groups(root, silent, &mut out).unwrap();
        writeln!(out).unwrap();
        // Print a partial tree.
        write!(out, "#  ").unwrap();
        let c = mtr[root].child.unwrap();
        mtr.print_groups(c, silent, &mut out).unwrap();
        writeln!(out).unwrap();
    }
    let node = mtr.find_group(root, 0, 6).unwrap();
    let _ = mtr.dissolve_group(node);
    if pr > 0 {
        mtr.print_tree(Some(root), &mut out).unwrap();
        write!(out, "#  ").unwrap();
        mtr.print_groups(root, silent, &mut out).unwrap();
        writeln!(out).unwrap();
    }
    let node = mtr.find_group(root, 4, 2).unwrap();
    let younger = mtr[node].younger.unwrap();
    if mtr.swap_groups(node, younger) == 0 {
        writeln!(out, "error in Mtr_SwapGroups").unwrap();
        return (3, out);
    }
    if pr > 0 {
        mtr.print_tree(Some(root), &mut out).unwrap();
        write!(out, "#  ").unwrap();
        mtr.print_groups(root, silent, &mut out).unwrap();
        writeln!(out, "#------------------------").unwrap();
    }
    mtr.free_tree(Some(root));

    // Create a group tree with fixed subgroups.
    let root = mtr.init_group_tree(0, 4);
    if pr > 0 {
        mtr.print_tree(Some(root), &mut out).unwrap();
        write!(out, "#  ").unwrap();
        mtr.print_groups(root, silent, &mut out).unwrap();
        writeln!(out).unwrap();
    }
    let _ = mtr.make_group(root, 0, 2, MTR_FIXED);
    let _ = mtr.make_group(root, 2, 2, MTR_FIXED);
    if pr > 0 {
        mtr.print_tree(Some(root), &mut out).unwrap();
        write!(out, "#  ").unwrap();
        mtr.print_groups(root, silent, &mut out).unwrap();
        writeln!(out).unwrap();
    }
    mtr.free_tree(Some(root));
    if pr > 0 {
        writeln!(out, "#------------------------").unwrap();
    }

    // Open input file.
    let mut fp = std::fs::File::open(file).expect("open group file");
    let root = mtr.read_groups(&mut fp, 12);
    if pr > 0 {
        match root {
            Some(root) => {
                mtr.print_tree(Some(root), &mut out).unwrap();
                write!(out, "#  ").unwrap();
                mtr.print_groups(root, silent, &mut out).unwrap();
                writeln!(out).unwrap();
            }
            None => writeln!(out, "error in group file").unwrap(),
        }
    }
    mtr.free_tree(root);
    assert_eq!(mtr.live_nodes(), 0, "all trees freed");
    (0, out)
}

/// `sed -r -e 2d -e 's/0x[0-9a-f][0-9a-f]*//g' -e '/modifiable/,$d'`
fn sed_filter(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if n == 1 {
            continue;
        }
        if line.contains("modifiable") {
            break;
        }
        let b = line.as_bytes();
        let mut s = String::new();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'0' && i + 2 < b.len() + 0 && b[i + 1] == b'x' && is_lhex(b[i + 2]) {
                i += 2;
                while i < b.len() && is_lhex(b[i]) {
                    i += 1;
                }
            } else {
                s.push(b[i] as char);
                i += 1;
            }
        }
        lines.push(s);
    }
    lines
}

fn is_lhex(c: u8) -> bool {
    c.is_ascii_digit() || (b'a'..=b'f').contains(&c)
}

/// `diff -b` line equivalence: ignore changes in the amount of white space.
fn diff_b_normalize(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn testmtr_matches_golden_output() {
    let groups = src_c().join("mtr/test.groups");
    let groups = groups.to_str().unwrap();
    let (ret, out) = testmtr_main(&["./testmtr", "-p", "2", groups]);
    assert_eq!(ret, 0);
    let out = String::from_utf8(out).unwrap();
    let golden = std::fs::read_to_string(src_c().join("mtr/test.out")).unwrap();
    let a: Vec<String> = sed_filter(&out).iter().map(|l| diff_b_normalize(l)).collect();
    let b: Vec<String> = sed_filter(&golden).iter().map(|l| diff_b_normalize(l)).collect();
    assert_eq!(a, b, "testmtr output differs from mtr/test.out\n{}", out);
    // Without the filter, the outputs agree except for pointer values.
    assert_eq!(out.lines().count(), golden.lines().count());
}

#[test]
fn testmtr_silent() {
    let groups = src_c().join("mtr/test.groups");
    let (ret, out) = testmtr_main(&["./testmtr", groups.to_str().unwrap()]);
    assert_eq!(ret, 0);
    assert!(out.is_empty());
}

#[test]
fn grouped_order_and_reorder() {
    let mut mtr = MtrArena::new();
    let root = mtr.init_group_tree(0, 8);
    let g1 = mtr.make_group(root, 2, 3, MTR_FIXED).unwrap();
    let g2 = mtr.make_group(root, 5, 2, MTR_DEFAULT).unwrap();
    let invperm = [7, 6, 5, 4, 3, 2, 1, 0];
    let mut out = Vec::new();
    assert_eq!(mtr.print_grouped_order(root, &invperm, &mut out), 1);
    // C quirk: no comma between a group and a single trailing level.
    assert_eq!(String::from_utf8(out).unwrap(), "(7,6,(5,4,3|F),(2,1)0)\n");
    // A copy with expansion 2.
    let copy = mtr.copy_tree(Some(root), 2).unwrap();
    let mut out = Vec::new();
    mtr.print_groups(copy, 0, &mut out).unwrap();
    assert_eq!(String::from_utf8(out).unwrap(), "(0(4,9|F)(10,13)15)\n");
    // Reorder the children: index = first variable, permutation moves g2
    // before g1.
    mtr[g1].index = 2;
    mtr[g2].index = 5;
    let perm = [0, 1, 4, 7, 7, 1, 2, 7];
    mtr.reorder_groups(g1, &perm);
    assert_eq!(mtr[root].child, Some(g2));
    assert_eq!(mtr[g2].younger, Some(g1));
    assert_eq!((mtr[g2].low, mtr[g1].low), (1, 4));
    // Errors.
    assert_eq!(mtr.make_group(root, 3, 3, MTR_DEFAULT), None); // cuts a group
    assert_eq!(mtr.make_group(root, 0, 9, MTR_DEFAULT), None); // too large
    assert_eq!(mtr.dissolve_group(root), None);
    let mut bad = "0 4 X".as_bytes();
    assert_eq!(mtr.read_groups(&mut bad, 12), None);
    // Flag strings longer than 32 characters are rejected, as in the C
    // source (the -O2 build of libcudd.a may accept some of them: buffer
    // overflow in `fscanf("%s")`, see PROGRESS.md).
    let long_ok = format!("0 4 {}", "F".repeat(32));
    let r = mtr.read_groups(&mut long_ok.as_bytes(), 12);
    assert!(r.is_some());
    mtr.free_tree(r);
    let long_bad = format!("0 4 {}", "F".repeat(33));
    assert_eq!(mtr.read_groups(&mut long_bad.as_bytes(), 12), None);
    let mut short = "0 4".as_bytes();
    assert_eq!(mtr.read_groups(&mut short, 12), None);
    mtr.free_tree(Some(root));
    mtr.free_tree(Some(copy));
    assert_eq!(mtr.live_nodes(), 0);
}
