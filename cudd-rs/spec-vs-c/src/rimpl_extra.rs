//! [`ExtraOps`] for the Rust port: one-to-one with the C adapter in `ops_extra.rs`.

use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

use cudd::cudd::api::{print_grouped_order, std_post_reord_hook, std_pre_reord_hook};
use cudd::cudd::read::CFile;
use cudd::dddmp::{self as dd, DddmpFile};
use cudd::DdNode;

use crate::imp::DdImpl;
use crate::ops_extra::{scratch_file, CnfHeader, ExtraOps, MiscFormat, ReadResult};
use crate::rimpl::RustImpl;

/// A `Write` sink shared with the test (the manager owns its stdout as a `Box`).
#[derive(Clone, Default)]
struct SharedBuf(Rc<RefCell<Vec<u8>>>);

impl Write for SharedBuf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn strs(v: Option<&[String]>) -> Option<Vec<&str>> {
    v.map(|v| v.iter().map(|s| s.as_str()).collect())
}

fn opt_strings(v: Option<&[String]>) -> Option<Vec<Option<String>>> {
    v.map(|v| v.iter().cloned().map(Some).collect())
}

fn cnf_store_mode(m: usize) -> dd::DddmpDecompCnfStoreType {
    [dd::DDDMP_CNF_MODE_NODE, dd::DDDMP_CNF_MODE_MAXTERM, dd::DDDMP_CNF_MODE_BEST][m]
}

impl RustImpl {
    fn r_add_read(&mut self, data: &[u8], b: [i32; 4], harwell: bool) -> ReadResult<DdNode> {
        let mut src: &[u8] = data;
        let mut fp = CFile::new(&mut src);
        let mut e = self.bdd_one();
        let (mut x, mut y, mut xn, mut yn) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (mut nx, mut ny, mut m, mut n) = (0, 0, -1, -1);
        let dd = self.dd.get_mut();
        let ret = if harwell {
            dd.add_harwell(&mut fp, &mut e, &mut x, &mut y, &mut xn, &mut yn, &mut nx, &mut ny, &mut m, &mut n, b[0], b[1], b[2], b[3], 0)
        } else {
            dd.add_read(&mut fp, &mut e, &mut x, &mut y, &mut xn, &mut yn, &mut nx, &mut ny, &mut m, &mut n, b[0], b[1], b[2], b[3])
        };
        let (kx, ky) = (nx.max(0) as usize, ny.max(0) as usize);
        x.truncate(kx);
        xn.truncate(kx);
        y.truncate(ky);
        yn.truncate(ky);
        self.after_new_vars();
        ReadResult { ret, e: (ret == 1).then_some(e), dims: (nx, ny, m, n), x, y, xn, yn }
    }

    fn after_new_vars(&mut self) {
        let n = self.m().read_size() as usize;
        self.set_n(n);
    }
}

