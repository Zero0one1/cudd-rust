//! Port of `dddmpLoad.c`: functions to read in BDDs and ADDs from file.

use super::binary::{dddmp_read_code, dddmp_read_int};
use super::cstdio::DddmpFile;
use super::store_bdd::check_goto;
use super::util::{dddmp_int_array_read, dddmp_str_array_read, dddmp_str_dup, find_varname, qsort_strcmp};
use super::*;
use crate::cudd::cudd_int::{DdManager, DdNode};

/// `matchkeywd(str, key)`: true if `str` starts with `key`.
#[inline]
pub(crate) fn matchkeywd(s: &str, key: &str) -> bool {
    s.as_bytes().starts_with(key.as_bytes())
}

/// Port of `Dddmp_cuddBddLoad`: reads a dump file representing the
/// argument BDD, through [`cudd_bdd_array_load`] with a dummy array.
///
/// `mode` (the requested input format) is checked against the file format.
/// The loaded BDD is referenced before returning it. Returns `None` (C
/// `NULL`) on failure.
///
/// # Examples
///
/// ```
/// # use cudd::{DdManager, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
/// use cudd::dddmp::{cudd_bdd_load, cudd_bdd_store, DddmpFile};
/// use cudd::dddmp::{DDDMP_MODE_BINARY, DDDMP_MODE_DEFAULT, DDDMP_VARIDS, DDDMP_VAR_MATCHIDS};
/// # let mut dd = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
/// let x = dd.bdd_ith_var(0).unwrap();
/// let y = dd.bdd_ith_var(1).unwrap();
/// let f = dd.bdd_xor(x, y).unwrap();
/// dd.ref_(f);
/// let mut buf: Vec<u8> = Vec::new();
/// cudd_bdd_store(&mut dd, None, f, None, None, DDDMP_MODE_BINARY, DDDMP_VARIDS, None, Some(&mut buf));
///
/// // Load into another manager, matching variables by index.
/// let mut dd2 = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
/// let mut file = DddmpFile::from_bytes(buf);
/// let g = cudd_bdd_load(&mut dd2, DDDMP_VAR_MATCHIDS, None, None, None, DDDMP_MODE_DEFAULT, None, Some(&mut file)).unwrap();
/// // The loaded root is already referenced.
/// assert_eq!(dd2.count_minterm(g, 2), 2.0);
/// assert_eq!(dd2.eval(g, &[1, 0]), dd2.read_one());
/// dd2.recursive_deref(g);
/// dd.recursive_deref(f);
/// ```
#[doc(alias = "Dddmp_cuddBddLoad")]
pub fn cudd_bdd_load(
    dd_mgr: &mut DdManager,
    var_match_mode: DddmpVarMatchType,
    varmatchnames: Option<&[Option<String>]>,
    varmatchauxids: Option<&[i32]>,
    varcomposeids: Option<&[i32]>,
    mode: i32,
    file: Option<&str>,
    fp: Option<&mut DddmpFile>,
) -> Option<DdNode> {
    let (n_roots, tmp_array) = cudd_bdd_array_load(
        dd_mgr,
        DDDMP_ROOT_MATCHLIST,
        None,
        var_match_mode,
        varmatchnames,
        varmatchauxids,
        varcomposeids,
        mode,
        file,
        fp,
    );

    if n_roots == 0 {
        None
    } else {
        let tmp_array = tmp_array.unwrap();
        let f = tmp_array[0];
        if n_roots > 1 {
            eprintln!("Warning: {} BDD roots found in file. Only first retrieved.", n_roots);
            for &r in tmp_array.iter().take(n_roots as usize).skip(1) {
                dd_mgr.recursive_deref(r);
            }
        }
        Some(f)
    }
}

/// Port of `Dddmp_cuddBddArrayLoad`: reads a dump file representing the
/// argument BDDs.
///
/// The header is common to text and binary mode. Variables of the manager
/// are matched with the variables of the file according to
/// `var_match_mode`: by IDs, permuted IDs, names (`varmatchnames`, one
/// entry per manager variable), auxiliary IDs (`varmatchauxids`), or by
/// composition with `varcomposeids`. All loaded BDDs are referenced.
///
/// Returns the number of roots (0 on failure) and the array of roots
/// (C `*pproots`, `None` on failure).
#[doc(alias = "Dddmp_cuddBddArrayLoad")]
pub fn cudd_bdd_array_load(
    dd_mgr: &mut DdManager,
    root_match_mode: DddmpRootMatchType,
    rootmatchnames: Option<&[Option<String>]>,
    var_match_mode: DddmpVarMatchType,
    varmatchnames: Option<&[Option<String>]>,
    varmatchauxids: Option<&[i32]>,
    varcomposeids: Option<&[i32]>,
    mode: i32,
    file: Option<&str>,
    fp: Option<&mut DddmpFile>,
) -> (i32, Option<Vec<DdNode>>) {
    /* The DDDMP_DEBUG consistency checks of the C code are disabled in the
    ** reference build. */
    dddmp_cudd_dd_array_load(
        DDDMP_BDD,
        dd_mgr,
        root_match_mode,
        rootmatchnames,
        var_match_mode,
        varmatchnames,
        varmatchauxids,
        varcomposeids,
        mode,
        file,
        fp,
    )
}

