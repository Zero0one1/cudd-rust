//! The dddmp package: storing and loading BDDs and ADDs (text and binary), variable
//! matching on load, the header, and CNF store/load (`D-n` entries of `AMBIGUITIES.md`).
//!
//! The documentation of dddmp is the doc comments of `src_c/dddmp/*.c` (the HTML and text
//! manuals in `src_c/dddmp/doc` are generated from them; `dddmpDoc.txt` is corrupted).
//! The central claim is the store -> load identity: "this is useful, for example, when
//! swapping DDs to file and restoring them later from file, after possible variable
//! reordering activations" (src_c/dddmp/dddmpLoad.c:146-148).

use crate::tt::Tt;

/// `DDDMP_VAR_MATCHIDS` load of a stored function: the same function, by variable index,
/// whatever the variable orders of the storing and the reading manager.
///
/// > "varMatchMode=DDDMP_VAR_MATCHIDS allows the loading of a DD keeping variable IDs
/// > unchanged (regardless of the variable ordering of the reading manager); this is
/// > useful, for example, when swapping DDs to file and restoring them later from file,
/// > after possible variable reordering activations." (src_c/dddmp/dddmpLoad.c:144-148);
/// > "Dumping is either in text or binary form." (src_c/dddmp/dddmpStoreBdd.c:115-116)
///
/// Applies to `Dddmp_cuddBddStore`/`Dddmp_cuddBddLoad`, the array versions (every root in
/// order, `nRoots` roots), and the ADD versions (`D-2`: text mode).
pub fn load_match_ids<T: Clone>(f: &T) -> T {
    f.clone()
}

/// Renames variables: `map[i]` is the reading-manager index of the variable stored with
/// index `i` (`None`: `i` is not in the support, unconstrained).
pub fn rename(f: &Tt, map: &[Option<usize>]) -> Option<Tt> {
    let n = f.n();
    let sup = f.support();
    let mut used = vec![false; n];
    for i in 0..n {
        if sup >> i & 1 == 1 {
            let j = map.get(i).copied().flatten()?;
            if j >= n || used[j] {
                return None;
            }
            used[j] = true;
        }
    }
    // g(x) = f(y) with y_i = x_{map[i]} for support variables
    Some(Tt::from_fn(n, |m| {
        let mut y = 0u32;
        for i in 0..n {
            if sup >> i & 1 == 1 && m >> map[i].unwrap() & 1 == 1 {
                y |= 1 << i;
            }
        }
        f.get(y)
    }))
}

/// `DDDMP_VAR_MATCHPERMIDS`: a stored variable is matched with the reading manager's
/// variable at the same level.
///
/// > "varMatchMode=DDDMP_VAR_MATCHPERMIDS is used to allow variable match according to the
/// > position in the ordering." (src_c/dddmp/dddmpLoad.c:150-152)
///
/// `store_order` and `load_order` are `order[level] = index` of the two managers.
pub fn load_match_perm_ids(f: &Tt, store_order: &[usize], load_order: &[usize]) -> Option<Tt> {
    let n = f.n();
    let mut map = vec![None; n];
    for (l, &i) in store_order.iter().enumerate() {
        map[i] = load_order.get(l).copied();
    }
    rename(f, &map)
}

/// `DDDMP_VAR_MATCHNAMES` and `DDDMP_VAR_MATCHAUXIDS`: a stored variable is matched with
/// the reading manager's variable that has the same name (resp. auxiliary id).
///
/// > "varMatchMode=DDDMP_VAR_MATCHNAMES requires a non NULL varmatchnames parameter; this
/// > is a vector of strings in one-to-one correspondence with variable IDs of the reading
/// > manager. Variables in the DD file read are matched with manager variables according to
/// > their name (a non NULL varnames parameter was required while storing the DD file).
/// > varMatchMode=DDDMP_VAR_MATCHIDS has a meaning similar to DDDMP_VAR_MATCHNAMES, but
/// > integer auxiliary IDs are used instead of strings; the additional non NULL
/// > varmatchauxids parameter is needed." (src_c/dddmp/dddmpLoad.c:154-165; the second
/// > mode is `DDDMP_VAR_MATCHAUXIDS`, `D-3`)
///
/// `stored[i]` is the key given for index `i` when storing, `reading[j]` the key of the
/// reading manager's index `j`.
pub fn load_match_keys<K: PartialEq>(f: &Tt, stored: &[K], reading: &[K]) -> Option<Tt> {
    let map: Vec<Option<usize>> = stored.iter().map(|k| reading.iter().position(|r| r == k)).collect();
    rename(f, &map)
}

