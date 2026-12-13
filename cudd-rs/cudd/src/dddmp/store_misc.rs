//! Port of `dddmpStoreMisc.c`: functions to write BDDs to file in prefix,
//! BLIF and SMV formats (multiplexer networks).
//!
//! C names each node after its address (`(ptruint) f / sizeof(DdNode)` in
//! hexadecimal); this port uses the arena index of the node in
//! hexadecimal, so these files are equal to the C ones up to a renaming of
//! the `node<hex>` names.
//!
//! C keeps the visited nodes in an `st` table that is only used as a set;
//! a `HashSet` plays that role here.

use std::collections::HashSet;
use std::io::Write;

use super::cstdio::{fclose_w, fopen_w};
use super::store_bdd::check_goto;
use super::*;
use crate::cudd::cudd_int::{DdManager, DdNode};

/// The node name used by the C code (`(ptruint) f / sizeof(DdNode)` with
/// `PRIxPTR`), with the arena index standing for the address.
#[inline]
fn nm(f: DdNode) -> String {
    format!("{:x}", f.idx())
}

/// `%s` of a possibly `NULL` name (glibc prints `(null)`).
#[inline]
fn name_of(names: &[Option<String>], i: usize) -> &str {
    names[i].as_deref().unwrap_or("(null)")
}

/// Opens the output as the C wrappers do (`fp`, or `fopen(fname, "w")`),
/// runs `body` and closes the file if it was opened here.
fn with_output(
    fname: Option<&str>,
    fp: Option<&mut dyn Write>,
    body: impl FnOnce(&mut dyn Write) -> i32,
) -> i32 {
    match fp {
        Some(fp) => body(fp),
        None => match fopen_w(fname) {
            Some(mut w) => {
                let r = body(&mut w);
                fclose_w(w);
                r
            }
            None => {
                dddmp_fatal!("Error opening file.");
                DDDMP_FAILURE
            }
        },
    }
}

/// Port of `Dddmp_cuddBddStorePrefix`: writes a dump file representing the
/// argument BDD in a prefix notation, through
/// [`cudd_bdd_array_store_prefix`] (`n_roots` is ignored, as in C).
#[doc(alias = "Dddmp_cuddBddStorePrefix")]
pub fn cudd_bdd_store_prefix(
    dd_mgr: &mut DdManager,
    _n_roots: i32,
    f: DdNode,
    input_names: Option<&[Option<String>]>,
    output_names: Option<&[Option<String>]>,
    model_name: Option<&str>,
    file_name: Option<&str>,
    fp: Option<&mut dyn Write>,
) -> i32 {
    let tmp_array = [f];
    cudd_bdd_array_store_prefix(dd_mgr, 1, &tmp_array, input_names, output_names, model_name, file_name, fp)
}

/// Port of `Dddmp_cuddBddArrayStorePrefix`: writes a dump file representing
/// the argument array of BDDs in a prefix notation.
#[doc(alias = "Dddmp_cuddBddArrayStorePrefix")]
pub fn cudd_bdd_array_store_prefix(
    dd_mgr: &mut DdManager,
    nroots: i32,
    f: &[DdNode],
    input_names: Option<&[Option<String>]>,
    output_names: Option<&[Option<String>]>,
    model_name: Option<&str>,
    fname: Option<&str>,
    fp: Option<&mut dyn Write>,
) -> i32 {
    with_output(fname, fp, |fp| {
        dddmp_cudd_dd_array_store_prefix(dd_mgr, nroots, f, input_names, output_names, model_name, fp)
    })
}

/// Port of `Dddmp_cuddBddStoreBlif`: writes a dump file representing the
/// argument BDD in BLIF format, through [`cudd_bdd_array_store_blif`]
/// (`n_roots` is ignored, as in C).
#[doc(alias = "Dddmp_cuddBddStoreBlif")]
pub fn cudd_bdd_store_blif(
    dd_mgr: &mut DdManager,
    _n_roots: i32,
    f: DdNode,
    input_names: Option<&[Option<String>]>,
    output_names: Option<&[Option<String>]>,
    model_name: Option<&str>,
    file_name: Option<&str>,
    fp: Option<&mut dyn Write>,
) -> i32 {
    let tmp_array = [f];
    cudd_bdd_array_store_blif(dd_mgr, 1, &tmp_array, input_names, output_names, model_name, file_name, fp)
}