/// Port of `Dddmp_cuddAddLoad`: reads a dump file representing the
/// argument ADD, through [`cudd_add_array_load`] with a dummy array.
#[doc(alias = "Dddmp_cuddAddLoad")]
pub fn cudd_add_load(
    dd_mgr: &mut DdManager,
    var_match_mode: DddmpVarMatchType,
    varmatchnames: Option<&[Option<String>]>,
    varmatchauxids: Option<&[i32]>,
    varcomposeids: Option<&[i32]>,
    mode: i32,
    file: Option<&str>,
    fp: Option<&mut DddmpFile>,
) -> Option<DdNode> {
    let (n_roots, tmp_array) = cudd_add_array_load(
        dd_mgr,
        DDDMP_ROOT_MATCHLIST,
        None,
        var_match_mode,
        varmatchnames,
        varmatchauxids,
        varcomposeids,
        mode,
        file,
        fp,
    );

    if n_roots == 0 {
        None
    } else {
        let tmp_array = tmp_array.unwrap();
        let f = tmp_array[0];
        if n_roots > 1 {
            eprintln!("Warning: {} BDD roots found in file. Only first retrieved.", n_roots);
            for &r in tmp_array.iter().take(n_roots as usize).skip(1) {
                dd_mgr.recursive_deref(r);
            }
        }
        Some(f)
    }
}

/// Port of `Dddmp_cuddAddArrayLoad`: reads a dump file representing the
/// argument ADDs. See [`cudd_bdd_array_load`].
#[doc(alias = "Dddmp_cuddAddArrayLoad")]
pub fn cudd_add_array_load(
    dd_mgr: &mut DdManager,
    root_match_mode: DddmpRootMatchType,
    rootmatchnames: Option<&[Option<String>]>,
    var_match_mode: DddmpVarMatchType,
    varmatchnames: Option<&[Option<String>]>,
    varmatchauxids: Option<&[i32]>,
    varcomposeids: Option<&[i32]>,
    mode: i32,
    file: Option<&str>,
    fp: Option<&mut DddmpFile>,
) -> (i32, Option<Vec<DdNode>>) {
    dddmp_cudd_dd_array_load(
        DDDMP_ADD,
        dd_mgr,
        root_match_mode,
        rootmatchnames,
        var_match_mode,
        varmatchnames,
        varmatchauxids,
        varcomposeids,
        mode,
        file,
        fp,
    )
}

/// Port of `Dddmp_cuddHeaderLoad`: reads the header of a dump file
/// representing the argument BDDs or ADDs (not the node section).
///
/// Returns the header information, or `None` for `DDDMP_FAILURE`. (C
/// dereferences a `NULL` header when the header cannot be read; this port
/// fails instead.)
#[doc(alias = "Dddmp_cuddHeaderLoad")]
pub fn cudd_header_load(file: Option<&str>, fp: Option<&mut DddmpFile>) -> Option<DddmpHeaderInfo> {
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

    let hdr = dddmp_bdd_read_header(None, Some(fp))?;
    if hdr.nnodes == 0 {
        dddmp_fatal!("Zero number of nodes.");
        return None;
    }

    header_info(&hdr, hdr.dd_type)
}

/// The copies made by `Dddmp_cuddHeaderLoad` and `Dddmp_cuddHeaderLoadCnf`
/// from the header to their output parameters.
pub(crate) fn header_info(hdr: &DddmpHdr, dd_type: DddmpDecompType) -> Option<DddmpHeaderInfo> {
    let nsuppvars = hdr.nsuppvars;
    let n_vars = hdr.n_vars;

    /*
     *  Support Varnames
     */
    let supp_var_names = match &hdr.supp_var_names {
        Some(names) => {
            if names.len() < nsuppvars.max(0) as usize {
                dddmp_fatal!("Support Variable Name Missing in File.");
                return None;
            }
            Some(names[..nsuppvars.max(0) as usize].to_vec())
        }
        None => None,
    };

    /*
     *  Ordered Varnames
     */
    let ordered_var_names = match &hdr.ordered_var_names {
        Some(names) => {
            if names.len() < n_vars.max(0) as usize {
                dddmp_fatal!("Support Variable Name Missing in File.");
                return None;
            }
            Some(names[..n_vars.max(0) as usize].to_vec())
        }
        None => None,
    };

    /*
     *  Variable Ids, Compose Ids (permids) and Auxiliary Ids
     */
    let copy = |a: &Option<Vec<i32>>| a.as_ref().map(|v| copy_ints(v, nsuppvars));

    Some(DddmpHeaderInfo {
        dd_type,
        n_vars,
        nsuppvars,
        supp_var_names,
        ordered_var_names,
        var_ids: copy(&hdr.ids),
        var_compose_ids: copy(&hdr.permids),
        var_aux_ids: copy(&hdr.auxids),
        n_roots: hdr.n_roots,
    })
}

