//! Port of `dddmpStoreBdd.c`: functions to write BDDs to file.
//!
//! BDDs are represented on file either in text or binary format, with the
//! header (common to both formats) described in the C documentation.

use std::io::Write;

use super::binary::{dddmp_write_code, dddmp_write_int};
use super::cstdio::{fclose_w, fopen_w};
use super::node_bdd::{
    dddmp_number_bdd_nodes, dddmp_read_node_index_bdd, dddmp_set_visited_bdd, dddmp_unnumber_bdd_nodes,
    dddmp_visited_bdd,
};
use super::*;
use crate::cudd::cudd_int::{DdManager, DdNode};

/// `Dddmp_CheckAndGotoLabel(expr, msg, label)`.
#[doc(alias = "Dddmp_CheckAndGotoLabel")]
macro_rules! check_goto {
    ($cond:expr, $msg:expr, $label:lifetime) => {
        if $cond {
            dddmp_fatal!($msg);
            break $label;
        }
    };
}
pub(crate) use check_goto;

/// Port of `Dddmp_cuddBddStore`: writes a dump file representing the
/// argument BDD, through [`cudd_bdd_array_store`] with a dummy array of one
/// root.
///
/// Nodes are temporarily removed from the unique table; they are re-linked
/// after the store operation in a modified order.
///
/// # Examples
///
/// ```
/// # use cudd::{DdManager, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
/// use cudd::dddmp::{cudd_bdd_store, DDDMP_MODE_TEXT, DDDMP_SUCCESS, DDDMP_VARIDS};
/// # let mut dd = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
/// let x = dd.bdd_ith_var(0).unwrap();
/// let y = dd.bdd_ith_var(1).unwrap();
/// let f = dd.bdd_and(x, y).unwrap();
/// dd.ref_(f);
/// // Store in text mode to a writer (with `fp = None` the file `fname` is created).
/// let mut buf: Vec<u8> = Vec::new();
/// let r = cudd_bdd_store(&mut dd, Some("f"), f, None, None, DDDMP_MODE_TEXT, DDDMP_VARIDS, None, Some(&mut buf));
/// assert_eq!(r, DDDMP_SUCCESS);
/// let text = String::from_utf8(buf).unwrap();
/// assert!(text.starts_with(".ver DDDMP-2.0"));
/// assert!(text.contains(".nnodes 3"));
/// dd.recursive_deref(f);
/// # assert_eq!(dd.check_zero_ref(), 0);
/// ```
#[doc(alias = "Dddmp_cuddBddStore")]
pub fn cudd_bdd_store(
    dd_mgr: &mut DdManager,
    ddname: Option<&str>,
    f: DdNode,
    varnames: Option<&mut [Option<String>]>,
    auxids: Option<&[i32]>,
    mode: i32,
    varinfo: DddmpVarInfoType,
    fname: Option<&str>,
    fp: Option<&mut dyn Write>,
) -> i32 {
    let tmp_array = [f];
    cudd_bdd_array_store(dd_mgr, ddname, 1, &tmp_array, None, varnames, auxids, mode, varinfo, fname, fp)
}

/// Port of `Dddmp_cuddBddArrayStore`: writes a dump file representing the
/// argument array of BDDs, in text or binary form.
///
/// BDDs are stored to `fp` if not `None`, otherwise the file `fname` is
/// created. Names are allowed for input variables (`varnames`) and for the
/// roots (`rootnames`). Variable IDs, permuted IDs and auxiliary IDs
/// (`auxids`) are included. In text mode an extra info per node may be
/// added, selected by `varinfo`.
#[doc(alias = "Dddmp_cuddBddArrayStore")]
pub fn cudd_bdd_array_store(
    dd_mgr: &mut DdManager,
    ddname: Option<&str>,
    n_roots: i32,
    f: &[DdNode],
    rootnames: Option<&mut [Option<String>]>,
    varnames: Option<&mut [Option<String>]>,
    auxids: Option<&[i32]>,
    mode: i32,
    varinfo: DddmpVarInfoType,
    fname: Option<&str>,
    fp: Option<&mut dyn Write>,
) -> i32 {
    /* The DDDMP_DEBUG consistency checks of the C code are disabled in the
    ** reference build. */
    dddmp_cudd_bdd_array_store(
        DDDMP_BDD, dd_mgr, ddname, n_roots, f, rootnames, varnames, auxids, mode, varinfo, fname, fp,
    )
}

