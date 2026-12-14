//! Port of `dddmpLoadCnf.c`: functions to read in CNF formulas (and turn
//! them into BDDs).

use super::cstdio::{c_atoi, DddmpFile};
use super::load::{header_info, matchkeywd, new_header, scan_int_into};
use super::store_bdd::check_goto;
use super::util::{dddmp_int_array_read, dddmp_str_array_read, dddmp_str_dup};
use super::*;
use crate::cudd::cudd_int::{DdManager, DdNode};

/// `DDDMP_MAX_CNF_ROW_LENGTH`.
const DDDMP_MAX_CNF_ROW_LENGTH: usize = 1000;

/// Port of `Dddmp_cuddBddLoadCnf`: reads a dump file in CNF format, through
/// [`cudd_bdd_array_load_cnf`].
///
/// `mode` selects the result: 0 returns the clauses without conjunction
/// (and no roots), 1 the BDDs without quantification, 2 the BDDs after
/// existential quantification of the auxiliary variables.
/// Returns `(status, roots, nRoots)`.
///
/// When more than one root is found, C dereferences `*rootsPtrPtr[i]`
/// (an out-of-bounds read); the intended `(*rootsPtrPtr)[i]` is used here.
#[doc(alias = "Dddmp_cuddBddLoadCnf")]
pub fn cudd_bdd_load_cnf(
    dd_mgr: &mut DdManager,
    varmatchmode: DddmpVarMatchType,
    varmatchnames: Option<&[Option<String>]>,
    varmatchauxids: Option<&[i32]>,
    varcomposeids: Option<&[i32]>,
    mode: i32,
    file: Option<&str>,
    fp: Option<&mut DddmpFile>,
) -> (i32, Option<Vec<DdNode>>, i32) {
    let (ret_value, roots, n_roots) = cudd_bdd_array_load_cnf(
        dd_mgr,
        DDDMP_ROOT_MATCHLIST,
        None,
        varmatchmode,
        varmatchnames,
        varmatchauxids,
        varcomposeids,
        mode,
        file,
        fp,
    );

    if ret_value == DDDMP_FAILURE {
        return (DDDMP_FAILURE, roots, n_roots);
    }

    if n_roots > 1 {
        eprintln!("Warning: {} BDD roots found in file. Only first retrieved.", n_roots);
        if let Some(r) = &roots {
            for &ri in r.iter().take(n_roots as usize).skip(1) {
                dd_mgr.recursive_deref(ri);
            }
        }
    }

    (DDDMP_SUCCESS, roots, n_roots)
}

/// Port of `Dddmp_cuddBddArrayLoadCnf`: reads a dump file in CNF format
/// representing an array of BDDs. Returns `(status, roots, nRoots)`.
#[doc(alias = "Dddmp_cuddBddArrayLoadCnf")]
pub fn cudd_bdd_array_load_cnf(
    dd_mgr: &mut DdManager,
    rootmatchmode: DddmpRootMatchType,
    rootmatchnames: Option<&[Option<String>]>,
    varmatchmode: DddmpVarMatchType,
    varmatchnames: Option<&[Option<String>]>,
    varmatchauxids: Option<&[i32]>,
    varcomposeids: Option<&[i32]>,
    mode: i32,
    file: Option<&str>,
    fp: Option<&mut DddmpFile>,
) -> (i32, Option<Vec<DdNode>>, i32) {
    /* The DDDMP_DEBUG consistency checks of the C code are disabled in the
    ** reference build. */
    dddmp_cudd_dd_array_load_cnf(
        dd_mgr,
        rootmatchmode,
        rootmatchnames,
        varmatchmode,
        varmatchnames,
        varmatchauxids,
        varcomposeids,
        mode,
        file,
        fp,
    )
}

