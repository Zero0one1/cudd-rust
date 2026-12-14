//! [`IoOps`] for the Rust port: one-to-one with the C adapter in `ops_io.rs`.

use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

use cudd::{DdManager, DdNode};

use crate::ops_io::{Dump, IoOps};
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

impl RustImpl {
    /// Runs `f` with the manager's stdout redirected to a buffer.
    fn r_capture(&mut self, f: impl FnOnce(&mut DdManager) -> i32) -> (i32, String) {
        let buf = SharedBuf::default();
        let dd = self.dd.get_mut();
        let old = dd.set_stdout(Box::new(buf.clone()));
        let r = f(dd);
        dd.set_stdout(old);
        let text = String::from_utf8_lossy(&buf.0.borrow()).into_owned();
        (r, text)
    }
    fn r_dump(&mut self, zdd: bool, which: Dump, fs: &[DdNode], inames: Option<&[String]>, onames: Option<&[String]>) -> (i32, String) {
        let mut out: Vec<u8> = Vec::new();
        let (i, o) = (strs(inames), strs(onames));
        let (i, o) = (i.as_deref(), o.as_deref());
        let dd = self.dd.get_mut();
        let n = fs.len() as i32;
        let r = match (zdd, which) {
            (true, _) => dd.zdd_dump_dot(n, fs, i, o, &mut out),
            (false, Dump::Dot) => dd.dump_dot(n, fs, i, o, &mut out),
            (false, Dump::Blif) => dd.dump_blif(n, fs, i, o, None, &mut out, 0),
            (false, Dump::BlifBody) => dd.dump_blif_body(n, fs, i, o, &mut out, 0),
            (false, Dump::DDcal) => dd.dump_ddcal(n, fs, i, o, &mut out),
            (false, Dump::FactoredForm) => dd.dump_factored_form(n, fs, i, o, &mut out),
        };
        (r, String::from_utf8_lossy(&out).into_owned())
    }
}

impl IoOps for RustImpl {
    fn print_minterm(&mut self, f: DdNode) -> (i32, String) {
        self.r_capture(|dd| dd.print_minterm(f))
    }
    fn print_minterm_add(&mut self, f: DdNode) -> (i32, String) {
        self.r_capture(|dd| dd.print_minterm(f))
    }
    fn print_cover(&mut self, l: DdNode, u: DdNode) -> (i32, String) {
        self.r_capture(|dd| dd.bdd_print_cover(l, u))
    }
    fn print_debug(&mut self, f: DdNode, n: i32, pr: i32) -> (i32, String) {
        self.r_capture(|dd| dd.print_debug(Some(f), n, pr))
    }
    fn print_debug_add(&mut self, f: DdNode, n: i32, pr: i32) -> (i32, String) {
        self.r_capture(|dd| dd.print_debug(Some(f), n, pr))
    }
    fn zdd_print_minterm(&mut self, z: DdNode) -> (i32, String) {
        self.r_capture(|dd| dd.zdd_print_minterm(z))
    }
    fn print_two_literal_clauses(&mut self, f: DdNode) -> (i32, String) {
        self.r_capture(|dd| dd.print_two_literal_clauses(f, None, None))
    }
    fn dump(&mut self, which: Dump, fs: &[DdNode], inames: Option<&[String]>, onames: Option<&[String]>) -> (i32, String) {
        self.r_dump(false, which, fs, inames, onames)
    }
    fn dump_dot_add(&mut self, fs: &[DdNode], inames: Option<&[String]>, onames: Option<&[String]>) -> (i32, String) {
        self.r_dump(false, Dump::Dot, fs, inames, onames)
    }
    fn zdd_dump_dot(&mut self, fs: &[DdNode], inames: Option<&[String]>, onames: Option<&[String]>) -> (i32, String) {
        self.r_dump(true, Dump::Dot, fs, inames, onames)
    }
    fn factored_form_string(&mut self, f: DdNode, inames: Option<&[String]>) -> Option<String> {
        let i = strs(inames);
        self.dd.get_mut().factored_form_string(f, i.as_deref())
    }
}