impl ExtraOps for RustImpl {
    fn capture_stdout<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> (R, String) {
        let buf = SharedBuf::default();
        let old = self.dd.get_mut().set_stdout(Box::new(buf.clone()));
        let r = f(self);
        self.dd.get_mut().set_stdout(old);
        let text = String::from_utf8_lossy(&buf.0.borrow()).into_owned();
        (r, text)
    }
    fn add_read(&mut self, data: &[u8], b: [i32; 4]) -> ReadResult<DdNode> {
        self.r_add_read(data, b, false)
    }
    fn add_harwell(&mut self, data: &[u8], b: [i32; 4]) -> ReadResult<DdNode> {
        self.r_add_read(data, b, true)
    }
    fn bdd_read(&mut self, data: &[u8], b: [i32; 4]) -> ReadResult<DdNode> {
        let mut src: &[u8] = data;
        let mut fp = CFile::new(&mut src);
        let mut e = self.bdd_one();
        let (mut x, mut y) = (Vec::new(), Vec::new());
        let (mut nx, mut ny, mut m, mut n) = (0, 0, -1, -1);
        let ret = self.dd.get_mut().bdd_read(&mut fp, &mut e, &mut x, &mut y, &mut nx, &mut ny, &mut m, &mut n, b[0], b[1], b[2], b[3]);
        x.truncate(nx.max(0) as usize);
        y.truncate(ny.max(0) as usize);
        self.after_new_vars();
        ReadResult { ret, e: (ret == 1).then_some(e), dims: (nx, ny, m, n), x, y, xn: Vec::new(), yn: Vec::new() }
    }
    fn dump_da_vinci(&mut self, fs: &[DdNode], inames: Option<&[String]>, onames: Option<&[String]>) -> (i32, String) {
        let mut out: Vec<u8> = Vec::new();
        let (i, o) = (strs(inames), strs(onames));
        let r = self.dd.get_mut().dump_da_vinci(fs.len() as i32, fs, i.as_deref(), o.as_deref(), &mut out);
        (r, String::from_utf8_lossy(&out).into_owned())
    }
    fn zdd_print_cover(&mut self, z: DdNode) -> (i32, String) {
        self.capture_stdout(|d| d.dd.get_mut().zdd_print_cover(z))
    }
    fn enable_reordering_reporting(&mut self) -> i32 {
        self.dd.get_mut().enable_reordering_reporting()
    }
    fn disable_reordering_reporting(&mut self) -> i32 {
        self.dd.get_mut().disable_reordering_reporting()
    }
    fn reordering_reporting(&mut self) -> i32 {
        self.dd.get_mut().reordering_reporting()
    }
    fn std_pre_reord_hook(&mut self, kind: &str, method: usize) -> i32 {
        std_pre_reord_hook(self.dd.get_mut(), kind, method)
    }
    fn std_post_reord_hook(&mut self, kind: &str) -> i32 {
        std_post_reord_hook(self.dd.get_mut(), kind, 0)
    }
    fn print_grouped_order(&mut self) -> (i32, String) {
        self.capture_stdout(|d| print_grouped_order(d.dd.get_mut(), "BDD", 0))
    }
    fn read_node_count(&mut self) -> i64 {
        self.dd.get_mut().read_node_count()
    }
    fn zdd_read_node_count(&mut self) -> i64 {
        self.dd.get_mut().zdd_read_node_count()
    }
    fn store_misc(&mut self, fmt: MiscFormat, array: bool, fs: &[DdNode], inames: Option<&[String]>, onames: Option<&[String]>) -> (i32, String) {
        let mut out: Vec<u8> = Vec::new();
        let (i, o) = (opt_strings(inames), opt_strings(onames));
        let (i, o) = (i.as_deref(), o.as_deref());
        let m = self.dd.get_mut();
        let k = fs.len() as i32;
        let w: &mut dyn Write = &mut out;
        let r = match (fmt, array) {
            (MiscFormat::Prefix, false) => dd::cudd_bdd_store_prefix(m, 1, fs[0], i, o, None, None, Some(w)),
            (MiscFormat::Prefix, true) => dd::cudd_bdd_array_store_prefix(m, k, fs, i, o, None, None, Some(w)),
            (MiscFormat::Blif, false) => dd::cudd_bdd_store_blif(m, 1, fs[0], i, o, None, None, Some(w)),
            (MiscFormat::Blif, true) => dd::cudd_bdd_array_store_blif(m, k, fs, i, o, None, None, Some(w)),
            (MiscFormat::Smv, false) => dd::cudd_bdd_store_smv(m, 1, fs[0], i, o, None, None, Some(w)),
            (MiscFormat::Smv, true) => dd::cudd_bdd_array_store_smv(m, k, fs, i, o, None, None, Some(w)),
        };
        (r, String::from_utf8_lossy(&out).into_owned())
    }
    fn convert(&mut self, data: &[u8], to_binary: bool) -> (i32, Vec<u8>) {
        let (pin, pout) = (scratch_file("rust-in"), scratch_file("rust-out"));
        std::fs::write(&pin, data).expect("write the input file");
        let (sin, sout) = (pin.to_str().expect("UTF-8 path"), pout.to_str().expect("UTF-8 path"));
        let r = if to_binary { dd::text2_bin(sin, sout) } else { dd::bin2_text(sin, sout) };
        (r, std::fs::read(&pout).unwrap_or_default())
    }
    fn array_store_cnf(&mut self, fs: &[DdNode], mode: usize, bdd_ids: &[i32], cnf_ids: &[i32], id_initial: i32) -> (i32, Vec<u8>) {
        let mut out: Vec<u8> = Vec::new();
        let w: &mut dyn Write = &mut out;
        let (r, _, _) = dd::cudd_bdd_array_store_cnf(
            self.dd.get_mut(),
            fs,
            fs.len() as i32,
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
        (r, out)
    }
    fn array_load_cnf(&mut self, data: &[u8], mode: usize) -> (i32, Option<Vec<DdNode>>, i32) {
        let mut file = DddmpFile::from_bytes(data.to_vec());
        let (r, roots, nr) = dd::cudd_bdd_array_load_cnf(
            self.dd.get_mut(),
            dd::DDDMP_ROOT_MATCHLIST,
            None,
            dd::DDDMP_VAR_MATCHIDS,
            None,
            None,
            None,
            mode as i32,
            None,
            Some(&mut file),
        );
        self.after_new_vars();
        (r, roots, nr)
    }
    fn header_load_cnf(&mut self, data: &[u8]) -> Option<CnfHeader> {
        let mut file = DddmpFile::from_bytes(data.to_vec());
        let h = dd::cudd_header_load_cnf(None, Some(&mut file))?;
        let ids = h.var_ids.unwrap_or_default().into_iter().map(|i| i as usize).collect();
        Some((h.n_vars as usize, h.nsuppvars as usize, ids, h.n_roots as usize))
    }
}
