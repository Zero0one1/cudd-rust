//! Function to read a matrix in Harwell format (port of `cuddHarwell.c`).

use std::io::Write;

use super::add_apply::DdAop;
use super::cudd_h::CuddErrorType;
use super::cudd_int::*;
use super::read::{CFile, EOF};

/// `%s` of a NUL-terminated C char array.
fn c_str(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

/// `ALLOC`/`REALLOC` of a variable array to `len` entries (`NULL` when
/// `len == 0` and the array is freshly allocated).
fn alloc_vars(v: &mut Vec<DdNode>, fresh: bool, len: usize) {
    if fresh {
        v.clear();
    }
    v.resize(len, DdNode::NULL);
}

impl DdManager {
    /// Port of `Cudd_addHarwell`: reads in a matrix in the format of the
    /// Harwell-Boeing benchmark suite.
    ///
    /// The variables are ordered as follows: x\[0\] y\[0\] x\[1\] y\[1\] ...
    /// 0 is the most significant bit. On input, nx and ny hold the numbers
    /// of row and column variables already in existence. On output, nx and
    /// ny hold the numbers of row and column variables actually used by the
    /// matrix. m and n are set to the numbers of rows and columns of the
    /// matrix. Their values on input are immaterial. The ADD for the sparse
    /// matrix is returned in `e`, and its reference count is > 0.
    ///
    /// Returns 1 on success; 0 otherwise.
    #[doc(alias = "Cudd_addHarwell")]
    #[allow(clippy::too_many_arguments)]
    pub fn add_harwell(
        &mut self,
        fp: &mut CFile<'_>,
        e: &mut DdNode,
        x: &mut Vec<DdNode>,
        y: &mut Vec<DdNode>,
        xn: &mut Vec<DdNode>,
        yn_: &mut Vec<DdNode>,
        nx: &mut i32,
        ny: &mut i32,
        m: &mut i32,
        n: &mut i32,
        bx: i32,
        sx: i32,
        by: i32,
        sy: i32,
        pr: i32,
    ) -> i32 {
        if *nx < 0 || *ny < 0 {
            return 0;
        }

        let one = self.dd_one();
        let zero = self.dd_zero();

        /* Read the header */
        let (err, vals) = fp.scanf("%72c %8c");
        if err == EOF {
            return 0;
        } else if err != 2 {
            return 0;
        }
        let title = c_str(vals[0].bytes());
        let key = c_str(vals[1].bytes());

        let (err, vals) = fp.scanf("%d %d %d %d %d");
        if err == EOF {
            return 0;
        } else if err != 5 {
            return 0;
        }
        let _totcrd = vals[0].int();
        let _ptrcrd = vals[1].int();
        let _indcrd = vals[2].int();
        let _valcrd = vals[3].int();
        let rhscrd = vals[4].int();

        let (err, vals) = fp.scanf("%3s %d %d %d %d");
        if err == EOF {
            return 0;
        } else if err != 5 {
            return 0;
        }
        let mxtype: Vec<u8> = vals[0].bytes().to_vec();
        let nrow = vals[1].int();
        let ncol = vals[2].int();
        let nnzero = vals[3].int();
        let neltvl = vals[4].int();

        /* Skip FORTRAN formats */
        let (err, _) = if rhscrd == 0 {
            fp.scanf("%*s %*s %*s \n")
        } else {
            fp.scanf("%*s %*s %*s %*s \n")
        };
        if err == EOF {
            return 0;
        } else if err != 0 {
            return 0;
        }

        /* Print out some stuff if requested to be verbose */
        let mxtype_s = c_str(&mxtype);
        if pr > 0 {
            let _ = writeln!(
                self.out,
                "{}: type {}, {} rows, {} columns, {} entries",
                key, mxtype_s, nrow, ncol, nnzero
            );
            if pr > 1 {
                let _ = writeln!(self.out, "{}", title);
            }
        }

        /* Check matrix type */
        let mt = |k: usize| mxtype.get(k).copied().unwrap_or(0);
        if mt(0) != b'R' || mt(1) != b'U' || mt(2) != b'A' {
            let _ = writeln!(self.err, "{}: Illegal matrix type: {}", key, mxtype_s);
            return 0;
        }
        if neltvl != 0 {
            return 0;
        }

        /* Read optional 5-th line */
        let nrhs;
        if rhscrd != 0 {
            let (err, vals) = fp.scanf("%3c %d %d");
            if err == EOF {
                return 0;
            } else if err != 3 {
                return 0;
            }
            let rhstyp = vals[0].bytes().to_vec();
            nrhs = vals[1].int();
            let _nrhsix = vals[2].int();
            if rhstyp[0] != b'F' {
                let _ = writeln!(self.err, "{}: Sparse right-hand side not yet supported", key);
                return 0;
            }
            if pr > 0 {
                let _ = writeln!(self.out, "{} right-hand side(s)", nrhs);
            }
        } else {
            nrhs = 0;
        }

        /* Compute the number of variables */

        /* row and column numbers start from 0 */
        let mut u = nrow - 1;
        let mut i = 0;
        while u > 0 {
            u >>= 1;
            i += 1;
        }
        let lnx = i;
        let mut v = if nrhs == 0 { ncol - 1 } else { 2 * (std::cmp::max(ncol, nrhs) - 1) };
        let mut i = 0;
        while v > 0 {
            v >>= 1;
            i += 1;
        }
        let lny = i;

        /* Allocate or reallocate arrays for variables as needed */
        if *nx == 0 {
            alloc_vars(x, true, lnx as usize);
            alloc_vars(xn, true, lnx as usize);
        } else if lnx > *nx {
            alloc_vars(x, false, lnx as usize);
            alloc_vars(xn, false, lnx as usize);
        }

        if *ny == 0 {
            alloc_vars(y, true, lny as usize);
            alloc_vars(yn_, true, lny as usize);
        } else if lny > *ny {
            alloc_vars(y, false, lny as usize);
            alloc_vars(yn_, false, lny as usize);
        }

        /* Create new variables as needed */
        let mut i = *nx;
        let mut nv = bx + (*nx) * sx;
        while i < lnx {
            if !self.read_make_var(nv, one, zero, &mut x[i as usize]) {
                return 0;
            }
            if !self.read_make_var(nv, zero, one, &mut xn[i as usize]) {
                return 0;
            }
            i += 1;
            nv += sx;
        }
        let mut i = *ny;
        let mut nv = by + (*ny) * sy;
        while i < lny {
            if !self.read_make_var(nv, one, zero, &mut y[i as usize]) {
                return 0;
            }
            if !self.read_make_var(nv, zero, one, &mut yn_[i as usize]) {
                return 0;
            }
            i += 1;
            nv += sy;
        }

        /* Update matrix parameters */
        *nx = lnx;
        *ny = lny;
        *m = nrow;
        if nrhs == 0 {
            *n = ncol;
        } else {
            /* C shifts by -1 when lny == 0 (one column, one right-hand
            ** side); x86 masks the shift count to 31. */
            *n = 1i32.wrapping_shl((lny - 1) as u32).wrapping_add(nrhs);
        }

        /* Read structure data */
        /* C fails with CUDD_MEMORY_OUT when an ALLOC fails; an infallible
        ** allocation would abort on a huge ncol or nnzero. */
        let alloc = |n: i32| -> Option<Vec<i32>> {
            let mut v = Vec::new();
            v.try_reserve_exact(n.max(0) as usize).ok()?;
            v.resize(n.max(0) as usize, 0);
            Some(v)
        };
        let (Some(mut colptr), Some(mut rowind)) = (alloc(ncol.saturating_add(1)), alloc(nnzero)) else {
            super::api::mm_alloc_failed((ncol.max(nnzero).max(0) as usize).saturating_mul(4));
            self.error_code = CuddErrorType::MemoryOut;
            return 0;
        };

        for slot in colptr.iter_mut() {
            let (err, vals) = fp.scanf(" %d ");
            if err == EOF {
                return 0;
            } else if err != 1 {
                return 0;
            }
            *slot = vals[0].int() - 1;
        }
        if colptr[0] != 0 {
            let _ = writeln!(self.err, "{}: Unexpected colptr[0] ({})", key, colptr[0]);
            return 0;
        }
        for slot in rowind.iter_mut() {
            let (err, vals) = fp.scanf(" %d ");
            if err == EOF {
                return 0;
            } else if err != 1 {
                return 0;
            }
            *slot = vals[0].int() - 1;
        }

        *e = zero;
        self.cudd_ref(*e);

        for j in 0..ncol {
            let v = j;
            let cubey = match self.harwell_cube(one, v, lny, y, yn_) {
                Some(c) => c,
                None => return 0,
            };
            for i in colptr[j as usize]..colptr[(j + 1) as usize] {
                let u = rowind[i as usize];
                let (err, vals) = fp.scanf(" %lf ");
                if err == EOF || err != 1 {
                    self.recursive_deref(cubey);
                    return 0;
                }
                let val = vals[0].float();
                /* Create new Constant node if necessary */
                let cubex = match self.cudd_unique_const(val) {
                    Some(c) => c,
                    None => {
                        self.recursive_deref(cubey);
                        return 0;
                    }
                };
                if !self.harwell_add_entry(e, cubey, cubex, u, lnx, x, xn) {
                    return 0;
                }
            }
            self.recursive_deref(cubey);
        }

        /* Read right-hand sides */
        for j in 0..nrhs {
            let v = j.wrapping_add(1i32.wrapping_shl((lny - 1) as u32));
            let cubey = match self.harwell_cube(one, v, lny, y, yn_) {
                Some(c) => c,
                None => return 0,
            };
            for i in 0..nrow {
                let u = i;
                let (err, vals) = fp.scanf(" %lf ");
                if err == EOF || err != 1 {
                    self.recursive_deref(cubey);
                    return 0;
                }
                let val = vals[0].float();
                /* Create new Constant node if necessary */
                if val == 0.0 {
                    continue;
                }
                let cubex = match self.cudd_unique_const(val) {
                    Some(c) => c,
                    None => {
                        self.recursive_deref(cubey);
                        return 0;
                    }
                };
                if !self.harwell_add_entry(e, cubey, cubex, u, lnx, x, xn) {
                    return 0;
                }
            }
            self.recursive_deref(cubey);
        }

        1
    }

    /// The `cubey` loop of `Cudd_addHarwell`: starting from `one` (which it
    /// references), multiplies in `ly[nv]` or `lyn[nv]` for each bit of `v`
    /// (LSB first, `nv` from `lny - 1` down to 0). Returns the referenced
    /// cube, or `None` after releasing it on failure.
    fn harwell_cube(&mut self, one: DdNode, v: i32, lny: i32, ly: &[DdNode], lyn: &[DdNode]) -> Option<DdNode> {
        let mut v = v;
        let mut cubey = one;
        self.cudd_ref(cubey);
        let mut nv = lny - 1;
        while nv >= 0 {
            let w = if v & 1 != 0 {
                self.add_apply(DdAop::Times, cubey, ly[nv as usize])
            } else {
                self.add_apply(DdAop::Times, cubey, lyn[nv as usize])
            };
            let w = match w {
                Some(w) => w,
                None => {
                    self.recursive_deref(cubey);
                    return None;
                }
            };
            self.cudd_ref(w);
            self.recursive_deref(cubey);
            cubey = w;
            v >>= 1;
            nv -= 1;
        }
        Some(cubey)
    }

    /// The entry-insertion body of the two loops of `Cudd_addHarwell`:
    /// references the constant `cubex`, multiplies in the row literals of
    /// `u`, multiplies by `cubey` and adds the minterm to `*e`. On failure
    /// it releases what the C code releases (including `cubey`) and returns
    /// false.
    #[allow(clippy::too_many_arguments)]
    fn harwell_add_entry(
        &mut self,
        e: &mut DdNode,
        cubey: DdNode,
        cubex: DdNode,
        u: i32,
        lnx: i32,
        lx: &[DdNode],
        lxn: &[DdNode],
    ) -> bool {
        let mut u = u;
        let mut cubex = cubex;
        self.cudd_ref(cubex);
        let mut nv = lnx - 1;
        while nv >= 0 {
            let w = if u & 1 != 0 {
                self.add_apply(DdAop::Times, cubex, lx[nv as usize])
            } else {
                self.add_apply(DdAop::Times, cubex, lxn[nv as usize])
            };
            let w = match w {
                Some(w) => w,
                None => {
                    self.recursive_deref(cubey);
                    self.recursive_deref(cubex);
                    return false;
                }
            };
            self.cudd_ref(w);
            self.recursive_deref(cubex);
            cubex = w;
            u >>= 1;
            nv -= 1;
        }
        let minterm1 = match self.add_apply(DdAop::Times, cubey, cubex) {
            Some(m) => m,
            None => {
                self.recursive_deref(cubey);
                self.recursive_deref(cubex);
                return false;
            }
        };
        self.cudd_ref(minterm1);
        self.recursive_deref(cubex);
        let w = match self.add_apply(DdAop::Plus, *e, minterm1) {
            Some(w) => w,
            None => {
                self.recursive_deref(cubey);
                return false;
            }
        };
        self.cudd_ref(w);
        self.recursive_deref(minterm1);
        let old = *e;
        self.recursive_deref(old);
        *e = w;
        true
    }
}