/// `DDDMP_VAR_COMPOSEIDS`: the stored variable with index `i` becomes variable
/// `composeids[i]` (`D-4`: the array is indexed by the stored ids).
///
/// > "varMatchMode=DDDMP_VAR_COMPOSEIDS uses the additional varcomposeids parameter is used
/// > as array of variable ids to be composed with ids stored in file. ... All arrays are
/// > sorted according to IDs." (src_c/dddmp/dddmpLoad.c:167-176)
pub fn load_compose_ids(f: &Tt, composeids: &[usize]) -> Option<Tt> {
    let map: Vec<Option<usize>> = composeids.iter().map(|&j| Some(j)).collect();
    rename(f, &map)
}

/// The header fields a reader must find (`Dddmp_cuddHeaderLoad`, `D-5`).
///
/// > "Reads the header of a dump file representing the argument BDDs. Returns main
/// > information regarding DD type stored in the file, the variable ordering used, the
/// > number of variables, etc." (src_c/dddmp/dddmpLoad.c:369-372); parameters: "OUT:
/// > selects the proper decomp type", "OUT: number of DD variables", "OUT: number of support
/// > variables", "OUT: array of variable ids", "OUT: number of root in the file"
/// > (dddmpLoad.c:385-393)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    /// `ddType`: 0 = `DDDMP_BDD`, 1 = `DDDMP_ADD`.
    pub dd_type: i32,
    /// `nVars`: the number of variables of the storing manager.
    pub n_vars: usize,
    /// `nsuppvars`: the size of the joint support of the roots.
    pub nsuppvars: usize,
    /// `varIds`: the support indices, increasing (`D-5`).
    pub var_ids: Vec<usize>,
    /// `nRoots`.
    pub n_roots: usize,
}

/// The header of a file holding `roots` (functions over `n_vars` variables).
pub fn header(dd_type: i32, n_vars: usize, supports: &[u32]) -> Header {
    let sup = supports.iter().fold(0u32, |a, &s| a | s);
    let var_ids: Vec<usize> = (0..n_vars).filter(|&i| sup >> i & 1 == 1).collect();
    Header { dd_type, n_vars, nsuppvars: var_ids.len(), var_ids, n_roots: supports.len() }
}

/// A CNF in DIMACS form: the clauses (literals are non-zero integers).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cnf {
    /// Values of the `p cnf <vars> <clauses>` line.
    pub header: Option<(usize, usize)>,
    /// The clauses.
    pub clauses: Vec<Vec<i32>>,
}

/// Parses DIMACS text: `c` comment lines, a `p cnf V C` line, clauses terminated by `0`.
pub fn parse_dimacs(text: &str) -> Option<Cnf> {
    let mut cnf = Cnf::default();
    let mut cur: Vec<i32> = Vec::new();
    for l in text.lines() {
        let t = l.trim();
        if t.is_empty() || t.starts_with('c') {
            continue;
        }
        if let Some(r) = t.strip_prefix('p') {
            let v: Vec<&str> = r.split_whitespace().collect();
            if v.len() != 3 || v[0] != "cnf" {
                return None;
            }
            cnf.header = Some((v[1].parse().ok()?, v[2].parse().ok()?));
            continue;
        }
        for tok in t.split_whitespace() {
            let x: i32 = tok.parse().ok()?;
            if x == 0 {
                cnf.clauses.push(std::mem::take(&mut cur));
            } else {
                cur.push(x);
            }
        }
    }
    if !cur.is_empty() {
        return None;
    }
    Some(cnf)
}