/// Port of `DddmpCuddBddArrayStore`: internal function doing the inner
/// steps of the BDD store.
///
/// As in C, a failure after the nodes have been numbered (a write error)
/// leaves them unlinked from the unique table.
#[doc(alias = "DddmpCuddBddArrayStore")]
pub(crate) fn dddmp_cudd_bdd_array_store(
    dd_type: DddmpDecompType,
    dd_mgr: &mut DdManager,
    ddname: Option<&str>,
    n_roots: i32,
    f: &[DdNode],
    mut rootnames: Option<&mut [Option<String>]>,
    mut varnames: Option<&mut [Option<String>]>,
    auxids: Option<&[i32]>,
    mode: i32,
    varinfo: DddmpVarInfoType,
    fname: Option<&str>,
    fp: Option<&mut dyn Write>,
) -> i32 {
    let n_vars = dd_mgr.size;
    let mut mode = mode;
    let mut file_to_close = None;

    'failure: {
        /*
         *  Check DD Type
         */
        check_goto!(dd_type == DDDMP_ADD, "Error writing to file: ADD Type.", 'failure);

        /*
         *  Check if File needs to be opened in the proper mode.
         */
        let fp: &mut dyn Write = match fp {
            Some(fp) => fp,
            None => {
                file_to_close = fopen_w(fname);
                check_goto!(file_to_close.is_none(), "Error opening file.", 'failure);
                file_to_close.as_mut().unwrap()
            }
        };

        /*
         *  Force binary mode if automatic.
         */
        match mode {
            DDDMP_MODE_TEXT | DDDMP_MODE_BINARY => {}
            DDDMP_MODE_DEFAULT => mode = DDDMP_MODE_BINARY,
            _ => mode = DDDMP_MODE_BINARY,
        }

        /*
         * Alloc vectors for variable IDs, perm IDs and support IDs.
         *  +1 to include a slot for terminals.
         */
        let nv = n_vars as usize;
        let mut ids = vec![-1i32; nv];
        let mut permids = vec![-1i32; nv];
        let mut invpermids = vec![-1i32; nv];
        let mut supportids = vec![-1i32; nv + 1];

        /*
         *  Take the union of the supports of each output function.
         *  skip NULL functions.
         *  Set permids and invpermids of support variables to the proper values.
         */
        for &fi in f.iter().take(n_roots as usize) {
            if fi.is_null() {
                continue;
            }
            let support = dd_mgr.support(fi);
            check_goto!(support.is_none(), "NULL support returned.", 'failure);
            let support = support.unwrap();
            dd_mgr.cudd_ref(support);
            let mut scan = support;
            while !dd_mgr.is_constant_int(scan) {
                let index = dd_mgr.index_of(scan) as usize;
                ids[index] = index as i32;
                permids[index] = dd_mgr.perm[index];
                invpermids[dd_mgr.perm[index] as usize] = index as i32;
                scan = dd_mgr.cudd_t(scan);
            }
            dd_mgr.recursive_deref(support);
        }

        /*
         *  Set supportids to incremental (shrinked) values following the ordering.
         */
        let mut var = 0;
        for i in 0..nv {
            if invpermids[i] >= 0 {
                supportids[invpermids[i] as usize] = var;
                var += 1;
            }
        }
        /* set a dummy id for terminal nodes */
        supportids[nv] = var;

        /*
         *  Select conversion array for extra var info
         */
        let mut outids: Option<&[i32]> = None;
        let mut use_outvarnames = false;
        match mode {
            DDDMP_MODE_TEXT => match varinfo {
                DddmpVarInfoType::VarIds => outids = Some(&ids),
                DddmpVarInfoType::VarPermIds => outids = Some(&permids),
                DddmpVarInfoType::VarAuxIds => outids = auxids,
                DddmpVarInfoType::VarNames => use_outvarnames = varnames.is_some(),
                DddmpVarInfoType::VarDefault => {}
            },
            _ => {
                /* DDDMP_MODE_BINARY */
                outids = None;
            }
        }

        /*
         *  Number dd nodes and count them (numbering is from 1 to nnodes)
         */
        let nnodes = dddmp_number_bdd_nodes(dd_mgr, f, n_roots);

        /*
         * Start Header
         */
        let r = fprintf!(fp, ".ver {}\n", DDDMP_VERSION);
        check_goto!(r == EOF, "Error writing to file.", 'failure);

        let r = fprintf!(fp, ".mode {}\n", mode as u8 as char);
        check_goto!(r == EOF, "Error writing to file.", 'failure);

        if mode == DDDMP_MODE_TEXT {
            let r = fprintf!(fp, ".varinfo {}\n", varinfo as i32);
            check_goto!(r == EOF, "Error writing to file.", 'failure);
        }

        if let Some(ddname) = ddname {
            let r = fprintf!(fp, ".dd {}\n", ddname);
            check_goto!(r == EOF, "Error writing to file.", 'failure);
        }

        let r = fprintf!(fp, ".nnodes {}\n", nnodes);
        check_goto!(r == EOF, "Error writing to file.", 'failure);

        let r = fprintf!(fp, ".nvars {}\n", n_vars);
        check_goto!(r == EOF, "Error writing to file.", 'failure);

        let r = fprintf!(fp, ".nsuppvars {}\n", var);
        check_goto!(r == EOF, "Error writing to file.", 'failure);

        /*------------  Write the Var Names by scanning the ids array -------------*/

        if let Some(varnames) = varnames.as_deref_mut() {
            let r = fprintf!(fp, ".suppvarnames");
            check_goto!(r == EOF, "Error writing to file.", 'failure);

            for (i, &id) in ids.iter().enumerate() {
                if id >= 0 {
                    if varnames[id as usize].is_none() {
                        eprintln!("DdStore Warning: null variable name. DUMMY{} generated", i);
                        varnames[id as usize] = Some(format!("DUMMY{}", i));
                    }
                    let r = fprintf!(fp, " {}", varnames[id as usize].as_deref().unwrap());
                    check_goto!(r == EOF, "Error writing to file.", 'failure);
                }
            }

            let r = fprintf!(fp, "\n");
            check_goto!(r == EOF, "Error writing to file.", 'failure);
        }

        /*--------- Write the Var SUPPORT Names by scanning the ids array ---------*/

        if let Some(varnames) = varnames.as_deref_mut() {
            let r = fprintf!(fp, ".orderedvarnames");
            check_goto!(r == EOF, "Error writing to file.", 'failure);

            for i in 0..nv {
                let ip = dd_mgr.invperm[i] as usize;
                if varnames[ip].is_none() {
                    eprintln!("DdStore Warning: null variable name. DUMMY{} generated", i);
                    varnames[ip] = Some(format!("DUMMY{}", i));
                }
                let r = fprintf!(fp, " {}", varnames[ip].as_deref().unwrap());
                check_goto!(r == EOF, "Error writing to file.", 'failure);
            }

            let r = fprintf!(fp, "\n");
            check_goto!(r == EOF, "Error writing to file.", 'failure);
        }

        /*------------ Write the var ids by scanning the ids array ---------------*/

        let r = fprintf!(fp, ".ids");
        check_goto!(r == EOF, "Error writing to file.", 'failure);
        for (i, &id) in ids.iter().enumerate() {
            if id >= 0 {
                let r = fprintf!(fp, " {}", i);
                check_goto!(r == EOF, "Error writing to file.", 'failure);
            }
        }
        let r = fprintf!(fp, "\n");
        check_goto!(r == EOF, "Error writing to file.", 'failure);

        /*
         *  Write the var permids by scanning the permids array.
         */

        let r = fprintf!(fp, ".permids");
        check_goto!(r == EOF, "Error writing to file.", 'failure);
        for &p in permids.iter() {
            if p >= 0 {
                let r = fprintf!(fp, " {}", p);
                check_goto!(r == EOF, "Error writing to file.", 'failure);
            }
        }
        let r = fprintf!(fp, "\n");
        check_goto!(r == EOF, "Error writing to file.", 'failure);

        if let Some(auxids) = auxids {
            /*
             * Write the var auxids by scanning the ids array.
             */
            let r = fprintf!(fp, ".auxids");
            check_goto!(r == EOF, "Error writing to file.", 'failure);
            for i in 0..nv {
                if ids[i] >= 0 {
                    let r = fprintf!(fp, " {}", auxids[i]);
                    check_goto!(r == EOF, "Error writing to file.", 'failure);
                }
            }
            let r = fprintf!(fp, "\n");
            check_goto!(r == EOF, "Error writing to file.", 'failure);
        }

        /*
         * Write the roots info.
         */

        let r = fprintf!(fp, ".nroots {}\n", n_roots);
        check_goto!(r == EOF, "Error writing to file.", 'failure);

        if let Some(rootnames) = rootnames.as_deref_mut() {
            /*
             * Write the root names.
             */
            let r = fprintf!(fp, ".rootnames");
            check_goto!(r == EOF, "Error writing to file.", 'failure);

            for i in 0..n_roots as usize {
                if rootnames[i].is_none() {
                    eprintln!("DdStore Warning: null variable name. ROOT{} generated", i);
                    /* C writes the name into rootnames[ids[i]] (a bug); the
                    ** intended slot is used here. */
                    rootnames[i] = Some(format!("ROOT{}", i));
                }
                let r = fprintf!(fp, " {}", rootnames[i].as_deref().unwrap());
                check_goto!(r == EOF, "Error writing to file.", 'failure);
            }

            let r = fprintf!(fp, "\n");
            check_goto!(r == EOF, "Error writing to file.", 'failure);
        }

        let r = fprintf!(fp, ".rootids");
        check_goto!(r == EOF, "Error writing to file.", 'failure);

        /*
         * Write BDD indexes of function roots.
         * Use negative integers for complemented edges.
         */

        for (i, &fi) in f.iter().enumerate().take(n_roots as usize) {
            let r;
            if fi.is_null() {
                eprintln!("DdStore Warning: {}-th root is NULL", i);
                /* C goes on and dereferences the NULL root. */
                r = fprintf!(fp, " 0");
            } else if fi.is_complement() {
                r = fprintf!(fp, " -{}", dddmp_read_node_index_bdd(dd_mgr, fi.regular()));
            } else {
                r = fprintf!(fp, " {}", dddmp_read_node_index_bdd(dd_mgr, fi.regular()));
            }
            check_goto!(r == EOF, "Error writing to file.", 'failure);
        }

        let r = fprintf!(fp, "\n");
        check_goto!(r == EOF, "Error writing to file.", 'failure);

        let r = fprintf!(fp, ".nodes\n");
        check_goto!(r == EOF, "Error writing to file.", 'failure);

        /*
         *  END HEADER
         */

        /*
         *  Call the function that really gets the job done.
         */

        let outvarnames: Option<&[Option<String>]> = if use_outvarnames { varnames.as_deref() } else { None };
        for &fi in f.iter().take(n_roots as usize) {
            if !fi.is_null() {
                let r = node_store_recur_bdd(dd_mgr, fi.regular(), mode, &supportids, outvarnames, outids, fp);
                check_goto!(r == DDDMP_FAILURE, "Error writing to file.", 'failure);
            }
        }

        /*
         *  Write trailer and return.
         */

        let r = fprintf!(fp, ".end\n");
        check_goto!(r == EOF, "Error writing to file.", 'failure);

        if let Some(w) = file_to_close.take() {
            fclose_w(w);
        }

        dddmp_unnumber_bdd_nodes(dd_mgr, f, n_roots);

        return DDDMP_SUCCESS;
    }

    /* failure: */
    DDDMP_FAILURE
}

/// Port of `NodeStoreRecurBdd`: performs the recursive step of the BDD
/// store, storing a node in text or binary mode after its children.
#[doc(alias = "NodeStoreRecurBdd")]
fn node_store_recur_bdd(
    dd_mgr: &mut DdManager,
    f: DdNode,
    mode: i32,
    supportids: &[i32],
    varnames: Option<&[Option<String>]>,
    outids: Option<&[i32]>,
    fp: &mut dyn Write,
) -> i32 {
    let mut t = DdNode::NULL;
    let mut e = DdNode::NULL;
    let idf;
    let mut id_t = -1;
    let mut id_e = -1;
    let mut vf = -1;
    let mut v_t = -1;
    let mut v_e = -1;
    let n_vars = dd_mgr.size;

    /* If already visited, nothing to do. */
    if dddmp_visited_bdd(dd_mgr, f) {
        return DDDMP_SUCCESS;
    }

    /* Mark node as visited. */
    dddmp_set_visited_bdd(dd_mgr, f);

    if dd_mgr.is_constant_int(f) {
        /* Check for special case: don't recur */
        idf = dddmp_read_node_index_bdd(dd_mgr, f);
    } else {
        /*
         *  Recursive call for Then edge
         */
        t = dd_mgr.cudd_t(f);
        /* recur */
        let r = node_store_recur_bdd(dd_mgr, t, mode, supportids, varnames, outids, fp);
        if r != DDDMP_SUCCESS {
            return r;
        }

        /*
         *  Recursive call for Else edge
         */
        e = dd_mgr.cudd_e(f).regular();
        let r = node_store_recur_bdd(dd_mgr, e, mode, supportids, varnames, outids, fp);
        if r != DDDMP_SUCCESS {
            return r;
        }

        /*
         *  Obtain nodeids and variable ids of f, T, E
         */
        idf = dddmp_read_node_index_bdd(dd_mgr, f);
        vf = dd_mgr.index_of(f) as i32;

        id_t = dddmp_read_node_index_bdd(dd_mgr, t);
        v_t = if dd_mgr.is_constant_int(t) { n_vars } else { dd_mgr.index_of(t) as i32 };

        id_e = dddmp_read_node_index_bdd(dd_mgr, e);
        v_e = if dd_mgr.is_constant_int(e) { n_vars } else { dd_mgr.index_of(e) as i32 };
    }

    match mode {
        DDDMP_MODE_TEXT => node_text_store_bdd(dd_mgr, f, mode, supportids, varnames, outids, fp, idf, vf, id_t, id_e),
        DDDMP_MODE_BINARY => node_binary_store_bdd(
            dd_mgr, f, mode, supportids, varnames, outids, fp, idf, vf, id_t, id_e, v_t, v_e, t, e,
        ),
        _ => DDDMP_FAILURE,
    }
}

/// Port of `NodeTextStoreBdd`: stores one node in text format
/// (`1 0 0` for the terminal node; id, variable, then and else otherwise).
#[doc(alias = "NodeTextStoreBdd")]
fn node_text_store_bdd(
    dd_mgr: &mut DdManager,
    f: DdNode,
    _mode: i32,
    supportids: &[i32],
    varnames: Option<&[Option<String>]>,
    outids: Option<&[i32]>,
    fp: &mut dyn Write,
    idf: i32,
    vf: i32,
    id_t: i32,
    id_e: i32,
) -> i32 {
    let mut ret_value = EOF;
    let mut id_e = id_e;

    /*
     *  Check for Constant
     */
    if dd_mgr.is_constant_int(f) {
        if f == dd_mgr.read_one() {
            if varnames.is_some() || outids.is_some() {
                ret_value = fprintf!(fp, "{} T 1 0 0\n", idf);
            } else {
                ret_value = fprintf!(fp, "{} 1 0 0\n", idf);
            }
            return if ret_value == EOF { DDDMP_FAILURE } else { DDDMP_SUCCESS };
        }

        if f == dd_mgr.read_zero() {
            if varnames.is_some() || outids.is_some() {
                ret_value = fprintf!(fp, "{} T 0 0 0\n", idf);
            } else {
                ret_value = fprintf!(fp, "{} 0 0 0\n", idf);
            }
            return if ret_value == EOF { DDDMP_FAILURE } else { DDDMP_SUCCESS };
        }

        /*
         *  A constant node different from 1: an ADD constant
         */
        if varnames.is_some() || outids.is_some() {
            dddmp_fatal!("Error writing to file: ADD Type.");
            return DDDMP_FAILURE;
        }

        return if ret_value == EOF { DDDMP_FAILURE } else { DDDMP_SUCCESS };
    }

    /*
     *  ... Not A Constant
     */
    if dd_mgr.cudd_e(f).is_complement() {
        id_e = -id_e;
    }

    let vfu = vf as usize;
    if let Some(varnames) = varnames {
        ret_value = fprintf!(
            fp,
            "{} {} {} {} {}\n",
            idf,
            varnames[vfu].as_deref().unwrap_or("(null)"),
            supportids[vfu],
            id_t,
            id_e
        );
        return if ret_value == EOF { DDDMP_FAILURE } else { DDDMP_SUCCESS };
    }

    if let Some(outids) = outids {
        ret_value = fprintf!(fp, "{} {} {} {} {}\n", idf, outids[vfu], supportids[vfu], id_t, id_e);
        return if ret_value == EOF { DDDMP_FAILURE } else { DDDMP_SUCCESS };
    }

    ret_value = fprintf!(fp, "{} {} {} {}\n", idf, supportids[vfu], id_t, id_e);
    if ret_value == EOF {
        DDDMP_FAILURE
    } else {
        DDDMP_SUCCESS
    }
}

/// Port of `NodeBinaryStoreBdd`: stores one node in binary format (a code
/// byte followed by the variable, then and else information when needed).
///
/// The `Unused` bit of the code of an internal node is left uninitialized
/// by C; it is 0 here.
#[doc(alias = "NodeBinaryStoreBdd")]
fn node_binary_store_bdd(
    dd_mgr: &mut DdManager,
    f: DdNode,
    _mode: i32,
    supportids: &[i32],
    _varnames: Option<&[Option<String>]>,
    _outids: Option<&[i32]>,
    fp: &mut dyn Write,
    idf: i32,
    vf: i32,
    id_t: i32,
    id_e: i32,
    v_t: i32,
    v_e: i32,
    t: DdNode,
    e: DdNode,
) -> i32 {
    let mut code = BinaryDdCode::default();
    let mut id_t = id_t;
    let mut id_e = id_e;

    /*
     *  Check for Constant
     */

    /* only integer ids used, varnames ignored */
    /* Terminal one is coded as DDDMP_TERMINAL, all other fields are 0 */

    if dd_mgr.is_constant_int(f) {
        code.unused = 0;
        code.v = DDDMP_TERMINAL;
        code.t = 0;
        code.e = 0;
        code.ecompl = 0;
        let r = dddmp_write_code(fp, code);
        return if r == EOF { DDDMP_FAILURE } else { DDDMP_SUCCESS };
    }

    /*
     * Non terminal: output variable id
     */

    let mut var = supportids[vf as usize];
    let diff = if supportids[v_t as usize] < supportids[v_e as usize] {
        supportids[v_t as usize] - var
    } else {
        supportids[v_e as usize] - var
    };
    code.v = DDDMP_ABSOLUTE_ID;
    if diff <= var {
        if diff == 1 {
            code.v = DDDMP_RELATIVE_1;
        } else {
            code.v = DDDMP_RELATIVE_ID;
            var = diff;
        }
    }

    if t == dd_mgr.dd_one() {
        code.t = DDDMP_TERMINAL;
    } else {
        /* compute displacement */
        let diff = idf - id_t;
        code.t = DDDMP_ABSOLUTE_ID;
        if diff <= id_t {
            if diff == 1 {
                code.t = DDDMP_RELATIVE_1;
            } else {
                code.t = DDDMP_RELATIVE_ID;
                id_t = diff;
            }
        }
    }

    if e == dd_mgr.dd_one() {
        code.e = DDDMP_TERMINAL;
    } else {
        /* compute displacement */
        let diff = idf - id_e;
        code.e = DDDMP_ABSOLUTE_ID;
        if diff <= id_e {
            if diff == 1 {
                code.e = DDDMP_RELATIVE_1;
            } else {
                code.e = DDDMP_RELATIVE_ID;
                id_e = diff;
            }
        }
    }

    code.ecompl = if dd_mgr.cudd_e(f).is_complement() { 1 } else { 0 };

    let mut ret_value = dddmp_write_code(fp, code);

    if ret_value == EOF {
        return DDDMP_FAILURE;
    }

    if code.v == DDDMP_ABSOLUTE_ID || code.v == DDDMP_RELATIVE_ID {
        ret_value = dddmp_write_int(fp, var);
        if ret_value == EOF {
            return DDDMP_FAILURE;
        }
    }

    if code.t == DDDMP_ABSOLUTE_ID || code.t == DDDMP_RELATIVE_ID {
        ret_value = dddmp_write_int(fp, id_t);
        if ret_value == EOF {
            return DDDMP_FAILURE;
        }
    }

    if code.e == DDDMP_ABSOLUTE_ID || code.e == DDDMP_RELATIVE_ID {
        ret_value = dddmp_write_int(fp, id_e);
        if ret_value == EOF {
            return DDDMP_FAILURE;
        }
    }

    ret_value
}