/// Port of `Dddmp_cuddBddArrayStoreBlif`: writes a dump file representing
/// the argument array of BDDs in BLIF format.
#[doc(alias = "Dddmp_cuddBddArrayStoreBlif")]
pub fn cudd_bdd_array_store_blif(
    dd_mgr: &mut DdManager,
    nroots: i32,
    f: &[DdNode],
    input_names: Option<&[Option<String>]>,
    output_names: Option<&[Option<String>]>,
    model_name: Option<&str>,
    fname: Option<&str>,
    fp: Option<&mut dyn Write>,
) -> i32 {
    with_output(fname, fp, |fp| {
        dddmp_cudd_dd_array_store_blif(dd_mgr, nroots, f, input_names, output_names, model_name, fp)
    })
}

/// Port of `Dddmp_cuddBddStoreSmv`: writes a dump file representing the
/// argument BDD in SMV format, through [`cudd_bdd_array_store_smv`]
/// (`n_roots` is ignored, as in C).
#[doc(alias = "Dddmp_cuddBddStoreSmv")]
pub fn cudd_bdd_store_smv(
    dd_mgr: &mut DdManager,
    _n_roots: i32,
    f: DdNode,
    input_names: Option<&[Option<String>]>,
    output_names: Option<&[Option<String>]>,
    model_name: Option<&str>,
    file_name: Option<&str>,
    fp: Option<&mut dyn Write>,
) -> i32 {
    let tmp_array = [f];
    cudd_bdd_array_store_smv(dd_mgr, 1, &tmp_array, input_names, output_names, model_name, file_name, fp)
}

/// Port of `Dddmp_cuddBddArrayStoreSmv`: writes a dump file representing
/// the argument array of BDDs in SMV format.
#[doc(alias = "Dddmp_cuddBddArrayStoreSmv")]
pub fn cudd_bdd_array_store_smv(
    dd_mgr: &mut DdManager,
    nroots: i32,
    f: &[DdNode],
    input_names: Option<&[Option<String>]>,
    output_names: Option<&[Option<String>]>,
    model_name: Option<&str>,
    fname: Option<&str>,
    fp: Option<&mut dyn Write>,
) -> i32 {
    with_output(fname, fp, |fp| {
        dddmp_cudd_dd_array_store_smv(dd_mgr, nroots, f, input_names, output_names, model_name, fp)
    })
}

/// The support marking shared by the three header writers: `sorted[i]` is
/// 1 if variable `i` is in the support of the roots. `None` on failure
/// (`Cudd_VectorSupport` returned `NULL`).
fn support_bits(dd_mgr: &mut DdManager, n: i32, f: &[DdNode]) -> Option<Vec<i32>> {
    let mut sorted = vec![0i32; dd_mgr.size as usize];
    /* Take the union of the supports of each output function. */
    let support = dd_mgr.vector_support(&f[..n as usize]);
    if support.is_none() {
        dddmp_fatal!("Error in function Cudd_VectorSupport.");
        return None;
    }
    let support = support.unwrap();
    dd_mgr.cudd_ref(support);
    let mut scan = support;
    while !dd_mgr.is_constant_int(scan) {
        sorted[dd_mgr.index_of(scan) as usize] = 1;
        scan = dd_mgr.cudd_t(scan);
    }
    dd_mgr.recursive_deref(support);
    Some(sorted)
}

