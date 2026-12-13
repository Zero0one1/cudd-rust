//! Port of `dddmpStoreCnf.c`: functions to write BDDs to file in CNF
//! format.
//!
//! The C code writes the header with blank placeholders for the root lines
//! and for the `p cnf` line, remembers their positions with `fgetpos`, and
//! overwrites them with `fsetpos` at the end. This port writes into an
//! in-memory buffer with the same overwrite semantics and copies the
//! buffer to the destination when the C code would be done with the file,
//! so the resulting file content is the same.

use std::io::Write;

use super::cstdio::{fclose_w, fopen_w};
use super::node_cnf::{
    dddmp_dd_nodes_count_edges_and_number, dddmp_number_dd_nodes_cnf, dddmp_read_node_index_cnf,
    dddmp_set_visited_cnf, dddmp_unnumber_dd_nodes_cnf, dddmp_visited_cnf, dddmp_write_node_index_cnf,
};
use super::store_bdd::check_goto;
use super::*;
use crate::cudd::cudd_int::{DdManager, DdNode};

/// `GET_MAX(x, y)`.
#[inline]
fn get_max(x: i32, y: i32) -> i32 {
    if x > y {
        x
    } else {
        y
    }
}

/// A seekable output buffer standing for the C `FILE *` (only
/// `fgetpos`/`fsetpos` and writes are used).
struct SeekBuf {
    buf: Vec<u8>,
    pos: usize,
}