/// Satisfiability of `clauses` under a partial assignment (`assign[v]`, 1-based variable
/// ids, 0 = free, 1 = true, -1 = false), by DPLL with unit propagation.
pub fn satisfiable(clauses: &[Vec<i32>], assign: &mut Vec<i8>) -> bool {
    loop {
        let mut unit: Option<i32> = None;
        let mut all_sat = true;
        for c in clauses {
            let mut sat = false;
            let mut free: Option<i32> = None;
            let mut nfree = 0;
            for &l in c {
                let v = assign[l.unsigned_abs() as usize];
                if v == 0 {
                    nfree += 1;
                    free = Some(l);
                } else if (v > 0) == (l > 0) {
                    sat = true;
                    break;
                }
            }
            if sat {
                continue;
            }
            all_sat = false;
            if nfree == 0 {
                return false;
            }
            if nfree == 1 && unit.is_none() {
                unit = free;
            }
        }
        if all_sat {
            return true;
        }
        match unit {
            Some(l) => assign[l.unsigned_abs() as usize] = if l > 0 { 1 } else { -1 },
            None => break,
        }
    }
    // branch on the first free variable of an unsatisfied clause
    let v = clauses
        .iter()
        .flat_map(|c| c.iter())
        .map(|l| l.unsigned_abs() as usize)
        .find(|&v| assign[v] == 0)
        .expect("an unsatisfied clause has a free literal");
    for val in [1i8, -1] {
        let mut a = assign.clone();
        a[v] = val;
        if satisfiable(clauses, &mut a) {
            return true;
        }
    }
    false
}

/// `Dddmp_cuddBddStoreCnf` / `Dddmp_cuddBddArrayStoreCnf`: the stored clauses, with the
/// auxiliary (cut-point) variables existentially quantified, denote the function.
///
/// > "Dumps the argument BDD to file." (src_c/dddmp/dddmpStoreCnf.c:79); "Three methods are
/// > allowed: NodeByNode method: Insert a cut-point for each BDD node (but the terminal
/// > nodes); MaxtermByMaxterm method: Insert no cut-points, i.e. the off-set of trhe
/// > function is stored; Best method: Tradeoff between the previous two methods."
/// > (dddmpStoreCnf.c:136-144); `bddIds`: "array of converted var IDs", `cnfIds`: "array
/// > of converted var IDs", `idInitial`: "starting id for cutting variables"
/// > (dddmpStoreCnf.c:189-193); "OUT: number of clause stored", "OUT: number of new
/// > variable created" (dddmpStoreCnf.c:196-197)
///
/// `cnf_of[i]` is the CNF id given for BDD index `i`; every other variable of the CNF is
/// auxiliary. Relation: for every assignment `x`, `f(x) = ∃aux. CNF(x, aux)` (`D-6`).
pub fn cnf_denotes(f: &Tt, cnf: &Cnf, cnf_of: &[i32]) -> bool {
    let n = f.n();
    let maxv = cnf.clauses.iter().flatten().map(|l| l.unsigned_abs() as usize).max().unwrap_or(0).max(cnf_of.iter().map(|&c| c as usize).max().unwrap_or(0));
    (0..f.size()).all(|m| {
        let mut a = vec![0i8; maxv + 1];
        for i in 0..n {
            a[cnf_of[i] as usize] = if m >> i & 1 == 1 { 1 } else { -1 };
        }
        satisfiable(&cnf.clauses, &mut a) == f.get(m)
    })
}

/// The counts reported by the CNF store: `clauseN` equals the number of clauses written,
/// and the `p cnf` line (when present) agrees with the clauses.
pub fn cnf_counts_ok(cnf: &Cnf, clause_n: i32) -> bool {
    let nv = cnf.clauses.iter().flatten().map(|l| l.unsigned_abs() as usize).max().unwrap_or(0);
    clause_n as usize == cnf.clauses.len() && cnf.header.is_none_or(|(v, c)| c == cnf.clauses.len() && v >= nv)
}

/// `Dddmp_cuddBddLoadCnf(mode)`: what is returned.
///
/// > "The results is returned in different formats depending on the mode selection: IFF
/// > mode == 0 Return the Clauses without Conjunction; IFF mode == 1 Return the sets of BDDs
/// > without Quantification; IFF mode == 2 Return the sets of BDDs AFTER Existential
/// > Quantification" (src_c/dddmp/dddmpLoadCnf.c:79-85)
///
/// For a file written by `Dddmp_cuddBddStoreCnf(f)`: mode 2 returns `f`; mode 1 returns
/// one BDD whose existential abstraction over the auxiliary variables is `f`; mode 0
/// returns the clauses as BDDs, whose conjunction is that BDD (`D-7`). The model only
/// fixes the mode-2 result and the mode-1/mode-0 relations, over the variables 0..n of `f`
/// after abstracting every other variable.
pub fn load_cnf_mode2(f: &Tt) -> Tt {
    f.clone()
}