/// Port of `DddmpCuddDdArrayStorePrefix`: writes a dump file representing
/// the argument BDDs in a prefix notation: for each node `f` with variable
/// `v` and children `T`, `E`, `(OR f (AND v T) (AND (NOT v) E))`. Returns
/// 1 on success, 0 otherwise. It does not close the file.
#[doc(alias = "DddmpCuddDdArrayStorePrefix")]
fn dddmp_cudd_dd_array_store_prefix(
    dd_mgr: &mut DdManager,
    n: i32,
    f: &[DdNode],
    input_names: Option<&[Option<String>]>,
    output_names: Option<&[Option<String>]>,
    model_name: Option<&str>,
    fp: &mut dyn Write,
) -> i32 {
    let n_vars = dd_mgr.size as usize;

    'failure: {
        /* Build a bit array with the support of f. */
        let sorted = support_bits(dd_mgr, n, f);
        if sorted.is_none() {
            break 'failure;
        }
        let sorted = sorted.unwrap();

        /* Write the header (.model .inputs .outputs). */
        let r = match model_name {
            None => fprintf!(fp, "(COMMENT - model name: Unknown )\n"),
            Some(m) => fprintf!(fp, "(COMMENT - model name: {} )\n", m),
        };
        if r == EOF {
            return 0;
        }

        let r = fprintf!(fp, "(COMMENT - input names: ");
        if r == EOF {
            return 0;
        }

        /* Write the input list by scanning the support array. */
        for i in 0..n_vars {
            if sorted[i] != 0 {
                let r = match input_names {
                    None => fprintf!(fp, " inNode{}", i),
                    Some(names) => fprintf!(fp, " {}", name_of(names, i)),
                };
                check_goto!(r == EOF, "Error during file store.", 'failure);
            }
        }

        let r = fprintf!(fp, " )\n");
        if r == EOF {
            return 0;
        }

        /* Write the .output line. */
        let r = fprintf!(fp, "(COMMENT - output names: ");
        if r == EOF {
            return 0;
        }
        for i in 0..n as usize {
            let r = match output_names {
                None => fprintf!(fp, " outNode{}", i),
                Some(names) => fprintf!(fp, " {}", name_of(names, i)),
            };
            check_goto!(r == EOF, "Error during file store.", 'failure);
        }

        let r = fprintf!(fp, " )\n");
        check_goto!(r == EOF, "Error during file store.", 'failure);

        let r = dddmp_cudd_dd_array_store_prefix_body(dd_mgr, n, f, input_names, output_names, fp);
        check_goto!(r == 0, "Error in function DddmpCuddDdArrayStorePrefixBody.", 'failure);

        return 1;
    }

    /* failure: */
    0
}

/// Port of `DddmpCuddDdArrayStorePrefixBody`: writes the multiplexer
/// network (prefix notation) of the BDDs, plus a buffer or inverter for
/// each root. Returns 1 on success, 0 otherwise.
#[doc(alias = "DddmpCuddDdArrayStorePrefixBody")]
fn dddmp_cudd_dd_array_store_prefix_body(
    dd_mgr: &mut DdManager,
    n: i32,
    f: &[DdNode],
    input_names: Option<&[Option<String>]>,
    output_names: Option<&[Option<String>]>,
    fp: &mut dyn Write,
) -> i32 {
    /* Initialize symbol table for visited nodes. */
    let mut visited: HashSet<DdNode> = HashSet::new();

    'failure: {
        /* Call the function that really gets the job done. */
        for &fi in f.iter().take(n as usize) {
            let r = dddmp_cudd_dd_array_store_prefix_step(dd_mgr, fi.regular(), fp, &mut visited, input_names);
            check_goto!(r == 0, "Error if function DddmpCuddDdArrayStorePrefixStep.", 'failure);
        }

        /* To account for the possible complement on the root,
         ** we put either a buffer or an inverter at the output of
         ** the multiplexer representing the top node.
         */
        for (i, &fi) in f.iter().enumerate().take(n as usize) {
            let r = match output_names {
                None => fprintf!(fp, "(BUF outNode{} ", i),
                Some(names) => fprintf!(fp, "(BUF {} ", name_of(names, i)),
            };
            check_goto!(r == EOF, "Error during file store.", 'failure);
            let r = if fi.is_complement() {
                fprintf!(fp, "(NOT node{}))\n", nm(fi))
            } else {
                fprintf!(fp, "node{})\n", nm(fi))
            };
            check_goto!(r == EOF, "Error during file store.", 'failure);
        }

        return 1;
    }

    /* failure: */
    0
}

/// Port of `DddmpCuddDdArrayStorePrefixStep`: performs the recursive step
/// of [`dddmp_cudd_dd_array_store_prefix_body`] (`f` is regular).
#[doc(alias = "DddmpCuddDdArrayStorePrefixStep")]
fn dddmp_cudd_dd_array_store_prefix_step(
    dd_mgr: &mut DdManager,
    f: DdNode,
    fp: &mut dyn Write,
    visited: &mut HashSet<DdNode>,
    names: Option<&[Option<String>]>,
) -> i32 {
    /* If already visited, nothing to do. */
    if visited.contains(&f) {
        return 1;
    }

    /* Check for abnormal condition that should never happen. */
    if f.is_null() {
        return 0;
    }

    /* Mark node as visited. */
    visited.insert(f);

    /* Check for special case: If constant node, generate constant 1. */
    if f == dd_mgr.dd_one() {
        let r = fprintf!(fp, "(OR node{} vss vdd)\n", nm(f));
        return if r == EOF { 0 } else { 1 };
    }

    /*
     *  Check whether this is an ADD. We deal with 0-1 ADDs, but not
     *  with the general case.
     */
    if f == dd_mgr.dd_zero() {
        let r = fprintf!(fp, "(AND node{} vss vdd)\n", nm(f));
        return if r == EOF { 0 } else { 1 };
    }

    if dd_mgr.is_constant_int(f) {
        return 0;
    }

    /* Recursive calls. */
    let t = dd_mgr.cudd_t(f);
    let r = dddmp_cudd_dd_array_store_prefix_step(dd_mgr, t, fp, visited, names);
    if r != 1 {
        return r;
    }
    let e = dd_mgr.cudd_e(f).regular();
    let r = dddmp_cudd_dd_array_store_prefix_step(dd_mgr, e, fp, visited, names);
    if r != 1 {
        return r;
    }

    /* Write multiplexer taking complement arc into account. */
    let index = dd_mgr.index_of(f) as usize;
    if fprintf!(fp, "(OR node{} (AND ", nm(f)) == EOF {
        return 0;
    }
    let r = match names {
        Some(names) => fprintf!(fp, "{} ", name_of(names, index)),
        None => fprintf!(fp, "inNode{} ", index),
    };
    if r == EOF {
        return 0;
    }
    if fprintf!(fp, "node{}) (AND (NOT ", nm(t)) == EOF {
        return 0;
    }
    let r = match names {
        Some(names) => fprintf!(fp, "{}", name_of(names, index)),
        None => fprintf!(fp, "inNode{}", index),
    };
    if r == EOF {
        return 0;
    }
    let r = if dd_mgr.cudd_e(f).is_complement() {
        fprintf!(fp, ") (NOT node{})))\n", nm(e))
    } else {
        fprintf!(fp, ") node{}))\n", nm(e))
    };
    if r == EOF {
        0
    } else {
        1
    }
}

/// Port of `DddmpCuddDdArrayStoreBlif`: writes a BLIF file representing
/// the argument BDDs as a network of multiplexers. Returns 1 on success, 0
/// otherwise. It does not close the file.
#[doc(alias = "DddmpCuddDdArrayStoreBlif")]
fn dddmp_cudd_dd_array_store_blif(
    dd_mgr: &mut DdManager,
    n: i32,
    f: &[DdNode],
    input_names: Option<&[Option<String>]>,
    output_names: Option<&[Option<String>]>,
    model_name: Option<&str>,
    fp: &mut dyn Write,
) -> i32 {
    let n_vars = dd_mgr.size as usize;

    'failure: {
        /* Build a bit array with the support of f. */
        let sorted = support_bits(dd_mgr, n, f);
        if sorted.is_none() {
            break 'failure;
        }
        let sorted = sorted.unwrap();

        /* Write the header (.model .inputs .outputs). */
        let r = match model_name {
            None => fprintf!(fp, ".model DD\n.inputs"),
            Some(m) => fprintf!(fp, ".model {}\n.inputs", m),
        };
        if r == EOF {
            return 0;
        }

        /* Write the input list by scanning the support array. */
        for i in 0..n_vars {
            if sorted[i] != 0 {
                let r = match input_names.and_then(|names| names[i].as_deref()) {
                    None => fprintf!(fp, " inNode{}", i),
                    Some(name) => fprintf!(fp, " {}", name),
                };
                check_goto!(r == EOF, "Error during file store.", 'failure);
            }
        }

        /* Write the .output line. */
        let r = fprintf!(fp, "\n.outputs");
        check_goto!(r == EOF, "Error during file store.", 'failure);
        for i in 0..n as usize {
            let r = match output_names.and_then(|names| names[i].as_deref()) {
                None => fprintf!(fp, " outNode{}", i),
                Some(name) => fprintf!(fp, " {}", name),
            };
            check_goto!(r == EOF, "Error during file store.", 'failure);
        }

        let r = fprintf!(fp, "\n");
        check_goto!(r == EOF, "Error during file store.", 'failure);

        let r = dddmp_cudd_dd_array_store_blif_body(dd_mgr, n, f, input_names, output_names, fp);
        check_goto!(r == 0, "Error if function DddmpCuddDdArrayStoreBlifBody.", 'failure);

        /* Write trailer and return. */
        let r = fprintf!(fp, ".end\n");
        check_goto!(r == EOF, "Error during file store.", 'failure);

        return 1;
    }

    /* failure: */
    0
}

/// Port of `DddmpCuddDdArrayStoreBlifBody`: writes the `.names` part of the
/// BLIF network. Returns 1 on success, 0 otherwise.
#[doc(alias = "DddmpCuddDdArrayStoreBlifBody")]
fn dddmp_cudd_dd_array_store_blif_body(
    dd_mgr: &mut DdManager,
    n: i32,
    f: &[DdNode],
    input_names: Option<&[Option<String>]>,
    output_names: Option<&[Option<String>]>,
    fp: &mut dyn Write,
) -> i32 {
    /* Initialize symbol table for visited nodes. */
    let mut visited: HashSet<DdNode> = HashSet::new();

    'failure: {
        /* Call the function that really gets the job done. */
        for &fi in f.iter().take(n as usize) {
            let r = dddmp_cudd_dd_array_store_blif_step(dd_mgr, fi.regular(), fp, &mut visited, input_names);
            check_goto!(r == 0, "Error if function DddmpCuddDdArrayStoreBlifStep.", 'failure);
        }

        /*
         *  To account for the possible complement on the root,
         *  we put either a buffer or an inverter at the output of
         *  the multiplexer representing the top node.
         */
        for (i, &fi) in f.iter().enumerate().take(n as usize) {
            let r = match output_names {
                None => fprintf!(fp, ".names node{} outNode{}\n", nm(fi), i),
                Some(names) => fprintf!(fp, ".names node{} {}\n", nm(fi), name_of(names, i)),
            };
            check_goto!(r == EOF, "Error during file store.", 'failure);
            let r = if fi.is_complement() { fprintf!(fp, "0 1\n") } else { fprintf!(fp, "1 1\n") };
            check_goto!(r == EOF, "Error during file store.", 'failure);
        }

        return 1;
    }

    /* failure: */
    0
}

/// Port of `DddmpCuddDdArrayStoreBlifStep`: performs the recursive step of
/// [`dddmp_cudd_dd_array_store_blif_body`] (`f` is regular).
#[doc(alias = "DddmpCuddDdArrayStoreBlifStep")]
fn dddmp_cudd_dd_array_store_blif_step(
    dd_mgr: &mut DdManager,
    f: DdNode,
    fp: &mut dyn Write,
    visited: &mut HashSet<DdNode>,
    names: Option<&[Option<String>]>,
) -> i32 {
    /* If already visited, nothing to do. */
    if visited.contains(&f) {
        return 1;
    }

    /* Check for abnormal condition that should never happen. */
    if f.is_null() {
        return 0;
    }

    /* Mark node as visited. */
    visited.insert(f);

    /* Check for special case: If constant node, generate constant 1. */
    if f == dd_mgr.dd_one() {
        let r = fprintf!(fp, ".names node{}\n1\n", nm(f));
        return if r == EOF { 0 } else { 1 };
    }

    /* Check whether this is an ADD. We deal with 0-1 ADDs, but not
     ** with the general case.
     */
    if f == dd_mgr.dd_zero() {
        let r = fprintf!(fp, ".names node{}\n", nm(f));
        return if r == EOF { 0 } else { 1 };
    }

    if dd_mgr.is_constant_int(f) {
        return 0;
    }

    /* Recursive calls. */
    let t = dd_mgr.cudd_t(f);
    let r = dddmp_cudd_dd_array_store_blif_step(dd_mgr, t, fp, visited, names);
    if r != 1 {
        return r;
    }
    let e = dd_mgr.cudd_e(f).regular();
    let r = dddmp_cudd_dd_array_store_blif_step(dd_mgr, e, fp, visited, names);
    if r != 1 {
        return r;
    }

    /* Write multiplexer taking complement arc into account. */
    let index = dd_mgr.index_of(f) as usize;
    let r = match names {
        Some(names) => fprintf!(fp, ".names {}", name_of(names, index)),
        None => fprintf!(fp, ".names inNode{}", index),
    };
    if r == EOF {
        return 0;
    }

    let r = if dd_mgr.cudd_e(f).is_complement() {
        fprintf!(fp, " node{} node{} node{}\n11- 1\n0-0 1\n", nm(t), nm(e), nm(f))
    } else {
        fprintf!(fp, " node{} node{} node{}\n11- 1\n0-1 1\n", nm(t), nm(e), nm(f))
    };
    if r == EOF {
        0
    } else {
        1
    }
}

/// Port of `DddmpCuddDdArrayStoreSmv`: writes a dump file representing the
/// argument BDDs in SMV format. Returns 1 on success, 0 otherwise. It does
/// not close the file.
#[doc(alias = "DddmpCuddDdArrayStoreSmv")]
fn dddmp_cudd_dd_array_store_smv(
    dd_mgr: &mut DdManager,
    n: i32,
    f: &[DdNode],
    input_names: Option<&[Option<String>]>,
    output_names: Option<&[Option<String>]>,
    model_name: Option<&str>,
    fp: &mut dyn Write,
) -> i32 {
    let n_vars = dd_mgr.size as usize;

    'failure: {
        /* Build a bit array with the support of f. */
        let sorted = support_bits(dd_mgr, n, f);
        if sorted.is_none() {
            break 'failure;
        }
        let sorted = sorted.unwrap();

        /* Write the header */
        let r = match model_name {
            None => fprintf!(fp, "MODULE main -- Unknown\n"),
            Some(m) => fprintf!(fp, "MODULE main -- {}\n", m),
        };
        if r == EOF {
            return 0;
        }

        let r = fprintf!(fp, "IVAR\n");
        if r == EOF {
            return 0;
        }

        /* Write the input list by scanning the support array. */
        for i in 0..n_vars {
            if sorted[i] != 0 {
                let r = match input_names {
                    None => fprintf!(fp, " inNode{} : boolean;\n", i),
                    Some(names) => fprintf!(fp, " {} : boolean;\n", name_of(names, i)),
                };
                check_goto!(r == EOF, "Error during file store.", 'failure);
            }
        }

        fprintf!(fp, "\nDEFINE\n");

        let r = dddmp_cudd_dd_array_store_smv_body(dd_mgr, n, f, input_names, output_names, fp);
        check_goto!(r == 0, "Error in function DddmpCuddDdArrayStoreSmvBody.", 'failure);

        return 1;
    }

    /* failure: */
    0
}

/// Port of `DddmpCuddDdArrayStoreSmvBody`: writes the `DEFINE` part of the
/// SMV file. Returns 1 on success, 0 otherwise.
#[doc(alias = "DddmpCuddDdArrayStoreSmvBody")]
fn dddmp_cudd_dd_array_store_smv_body(
    dd_mgr: &mut DdManager,
    n: i32,
    f: &[DdNode],
    input_names: Option<&[Option<String>]>,
    output_names: Option<&[Option<String>]>,
    fp: &mut dyn Write,
) -> i32 {
    /* Initialize symbol table for visited nodes. */
    let mut visited: HashSet<DdNode> = HashSet::new();

    'failure: {
        /* Call the function that really gets the job done. */
        for &fi in f.iter().take(n as usize) {
            let r = dddmp_cudd_dd_array_store_smv_step(dd_mgr, fi.regular(), fp, &mut visited, input_names);
            check_goto!(r == 0, "Error if function DddmpCuddDdArrayStoreSmvStep.", 'failure);
        }

        /*
         *  To account for the possible complement on the root,
         *  we put either a buffer or an inverter at the output of
         *  the multiplexer representing the top node.
         */
        for (i, &fi) in f.iter().enumerate().take(n as usize) {
            let r = match output_names {
                None => fprintf!(fp, "outNode{} := ", i),
                Some(names) => fprintf!(fp, "{} := ", name_of(names, i)),
            };
            check_goto!(r == EOF, "Error during file store.", 'failure);
            let r = if fi.is_complement() {
                fprintf!(fp, "!node{}\n", nm(fi))
            } else {
                fprintf!(fp, "node{}\n", nm(fi))
            };
            check_goto!(r == EOF, "Error during file store.", 'failure);
        }

        return 1;
    }

    /* failure: */
    0
}

/// Port of `DddmpCuddDdArrayStoreSmvStep`: performs the recursive step of
/// [`dddmp_cudd_dd_array_store_smv_body`] (`f` is regular).
#[doc(alias = "DddmpCuddDdArrayStoreSmvStep")]
fn dddmp_cudd_dd_array_store_smv_step(
    dd_mgr: &mut DdManager,
    f: DdNode,
    fp: &mut dyn Write,
    visited: &mut HashSet<DdNode>,
    names: Option<&[Option<String>]>,
) -> i32 {
    /* If already visited, nothing to do. */
    if visited.contains(&f) {
        return 1;
    }

    /* Check for abnormal condition that should never happen. */
    if f.is_null() {
        return 0;
    }

    /* Mark node as visited. */
    visited.insert(f);

    /* Check for special case: If constant node, generate constant 1. */
    if f == dd_mgr.dd_one() {
        let r = fprintf!(fp, "node{} := 1;\n", nm(f));
        return if r == EOF { 0 } else { 1 };
    }

    /*
     *  Check whether this is an ADD. We deal with 0-1 ADDs, but not
     *  with the general case.
     */
    if f == dd_mgr.dd_zero() {
        let r = fprintf!(fp, "node{} := 0;\n", nm(f));
        return if r == EOF { 0 } else { 1 };
    }

    if dd_mgr.is_constant_int(f) {
        return 0;
    }

    /* Recursive calls. */
    let t = dd_mgr.cudd_t(f);
    let r = dddmp_cudd_dd_array_store_smv_step(dd_mgr, t, fp, visited, names);
    if r != 1 {
        return r;
    }
    let e = dd_mgr.cudd_e(f).regular();
    let r = dddmp_cudd_dd_array_store_smv_step(dd_mgr, e, fp, visited, names);
    if r != 1 {
        return r;
    }

    /* Write multiplexer taking complement arc into account. */
    let index = dd_mgr.index_of(f) as usize;
    if fprintf!(fp, "node{} := ", nm(f)) == EOF {
        return 0;
    }
    let r = match names {
        Some(names) => fprintf!(fp, "{} ", name_of(names, index)),
        None => fprintf!(fp, "inNode{} ", index),
    };
    if r == EOF {
        return 0;
    }
    if fprintf!(fp, "& node{} | ", nm(t)) == EOF {
        return 0;
    }
    let r = match names {
        Some(names) => fprintf!(fp, "!{} ", name_of(names, index)),
        None => fprintf!(fp, "!inNode{} ", index),
    };
    if r == EOF {
        return 0;
    }
    let r = if dd_mgr.cudd_e(f).is_complement() {
        fprintf!(fp, "& !node{}\n", nm(e))
    } else {
        fprintf!(fp, "& node{}\n", nm(e))
    };
    if r == EOF {
        0
    } else {
        1
    }
}
