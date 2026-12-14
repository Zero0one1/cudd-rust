//! [`DddmpOps`] for the Rust port: one-to-one with the C adapter in `ops_dddmp.rs`.

use cudd::dddmp::{self as dd, DddmpFile};
use cudd::DdNode;

use crate::imp::DdImpl;
use crate::ops_dddmp::{DddmpOps, HeaderFields, Match, StoreArgs};
use crate::rimpl::RustImpl;

fn var_match(m: &Match) -> dd::DddmpVarMatchType {
    match m {
        Match::Ids => dd::DDDMP_VAR_MATCHIDS,
        Match::PermIds => dd::DDDMP_VAR_MATCHPERMIDS,
        Match::AuxIds(_) => dd::DDDMP_VAR_MATCHAUXIDS,
        Match::Names(_) => dd::DDDMP_VAR_MATCHNAMES,
        Match::ComposeIds(_) => dd::DDDMP_VAR_COMPOSEIDS,
    }
}

fn cnf_store_mode(m: usize) -> dd::DddmpDecompCnfStoreType {
    [dd::DDDMP_CNF_MODE_NODE, dd::DDDMP_CNF_MODE_MAXTERM, dd::DDDMP_CNF_MODE_BEST][m]
}

impl RustImpl {
    fn r_store(&mut self, add: bool, roots: &[DdNode], args: &StoreArgs) -> (i32, Vec<u8>) {
        let mut out: Vec<u8> = Vec::new();
        let mut names: Option<Vec<Option<String>>> = args.varnames.as_ref().map(|v| v.iter().cloned().map(Some).collect());
        let aux = args.auxids.as_deref();
        let mode = if args.binary { dd::DDDMP_MODE_BINARY } else { dd::DDDMP_MODE_TEXT };
        let m = self.dd.get_mut();
        let w: &mut dyn std::io::Write = &mut out;
        let r = match (add, args.array) {
            (false, false) => dd::cudd_bdd_store(m, None, roots[0], names.as_deref_mut(), aux, mode, dd::DDDMP_VARIDS, None, Some(w)),
            (false, true) => dd::cudd_bdd_array_store(
                m,
                None,
                roots.len() as i32,
                roots,
                None,
                names.as_deref_mut(),
                aux,
                mode,
                dd::DDDMP_VARIDS,
                None,
                Some(w),
            ),
            (true, false) => dd::cudd_add_store(m, None, roots[0], names.as_deref_mut(), aux, mode, dd::DDDMP_VARIDS, None, Some(w)),
            (true, true) => dd::cudd_add_array_store(
                m,
                None,
                roots.len() as i32,
                roots,
                None,
                names.as_deref_mut(),
                aux,
                mode,
                dd::DDDMP_VARIDS,
                None,
                Some(w),
            ),
        };
        (r, out)
    }

    fn r_load(&mut self, add: bool, data: &[u8], m: &Match, array: bool) -> Option<Vec<DdNode>> {
        let mut file = DddmpFile::from_bytes(data.to_vec());
        let names: Option<Vec<Option<String>>> = match m {
            Match::Names(v) => Some(v.iter().cloned().map(Some).collect()),
            _ => None,
        };
        let (aux, comp) = match m {
            Match::AuxIds(a) => (Some(a.as_slice()), None),
            Match::ComposeIds(c) => (None, Some(c.as_slice())),
            _ => (None, None),
        };
        let vm = var_match(m);
        let mgr = self.dd.get_mut();
        let out = if array {
            let (n, roots) = if add {
                dd::cudd_add_array_load(mgr, dd::DDDMP_ROOT_MATCHLIST, None, vm, names.as_deref(), aux, comp, dd::DDDMP_MODE_DEFAULT, None, Some(&mut file))
            } else {
                dd::cudd_bdd_array_load(mgr, dd::DDDMP_ROOT_MATCHLIST, None, vm, names.as_deref(), aux, comp, dd::DDDMP_MODE_DEFAULT, None, Some(&mut file))
            };
            if n <= 0 {
                None
            } else {
                roots.map(|v| v.into_iter().take(n as usize).collect())
            }
        } else {
            let p = if add {
                dd::cudd_add_load(mgr, vm, names.as_deref(), aux, comp, dd::DDDMP_MODE_DEFAULT, None, Some(&mut file))
            } else {
                dd::cudd_bdd_load(mgr, vm, names.as_deref(), aux, comp, dd::DDDMP_MODE_DEFAULT, None, Some(&mut file))
            };
            p.map(|h| vec![h])
        };
        let n = self.read_size();
        if n != self.nvars() {
            self.set_n(n);
        }
        out
    }
}

impl DddmpOps for RustImpl {
    fn bdd_store(&mut self, roots: &[DdNode], args: &StoreArgs) -> (i32, Vec<u8>) {
        self.r_store(false, roots, args)
    }
    fn bdd_load(&mut self, data: &[u8], m: &Match, array: bool) -> Option<Vec<DdNode>> {
        self.r_load(false, data, m, array)
    }
    fn add_store(&mut self, roots: &[DdNode], args: &StoreArgs) -> (i32, Vec<u8>) {
        self.r_store(true, roots, args)
    }
    fn add_load(&mut self, data: &[u8], m: &Match, array: bool) -> Option<Vec<DdNode>> {
        self.r_load(true, data, m, array)
    }
    fn header_load(&mut self, data: &[u8]) -> Option<HeaderFields> {
        let mut file = DddmpFile::from_bytes(data.to_vec());
        let h = dd::cudd_header_load(None, Some(&mut file))?;
        let ids = h.var_ids.unwrap_or_default().into_iter().map(|i| i as usize).collect();
        Some((h.dd_type as i32, h.n_vars as usize, h.nsuppvars as usize, ids, h.n_roots as usize))
    }
    fn store_cnf(&mut self, f: DdNode, mode: usize, bdd_ids: &[i32], cnf_ids: &[i32], id_initial: i32) -> (i32, i32, i32, Vec<u8>) {
        let mut out: Vec<u8> = Vec::new();
        let w: &mut dyn std::io::Write = &mut out;
        let (r, cl, nv) = dd::cudd_bdd_store_cnf(
            self.dd.get_mut(),
            f,
            cnf_store_mode(mode),
            0,
            None,
            Some(bdd_ids),
            None,
            Some(cnf_ids),
            id_initial,
            -1,
            -1,
            None,
            Some(w),
        );
        (r, cl, nv, out)
    }
    fn load_cnf(&mut self, data: &[u8], mode: usize) -> (i32, Option<Vec<DdNode>>, i32) {
        let mut file = DddmpFile::from_bytes(data.to_vec());
        let (r, roots, nr) =
            dd::cudd_bdd_load_cnf(self.dd.get_mut(), dd::DDDMP_VAR_MATCHIDS, None, None, None, mode as i32, None, Some(&mut file));
        let n = self.read_size();
        self.set_n(n);
        (r, roots, nr)
    }
    fn read_size(&self) -> usize {
        self.m().read_size() as usize
    }
}
