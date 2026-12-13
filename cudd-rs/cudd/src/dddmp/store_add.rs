//! Port of `dddmpStoreAdd.c`: functions to write ADDs to file.
//!
//! ADDs are stored in text mode only, with the same header as BDDs plus
//! the `.add` keyword.

use std::io::Write;

use super::cstdio::{c_fmt_g, fclose_w, fopen_w};
use super::node_add::{
    dddmp_number_add_nodes, dddmp_read_node_index_add, dddmp_set_visited_add, dddmp_unnumber_add_nodes,
    dddmp_visited_add,
};
use super::store_bdd::check_goto;
use super::*;
use crate::cudd::cudd_int::{DdManager, DdNode};

/// Port of `Dddmp_cuddAddStore`: writes a dump file representing the
/// argument ADD, through [`cudd_add_array_store`] with a dummy array of one
/// root.
#[doc(alias = "Dddmp_cuddAddStore")]
pub fn cudd_add_store(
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
    cudd_add_array_store(dd_mgr, ddname, 1, &tmp_array, None, varnames, auxids, mode, varinfo, fname, fp)
}

/// Port of `Dddmp_cuddAddArrayStore`: writes a dump file representing the
/// argument array of ADDs (text mode only). See
/// [`cudd_bdd_array_store`](super::cudd_bdd_array_store).
#[doc(alias = "Dddmp_cuddAddArrayStore")]
pub fn cudd_add_array_store(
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
    dddmp_cudd_dd_array_store_bdd(
        DDDMP_ADD, dd_mgr, ddname, n_roots, f, rootnames, varnames, auxids, mode, varinfo, fname, fp,
    )
}