/// Copies the first `n` entries of an int array read from the header. (If
/// the header changed its counts after reading the array, C reads beyond
/// the array; missing entries are 0 here.)
fn copy_ints(v: &[i32], n: i32) -> Vec<i32> {
    (0..n.max(0) as usize).map(|i| v.get(i).copied().unwrap_or(0)).collect()
}

/// Port of `DddmpCuddDdArrayLoad`: reads a dump file representing the
/// argument BDDs (or ADDs).
///
/// A dynamic vector of DD pointers converts DD indexes to nodes. As in C:
/// * in binary mode the terminal node is not referenced, but it is
///   dereferenced at the end with all the other nodes (so each binary load
///   decreases the reference count of the constant one by one);
/// * a node built while reading is not dereferenced on failure.
///
/// Where C would pass a `NULL` result of `Cudd_bddIthVar`/`Cudd_bddIte` on
/// (and crash), this port takes the failure path.
#[doc(alias = "DddmpCuddDdArrayLoad")]
pub(crate) fn dddmp_cudd_dd_array_load(
    dd_type: DddmpDecompType,
    dd_mgr: &mut DdManager,
    root_match_mode: DddmpRootMatchType,
    rootmatchnames: Option<&[Option<String>]>,
    var_match_mode: DddmpVarMatchType,
    varmatchnames: Option<&[Option<String>]>,
    varmatchauxids: Option<&[i32]>,
    varcomposeids: Option<&[i32]>,
    mode: i32,
    file: Option<&str>,
    fp: Option<&mut DddmpFile>,
) -> (i32, Option<Vec<DdNode>>) {
    dddmp_cudd_dd_array_load_counting(
        dd_type,
        dd_mgr,
        root_match_mode,
        rootmatchnames,
        var_match_mode,
        varmatchnames,
        varmatchauxids,
        varcomposeids,
        mode,
        file,
        fp,
        &mut 0,
    )
}