impl Write for SeekBuf {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        let end = self.pos + data.len();
        if end > self.buf.len() {
            self.buf.resize(end, 0);
        }
        self.buf[self.pos..end].copy_from_slice(data);
        self.pos = end;
        Ok(data.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Port of `Dddmp_cuddBddStoreCnf`: writes a dump file representing the
/// argument BDD in CNF format, through [`cudd_bdd_array_store_cnf`].
///
/// Returns `(status, clauseN, varNewN)`: the number of clauses stored and
/// the number of new (auxiliary) variables created.
#[doc(alias = "Dddmp_cuddBddStoreCnf")]
pub fn cudd_bdd_store_cnf(
    dd_mgr: &mut DdManager,
    f: DdNode,
    mode: DddmpDecompCnfStoreType,
    no_header: i32,
    var_names: Option<&mut [Option<String>]>,
    bdd_ids: Option<&[i32]>,
    bdd_aux_ids: Option<&[i32]>,
    cnf_ids: Option<&[i32]>,
    id_initial: i32,
    edge_in_th: i32,
    path_length_th: i32,
    fname: Option<&str>,
    fp: Option<&mut dyn Write>,
) -> (i32, i32, i32) {
    let tmp_array = [f];
    let r = cudd_bdd_array_store_cnf(
        dd_mgr,
        &tmp_array,
        1,
        mode,
        no_header,
        var_names,
        bdd_ids,
        bdd_aux_ids,
        cnf_ids,
        id_initial,
        edge_in_th,
        path_length_th,
        fname,
        fp,
    );
    if r.0 == DDDMP_FAILURE {
        dddmp_fatal!("Failure.");
        return (DDDMP_FAILURE, r.1, r.2);
    }
    (DDDMP_SUCCESS, r.1, r.2)
}

/// Port of `Dddmp_cuddBddArrayStoreCnf`: writes a dump file representing
/// the argument array of BDDs in CNF format.
///
/// Three methods are allowed: NodeByNode (a cut point for each BDD node),
/// MaxtermByMaxterm (no cut points: the off-set is stored) and Best
/// (cut points according to `edge_in_th` and `path_length_th`).
/// Returns `(status, clauseN, varNewN)`.
#[doc(alias = "Dddmp_cuddBddArrayStoreCnf")]
pub fn cudd_bdd_array_store_cnf(
    dd_mgr: &mut DdManager,
    f: &[DdNode],
    root_n: i32,
    mode: DddmpDecompCnfStoreType,
    no_header: i32,
    var_names: Option<&mut [Option<String>]>,
    bdd_ids: Option<&[i32]>,
    bdd_aux_ids: Option<&[i32]>,
    cnf_ids: Option<&[i32]>,
    id_initial: i32,
    edge_in_th: i32,
    path_length_th: i32,
    fname: Option<&str>,
    fp: Option<&mut dyn Write>,
) -> (i32, i32, i32) {
    dddmp_cudd_bdd_array_store_cnf(
        dd_mgr,
        f,
        root_n,
        mode,
        no_header,
        var_names,
        bdd_ids,
        bdd_aux_ids,
        cnf_ids,
        id_initial,
        edge_in_th,
        path_length_th,
        fname,
        fp,
    )
}

/// Port of `DddmpCuddBddArrayStoreCnf`: writes a dump file representing the
/// argument array of BDDs in the CNF standard format.
///
/// `varNames`, `bddIds`, `bddAuxIds` and `cnfIds` are created when `None`
/// (missing names in a user array are filled with `DUMMY<id>`, as in C).
/// Auxiliary variables start at `idInitial` (if <= 0, the number of
/// variables + 1).
#[doc(alias = "DddmpCuddBddArrayStoreCnf")]
fn dddmp_cudd_bdd_array_store_cnf(
    dd_mgr: &mut DdManager,
    f: &[DdNode],
    root_n: i32,
    mode: DddmpDecompCnfStoreType,
    no_header: i32,
    var_names: Option<&mut [Option<String>]>,
    bdd_ids: Option<&[i32]>,
    bdd_aux_ids: Option<&[i32]>,
    cnf_ids: Option<&[i32]>,
    id_initial: i32,
    edge_in_th: i32,
    path_length_th: i32,
    fname: Option<&str>,
    fp: Option<&mut dyn Write>,
) -> (i32, i32, i32) {
    /*---------------------------- Set Initial Values -------------------------*/

    let n_var = dd_mgr.size;
    let nv = n_var as usize;
    let mut id_initial = id_initial;
    let mut clause_n_ptr = 0;
    let mut var_new_n_ptr = 0;
    let int_string_length = format!("{}", i32::MAX).len();

    /*---------- Check if File needs to be opened in the proper mode ----------*/

    let mut file_to_close = None;
    let dest: &mut dyn Write = match fp {
        Some(fp) => fp,
        None => {
            file_to_close = fopen_w(fname);
            if file_to_close.is_none() {
                dddmp_fatal!("Error opening file.");
                return (DDDMP_FAILURE, clause_n_ptr, var_new_n_ptr);
            }
            file_to_close.as_mut().unwrap()
        }
    };
    let mut sb = SeekBuf { buf: Vec::new(), pos: 0 };
    let fp: &mut SeekBuf = &mut sb;

    let mut status = DDDMP_FAILURE;

    'failure: {
        /*--------- Generate Bdd LOCAL IDs and Perm IDs and count them ------------*/

        /* BDD Ids */
        let mut bdd_ids_in_support = vec![-1i32; nv];
        /* BDD PermIds */
        let mut perm_ids_in_support = vec![-1i32; nv];
        /* Support Size (Number of BDD Ids-PermIds */
        let mut n_var_in_support = 0;

        /*
         *  Take the union of the supports of each output function.
         *  Skip NULL functions.
         */
        for &fi in f.iter().take(root_n as usize) {
            if fi.is_null() {
                continue;
            }
            let support = dd_mgr.support(fi);
            check_goto!(support.is_none(), "NULL support returned.", 'failure);
            let support = support.unwrap();
            dd_mgr.cudd_ref(support);
            let mut scan = support;
            while !dd_mgr.is_constant_int(scan) {
                /* Count Number of Variable in the Support */
                n_var_in_support += 1;
                /* Set Ids and Perm-Ids */
                let index = dd_mgr.index_of(scan) as usize;
                bdd_ids_in_support[index] = index as i32;
                perm_ids_in_support[index] = dd_mgr.perm[index];
                scan = dd_mgr.cudd_t(scan);
            }
            dd_mgr.recursive_deref(support);
        }

        /*---------------------------- Start HEADER -------------------------------*/

        if no_header == 0 {
            let r = fprintf!(fp, "c # BDD stored by the DDDMP tool in CNF format\n");
            check_goto!(r == EOF, "Error writing on file.", 'failure);
            fprintf!(fp, "c #\n");
        }

        /*-------------------- Generate Bdd IDs IFF necessary ---------------------*/

        let own_bdd_ids: Vec<i32>;
        let bdd_ids: &[i32] = match bdd_ids {
            Some(b) => b,
            None => {
                if no_header == 0 {
                    fprintf!(fp, "c # Warning: BDD IDs missing ... evaluating them.\n");
                    fprintf!(fp, "c # \n");
                }
                /* Get BDD-IDs Directly from Cudd Manager */
                own_bdd_ids = (0..n_var).collect();
                &own_bdd_ids
            }
        };

        /*------------------ Generate AUX BDD IDs IF necessary --------------------*/

        let own_bdd_aux_ids: Vec<i32>;
        let bdd_aux_ids: &[i32] = match bdd_aux_ids {
            Some(b) => b,
            None => {
                if no_header == 0 {
                    fprintf!(fp, "c # Warning: AUX IDs missing ... equal to BDD IDs.\n");
                    fprintf!(fp, "c #\n");
                }
                own_bdd_aux_ids = bdd_ids[..nv].to_vec();
                &own_bdd_aux_ids
            }
        };

        /*------------------- Generate CNF IDs IF necessary -----------------------*/

        let own_cnf_ids: Vec<i32>;
        let cnf_ids: &[i32] = match cnf_ids {
            Some(c) => c,
            None => {
                if no_header == 0 {
                    fprintf!(fp, "c # Warning: CNF IDs missing ... equal to BDD IDs.\n");
                    fprintf!(fp, "c #\n");
                }
                own_cnf_ids = bdd_ids[..nv].iter().map(|&b| b + 1).collect();
                &own_cnf_ids
            }
        };

        /*------------------ Generate Var Names IF necessary ----------------------*/

        let mut own_var_names: Vec<Option<String>>;
        let var_names: &mut [Option<String>] = match var_names {
            Some(v) => v,
            None => {
                if no_header == 0 {
                    fprintf!(fp, "c # Warning: null variable names ... create DUMMY names.\n");
                    fprintf!(fp, "c #\n");
                }
                own_var_names = vec![None; nv];
                &mut own_var_names
            }
        };
        /* Protect the user also from partially loaded varNames array !!! */
        let flag_var = var_names.iter().take(nv).any(|v| v.is_none());
        if flag_var {
            for i in 0..nv {
                if var_names[i].is_none() {
                    var_names[i] = Some(format!("DUMMY{}", bdd_ids[i]));
                }
            }
        }

        /*----------------------- Set Initial ID  IF necessary --------------------*/

        if id_initial <= 0 {
            id_initial = n_var + 1;
        }

        /*--------------------------- Continue HEADER -----------------------------*/

        let mut pos_file1 = 0;
        let mut pos_file2 = 0;

        if no_header == 0 {
            fprintf!(fp, "c .ver {}\n", DDDMP_VERSION);
            let ss = dd_mgr.sharing_size(&f[..root_n as usize]);
            fprintf!(fp, "c .nnodes {}\n", ss);
            fprintf!(fp, "c .nvars {}\n", n_var);
            fprintf!(fp, "c .nsuppvars {}\n", n_var_in_support);

            /* Support Variable Names */
            fprintf!(fp, "c .suppvarnames");
            for i in 0..nv {
                if bdd_ids_in_support[i] >= 0 {
                    fprintf!(fp, " {}", var_names[i].as_deref().unwrap());
                }
            }
            fprintf!(fp, "\n");

            /* Ordered Variable Names */
            fprintf!(fp, "c .orderedvarnames");
            for v in var_names.iter().take(nv) {
                fprintf!(fp, " {}", v.as_deref().unwrap());
            }
            fprintf!(fp, "\n");

            /* BDD Variable Ids */
            fprintf!(fp, "c .ids ");
            for &b in bdd_ids_in_support.iter() {
                if b >= 0 {
                    fprintf!(fp, " {}", b);
                }
            }
            fprintf!(fp, "\n");

            /* BDD Variable Permutation Ids */
            fprintf!(fp, "c .permids ");
            for i in 0..nv {
                if bdd_ids_in_support[i] >= 0 {
                    fprintf!(fp, " {}", perm_ids_in_support[i]);
                }
            }
            fprintf!(fp, "\n");

            /* BDD Variable Auxiliary Ids */
            fprintf!(fp, "c .auxids ");
            for i in 0..nv {
                if bdd_ids_in_support[i] >= 0 {
                    fprintf!(fp, " {}", bdd_aux_ids[i]);
                }
            }
            fprintf!(fp, "\n");

            /* CNF Ids */
            fprintf!(fp, "c .cnfids ");
            for i in 0..nv {
                if bdd_ids_in_support[i] >= 0 {
                    fprintf!(fp, " {}", cnf_ids[i]);
                }
            }
            fprintf!(fp, "\n");

            /* Number of Roots */
            fprintf!(fp, "c .nroots {}", root_n);
            fprintf!(fp, "\n");

            /* Root Starting Line */
            pos_file1 = fp.pos;
            fprintf!(fp, "c .rootids");
            for _ in 0..root_n {
                for _ in 0..int_string_length + 1 {
                    fprintf!(fp, " ");
                }
            }
            fprintf!(fp, "\n");
        } /* End of noHeader check */

        /*------------ Select Mode and Print Number of Tmp Var Created ------------*/

        match mode {
            DddmpDecompCnfStoreType::Node => {
                var_new_n_ptr = id_initial;
                var_new_n_ptr = dddmp_number_dd_nodes_cnf(dd_mgr, f, root_n, cnf_ids, id_initial) - var_new_n_ptr;
            }
            DddmpDecompCnfStoreType::Maxterm => {
                var_new_n_ptr = 0;
            }
            DddmpDecompCnfStoreType::Best => {
                var_new_n_ptr = id_initial;
                var_new_n_ptr =
                    dddmp_dd_nodes_count_edges_and_number(dd_mgr, f, root_n, edge_in_th, path_length_th, cnf_ids, id_initial)
                        - var_new_n_ptr;
            }
        }

        /*------------ Print Space for Number of Variable and Clauses -------------*/

        if no_header == 0 {
            fprintf!(fp, "c .nAddedCnfVar {}\n", var_new_n_ptr);
            fprintf!(fp, "c #\n");
            fprintf!(fp, "c # Init CNF Clauses\n");
            fprintf!(fp, "c #\n");
            pos_file2 = fp.pos;
            fprintf!(fp, "p cnf");
            for _ in 0..2 * (int_string_length + 1) {
                fprintf!(fp, " ");
            }
            fprintf!(fp, "\n");
        }

        /*---------------------- Select Mode and Do the Job -----------------------*/

        let mut clause_n = 0;
        let mut var_max = -1;
        let mut root_start_line = vec![-1i32; root_n.max(0) as usize];

        match mode {
            DddmpDecompCnfStoreType::Node => {
                store_cnf_node_by_node(
                    dd_mgr,
                    f,
                    root_n,
                    bdd_ids,
                    cnf_ids,
                    fp,
                    &mut clause_n,
                    &mut var_max,
                    &mut root_start_line,
                );
                dddmp_unnumber_dd_nodes_cnf(dd_mgr, f, root_n);
            }
            DddmpDecompCnfStoreType::Maxterm => {
                store_cnf_maxterm_by_maxterm(
                    dd_mgr,
                    f,
                    root_n,
                    bdd_ids,
                    cnf_ids,
                    id_initial,
                    fp,
                    &mut var_max,
                    &mut clause_n,
                    &mut root_start_line,
                );
            }
            DddmpDecompCnfStoreType::Best => {
                store_cnf_best(
                    dd_mgr,
                    f,
                    root_n,
                    bdd_ids,
                    cnf_ids,
                    id_initial,
                    fp,
                    &mut var_max,
                    &mut clause_n,
                    &mut root_start_line,
                );
                dddmp_unnumber_dd_nodes_cnf(dd_mgr, f, root_n);
            }
        }

        /*------------------------------ Write trailer ----------------------------*/

        if no_header == 0 {
            let r = fprintf!(fp, "c # End of Cnf From dddmp-2.0\n");
            check_goto!(r == EOF, "Error writing to file.", 'failure);
        }

        /*
         *  Write Root Starting Line
         */

        if no_header == 0 {
            fp.pos = pos_file1;
            fprintf!(fp, "c .rootids");
            for &rs in root_start_line.iter() {
                dddmp_warning!(rs == -1, "Init Line for CNF file = (-1) {[(Stored one or zero BDD)]}.");
                let mut tmp_string = format!(" {}", rs);
                while tmp_string.len() < int_string_length + 1 {
                    tmp_string.push(' ');
                }
                fprintf!(fp, "{}", tmp_string);
            }
            fprintf!(fp, "\n");
        }

        /*
         *  Write Number of clauses and variable in the header
         */

        clause_n_ptr = clause_n;

        if no_header == 0 {
            fp.pos = pos_file2;
            fprintf!(fp, "p cnf");
            let mut tmp_string = format!(" {} {}", var_max, clause_n);
            while tmp_string.len() < 2 * (int_string_length + 1) {
                tmp_string.push(' ');
            }
            fprintf!(fp, "{}\n", tmp_string);
        }

        status = DDDMP_SUCCESS;
    }

    /*-------------------------- Close file and return ------------------------*/

    let _ = dest.write_all(&sb.buf);
    if let Some(w) = file_to_close.take() {
        fclose_w(w);
    }

    (status, clause_n_ptr, var_new_n_ptr)
}

/// Port of `StoreCnfNodeByNode`: stores the BDDs in CNF format with one
/// auxiliary variable per BDD node (a multiplexer for each node).
#[doc(alias = "StoreCnfNodeByNode")]
fn store_cnf_node_by_node(
    dd_mgr: &mut DdManager,
    f: &[DdNode],
    root_n: i32,
    bdd_ids: &[i32],
    cnf_ids: &[i32],
    fp: &mut dyn Write,
    clause_n: &mut i32,
    var_max: &mut i32,
    root_start_line: &mut [i32],
) -> i32 {
    let mut ret_value = 0;

    for i in 0..root_n as usize {
        let fi = f[i];
        if !fi.is_null() && !dd_mgr.is_constant_int(fi.regular()) {
            /*
             *  Set Starting Line for this Root
             */
            root_start_line[i] = *clause_n + 1;

            /*
             *  Store the BDD
             */
            ret_value = store_cnf_node_by_node_recur(dd_mgr, fi.regular(), bdd_ids, cnf_ids, fp, clause_n, var_max);
            if ret_value == 0 {
                eprintln!("DdStoreCnf: Error in recursive node store");
            }

            /*
             *  Store CNF for the root if necessary
             */
            let idf = dddmp_read_node_index_cnf(dd_mgr, fi.regular());
            if fi.is_complement() {
                ret_value = fprintf!(fp, "-{} 0\n", idf);
            } else {
                ret_value = fprintf!(fp, "{} 0\n", idf);
            }
            *var_max = get_max(*var_max, idf);
            *clause_n += 1;

            if ret_value == EOF {
                eprintln!("DdStoreCnf: Error in recursive node store");
            }
        }
    }

    ret_value
}

/// Port of `StoreCnfNodeByNodeRecur`: traverses the BDD and stores the
/// clauses of each internal node.
#[doc(alias = "StoreCnfNodeByNodeRecur")]
fn store_cnf_node_by_node_recur(
    dd_mgr: &mut DdManager,
    f: DdNode,
    bdd_ids: &[i32],
    cnf_ids: &[i32],
    fp: &mut dyn Write,
    clause_n: &mut i32,
    var_max: &mut i32,
) -> i32 {
    /* If constant, nothing to do. */
    if dd_mgr.is_constant_int(f) {
        return 1;
    }

    /* If already visited, nothing to do. */
    if dddmp_visited_cnf(dd_mgr, f) {
        return 1;
    }

    /* Mark node as visited. */
    dddmp_set_visited_cnf(dd_mgr, f);

    /*------------------ Non Terminal Node -------------------------------*/

    /*
     *  Recursive call for Then edge
     */
    let t = dd_mgr.cudd_t(f);
    /* recur */
    let r = store_cnf_node_by_node_recur(dd_mgr, t, bdd_ids, cnf_ids, fp, clause_n, var_max);
    if r != 1 {
        return r;
    }

    /*
     *  Recursive call for Else edge
     */
    let e = dd_mgr.cudd_e(f).regular();
    let r = store_cnf_node_by_node_recur(dd_mgr, e, bdd_ids, cnf_ids, fp, clause_n, var_max);
    if r != 1 {
        return r;
    }

    /*
     *  Obtain nodeids and variable ids of f, T, E
     */
    let idf = dddmp_read_node_index_cnf(dd_mgr, f);
    let vf = dd_mgr.index_of(f) as i32;

    if bdd_ids[vf as usize] != vf {
        eprintln!("DdStoreCnf: Error writing to file");
        return 0;
    }

    let id_t = dddmp_read_node_index_cnf(dd_mgr, t);
    let mut id_e = dddmp_read_node_index_cnf(dd_mgr, e);
    if dd_mgr.cudd_e(f).is_complement() {
        id_e = -id_e;
    }

    let r = store_cnf_one_node(dd_mgr, f, idf, cnf_ids[vf as usize], id_t, id_e, fp, clause_n, var_max);

    if r == EOF {
        0
    } else {
        1
    }
}

/// Port of `StoreCnfOneNode`: stores the clauses of one BDD node (the
/// multiplexer `idf <-> ite(vf, idT, idE)`).
#[doc(alias = "StoreCnfOneNode")]
fn store_cnf_one_node(
    dd_mgr: &DdManager,
    f: DdNode,
    idf: i32,
    vf: i32,
    id_t: i32,
    id_e: i32,
    fp: &mut dyn Write,
    clause_n: &mut i32,
    var_max: &mut i32,
) -> i32 {
    let mut ret_value = 0;

    let idf_abs = idf.abs();
    let id_t_abs = id_t.abs();
    let id_e_abs = id_e.abs();

    /*----------------------------- Check for Constant ------------------------*/

    assert!(!dd_mgr.is_constant_int(f));

    /*------------------------- Check for terminal nodes ----------------------*/

    if id_t_abs == 1 && id_e_abs == 1 {
        return 1;
    }

    /*------------------------------ Internal Node ----------------------------*/

    /*
     *  Then to terminal
     */
    if id_t_abs == 1 && id_e_abs != 1 {
        fprintf!(fp, "{} {} 0\n", idf, -vf);
        fprintf!(fp, "{} {} 0\n", idf, -id_e);
        ret_value = fprintf!(fp, "{} {} {} 0\n", -idf, vf, id_e);
        *clause_n += 3;

        *var_max = get_max(*var_max, idf_abs);
        *var_max = get_max(*var_max, vf);
        *var_max = get_max(*var_max, id_e_abs);
    }

    /*
     *  Else to terminal
     */
    if id_t_abs != 1 && id_e_abs == 1 {
        if id_e == 1 {
            fprintf!(fp, "{} {} 0\n", idf, vf);
            fprintf!(fp, "{} {} 0\n", idf, -id_t);
            ret_value = fprintf!(fp, "{} {} {} 0\n", -idf, -vf, id_t);
        } else {
            fprintf!(fp, "{} {} 0\n", -idf, vf);
            fprintf!(fp, "{} {} 0\n", -idf, id_t);
            ret_value = fprintf!(fp, "{} {} {} 0\n", idf, -vf, -id_t);
        }

        *var_max = get_max(*var_max, idf_abs);
        *var_max = get_max(*var_max, vf);
        *var_max = get_max(*var_max, id_t_abs);

        *clause_n += 3;
    }

    /*
     *  Nor Then or Else to terminal
     */
    if id_t_abs != 1 && id_e_abs != 1 {
        fprintf!(fp, "{} {} {} 0\n", idf, vf, -id_e);
        fprintf!(fp, "{} {} {} 0\n", -idf, vf, id_e);
        fprintf!(fp, "{} {} {} 0\n", idf, -vf, -id_t);
        ret_value = fprintf!(fp, "{} {} {} 0\n", -idf, -vf, id_t);

        *var_max = get_max(*var_max, idf_abs);
        *var_max = get_max(*var_max, vf);
        *var_max = get_max(*var_max, id_t_abs);
        *var_max = get_max(*var_max, id_e_abs);

        *clause_n += 4;
    }

    ret_value
}

/// Port of `StoreCnfMaxtermByMaxterm`: prints a disjoint sum of products
/// (the off-set of each function, one clause per path to the constant
/// zero), without cut points.
#[doc(alias = "StoreCnfMaxtermByMaxterm")]
fn store_cnf_maxterm_by_maxterm(
    dd_mgr: &mut DdManager,
    f: &[DdNode],
    root_n: i32,
    bdd_ids: &[i32],
    cnf_ids: &[i32],
    _id_initial: i32,
    fp: &mut dyn Write,
    var_max: &mut i32,
    clause_n: &mut i32,
    root_start_line: &mut [i32],
) -> i32 {
    let mut list = vec![0i32; dd_mgr.size as usize];

    for i in 0..root_n as usize {
        let fi = f[i];
        if !fi.is_null() && !dd_mgr.is_constant_int(fi.regular()) {
            for l in list.iter_mut() {
                *l = 2;
            }

            /*
             *  Set Starting Line for this Root
             */
            root_start_line[i] = *clause_n + 1;

            store_cnf_maxterm_by_maxterm_recur(dd_mgr, fi, bdd_ids, cnf_ids, fp, &mut list, clause_n, var_max);
        }
    }

    1
}

/// Port of `StoreCnfBest`: prints the CNF of the BDDs introducing cut
/// points where `DddmpDdNodesCountEdgesAndNumber` placed them.
#[doc(alias = "StoreCnfBest")]
fn store_cnf_best(
    dd_mgr: &mut DdManager,
    f: &[DdNode],
    root_n: i32,
    bdd_ids: &[i32],
    cnf_ids: &[i32],
    _id_initial: i32,
    fp: &mut dyn Write,
    var_max: &mut i32,
    clause_n: &mut i32,
    root_start_line: &mut [i32],
) -> i32 {
    let mut list = vec![0i32; dd_mgr.size as usize];

    for i in 0..root_n as usize {
        let fi = f[i];
        if !fi.is_null() && !dd_mgr.is_constant_int(fi.regular()) {
            for l in list.iter_mut() {
                *l = 2;
            }

            /*
             *  Set Starting Line for this Root
             */
            root_start_line[i] = *clause_n + 1;

            store_cnf_best_not_shared_recur(dd_mgr, fi, 0, bdd_ids, cnf_ids, fp, &mut list, clause_n, var_max);

            store_cnf_best_shared_recur(dd_mgr, fi.regular(), bdd_ids, cnf_ids, fp, &mut list, clause_n, var_max);
        }
    }

    DDDMP_SUCCESS
}

/// Port of `StoreCnfMaxtermByMaxtermRecur`: traverses the BDD and prints a
/// clause each time the constant zero is reached.
#[doc(alias = "StoreCnfMaxtermByMaxtermRecur")]
fn store_cnf_maxterm_by_maxterm_recur(
    dd_mgr: &mut DdManager,
    node: DdNode,
    bdd_ids: &[i32],
    cnf_ids: &[i32],
    fp: &mut dyn Write,
    list: &mut [i32],
    clause_n: &mut i32,
    var_max: &mut i32,
) {
    let n = node.regular();

    /*
     *  Terminal case: Print one cube based on the current recursion
     */
    if dd_mgr.is_constant_int(n) {
        let r = print_cube_cnf(dd_mgr, node, cnf_ids, fp, list, var_max);
        if r == DDDMP_SUCCESS {
            fprintf!(fp, "0\n");
            *clause_n += 1;
        }
        return;
    }

    /*
     *  NON Terminal case: Recur
     */
    let mut nv = dd_mgr.cudd_t(n);
    let mut nnv = dd_mgr.cudd_e(n);
    if node.is_complement() {
        nv = nv.not();
        nnv = nnv.not();
    }
    let index = dd_mgr.index_of(n) as usize;

    /*
     *  StQ 06.05.2003
     *  Perform the optimization:
     *  f = (a + b)' = (a') ^ (a + b') = (a') ^ (b')
     *  i.e., if the THEN node is the constant ZERO then that variable
     *  can be forgotten (list[index] = 2) for subsequent ELSE cubes
     */
    if dd_mgr.is_constant_int(nv.regular()) && nv != dd_mgr.one {
        list[index] = 2;
    } else {
        list[index] = 0;
    }
    store_cnf_maxterm_by_maxterm_recur(dd_mgr, nnv, bdd_ids, cnf_ids, fp, list, clause_n, var_max);

    /*
     *  StQ 06.05.2003
     *  Perform the optimization:
     *  f = a ^ b = (a) ^ (a' + b) = (a) ^ (b)
     *  i.e., if the ELSE node is the constant ZERO then that variable
     *  can be forgotten (list[index] = 2) for subsequent THEN cubes
     */
    if dd_mgr.is_constant_int(nnv.regular()) && nnv != dd_mgr.one {
        list[index] = 2;
    } else {
        list[index] = 1;
    }
    store_cnf_maxterm_by_maxterm_recur(dd_mgr, nv, bdd_ids, cnf_ids, fp, list, clause_n, var_max);
    list[index] = 2;
}

/// Port of `StoreCnfBestNotSharedRecur`: prints the clauses of the parts of
/// the BDD that are not shared (stopping at cut points).
#[doc(alias = "StoreCnfBestNotSharedRecur")]
fn store_cnf_best_not_shared_recur(
    dd_mgr: &mut DdManager,
    node: DdNode,
    idf: i32,
    bdd_ids: &[i32],
    cnf_ids: &[i32],
    fp: &mut dyn Write,
    list: &mut [i32],
    clause_n: &mut i32,
    var_max: &mut i32,
) -> i32 {
    let n = node.regular();

    /*
     *  Terminal case or Already Visited:
     *    Print one cube based on the current recursion
     */
    if dd_mgr.is_constant_int(n) {
        let r = print_cube_cnf(dd_mgr, node, cnf_ids, fp, list, var_max);
        if r == DDDMP_SUCCESS {
            if idf != 0 {
                fprintf!(fp, "{} ", idf);
            }
            fprintf!(fp, "0\n");
            *var_max = get_max(*var_max, idf.abs());
            *clause_n += 1;
        }
        return DDDMP_SUCCESS;
    }

    /*
     *  Shared Sub-Tree: Print Cube
     */
    let index = dddmp_read_node_index_cnf(dd_mgr, n);
    if index > 0 {
        if idf != 0 {
            fprintf!(fp, "{} ", idf);
        }
        if node.is_complement() {
            fprintf!(fp, "-{} ", index);
        } else {
            fprintf!(fp, "{} ", index);
        }
        print_cube_cnf(dd_mgr, node, cnf_ids, fp, list, var_max);
        fprintf!(fp, "0\n");
        *var_max = get_max(*var_max, index.abs());
        *clause_n += 1;
        return DDDMP_SUCCESS;
    }

    /*
     *  NON Terminal case: Recur
     */
    let mut nv = dd_mgr.cudd_t(n);
    let mut nnv = dd_mgr.cudd_e(n);
    if node.is_complement() {
        nv = nv.not();
        nnv = nnv.not();
    }
    let index = dd_mgr.index_of(n) as usize;

    /*
     *  StQ 06.05.2003
     *  Perform the optimization:
     *  f = (a + b)' = (a') ^ (a + b') = (a') ^ (b')
     *  i.e., if the THEN node is the constant ZERO then that variable
     *  can be forgotten (list[index] = 2) for subsequent ELSE cubes
     */
    if dd_mgr.is_constant_int(nv.regular()) && nv != dd_mgr.one {
        list[index] = 2;
    } else {
        list[index] = 0;
    }
    store_cnf_best_not_shared_recur(dd_mgr, nnv, idf, bdd_ids, cnf_ids, fp, list, clause_n, var_max);

    /*
     *  StQ 06.05.2003
     *  Perform the optimization:
     *  f = a ^ b = (a) ^ (a' + b) = (a) ^ (b)
     *  i.e., if the ELSE node is the constant ZERO then that variable
     *  can be forgotten (list[index] = 2) for subsequent THEN cubes
     */
    if dd_mgr.is_constant_int(nnv.regular()) && nnv != dd_mgr.one {
        list[index] = 2;
    } else {
        list[index] = 1;
    }
    store_cnf_best_not_shared_recur(dd_mgr, nv, idf, bdd_ids, cnf_ids, fp, list, clause_n, var_max);
    list[index] = 2;

    DDDMP_SUCCESS
}

/// Port of `StoreCnfBestSharedRecur`: prints the clauses of the shared
/// sub-BDDs (each cut point defines an auxiliary variable).
#[doc(alias = "StoreCnfBestSharedRecur")]
fn store_cnf_best_shared_recur(
    dd_mgr: &mut DdManager,
    node: DdNode,
    bdd_ids: &[i32],
    cnf_ids: &[i32],
    fp: &mut dyn Write,
    list: &mut [i32],
    clause_n: &mut i32,
    var_max: &mut i32,
) -> i32 {
    /* If constant, nothing to do. */
    if dd_mgr.is_constant_int(node) {
        return DDDMP_SUCCESS;
    }

    /* If already visited, nothing to do. */
    if dddmp_visited_cnf(dd_mgr, node) {
        return DDDMP_SUCCESS;
    }

    /*
     *  Shared Sub-Tree: Print Cube
     */
    let idf = dddmp_read_node_index_cnf(dd_mgr, node);
    if idf > 0 {
        /* Cheat the Recur Function about the Index of the Current Node */
        dddmp_write_node_index_cnf(dd_mgr, node, 0);

        for l in list.iter_mut() {
            *l = 2;
        }
        store_cnf_best_not_shared_recur(dd_mgr, node.not(), idf, bdd_ids, cnf_ids, fp, list, clause_n, var_max);

        for l in list.iter_mut() {
            *l = 2;
        }
        store_cnf_best_not_shared_recur(dd_mgr, node, -idf, bdd_ids, cnf_ids, fp, list, clause_n, var_max);

        /* Set Back Index of Current Node */
        dddmp_write_node_index_cnf(dd_mgr, node, idf);
    }

    /* Mark node as visited. */
    dddmp_set_visited_cnf(dd_mgr, node);

    /*
     *  Recur
     */
    let node_then = dd_mgr.cudd_t(node);
    let node_else = dd_mgr.cudd_e(node);

    store_cnf_best_shared_recur(dd_mgr, node_then.regular(), bdd_ids, cnf_ids, fp, list, clause_n, var_max);
    store_cnf_best_shared_recur(dd_mgr, node_else.regular(), bdd_ids, cnf_ids, fp, list, clause_n, var_max);

    DDDMP_SUCCESS
}

/// Port of `printCubeCnf`: prints the literals of the current cube.
/// Returns `DDDMP_SUCCESS` if something is printed, `DDDMP_FAILURE`
/// otherwise.
#[doc(alias = "printCubeCnf")]
fn print_cube_cnf(
    dd_mgr: &DdManager,
    node: DdNode,
    cnf_ids: &[i32],
    fp: &mut dyn Write,
    list: &[i32],
    var_max: &mut i32,
) -> i32 {
    let mut ret_value = DDDMP_FAILURE;
    let one = dd_mgr.one;

    if node != one {
        for i in 0..dd_mgr.size as usize {
            if list[i] == 0 {
                ret_value = DDDMP_SUCCESS;
                fprintf!(fp, "{} ", cnf_ids[i]);
                *var_max = get_max(*var_max, cnf_ids[i]);
            } else if list[i] == 1 {
                ret_value = DDDMP_SUCCESS;
                fprintf!(fp, "-{} ", cnf_ids[i]);
                *var_max = get_max(*var_max, cnf_ids[i]);
            }
        }
    }

    ret_value
}