/// Port of `DddmpCuddDdArrayStoreBdd`: internal function doing the inner
/// steps of the BDD and ADD store. ADD store is supported only in text mode.
///
/// As in C, a failure after the nodes have been numbered (a write error)
/// leaves them unlinked from the unique table.
#[doc(alias = "DddmpCuddDdArrayStoreBdd")]
pub(crate) fn dddmp_cudd_dd_array_store_bdd(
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
         *  Check DD Type and Mode
         */
        check_goto!(dd_type == DDDMP_BDD, "Error writing to file: BDD Type.", 'failure);
        check_goto!(mode == DDDMP_MODE_BINARY, "Error writing to file: ADD Type with Binary Mode.", 'failure);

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
        let nnodes = dddmp_number_add_nodes(dd_mgr, f, n_roots);

        /*
         * Start Header
         */
        let r = fprintf!(fp, ".ver {}\n", DDDMP_VERSION);
        check_goto!(r == EOF, "Error writing to file.", 'failure);

        let r = fprintf!(fp, ".add\n");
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
                r = fprintf!(fp, " -{}", dddmp_read_node_index_add(dd_mgr, fi.regular()));
            } else {
                r = fprintf!(fp, " {}", dddmp_read_node_index_add(dd_mgr, fi.regular()));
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
                let r = node_store_recur_add(dd_mgr, fi.regular(), mode, &supportids, outvarnames, outids, fp);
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

        dddmp_unnumber_add_nodes(dd_mgr, f, n_roots);

        return DDDMP_SUCCESS;
    }

    /* failure: */
    DDDMP_FAILURE
}

/// Port of `NodeStoreRecurAdd`: performs the recursive step of the ADD
/// store (text mode).
#[doc(alias = "NodeStoreRecurAdd")]
fn node_store_recur_add(
    dd_mgr: &mut DdManager,
    f: DdNode,
    mode: i32,
    supportids: &[i32],
    varnames: Option<&[Option<String>]>,
    outids: Option<&[i32]>,
    fp: &mut dyn Write,
) -> i32 {
    let idf;
    let mut id_t = -1;
    let mut id_e = -1;
    let mut vf = -1;

    /* If already visited, nothing to do. */
    if dddmp_visited_add(dd_mgr, f) {
        return DDDMP_SUCCESS;
    }

    /* Mark node as visited. */
    dddmp_set_visited_add(dd_mgr, f);

    if dd_mgr.is_constant_int(f) {
        /* Check for special case: don't recur */
        idf = dddmp_read_node_index_add(dd_mgr, f);
    } else {
        /*
         *  Recursive call for Then edge
         */
        let t = dd_mgr.cudd_t(f);
        /* recur */
        let r = node_store_recur_add(dd_mgr, t, mode, supportids, varnames, outids, fp);
        if r != DDDMP_SUCCESS {
            return r;
        }

        /*
         *  Recursive call for Else edge
         */
        let e = dd_mgr.cudd_e(f).regular();
        let r = node_store_recur_add(dd_mgr, e, mode, supportids, varnames, outids, fp);
        if r != DDDMP_SUCCESS {
            return r;
        }

        /*
         *  Obtain nodeids and variable ids of f, T, E
         */
        idf = dddmp_read_node_index_add(dd_mgr, f);
        vf = dd_mgr.index_of(f) as i32;

        id_t = dddmp_read_node_index_add(dd_mgr, t);
        id_e = dddmp_read_node_index_add(dd_mgr, e);
    }

    node_text_store_add(dd_mgr, f, mode, supportids, varnames, outids, fp, idf, vf, id_t, id_e)
}

/// Port of `NodeTextStoreAdd`: stores one ADD node in text format
/// (constants other than 0 and 1 with their `%g` value).
#[doc(alias = "NodeTextStoreAdd")]
fn node_text_store_add(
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
    let ret_value;
    let mut id_e = id_e;

    /*
     *  Check for Constant
     */
    if dd_mgr.is_constant_int(f) {
        if f == dd_mgr.read_one() {
            let r = if varnames.is_some() || outids.is_some() {
                fprintf!(fp, "{} T 1 0 0\n", idf)
            } else {
                fprintf!(fp, "{} 1 0 0\n", idf)
            };
            return if r == EOF { DDDMP_FAILURE } else { DDDMP_SUCCESS };
        }

        if f == dd_mgr.read_zero() {
            let r = if varnames.is_some() || outids.is_some() {
                fprintf!(fp, "{} T 0 0 0\n", idf)
            } else {
                fprintf!(fp, "{} 0 0 0\n", idf)
            };
            return if r == EOF { DDDMP_FAILURE } else { DDDMP_SUCCESS };
        }

        /*
         *  A constant node different from 1: an ADD constant
         */
        let v = c_fmt_g(dd_mgr.cudd_v(f));
        let r = if varnames.is_some() || outids.is_some() {
            fprintf!(fp, "{} T {} 0 0\n", idf, v)
        } else {
            fprintf!(fp, "{} {} 0 0\n", idf, v)
        };
        return if r == EOF { DDDMP_FAILURE } else { DDDMP_SUCCESS };
    }

    /*
     *  ... Not A Constant
     */
    if dd_mgr.cudd_e(f).is_complement() {
        id_e = -id_e;
    }

    let vfu = vf as usize;
    if let Some(varnames) = varnames {
        let r = fprintf!(
            fp,
            "{} {} {} {} {}\n",
            idf,
            varnames[vfu].as_deref().unwrap_or("(null)"),
            supportids[vfu],
            id_t,
            id_e
        );
        return if r == EOF { DDDMP_FAILURE } else { DDDMP_SUCCESS };
    }

    if let Some(outids) = outids {
        let r = fprintf!(fp, "{} {} {} {} {}\n", idf, outids[vfu], supportids[vfu], id_t, id_e);
        return if r == EOF { DDDMP_FAILURE } else { DDDMP_SUCCESS };
    }

    ret_value = fprintf!(fp, "{} {} {} {}\n", idf, supportids[vfu], id_t, id_e);
    if ret_value == EOF {
        DDDMP_FAILURE
    } else {
        DDDMP_SUCCESS
    }
}