/// [`dddmp_cudd_dd_array_load`] that also counts, in `unref_terminals`, the
/// terminal entries read in binary mode: each is the constant one taken
/// without a `Cudd_Ref` and dereferenced by the final loop of a successful
/// load (the C quirk above). The behaviour is that of C; only `cudd::obj`
/// uses the count, to give the references back.
pub(crate) fn dddmp_cudd_dd_array_load_counting(
    dd_type: DddmpDecompType,
    dd_mgr: &mut DdManager,
    root_match_mode: DddmpRootMatchType,
    rootmatchnames: Option<&[Option<String>]>,
    var_match_mode: DddmpVarMatchType,
    varmatchnames: Option<&[Option<String>]>,
    varmatchauxids: Option<&[i32]>,
    varcomposeids: Option<&[i32]>,
    mode: i32,
    file: Option<&str>,
    fp: Option<&mut DddmpFile>,
    unref_terminals: &mut usize,
) -> (i32, Option<Vec<DdNode>>) {
    let mut mode = mode;
    let mut var_match_mode = var_match_mode;
    let mut code = BinaryDdCode::default();
    let mut buf = String::new();
    let mut id: i32 = 0;
    let mut var: i32 = 0;
    let mut id_t: i32 = 0;
    let mut id_e: i32 = 0;
    let mut t = DdNode::NULL;
    let mut e = DdNode::NULL;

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
                return (0, None);
            }
        },
    };

    let nddvars = dd_mgr.size;

    'failure: {
        let hdr = dddmp_bdd_read_header(None, Some(&mut *fp));
        check_goto!(hdr.is_none(), "Zero number of nodes.", 'failure);
        let hdr = hdr.unwrap();
        check_goto!(hdr.nnodes == 0, "Zero number of nodes.", 'failure);
        /* Header fields that C uses as lengths and indices unchecked. */
        let bad = header_error(&hdr);
        check_goto!(bad.is_some(), bad.unwrap_or_default(), 'failure);

        let n_roots = hdr.n_roots;

        if hdr.dd_type != dd_type {
            eprintln!("DdLoad Error: ddType mismatch");
            if hdr.dd_type == DDDMP_BDD {
                eprintln!("BDD found");
            }
            if hdr.dd_type == DDDMP_ADD {
                eprintln!("ADD found");
            }
            if dd_type == DDDMP_BDD {
                eprintln!("when loading a BDD");
            }
            if dd_type == DDDMP_ADD {
                eprintln!("when loading an ADD");
            }
            break 'failure;
        }

        if hdr.mode != mode {
            check_goto!(mode != DDDMP_MODE_DEFAULT, "Mode Mismatch.", 'failure);
            mode = hdr.mode;
        }

        let nsupp = hdr.nsuppvars.max(0) as usize;
        let empty: Vec<i32> = Vec::new();
        let h_ids = hdr.ids.as_ref().unwrap_or(&empty);
        let h_permids = hdr.permids.as_ref().unwrap_or(&empty);

        /*
         *  For each variable in the support
         *  compute the relative position in the ordering
         *  (within the support only)
         */
        /* C loops over i < nVars and j < nsuppvars, numbering the support
        ** entries with permids[j] == i in (i, j) order: O(nVars * nsupp),
        ** minutes for a huge .nvars. Same numbering by sorting the entries
        ** with 0 <= permids[j] < nVars by (permids[j], j). */
        let mut permsupport = vec![0i32; nsupp];
        let mut order: Vec<usize> = (0..nsupp).filter(|&j| (0..hdr.n_vars).contains(&h_permids[j])).collect();
        order.sort_by_key(|&j| (h_permids[j], j));
        for (k, &j) in order.iter().enumerate() {
            permsupport[j] = k as i32;
        }

        let mut sortedvarnames: Vec<String> = Vec::new();
        if let Some(supp) = &hdr.supp_var_names {
            /*
             *  Varnames are sorted for binary search
             */
            sortedvarnames = supp[..nsupp].to_vec();
            sortedvarnames.sort_by(|a, b| qsort_strcmp(a, b));
        }

        /*
         *  Convertids is the array used to convert variable ids from positional
         *  (shrinked) ids used within the DD file.
         *  Positions in the file are from 0 to nsuppvars-1.
         */
        let mut convertids = vec![0i32; nsupp];

        'again_matchmode: loop {
            match var_match_mode {
                DddmpVarMatchType::MatchIds => {
                    for i in 0..nsupp {
                        convertids[permsupport[i] as usize] = h_ids[i];
                    }
                }
                DddmpVarMatchType::MatchPermIds => {
                    for i in 0..nsupp {
                        convertids[permsupport[i] as usize] = dd_mgr.read_inv_perm(h_permids[i]);
                    }
                }
                DddmpVarMatchType::MatchAuxIds => {
                    let h_auxids = match &hdr.auxids {
                        None => {
                            eprintln!("DdLoad Error: variable auxids matching requested");
                            eprintln!("but .auxids not found in BDD file");
                            eprintln!("Matching IDs forced.");
                            var_match_mode = DDDMP_VAR_MATCHIDS;
                            continue 'again_matchmode;
                        }
                        Some(a) => a,
                    };
                    let varmatchauxids = varmatchauxids.expect("varmatchauxids required");
                    /* find max auxid value to alloc invaux array */
                    let mut maxaux = -1;
                    for i in 0..nddvars as usize {
                        if varmatchauxids[i] > maxaux {
                            maxaux = varmatchauxids[i];
                        }
                    }
                    /* generate invaux array */
                    let mut invauxids = vec![-1i32; (maxaux + 1) as usize];
                    for i in 0..nsupp {
                        invauxids[varmatchauxids[h_ids[i] as usize] as usize] = h_ids[i];
                    }
                    /* generate convertids array */
                    for i in 0..nsupp {
                        if h_auxids[i] > maxaux || invauxids[h_auxids[i] as usize] < 0 {
                            eprintln!("DdLoad Error: auxid {} not found in DD manager.", h_auxids[i]);
                            eprintln!("ID matching forced ({}).", i);
                            eprintln!("Beware of possible overlappings with other variables");
                            convertids[permsupport[i] as usize] = i as i32;
                        } else {
                            convertids[permsupport[i] as usize] = invauxids[h_auxids[i] as usize];
                        }
                    }
                }
                DddmpVarMatchType::MatchNames => {
                    let supp = match &hdr.supp_var_names {
                        None => {
                            eprintln!("DdLoad Error: variable names matching requested");
                            eprintln!("but .suppvarnames not found in BDD file");
                            eprintln!("Matching IDs forced.");
                            var_match_mode = DDDMP_VAR_MATCHIDS;
                            continue 'again_matchmode;
                        }
                        Some(s) => s,
                    };
                    let varmatchnames = varmatchnames.expect("varmatchnames required");
                    /* generate invaux array */
                    let mut invauxids = vec![-1i32; nsupp];
                    for i in 0..nddvars as usize {
                        match &varmatchnames[i] {
                            None => {
                                eprintln!("DdLoad Warning: NULL match variable name (id: {}). Ignored.", i);
                            }
                            Some(name) => {
                                let j = find_varname(name, &sortedvarnames, hdr.nsuppvars);
                                if j >= 0 {
                                    invauxids[j as usize] = i as i32;
                                }
                            }
                        }
                    }
                    /* generate convertids array */
                    for i in 0..nsupp {
                        let j = find_varname(&supp[i], &sortedvarnames, hdr.nsuppvars);
                        if invauxids[j as usize] < 0 {
                            eprint!("DdLoad Error: varname {} not found in DD manager.", supp[i]);
                            eprintln!("ID matching forced ({})", i);
                            convertids[permsupport[i] as usize] = i as i32;
                        } else {
                            convertids[permsupport[i] as usize] = invauxids[j as usize];
                        }
                    }
                }
                DddmpVarMatchType::ComposeIds => {
                    let varcomposeids = varcomposeids.expect("varcomposeids required");
                    for i in 0..nsupp {
                        convertids[permsupport[i] as usize] = varcomposeids[h_ids[i] as usize];
                    }
                }
            }
            break;
        }

        let mut maxv = -1;
        for &c in convertids.iter() {
            if c > maxv {
                maxv = c;
            }
        }

        /* C checks this DDDMP_ALLOC (a variable id in the file may be huge). */
        let invconvertids = try_alloc((maxv as i64 + 1) as usize, -1i32);
        check_goto!(invconvertids.is_none(), "Error allocating memory.", 'failure);
        let mut invconvertids = invconvertids.unwrap();
        for (i, &c) in convertids.iter().enumerate() {
            invconvertids[c as usize] = i as i32;
        }

        let nn = hdr.nnodes.max(0) as usize;
        /* C checks these DDDMP_ALLOCs ("Error allocating memory."); an
        ** infallible allocation would abort on a huge .nnodes. */
        let pnodes = try_alloc(nn + 1, DdNode::NULL);
        check_goto!(pnodes.is_none(), "Error allocating memory.", 'failure);
        let mut pnodes = pnodes.unwrap();
        /* pvars1byte / pvars2byte: the (shrinked) variable of each node. */
        let mut pvars1byte: Option<Vec<u8>> = None;
        let mut pvars2byte: Option<Vec<u16>> = None;
        if hdr.nsuppvars < 256 {
            pvars1byte = try_alloc(nn + 1, 0u8);
            check_goto!(pvars1byte.is_none(), "Error allocating memory.", 'failure);
        } else if hdr.nsuppvars < 0xffff {
            pvars2byte = try_alloc(nn + 1, 0u16);
            check_goto!(pvars2byte.is_none(), "Error allocating memory.", 'failure);
        } else {
            eprintln!("DdLoad Error: more than {} variables. Not supported.", 0xffff);
            break 'failure;
        }

        /*-------------- Deal With Nodes ... One Row File at a Time --------------*/

        for i in 1..=nn {
            check_goto!(fp.feof(), "Unexpected EOF While Reading DD Nodes.", 'failure);

            match mode {
                /*
                 *  Text FORMAT
                 */
                DDDMP_MODE_TEXT => {
                    match hdr.varinfo {
                        0..=3 => {
                            /* DDDMP_VARIDS, DDDMP_VARPERMIDS, DDDMP_VARAUXIDS, DDDMP_VARNAMES */
                            let (r, v) = fp.fscanf("%d %*s %s %d %d\n");
                            assign_scan(&v, &mut id, &mut buf, &mut id_t, &mut id_e);
                            check_goto!(r < 4, "Error Reading Nodes in Text Mode.", 'failure);
                        }
                        4 => {
                            /* DDDMP_VARDEFAULT */
                            let (r, v) = fp.fscanf("%d %s %d %d\n");
                            assign_scan(&v, &mut id, &mut buf, &mut id_t, &mut id_e);
                            check_goto!(r < 4, "Error Reading Nodes in Text Mode.", 'failure);
                        }
                        _ => {}
                    }
                    let _ = id;

                    if id_t == 0 && id_e == 0 {
                        /* leaf node: a constant */
                        let leaf = if buf == "1" {
                            Some(dd_mgr.read_one())
                        } else {
                            /* this is an ADD constant ! */
                            if buf == "0" {
                                Some(dd_mgr.read_zero())
                            } else {
                                let add_constant = super::cstdio::c_atof(&buf);
                                dd_mgr.add_const(add_constant)
                            }
                        };

                        /* StQ 11.02.2004:
                        Bug fixed --> Reference All Nodes for ADD */
                        check_goto!(leaf.is_none(), "NULL pnodes.", 'failure);
                        pnodes[i] = leaf.unwrap();
                        dd_mgr.ref_(pnodes[i]);
                        continue;
                    } else {
                        var = super::cstdio::c_atoi(&buf);
                        /* C reads pnodes[idT] and pnodes[|idE|] unchecked: an id
                        ** that is not a node read before is an out-of-bounds or
                        ** uninitialized read. Here the load fails. */
                        check_goto!(
                            !node_id_ok(id_t, i) || id_e == i32::MIN || !node_id_ok(id_e.abs(), i),
                            "Wrong node id.",
                            'failure
                        );
                        t = pnodes[id_t as usize];
                        if id_e < 0 {
                            id_e = -id_e;
                            e = pnodes[id_e as usize];
                            e = e.not();
                        } else {
                            e = pnodes[id_e as usize];
                        }
                        /* A leaf other than 1 is an ADD constant: C passes it to
                        ** Cudd_bddIte, which indexes perm with its index. */
                        let one = dd_mgr.read_one();
                        let add_leaf = |x: DdNode| dd_mgr.is_constant_int(x) && x.regular() != one;
                        check_goto!(
                            dd_type == DddmpDecompType::Bdd && (add_leaf(t) || add_leaf(e)),
                            "Wrong BDD leaf.",
                            'failure
                        );
                    }
                }

                /*
                 *  Binary FORMAT
                 */
                DDDMP_MODE_BINARY => {
                    check_goto!(dddmp_read_code(fp, &mut code) == 0, "Error Reading witn ReadCode.", 'failure);

                    match code.v {
                        DDDMP_TERMINAL => {
                            /* only 1 terminal presently supported */
                            pnodes[i] = dd_mgr.read_one();
                            *unref_terminals += 1;
                            continue;
                        }
                        DDDMP_RELATIVE_1 => {}
                        _ => {
                            /* DDDMP_RELATIVE_ID, DDDMP_ABSOLUTE_ID */
                            let size = dddmp_read_int(fp, &mut var);
                            check_goto!(size == 0, "Error reading size.", 'failure);
                        }
                    }

                    match code.t {
                        DDDMP_TERMINAL => id_t = 1,
                        DDDMP_RELATIVE_1 => id_t = i as i32 - 1,
                        DDDMP_RELATIVE_ID => {
                            let size = dddmp_read_int(fp, &mut id);
                            check_goto!(size == 0, "Error reading size.", 'failure);
                            id_t = i as i32 - id;
                        }
                        _ => {
                            /* DDDMP_ABSOLUTE_ID */
                            let size = dddmp_read_int(fp, &mut id_t);
                            check_goto!(size == 0, "Error reading size.", 'failure);
                        }
                    }

                    match code.e {
                        DDDMP_TERMINAL => id_e = 1,
                        DDDMP_RELATIVE_1 => id_e = i as i32 - 1,
                        DDDMP_RELATIVE_ID => {
                            let size = dddmp_read_int(fp, &mut id);
                            check_goto!(size == 0, "Error reading size.", 'failure);
                            id_e = i as i32 - id;
                        }
                        _ => {
                            /* DDDMP_ABSOLUTE_ID */
                            let size = dddmp_read_int(fp, &mut id_e);
                            check_goto!(size == 0, "Error reading size.", 'failure);
                        }
                    }

                    /* See the text mode: C reads unchecked. */
                    check_goto!(!node_id_ok(id_t, i) || !node_id_ok(id_e, i), "Wrong node id.", 'failure);
                    t = pnodes[id_t as usize];
                    let v_t = if dd_mgr.is_constant_int(t) {
                        hdr.nsuppvars
                    } else if let Some(p) = &pvars1byte {
                        p[id_t as usize] as i32
                    } else if let Some(p) = &pvars2byte {
                        p[id_t as usize] as i32
                    } else {
                        invconvertids[dd_mgr.index_of(t) as usize]
                    };

                    e = pnodes[id_e as usize];
                    let v_e = if dd_mgr.is_constant_int(e) {
                        hdr.nsuppvars
                    } else if let Some(p) = &pvars1byte {
                        p[id_e as usize] as i32
                    } else if let Some(p) = &pvars2byte {
                        p[id_e as usize] as i32
                    } else {
                        invconvertids[dd_mgr.index_of(e) as usize]
                    };

                    match code.v {
                        DDDMP_RELATIVE_1 => var = if v_t < v_e { v_t - 1 } else { v_e - 1 },
                        DDDMP_RELATIVE_ID => var = if v_t < v_e { v_t - var } else { v_e - var },
                        _ => {}
                    }

                    if code.ecompl != 0 {
                        e = e.not();
                    }
                }
                _ => {}
            }

            if let Some(p) = &mut pvars1byte {
                p[i] = var as u8;
            } else if let Some(p) = &mut pvars2byte {
                p[i] = var as u16;
            }

            /* C indexes `convertids` with whatever `var` holds; a file whose
            ** `.varinfo` announces names or auxids that its node lines lack
            ** (as the store functions write when called without them)
            ** gives an out-of-range `var` and an out-of-bounds read. Here
            ** such an index gives -1, so `Cudd_bddIthVar` fails and the
            ** load fails. */
            var = usize::try_from(var).ok().and_then(|k| convertids.get(k).copied()).unwrap_or(-1);
            let node = match dd_type {
                DddmpDecompType::Bdd => match dd_mgr.bdd_ith_var(var) {
                    Some(v) => dd_mgr.bdd_ite(v, t, e),
                    None => None,
                },
                DddmpDecompType::Add => match dd_mgr.add_ith_var(var) {
                    Some(tmp) => {
                        dd_mgr.ref_(tmp);
                        let r = super::shim::add_ite(dd_mgr, tmp, t, e);
                        dd_mgr.recursive_deref(tmp);
                        r
                    }
                    None => None,
                },
                DddmpDecompType::Cnf | DddmpDecompType::None => {
                    dddmp_warning!(true, "Wrong DD Type.");
                    None
                }
            };
            check_goto!(node.is_none(), "NULL pnodes.", 'failure);
            pnodes[i] = node.unwrap();
            dd_mgr.cudd_ref(pnodes[i]);
        }

        /*------------------------ Deal With the File Tail -----------------------*/

        let retval = fp.fgets(DDDMP_MAXSTRLEN - 1);
        check_goto!(retval.is_none(), "Error on reading file tail.", 'failure);
        check_goto!(!matchkeywd(retval.as_deref().unwrap(), ".end"), "Error .end not found.", 'failure);

        /* BDD Roots */
        let mut proots = Vec::with_capacity(n_roots.max(0) as usize);
        let h_rootids = hdr.rootids.as_ref().unwrap_or(&empty);
        for i in 0..n_roots.max(0) as usize {
            match root_match_mode {
                DddmpRootMatchType::MatchNames => {
                    let rootmatchnames = rootmatchnames.expect("rootmatchnames required");
                    let h_rootnames = hdr.rootnames.as_deref().unwrap_or(&[]);
                    let name = rootmatchnames[i].as_deref().unwrap_or("(null)");
                    let mut j = 0;
                    while j < n_roots as usize {
                        if h_rootnames.get(j).map(|s| s.as_str()) == Some(name) {
                            break;
                        }
                        j += 1;
                    }
                    if j >= n_roots as usize {
                        /* rootname not found */
                        eprintln!("Warning: unable to match root name <{}>", name);
                    }
                }
                DddmpRootMatchType::MatchList => {}
            }

            let id = h_rootids[i];
            let f;
            if id == 0 {
                eprintln!("DdLoad Warning: NULL root found in file");
                f = DdNode::NULL;
            } else if id < 0 {
                f = pnodes[(-id) as usize].not();
            } else {
                f = pnodes[id as usize];
            }
            proots.push(f);
            /* C references the NULL root as well (and crashes). */
            if !f.is_null() {
                dd_mgr.cudd_ref(f);
            }
        }

        /*
         *  Decrease Reference for all Nodes
         */

        /* StQ 11.02.2004:
        Bug fixed --> De-Reference All Nodes for ADD */
        for &p in pnodes.iter().skip(1) {
            dd_mgr.recursive_deref(p);
        }

        return (n_roots, Some(proots));
    }

    /* failure: return 0 on error ! */
    (0, None)
}

/// Copies the values of a node line read by `fscanf` into the C variables
/// (`id`, `buf`, `idT`, `idE`), as far as they were assigned.
/// A header on which C reads out of bounds, through a `NULL` array or an
/// uninitialized node pointer (missing or short `.ids`/`.permids`/
/// `.auxids`/`.suppvarnames`/`.rootids`, negative ids, root ids that are not
/// nodes of the file), or allocates a negative number of nodes. Such files
/// are rejected (C has undefined behaviour on them).
fn header_error(hdr: &DddmpHdr) -> Option<&'static str> {
    let nsupp = hdr.nsuppvars.max(0) as usize;
    let short = |v: &Option<Vec<i32>>| v.as_ref().map_or(nsupp > 0, |v| v.len() < nsupp);
    if hdr.nnodes < 0 {
        return Some("Error allocating memory.");
    }
    if short(&hdr.ids) || short(&hdr.permids) {
        return Some("Missing or short .ids or .permids.");
    }
    let negative = |v: &Option<Vec<i32>>| v.iter().flatten().take(nsupp).any(|&i| i < 0);
    if negative(&hdr.ids) || negative(&hdr.permids) {
        return Some("Negative variable id.");
    }
    if hdr.auxids.as_ref().is_some_and(|v| v.len() < nsupp) || hdr.supp_var_names.as_ref().is_some_and(|v| v.len() < nsupp) {
        return Some("Short .auxids or .suppvarnames.");
    }
    let nroots = hdr.n_roots.max(0) as usize;
    let roots_ok = match &hdr.rootids {
        None => nroots == 0,
        Some(r) => r.len() >= nroots && r[..nroots].iter().all(|&id| id.unsigned_abs() <= hdr.nnodes as u32),
    };
    if !roots_ok {
        return Some("Wrong root id.");
    }
    None
}

/// `DDDMP_ALLOC` of `n` copies of `x`: `None` if the allocation fails.
pub(crate) fn try_alloc<T: Clone>(n: usize, x: T) -> Option<Vec<T>> {
    let mut v = Vec::new();
    if v.try_reserve_exact(n).is_err() {
        crate::cudd::api::mm_alloc_failed(n.saturating_mul(std::mem::size_of::<T>()));
        return None;
    }
    v.resize(n, x);
    Some(v)
}

/// Whether `id` names a node read before node `i` (ids start at 1).
fn node_id_ok(id: i32, i: usize) -> bool {
    id >= 1 && (id as usize) < i
}

fn assign_scan(v: &[cstdio::ScanVal], id: &mut i32, buf: &mut String, id_t: &mut i32, id_e: &mut i32) {
    if let Some(x) = v.first() {
        *id = x.int();
    }
    if let Some(x) = v.get(1) {
        *buf = x.clone().into_string();
    }
    if let Some(x) = v.get(2) {
        *id_t = x.int();
    }
    if let Some(x) = v.get(3) {
        *id_e = x.int();
    }
}

/// A header with the initial values set by `DddmpBddReadHeader`.
pub(crate) fn new_header(dd_type: DddmpDecompType) -> DddmpHdr {
    DddmpHdr {
        ver: None,
        mode: 0,
        dd_type,
        varinfo: DDDMP_VARIDS as i32,
        dd: None,
        nnodes: 0,
        n_vars: 0,
        nsuppvars: 0,
        ordered_var_names: None,
        supp_var_names: None,
        ids: None,
        permids: None,
        auxids: None,
        cnfids: None,
        n_roots: 0,
        rootids: None,
        rootnames: None,
        n_added_cnf_var: 0,
        n_vars_cnf: 0,
        n_clauses_cnf: 0,
    }
}

/// `fscanf(fp, "%d", &x)` into an existing variable, returning the C value.
pub(crate) fn scan_int_into(fp: &mut DddmpFile, x: &mut i32) -> i32 {
    let (r, v) = fp.scan_int();
    if let Some(v) = v {
        *x = v;
    }
    r
}


/// Port of `DddmpBddReadHeader`: reads the header of a dump file and
/// builds the header structure. Returns `None` (C `NULL`) on failure.
#[doc(alias = "DddmpBddReadHeader")]
pub(crate) fn dddmp_bdd_read_header(file: Option<&str>, fp: Option<&mut DddmpFile>) -> Option<DddmpHdr> {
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

    /* START HEADER */

    let mut hdr = new_header(DDDMP_BDD);

    'failure: {
        while let Some(mut buf) = fp.scan_str() {
            /* comment */
            if buf.starts_with('#') {
                let retval = fp.fgets(DDDMP_MAXSTRLEN);
                check_goto!(retval.is_none(), "Error on reading comment.", 'failure);
                continue;
            }

            check_goto!(!buf.starts_with('.'), "Error; line must begin with '.' or '#'.", 'failure);

            if matchkeywd(&buf, ".ver") {
                /* this not checked so far: only read */
                let r = fp.scan_str();
                check_goto!(r.is_none(), "Error reading from file.", 'failure);
                buf = r.unwrap();
                hdr.ver = Some(dddmp_str_dup(&buf));
                continue;
            }

            if matchkeywd(&buf, ".add") {
                hdr.dd_type = DDDMP_ADD;
                continue;
            }

            if matchkeywd(&buf, ".bdd") {
                hdr.dd_type = DDDMP_BDD;
                continue;
            }

            if matchkeywd(&buf, ".mode") {
                let r = fp.scan_str();
                check_goto!(r.is_none(), "Error reading to file.", 'failure);
                buf = r.unwrap();
                hdr.mode = buf.as_bytes()[0] as i32;
                continue;
            }

            if matchkeywd(&buf, ".varinfo") {
                let mut read_me = 0;
                let r = scan_int_into(fp, &mut read_me);
                check_goto!(r == EOF, "Error reading file.", 'failure);
                hdr.varinfo = read_me;
                continue;
            }

            if matchkeywd(&buf, ".dd") {
                let r = fp.scan_str();
                check_goto!(r.is_none(), "Error reading file.", 'failure);
                buf = r.unwrap();
                hdr.dd = Some(dddmp_str_dup(&buf));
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

            if matchkeywd(&buf, ".suppvarnames")
                || (hdr.ver.as_deref() == Some("DDDMP-1.0") && matchkeywd(&buf, ".varnames"))
            {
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

            if matchkeywd(&buf, ".nodes") {
                let retval = fp.fgets(DDDMP_MAXSTRLEN);
                check_goto!(retval.is_none(), "Error on reading nodes.", 'failure);
                break;
            }
        }

        /* END HEADER */
        return Some(hdr);
    }

    /* failure: */
    dddmp_free_header(hdr);
    None
}

/// Port of `DddmpFreeHeader`: frees the header structure (a no-op beyond
/// dropping it).
#[doc(alias = "DddmpFreeHeader")]
pub(crate) fn dddmp_free_header(hdr: DddmpHdr) {
    drop(hdr);
}