/// Port of `Dddmp_cuddHeaderLoadCnf`: reads the header of a dump file in
/// CNF format. Returns `None` for `DDDMP_FAILURE`; the `dd_type` field of
/// the result is [`DDDMP_CNF`].
#[doc(alias = "Dddmp_cuddHeaderLoadCnf")]
pub fn cudd_header_load_cnf(file: Option<&str>, fp: Option<&mut DddmpFile>) -> Option<DddmpHeaderInfo> {
    let mut opened;
    let fp: &mut DddmpFile = match fp {
        Some(fp) => fp,
        None => match file.and_then(DddmpFile::open) {
            Some(f) => {
                opened = f;
                &mut opened
            }
            None => {
                dddmp_fatal!("Error opening file.");
                return None;
            }
        },
    };

    let hdr = dddmp_bdd_read_header_cnf(None, Some(fp))?;
    if hdr.nnodes == 0 {
        dddmp_fatal!("Zero number of nodes.");
        return None;
    }

    header_info(&hdr, DDDMP_CNF)
}

/// Port of `DddmpCuddDdArrayLoadCnf`: reads the header and the clauses of a
/// CNF file and builds the BDDs. The variable and root matching arguments
/// are ignored, as in C.
#[doc(alias = "DddmpCuddDdArrayLoadCnf")]
fn dddmp_cudd_dd_array_load_cnf(
    dd_mgr: &mut DdManager,
    _rootmatchmode: DddmpRootMatchType,
    _rootmatchnames: Option<&[Option<String>]>,
    _varmatchmode: DddmpVarMatchType,
    _varmatchnames: Option<&[Option<String>]>,
    _varmatchauxids: Option<&[i32]>,
    _varcomposeids: Option<&[i32]>,
    mode: i32,
    file: Option<&str>,
    fp: Option<&mut DddmpFile>,
) -> (i32, Option<Vec<DdNode>>, i32) {
    let mut opened;
    let fp: &mut DddmpFile = match fp {
        Some(fp) => fp,
        None => match file.and_then(DddmpFile::open) {
            Some(f) => {
                opened = f;
                &mut opened
            }
            None => {
                dddmp_fatal!("Error opening file.");
                return (DDDMP_FAILURE, None, 0);
            }
        },
    };

    'failure: {
        /*--------------------------- Read the Header -----------------------------*/

        let hdr = dddmp_bdd_read_header_cnf(None, Some(&mut *fp));
        check_goto!(hdr.is_none(), "Zero number of nodes.", 'failure);
        let hdr = hdr.unwrap();
        check_goto!(hdr.nnodes == 0, "Zero number of nodes.", 'failure);

        /*------------------------ Read the CNF Clauses ---------------------------*/

        let (ret_value, cnf_table) = dddmp_read_cnf_clauses(&hdr, fp);
        check_goto!(ret_value == DDDMP_FAILURE, "Read CNF Clauses Failure.", 'failure);

        /*------------------------- From Clauses to BDDs --------------------------*/

        let (ret_value, roots) = dddmp_cnf_clauses2_bdd(&hdr, dd_mgr, &cnf_table.unwrap(), mode);
        check_goto!(ret_value == DDDMP_FAILURE, "CNF Clauses To BDDs Failure.", 'failure);

        let n_roots = hdr.n_roots;

        dddmp_free_header_cnf(Some(hdr));

        return (DDDMP_SUCCESS, roots, n_roots);
    }

    /* failure: */
    (DDDMP_FAILURE, None, 0)
}

/// Port of `DddmpBddReadHeaderCnf`: reads the header of a CNF dump file
/// (the DDDMP information is in comment lines) up to the `p cnf` line.
/// Returns `None` (C `NULL`) on failure.
#[doc(alias = "DddmpBddReadHeaderCnf")]
fn dddmp_bdd_read_header_cnf(file: Option<&str>, fp: Option<&mut DddmpFile>) -> Option<DddmpHdr> {
    let mut opened;
    let fp: &mut DddmpFile = match fp {
        Some(fp) => fp,
        None => match file.and_then(DddmpFile::open) {
            Some(f) => {
                opened = f;
                &mut opened
            }
            None => {
                dddmp_fatal!("Error opening file.");
                return None;
            }
        },
    };

    /* Start Header */
    let mut hdr = new_header(DDDMP_CNF);

    'failure: {
        while let Some(mut buf) = fp.scan_str() {
            /* Init Problem Line */
            if buf.starts_with('p') {
                let (r, v) = fp.fscanf("%*s %d %d");
                check_goto!(r != 2, "Error reading problem line.", 'failure);
                hdr.n_vars_cnf = v[0].int();
                hdr.n_clauses_cnf = v[1].int();
                break;
            }

            /* CNF Comment Line */
            if buf.starts_with('c') {
                match fp.scan_str() {
                    Some(b) => buf = b,
                    None => break,
                }
            }

            /* Skip Comment? */
            if !buf.starts_with('.') {
                let r = fp.fgets(DDDMP_MAXSTRLEN);
                check_goto!(r.is_none(), "Error reading comment.", 'failure);
                continue;
            }

            if matchkeywd(&buf, ".ver") {
                /* this not checked so far: only read */
                let r = fp.scan_str();
                check_goto!(r.is_none(), "Error reading from file.", 'failure);
                hdr.ver = Some(dddmp_str_dup(&r.unwrap()));
                continue;
            }

            if matchkeywd(&buf, ".dd") {
                let r = fp.scan_str();
                check_goto!(r.is_none(), "Error reading file.", 'failure);
                hdr.dd = Some(dddmp_str_dup(&r.unwrap()));
                continue;
            }

            if matchkeywd(&buf, ".nnodes") {
                let r = scan_int_into(fp, &mut hdr.nnodes);
                check_goto!(r == EOF, "Error reading file.", 'failure);
                continue;
            }

            if matchkeywd(&buf, ".nvars") {
                let r = scan_int_into(fp, &mut hdr.n_vars);
                check_goto!(r == EOF, "Error reading file.", 'failure);
                continue;
            }

            if matchkeywd(&buf, ".nsuppvars") {
                let r = scan_int_into(fp, &mut hdr.nsuppvars);
                check_goto!(r == EOF, "Error reading file.", 'failure);
                continue;
            }

            if matchkeywd(&buf, ".orderedvarnames") {
                hdr.ordered_var_names = dddmp_str_array_read(fp, hdr.n_vars);
                check_goto!(hdr.ordered_var_names.is_none(), "Error allocating memory.", 'failure);
                continue;
            }

            if matchkeywd(&buf, ".suppvarnames") {
                hdr.supp_var_names = dddmp_str_array_read(fp, hdr.nsuppvars);
                check_goto!(hdr.supp_var_names.is_none(), "Error allocating memory.", 'failure);
                continue;
            }

            if matchkeywd(&buf, ".ids") {
                hdr.ids = dddmp_int_array_read(fp, hdr.nsuppvars);
                check_goto!(hdr.ids.is_none(), "Error allocating memory.", 'failure);
                continue;
            }

            if matchkeywd(&buf, ".permids") {
                hdr.permids = dddmp_int_array_read(fp, hdr.nsuppvars);
                check_goto!(hdr.permids.is_none(), "Error allocating memory.", 'failure);
                continue;
            }

            if matchkeywd(&buf, ".auxids") {
                hdr.auxids = dddmp_int_array_read(fp, hdr.nsuppvars);
                check_goto!(hdr.auxids.is_none(), "Error allocating memory.", 'failure);
                continue;
            }

            if matchkeywd(&buf, ".cnfids") {
                hdr.cnfids = dddmp_int_array_read(fp, hdr.nsuppvars);
                check_goto!(hdr.cnfids.is_none(), "Error allocating memory.", 'failure);
                continue;
            }

            if matchkeywd(&buf, ".nroots") {
                let r = scan_int_into(fp, &mut hdr.n_roots);
                check_goto!(r == EOF, "Error reading file.", 'failure);
                continue;
            }

            if matchkeywd(&buf, ".rootids") {
                hdr.rootids = dddmp_int_array_read(fp, hdr.n_roots);
                check_goto!(hdr.rootids.is_none(), "Error allocating memory.", 'failure);
                continue;
            }

            if matchkeywd(&buf, ".rootnames") {
                hdr.rootnames = dddmp_str_array_read(fp, hdr.n_roots);
                check_goto!(hdr.rootnames.is_none(), "Error allocating memory.", 'failure);
                continue;
            }

            if matchkeywd(&buf, ".nAddedCnfVar") {
                let r = scan_int_into(fp, &mut hdr.n_added_cnf_var);
                check_goto!(r == EOF, "Error reading file.", 'failure);
                continue;
            }
        }

        /* END HEADER */
        return Some(hdr);
    }

    /* failure: */
    dddmp_free_header_cnf(Some(hdr));
    None
}

/// Port of `DddmpFreeHeaderCnf`: frees the header structure.
#[doc(alias = "DddmpFreeHeaderCnf")]
fn dddmp_free_header_cnf(hdr: Option<DddmpHdr>) {
    drop(hdr);
}

/// Port of `DddmpReadCnfClauses`: reads the clauses of a CNF file into a
/// table (one zero-terminated array of literals per clause). Reading stops
/// at the first comment line or at end of file.
///
/// C writes beyond its arrays when the file has more clauses or longer
/// clauses than the header declares; this port grows them instead.
#[doc(alias = "DddmpReadCnfClauses")]
fn dddmp_read_cnf_clauses(hdr: &DddmpHdr, fp: &mut DddmpFile) -> (i32, Option<Vec<Option<Vec<i32>>>>) {
    /* C checks these DDDMP_ALLOCs (sized by the `p cnf` line). */
    let table = super::load::try_alloc(hdr.n_clauses_cnf.max(0) as usize, None);
    let clause = super::load::try_alloc((2 * hdr.n_vars_cnf as i64 + 1).max(0) as usize, 0i32);
    let (Some(mut cnf_table_local), Some(mut clause)) = (table, clause) else {
        return (DDDMP_FAILURE, None);
    };

    let mut i: usize = 0;
    let mut j: usize = 0;
    loop {
        let word = match fp.scan_str() {
            Some(w) => w,
            None => {
                if j > 0 {
                    /* force last zero */
                    "0".to_string()
                } else {
                    break;
                }
            }
        };

        /* Check for Comment */
        if word.starts_with('c') {
            /* Comment Found: Skip line */
            if fp.fgets(DDDMP_MAX_CNF_ROW_LENGTH - 1).is_none() {
                return (DDDMP_FAILURE, None);
            }
            break;
        }

        let var = c_atoi(&word);
        if j >= clause.len() {
            clause.resize(j + 1, 0);
        }
        clause[j] = var;
        j += 1;
        if var == 0 {
            if i >= cnf_table_local.len() {
                cnf_table_local.resize(i + 1, None);
            }
            cnf_table_local[i] = Some(clause[..j].to_vec());
            i += 1;
            j = 0;
        }

        if fp.feof() {
            break;
        }
    }

    (DDDMP_SUCCESS, Some(cnf_table_local))
}

/// Port of `DddmpCnfClauses2Bdd`: transforms the CNF clauses into BDDs.
///
/// `mode` 0 returns the clauses without conjunction (no roots; the clause
/// BDDs and the cubes stay referenced, as in C), 1 the conjunctions of the
/// clauses of each root, 2 the conjunctions after existential
/// quantification of the auxiliary CNF variables. As in C, in mode 2 the
/// returned roots are not referenced.
///
/// Where C would pass a `NULL` result of a CUDD operation on (and crash),
/// this port panics.
#[doc(alias = "DddmpCnfClauses2Bdd")]
fn dddmp_cnf_clauses2_bdd(
    hdr: &DddmpHdr,
    dd_mgr: &mut DdManager,
    cnf_table: &[Option<Vec<i32>>],
    mode: i32,
) -> (i32, Option<Vec<DdNode>>) {
    const NULL_MSG: &str = "dddmp: NULL result while building the CNF BDDs (C would crash)";

    /*-------------------------- Read The Clauses -----------------------------*/

    let n_clauses = hdr.n_clauses_cnf.max(0) as usize;
    let mut rel: Vec<DdNode> = Vec::new();
    if rel.try_reserve_exact(n_clauses).is_err() {
        crate::cudd::api::mm_alloc_failed(n_clauses.saturating_mul(4));
        return (DDDMP_FAILURE, None);
    }

    let one = dd_mgr.read_one();
    let mut cube_bdd_var = one;
    let mut cube_cnf_var = one;
    let mut cube_all_var = one;
    dd_mgr.ref_(cube_bdd_var);
    dd_mgr.ref_(cube_cnf_var);
    dd_mgr.ref_(cube_all_var);

    let empty: Vec<i32> = Vec::new();
    let cnfids = hdr.cnfids.as_ref().unwrap_or(&empty);
    let ids = hdr.ids.as_ref().unwrap_or(&empty);

    for i in 0..n_clauses {
        let mut r = dd_mgr.read_one().not();
        dd_mgr.ref_(r);
        let clause = cnf_table[i].as_ref().expect(NULL_MSG);
        let mut j = 0;
        loop {
            let var1 = clause[j];
            j += 1;
            if var1 == 0 {
                break;
            }
            /* Deal with the Literal */
            let var2 = var1.abs();
            let mut n: i32 = -1;
            for k in 0..hdr.nsuppvars.max(0) as usize {
                if cnfids[k] == var2 {
                    n = k as i32;
                    break;
                }
            }

            let mut lit;
            if n == -1 {
                lit = dd_mgr.bdd_ith_var(var2).expect(NULL_MSG);
                /* Create the cubes of CNF Variables */
                let tmp1 = dd_mgr.bdd_and(cube_cnf_var, lit).expect(NULL_MSG);
                dd_mgr.ref_(tmp1);
                dd_mgr.recursive_deref(cube_cnf_var);
                cube_cnf_var = tmp1;
            } else {
                lit = dd_mgr.bdd_ith_var(ids[n as usize]).expect(NULL_MSG);
                /* Create the cubes of BDD Variables */
                let tmp1 = dd_mgr.bdd_and(cube_bdd_var, lit).expect(NULL_MSG);
                dd_mgr.ref_(tmp1);
                dd_mgr.recursive_deref(cube_bdd_var);
                cube_bdd_var = tmp1;
            }

            /* Create the cubes of ALL Variables */
            let tmp1 = dd_mgr.bdd_and(cube_all_var, lit).expect(NULL_MSG);
            dd_mgr.ref_(tmp1);
            dd_mgr.recursive_deref(cube_all_var);
            cube_all_var = tmp1;

            /* Deal with Relations */
            if var1 < 0 {
                lit = lit.not();
            }
            let tmp1 = dd_mgr.bdd_or(r, lit).expect(NULL_MSG);
            dd_mgr.ref_(tmp1);
            dd_mgr.recursive_deref(r);
            r = tmp1;
        }
        rel.push(r);
    }

    /*
     *  Mode == 0 Return the Clauses without Conjunction
     */
    if mode == 0 {
        return (DDDMP_SUCCESS, None);
    }

    let n_roots = hdr.n_roots.max(0) as usize;
    let rootids = hdr.rootids.as_ref().unwrap_or(&empty);
    let mut roots_ptr: Vec<DdNode> = Vec::new();
    if roots_ptr.try_reserve_exact(n_roots).is_err() {
        crate::cudd::api::mm_alloc_failed(n_roots.saturating_mul(4));
        return (DDDMP_FAILURE, None);
    }

    for i in 0..n_roots {
        let (from_line, to_line);
        if i == n_roots - 1 {
            from_line = rootids[i] - 1;
            to_line = hdr.n_clauses_cnf;
        } else {
            from_line = rootids[i] - 1;
            to_line = rootids[i + 1];
        }

        let mut tmp1 = dd_mgr.read_one();
        dd_mgr.ref_(tmp1);
        for j in from_line..to_line {
            let j = j as usize;
            let tmp2 = dd_mgr.bdd_and(rel[j], tmp1).expect(NULL_MSG);
            dd_mgr.ref_(tmp2);
            dd_mgr.recursive_deref(tmp1);
            dd_mgr.recursive_deref(rel[j]);
            tmp1 = tmp2;
        }
        roots_ptr.push(tmp1);
    }

    /*
     *  Mode == 1 Return the sets of BDDs without Quantification
     */
    if mode == 1 {
        return (DDDMP_SUCCESS, Some(roots_ptr));
    }

    /*
     *  Mode == 2 Return the sets of BDDs AFTER Existential Quantification
     */
    for root in roots_ptr.iter_mut() {
        let tmp1 = super::shim::bdd_exist_abstract(dd_mgr, *root, cube_cnf_var).expect(NULL_MSG);
        dd_mgr.recursive_deref(*root);
        *root = tmp1;
    }

    dd_mgr.recursive_deref(cube_all_var);
    dd_mgr.recursive_deref(cube_bdd_var);
    dd_mgr.recursive_deref(cube_cnf_var);

    (DDDMP_SUCCESS, Some(roots_ptr))
}
