//! Utility functions: the part of `cuddUtil.c` assigned to work package
//! G1-bdd that is not in [`super::util`] (which holds the P0-core subset).
//!
//! Ported here: `Cudd_bddPrintCover`, `Cudd_EstimateCofactor` (with
//! `cuddEstimateCofactor` and `cuddUniqueLookup`),
//! `Cudd_EstimateCofactorSimple`, `Cudd_EpdCountMinterm`,
//! `Cudd_LdblCountMinterm`, `Cudd_EpdPrintMinterm`, `Cudd_bddPickOneMinterm`,
//! `Cudd_bddPickArbitraryMinterms`, `Cudd_SubsetWithMaskVars`,
//! `Cudd_FirstPrime`, `Cudd_NextPrime` and their static helpers.
//!
//! Memo tables that C keeps in an `st_table` keyed by node pointer are only
//! looked up and inserted (the final `st_foreach` frees the entries:
//! `ddEpdFree`, `ddLdblFree`), so a `HashMap` gives identical results.
//!
//! C's `long double` (x87 80-bit extended precision on the reference
//! platform) has no Rust equivalent; [`LongDouble`] emulates the format and
//! the operations `Cudd_LdblCountMinterm` needs (exact powers of two,
//! addition, subtraction and scaling by powers of two, rounded to nearest
//! even on a 64-bit significand, with the x87 exponent range and
//! denormals).

use std::collections::HashMap;
use std::io::Write;

use super::cudd_h::*;
use super::cudd_int::*;
use super::util::DdGen;
use crate::epd::*;

/// `LDBL_MIN_EXP` (x87 extended precision).
pub const LDBL_MIN_EXP: i32 = -16381;
/// `LDBL_MAX_EXP` (x87 extended precision).
pub const LDBL_MAX_EXP: i32 = 16384;

/// Exponent of the least significant significand bit of the smallest
/// (denormal) x87 extended value: 2^-16445.
const LD_EMIN: i32 = -16445;
/// Largest exponent of the least significant significand bit of a finite
/// x87 extended value (significand < 2^64, value < 2^16384).
const LD_EMAX: i32 = 16320;

/// A C `long double` (x87 80-bit extended precision) as used by
/// `Cudd_LdblCountMinterm`: the value is `mant * 2^exp`, or +infinity
/// (`HUGE_VALL`). Negative values only occur as the error return
/// `(long double) CUDD_OUT_OF_MEM` ([`LongDouble::OUT_OF_MEM`]); the
/// arithmetic operations are only defined on non-negative values.
///
/// Finite values are kept normalised (bit 63 of `mant` set) unless they are
/// denormal (`exp == -16445`) or zero, exactly like the x87 format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LongDouble {
    mant: u64,
    exp: i32,
    inf: bool,
    neg: bool,
}

impl LongDouble {
    /// `0.0L`.
    pub const ZERO: LongDouble = LongDouble { mant: 0, exp: LD_EMIN, inf: false, neg: false };
    /// `HUGE_VALL` (+infinity).
    pub const HUGE_VALL: LongDouble = LongDouble { mant: 0, exp: 0, inf: true, neg: false };
    /// `(long double) CUDD_OUT_OF_MEM` (-1.0L).
    pub const OUT_OF_MEM: LongDouble = LongDouble { mant: 1 << 63, exp: -63, inf: false, neg: true };

    /// The x87 extended-precision encoding of the value: `(significand,
    /// sign_and_biased_exponent)`, i.e. the 8 low bytes and the 2 high bytes
    /// of the 80-bit representation.
    pub fn to_x87_bits(self) -> (u64, u16) {
        let sign = if self.neg { 0x8000u16 } else { 0 };
        if self.inf {
            return (1 << 63, sign | 0x7fff);
        }
        if self.mant == 0 {
            return (0, sign);
        }
        if self.mant >> 63 == 0 {
            /* Denormal: biased exponent 0, value mant * 2^-16445. */
            debug_assert_eq!(self.exp, LD_EMIN);
            return (self.mant, sign);
        }
        let biased = self.exp + 63 + 16383;
        (self.mant, sign | biased as u16)
    }

    /// Rounds the exact value `v * 2^e` (plus a positive amount below one
    /// unit of `2^e` when `inexact`) to the format, to nearest even.
    fn round(v: u128, e: i32, inexact: bool) -> LongDouble {
        if v == 0 {
            debug_assert!(!inexact);
            return LongDouble::ZERO;
        }
        let len = 128 - v.leading_zeros() as i32;
        let shift = std::cmp::max(len - 64, LD_EMIN - e);
        let (mut kept, mut e2);
        if shift > 0 {
            if shift >= 128 {
                /* Everything is below the rounding point. */
                let half_above = shift > 128 || v < (1u128 << 127) || (v == (1u128 << 127) && !inexact);
                kept = if half_above { 0 } else { 1 };
                e2 = e + shift;
            } else {
                kept = v >> shift;
                let dropped = v & ((1u128 << shift) - 1);
                let half = 1u128 << (shift - 1);
                let up = dropped > half || (dropped == half && (inexact || kept & 1 == 1));
                if up {
                    kept += 1;
                }
                e2 = e + shift;
            }
            if kept == 1u128 << 64 {
                kept >>= 1;
                e2 += 1;
            }
        } else {
            debug_assert!(!inexact);
            /* Exact: normalise to the left as far as the format allows. */
            let s = std::cmp::min(64 - len, e - LD_EMIN);
            kept = v << s;
            e2 = e - s;
        }
        if kept == 0 {
            return LongDouble::ZERO;
        }
        if e2 > LD_EMAX {
            return LongDouble::HUGE_VALL;
        }
        LongDouble { mant: kept as u64, exp: e2, inf: false, neg: false }
    }

    /// `powl(2.0L, k)` for an integer k (exact, or 0 / `HUGE_VALL` when out
    /// of range).
    pub fn pow2(k: i32) -> LongDouble {
        LongDouble::round(1, k, false)
    }

    /// `x * 2^k` (as `x *= 0.5L` or `x *= powl(2.0L, k)`).
    pub fn mul_pow2(self, k: i32) -> LongDouble {
        if self.inf {
            return self;
        }
        LongDouble::round(self.mant as u128, self.exp.saturating_add(k), false)
    }

    /// Aligns `a >= b` (by exponent) in a 128-bit frame: returns
    /// `(A, B, e, inexact)` with `a = A * 2^e` and `b ~ B * 2^e` (B rounded
    /// down; `inexact` if bits were dropped).
    fn align(a: LongDouble, b: LongDouble) -> (u128, u128, i32, bool) {
        let d = a.exp - b.exp;
        debug_assert!(d >= 0);
        let frame = a.exp - 62;
        let big = (a.mant as u128) << 62;
        let k = b.exp - frame; /* = 62 - d */
        if k >= 0 {
            (big, (b.mant as u128) << k, frame, false)
        } else {
            let r = -k;
            if r >= 128 {
                (big, 0, frame, b.mant != 0)
            } else {
                let sm = (b.mant as u128) >> r;
                let lost = (b.mant as u128) & ((1u128 << r) - 1);
                (big, sm, frame, lost != 0)
            }
        }
    }

    /// `x + y` (round to nearest even).
    pub fn add(self, other: LongDouble) -> LongDouble {
        assert!(!self.neg && !other.neg, "LongDouble arithmetic on negative values");
        if self.inf || other.inf {
            return LongDouble::HUGE_VALL;
        }
        if other.mant == 0 {
            return self;
        }
        if self.mant == 0 {
            return other;
        }
        let (a, b) = if self.exp >= other.exp { (self, other) } else { (other, self) };
        let (va, vb, e, inexact) = LongDouble::align(a, b);
        LongDouble::round(va + vb, e, inexact)
    }

    /// `x - y` for `x >= y >= 0` (round to nearest even).
    pub fn sub(self, other: LongDouble) -> LongDouble {
        assert!(!self.neg && !other.neg, "LongDouble arithmetic on negative values");
        if self.inf {
            return self;
        }
        if other.mant == 0 {
            return self;
        }
        assert!(self.exp >= other.exp, "LongDouble::sub supports only x >= y >= 0");
        let (va, vb, e, inexact) = LongDouble::align(self, other);
        if inexact {
            /* The true value lies in (va - vb - 1, va - vb). */
            LongDouble::round(va - vb - 1, e, true)
        } else {
            LongDouble::round(va - vb, e, false)
        }
    }

    /// `x >= y`.
    pub fn ge(self, other: LongDouble) -> bool {
        if self.inf {
            return true;
        }
        if other.inf {
            return false;
        }
        if self.mant == 0 || other.mant == 0 {
            return other.mant == 0;
        }
        let l1 = self.exp + (64 - self.mant.leading_zeros() as i32);
        let l2 = other.exp + (64 - other.mant.leading_zeros() as i32);
        if l1 != l2 {
            return l1 > l2;
        }
        /* Same magnitude: compare aligned significands. */
        let s1 = (self.mant as u128) << (self.exp - std::cmp::min(self.exp, other.exp));
        let s2 = (other.mant as u128) << (other.exp - std::cmp::min(self.exp, other.exp));
        s1 >= s2
    }

    /// True for `HUGE_VALL`.
    pub fn is_inf(self) -> bool {
        self.inf
    }

    /// Conversion to `double` (round to nearest even), as C's
    /// `(double) x`.
    pub fn to_f64(self) -> f64 {
        if self.neg {
            let mut abs = self;
            abs.neg = false;
            return -abs.to_f64();
        }
        if self.inf {
            return f64::INFINITY;
        }
        if self.mant == 0 {
            return 0.0;
        }
        let len = 64 - self.mant.leading_zeros() as i32;
        /* double: 53-bit significand, least significant bit >= 2^-1074. */
        let shift = std::cmp::max(len - 53, -1074 - self.exp);
        let (mut kept, mut e) = (self.mant as u128, self.exp);
        if shift > 0 {
            if shift >= 128 {
                return 0.0;
            }
            let dropped = kept & ((1u128 << shift) - 1);
            let half = 1u128 << (shift - 1);
            kept >>= shift;
            if dropped > half || (dropped == half && kept & 1 == 1) {
                kept += 1;
            }
            e += shift;
        }
        /* kept <= 2^53 and e >= -1074: kept * 2^e is representable (or
        ** overflows to infinity), and every intermediate product below is
        ** between kept and the final value, so all steps are exact. */
        let mut r = kept as f64;
        let mut e = e;
        while e > 0 {
            let step = std::cmp::min(e, 1000);
            r *= 2f64.powi(step);
            e -= step;
        }
        while e < 0 {
            let step = std::cmp::min(-e, 1000);
            r *= 2f64.powi(-step);
            e += step;
        }
        r
    }
}

/// `cuddGetBranches`: children of g, complemented if g is.
#[inline]
fn branches(dd: &DdManager, g: DdNode) -> (DdNode, DdNode) {
    let nd = dd.node(g);
    (nd.t.not_cond(g.is_complement()), nd.e.not_cond(g.is_complement()))
}

impl DdManager {
    /// Port of `Cudd_bddPrintCover`: prints a sum of prime implicants of a
    /// BDD.
    ///
    /// Prints a sum of product cover for an incompletely specified function
    /// given by a lower bound and an upper bound. Each product is a prime
    /// implicant obtained by expanding the product corresponding to a path
    /// from node to the constant one. Uses the package default output file.
    /// Returns 1 if successful; 0 otherwise.
    #[doc(alias = "Cudd_bddPrintCover")]
    pub fn bdd_print_cover(&mut self, l: DdNode, u: DdNode) -> i32 {
        let mut array = vec![0i32; self.read_size() as usize];
        let mut lb = l;
        self.cudd_ref(lb);
        while lb != self.read_logic_zero() {
            let (implicant, _length) = self.largest_cube(lb);
            let implicant = match implicant {
                Some(x) => x,
                None => {
                    self.recursive_deref(lb);
                    return 0;
                }
            };
            self.cudd_ref(implicant);
            let prime = match self.bdd_make_prime(implicant, u) {
                Some(x) => x,
                None => {
                    self.recursive_deref(lb);
                    self.recursive_deref(implicant);
                    return 0;
                }
            };
            self.cudd_ref(prime);
            self.recursive_deref(implicant);
            let tmp = match self.bdd_and(lb, prime.not()) {
                Some(x) => x,
                None => {
                    self.recursive_deref(lb);
                    self.recursive_deref(prime);
                    return 0;
                }
            };
            self.cudd_ref(tmp);
            self.recursive_deref(lb);
            lb = tmp;
            let result = self.bdd_to_cube_array(prime, &mut array);
            if result == 0 {
                self.recursive_deref(lb);
                self.recursive_deref(prime);
                return 0;
            }
            let mut line = String::with_capacity(self.size as usize + 3);
            for &a in array[..self.size as usize].iter() {
                line.push(match a {
                    0 => '0',
                    1 => '1',
                    2 => '-',
                    _ => '?',
                });
            }
            let _ = writeln!(self.out, "{} 1", line);
            self.recursive_deref(prime);
        }
        let _ = writeln!(self.out);
        self.recursive_deref(lb);
        1
    }

    /// Port of `Cudd_EstimateCofactor`: estimates the number of nodes in a
    /// cofactor of a DD.
    ///
    /// This function uses a refinement of the algorithm of Cabodi et al.
    /// (ICCAD96). The refinement allows the procedure to account for part of
    /// the recombination that may occur in the part of the cofactor above
    /// the cofactoring variable. This procedure does not create any new
    /// node. Returns an estimate of the number of nodes in a cofactor of the
    /// graph rooted at f with respect to the variable whose index is i
    /// (phase 1: positive; 0: negative).
    #[doc(alias = "Cudd_EstimateCofactor")]
    pub fn estimate_cofactor(&mut self, f: DdNode, i: i32, phase: i32) -> i32 {
        let mut table: HashMap<DdNode, DdNode> = HashMap::new();
        let mut ptr = DdNode::NULL;
        let val = self.cudd_estimate_cofactor(&mut table, f.regular(), i, phase, &mut ptr);
        self.dd_clear_flag(f.regular());
        if val == CUDD_OUT_OF_MEM {
            self.error_code = CuddErrorType::MemoryOut;
        }
        val
    }

    /// Port of `Cudd_EstimateCofactorSimple`: estimates the number of nodes
    /// in a cofactor of a DD.
    ///
    /// Returns an estimate of the number of nodes in the positive cofactor
    /// of the graph rooted at node with respect to the variable whose index
    /// is i. This procedure implements with minor changes the algorithm of
    /// Cabodi et al. (ICCAD96). It does not allocate any memory, it does not
    /// change the state of the manager, and it is fast. However, it has been
    /// observed to overestimate the size of the cofactor by as much as a
    /// factor of 2.
    #[doc(alias = "Cudd_EstimateCofactorSimple")]
    pub fn estimate_cofactor_simple(&mut self, node: DdNode, i: i32) -> i32 {
        let val = self.cudd_estimate_cofactor_simple(node.regular(), i);
        self.dd_clear_flag(node.regular());
        val
    }

    /// Port of `Cudd_EpdCountMinterm`: counts the number of minterms of a
    /// DD with extended precision.
    ///
    /// The function is assumed to depend on nvars variables. The minterm
    /// count is represented as an `EpDouble`, to allow for any number of
    /// variables. Returns `(0, count)` if successful; `(CUDD_OUT_OF_MEM,
    /// 0)` otherwise.
    #[doc(alias = "Cudd_EpdCountMinterm")]
    pub fn epd_count_minterm(&self, node: DdNode, nvars: i32) -> (i32, EpDouble) {
        let mut max = EpDouble::default();
        let mut epd = EpDouble::default();
        epd_pow2(nvars, &mut max);
        let mut table: HashMap<DdNode, EpDouble> = HashMap::new();
        match self.dd_epd_count_minterm_aux(node.regular(), &max, &mut table) {
            Some(e) => epd = e,
            None => {
                epd_make_zero(&mut epd, 0);
                return (CUDD_OUT_OF_MEM, epd);
            }
        }
        if node.is_complement() {
            let mut tmp = EpDouble::default();
            epd_subtract3(&max, &epd, &mut tmp);
            epd_copy(&tmp, &mut epd);
        }
        (0, epd)
    }

    /// Port of `Cudd_LdblCountMinterm`: returns the number of minterms of
    /// a DD as a `long double`.
    ///
    /// On systems where double and long double are the same type,
    /// `Cudd_CountMinterm()` is preferable. On systems where long double
    /// values have 15-bit exponents, this function avoids overflow for up
    /// to 16383 variables. It applies scaling to try to avoid overflow when
    /// the number of variables is larger than 16383, but smaller than
    /// 32764. Returns the number of minterms (`HUGE_VALL` if it is too
    /// large for representation as a long double), or
    /// [`LongDouble::OUT_OF_MEM`] if `nvars + LDBL_MIN_EXP` overflows the
    /// scaling factor (C's `(long double) CUDD_OUT_OF_MEM`).
    #[doc(alias = "Cudd_LdblCountMinterm")]
    pub fn ldbl_count_minterm(&self, node: DdNode, nvars: i32) -> LongDouble {
        let max = LongDouble::pow2(nvars + LDBL_MIN_EXP);
        if max == LongDouble::HUGE_VALL {
            return LongDouble::OUT_OF_MEM;
        }
        let mut table: HashMap<DdNode, LongDouble> = HashMap::new();
        let mut count = self.dd_ldbl_count_minterm_aux(node.regular(), max, &mut table);
        if node.is_complement() {
            count = max.sub(count);
        }
        if count.ge(LongDouble::pow2(LDBL_MAX_EXP + LDBL_MIN_EXP)) {
            /* Minterm count is too large to be scaled back. */
            LongDouble::HUGE_VALL
        } else {
            /* Undo the scaling. */
            count.mul_pow2(-LDBL_MIN_EXP)
        }
    }

    /// Port of `Cudd_EpdPrintMinterm`: prints the number of minterms of a
    /// BDD or ADD in exponential format using extended precision. Returns 1
    /// if successful; 0 otherwise.
    #[doc(alias = "Cudd_EpdPrintMinterm")]
    pub fn epd_print_minterm(&mut self, node: DdNode, nvars: i32) -> i32 {
        let (ret, epd) = self.epd_count_minterm(node, nvars);
        if ret != 0 {
            return 0;
        }
        let pstring = epd_get_string(&epd);
        let _ = write!(self.out, "{}", pstring);
        1
    }

    /// Port of `Cudd_bddPickOneMinterm`: picks one on-set minterm randomly
    /// from the given DD.
    ///
    /// The minterm is in terms of vars. The array vars should contain at
    /// least all variables in the support of f; if this condition is not
    /// met the minterm built by this procedure may not be contained in f.
    /// Returns the minterm if successful; `None` otherwise.
    #[doc(alias = "Cudd_bddPickOneMinterm")]
    pub fn bdd_pick_one_minterm(&mut self, f: DdNode, vars: &[DdNode], n: i32) -> Option<DdNode> {
        let size = self.size;
        let mut string = vec![0i8; size.max(1) as usize];
        let indices: Vec<usize> = (0..n as usize).map(|i| self.node(vars[i]).index as usize).collect();

        let result = self.bdd_pick_one_cube(f, &mut string);
        if result == 0 {
            return None;
        }

        /* Randomize choice for don't cares. */
        for &ix in indices.iter() {
            if string[ix] == 2 {
                string[ix] = ((self.random() & 0x20) >> 5) as i8;
            }
        }

        /* Build result BDD. */
        let mut old = self.read_one();
        self.cudd_ref(old);

        let mut i = n - 1;
        while i >= 0 {
            let iu = i as usize;
            let new = match self.bdd_and(old, vars[iu].not_cond(string[indices[iu]] == 0)) {
                Some(x) => x,
                None => {
                    self.recursive_deref(old);
                    return None;
                }
            };
            self.cudd_ref(new);
            self.recursive_deref(old);
            old = new;
            i -= 1;
        }

        self.cudd_deref(old);
        Some(old)
    }

    /// Port of `Cudd_bddPickArbitraryMinterms`: picks k on-set minterms
    /// evenly distributed from given DD.
    ///
    /// The minterms are in terms of vars. The array vars should contain at
    /// least all variables in the support of f; if this condition is not
    /// met the minterms built by this procedure may not be contained in f.
    /// Returns the array of k minterms (not referenced, as in C) if
    /// successful; `None` otherwise. The procedure may fail if it runs out
    /// of memory, if f is the constant 0, or if the minterms are not
    /// contained in f.
    #[doc(alias = "Cudd_bddPickArbitraryMinterms")]
    pub fn bdd_pick_arbitrary_minterms(&mut self, f: DdNode, vars: &[DdNode], n: i32, k: i32) -> Option<Vec<DdNode>> {
        let minterms = self.count_minterm(f, n);
        if k as f64 > minterms {
            return None;
        }

        let size = self.size as usize;
        let ku = k.max(0) as usize;
        let mut string: Vec<Vec<u8>> = vec![vec![b'2'; size]; ku];

        let indices: Vec<usize> = (0..n as usize).map(|i| self.node(vars[i]).index as usize).collect();

        let result = self.dd_pick_arbitrary_minterms(f, n, k, &mut string);
        if result == 0 {
            return None;
        }

        let mut old: Vec<DdNode> = vec![DdNode::NULL; ku];
        let mut save_string: Vec<u8> = vec![0; size];
        let mut save_flag = false;
        let mut save_point = 0usize;

        /* Build result BDD array. */
        for i in 0..ku {
            let mut is_same = false;
            if !save_flag {
                for j in i + 1..ku {
                    if string[i] == string[j] {
                        save_point = i;
                        save_string.copy_from_slice(&string[i]);
                        save_flag = true;
                        break;
                    }
                }
            } else if string[i] == save_string {
                is_same = true;
            } else {
                save_flag = false;
                for j in i + 1..ku {
                    if string[i] == string[j] {
                        save_point = i;
                        save_string.copy_from_slice(&string[i]);
                        save_flag = true;
                        break;
                    }
                }
            }
            /* Randomize choice for don't cares. */
            for &ix in indices.iter() {
                if string[i][ix] == b'2' {
                    string[i][ix] = if self.random() & 0x20 != 0 { b'1' } else { b'0' };
                }
            }

            while is_same {
                is_same = false;
                for j in save_point..i {
                    if string[i] == string[j] {
                        is_same = true;
                        break;
                    }
                }
                if is_same {
                    string[i].copy_from_slice(&save_string);
                    /* Randomize choice for don't cares. */
                    for &ix in indices.iter() {
                        if string[i][ix] == b'2' {
                            string[i][ix] = if self.random() & 0x20 != 0 { b'1' } else { b'0' };
                        }
                    }
                }
            }

            old[i] = self.read_one();
            self.cudd_ref(old[i]);

            for j in 0..n as usize {
                let new = if string[i][indices[j]] == b'0' {
                    self.bdd_and(old[i], vars[j].not())
                } else {
                    self.bdd_and(old[i], vars[j])
                };
                let new = match new {
                    Some(x) => x,
                    None => {
                        for &o in old[..=i].iter() {
                            self.recursive_deref(o);
                        }
                        return None;
                    }
                };
                self.cudd_ref(new);
                self.recursive_deref(old[i]);
                old[i] = new;
            }

            /* Test. */
            if self.bdd_leq(old[i], f) == 0 {
                for &o in old[..=i].iter() {
                    self.recursive_deref(o);
                }
                return None;
            }
        }

        for &o in old.iter() {
            self.cudd_deref(o);
        }
        Some(old)
    }

    /// Port of `Cudd_SubsetWithMaskVars`: extracts a subset from a BDD in
    /// the following procedure.
    ///
    /// 1. Compute the weight for each mask variable by counting the number
    ///    of minterms for both positive and negative cofactors of the BDD
    ///    with respect to each mask variable. (weight = # positive -
    ///    # negative)
    /// 2. Find a representative cube of the BDD by using the weight. From
    ///    the top variable of the BDD, for each variable, if the weight is
    ///    greater than 0.0, choose THEN branch, otherwise ELSE branch, until
    ///    meeting the constant 1.
    /// 3. Quantify out the variables not in maskVars from the
    ///    representative cube and if a variable in maskVars is don't care,
    ///    replace the variable with a constant(1 or 0) depending on the
    ///    weight.
    /// 4. Make a subset of the BDD by multiplying with the modified cube.
    ///
    /// As in C, the weights are stored at the position of the mask variable
    /// in `mask_vars` but read at the variable's index. Returns the subset
    /// if successful; `None` otherwise.
    #[doc(alias = "Cudd_SubsetWithMaskVars")]
    pub fn subset_with_mask_vars(
        &mut self,
        f: DdNode,
        vars: &[DdNode],
        nvars: i32,
        mask_vars: &[DdNode],
        mvars: i32,
    ) -> Option<DdNode> {
        let support = self.support(f)?;
        self.cudd_ref(support);
        self.recursive_deref(support);

        let size = self.size as usize;
        let mut weight = vec![0.0f64; size];
        for i in 0..mvars as usize {
            let cof = self.cofactor(f, mask_vars[i])?;
            self.cudd_ref(cof);
            weight[i] = self.count_minterm(cof, nvars);
            self.recursive_deref(cof);

            let cof = self.cofactor(f, mask_vars[i].not())?;
            self.cudd_ref(cof);
            weight[i] -= self.count_minterm(cof, nvars);
            self.recursive_deref(cof);
        }

        let mut string = vec![b'2'; size];
        let mut mask = vec![0i32; size];
        let indices: Vec<usize> = (0..nvars as usize).map(|i| self.node(vars[i]).index as usize).collect();

        let result = self.dd_pick_representative_cube(f, &weight, &mut string);
        if result == 0 {
            return None;
        }

        let mut cube = self.read_one();
        self.cudd_ref(cube);
        let zero = self.read_one().not();
        for i in 0..nvars as usize {
            let new_cube = if string[indices[i]] == b'0' {
                self.bdd_ite(cube, vars[i].not(), zero)
            } else if string[indices[i]] == b'1' {
                self.bdd_ite(cube, vars[i], zero)
            } else {
                continue;
            };
            let new_cube = match new_cube {
                Some(x) => x,
                None => {
                    self.recursive_deref(cube);
                    return None;
                }
            };
            self.cudd_ref(new_cube);
            self.recursive_deref(cube);
            cube = new_cube;
        }
        self.recursive_deref(cube);

        for mv in mask_vars[..mvars as usize].iter() {
            mask[self.node(*mv).index as usize] = 1;
        }
        for &ix in indices.iter() {
            if mask[ix] != 0 {
                if string[ix] == b'2' {
                    string[ix] = if weight[ix] >= 0.0 { b'1' } else { b'0' };
                }
            } else {
                string[ix] = b'2';
            }
        }

        cube = self.read_one();
        self.cudd_ref(cube);
        let zero = self.read_one().not();

        /* Build result BDD. */
        for i in 0..nvars as usize {
            let new_cube = if string[indices[i]] == b'0' {
                self.bdd_ite(cube, vars[i].not(), zero)
            } else if string[indices[i]] == b'1' {
                self.bdd_ite(cube, vars[i], zero)
            } else {
                continue;
            };
            let new_cube = match new_cube {
                Some(x) => x,
                None => {
                    self.recursive_deref(cube);
                    return None;
                }
            };
            self.cudd_ref(new_cube);
            self.recursive_deref(cube);
            cube = new_cube;
        }

        let subset = match self.bdd_and(f, cube) {
            Some(x) => x,
            None => {
                self.recursive_deref(cube);
                return None;
            }
        };
        self.cudd_ref(subset);
        self.recursive_deref(cube);

        /* Test. */
        if self.bdd_leq(subset, f) != 0 {
            self.cudd_deref(subset);
            Some(subset)
        } else {
            self.recursive_deref(subset);
            None
        }
    }

    /// Port of `Cudd_FirstPrime`: finds the first prime of a Boolean
    /// function.
    ///
    /// Defines an iterator on a pair of BDDs describing a (possibly
    /// incompletely specified) Boolean function and finds the first cube of
    /// a cover of the function. The cube is available from
    /// [`DdGen::cube`] (0: complemented literal, 1: uncomplemented
    /// literal, 2: don't care); check [`DdGen::is_gen_empty`] for its
    /// existence. Returns a generator if successful; `None` otherwise. The
    /// generator holds a reference to its current function and must be
    /// released with [`DdManager::gen_free`].
    #[doc(alias = "Cudd_FirstPrime")]
    pub fn first_prime(&mut self, l: DdNode, u: DdNode) -> Option<DdGen> {
        /* Allocate generator an initialize it. The upper bound (C
        ** gen->gen.primes.ub) is kept in stack[0]. */
        let mut gen = DdGen {
            type_: CUDD_GEN_PRIMES,
            status: CUDD_GEN_EMPTY,
            cube: vec![0; self.size as usize],
            value: DD_ZERO_VAL,
            size: 0,
            sp: 0,
            stack: vec![u],
            node: l,
        };
        self.cudd_ref(l);

        if gen.node == self.read_logic_zero() {
            gen.status = CUDD_GEN_EMPTY;
        } else {
            let (implicant, _length) = self.largest_cube(gen.node);
            let implicant = match implicant {
                Some(x) => x,
                None => {
                    self.recursive_deref(gen.node);
                    return None;
                }
            };
            self.cudd_ref(implicant);
            let prime = match self.bdd_make_prime(implicant, u) {
                Some(x) => x,
                None => {
                    self.recursive_deref(gen.node);
                    self.recursive_deref(implicant);
                    return None;
                }
            };
            self.cudd_ref(prime);
            self.recursive_deref(implicant);
            let tmp = match self.bdd_and(gen.node, prime.not()) {
                Some(x) => x,
                None => {
                    self.recursive_deref(gen.node);
                    self.recursive_deref(prime);
                    return None;
                }
            };
            self.cudd_ref(tmp);
            self.recursive_deref(gen.node);
            gen.node = tmp;
            let result = self.bdd_to_cube_array(prime, &mut gen.cube);
            if result == 0 {
                self.recursive_deref(gen.node);
                self.recursive_deref(prime);
                return None;
            }
            self.recursive_deref(prime);
            gen.status = CUDD_GEN_NONEMPTY;
        }
        Some(gen)
    }

    /// Port of `Cudd_NextPrime`: generates the next prime of a Boolean
    /// function. Returns 0 if the enumeration is completed; 1 otherwise
    /// (the cube is then available from [`DdGen::cube`]).
    #[doc(alias = "Cudd_NextPrime")]
    pub fn next_prime(&mut self, gen: &mut DdGen) -> i32 {
        if gen.node == self.read_logic_zero() {
            gen.status = CUDD_GEN_EMPTY;
        } else {
            let (implicant, _length) = self.largest_cube(gen.node);
            let implicant = match implicant {
                Some(x) => x,
                None => {
                    gen.status = CUDD_GEN_EMPTY;
                    return 0;
                }
            };
            self.cudd_ref(implicant);
            let ub = gen.stack[0];
            let prime = match self.bdd_make_prime(implicant, ub) {
                Some(x) => x,
                None => {
                    self.recursive_deref(implicant);
                    gen.status = CUDD_GEN_EMPTY;
                    return 0;
                }
            };
            self.cudd_ref(prime);
            self.recursive_deref(implicant);
            let tmp = match self.bdd_and(gen.node, prime.not()) {
                Some(x) => x,
                None => {
                    self.recursive_deref(prime);
                    gen.status = CUDD_GEN_EMPTY;
                    return 0;
                }
            };
            self.cudd_ref(tmp);
            self.recursive_deref(gen.node);
            gen.node = tmp;
            let result = self.bdd_to_cube_array(prime, &mut gen.cube);
            if result == 0 {
                self.recursive_deref(prime);
                gen.status = CUDD_GEN_EMPTY;
                return 0;
            }
            self.recursive_deref(prime);
            gen.status = CUDD_GEN_NONEMPTY;
        }
        if gen.status == CUDD_GEN_EMPTY {
            return 0;
        }
        1
    }

    /*-----------------------------------------------------------------------*/
    /* Static functions                                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `cuddEstimateCofactor`: performs the recursive step of
    /// `Cudd_EstimateCofactor`. It uses the complement bit of `next` as
    /// visited flag; node is supposed to be regular. Returns an estimate of
    /// the number of nodes in the DD of a cofactor of node; `*ptr` receives
    /// the (estimated) cofactor.
    #[doc(alias = "cuddEstimateCofactor")]
    fn cudd_estimate_cofactor(
        &mut self,
        table: &mut HashMap<DdNode, DdNode>,
        node: DdNode,
        i: i32,
        phase: i32,
        ptr: &mut DdNode,
    ) -> i32 {
        if self.node(node).next.is_complement() {
            match table.get(&node) {
                Some(&p) => *ptr = p,
                None => {
                    table.insert(node, node);
                    *ptr = node;
                }
            }
            return 0;
        }
        {
            let nd = self.node_mut(node);
            nd.next = nd.next.not();
        }
        if self.is_constant_int(node) {
            *ptr = node;
            table.insert(node, node);
            return 1;
        }
        let index = self.node(node).index;
        if index as i32 == i {
            let val;
            if phase == 1 {
                *ptr = self.cudd_t(node);
                let t = self.cudd_t(node);
                val = self.dd_dag_int(t);
            } else {
                *ptr = self.cudd_e(node);
                let e = self.cudd_e(node).regular();
                val = self.dd_dag_int(e);
            }
            if self.node(node).ref_ > 1 {
                table.insert(node, *ptr);
            }
            return val;
        }
        if self.perm[index as usize] > self.perm[i as usize] {
            *ptr = node;
            if self.node(node).ref_ > 1 {
                table.insert(node, node);
            }
            let t = self.cudd_t(node);
            let e = self.cudd_e(node).regular();
            let tv = self.dd_dag_int(t);
            let ev = self.dd_dag_int(e);
            return 1 + tv + ev;
        }
        let mut ptr_t = DdNode::NULL;
        let mut ptr_e = DdNode::NULL;
        let t = self.cudd_t(node);
        let tval = self.cudd_estimate_cofactor(table, t, i, phase, &mut ptr_t);
        if tval == CUDD_OUT_OF_MEM {
            return CUDD_OUT_OF_MEM;
        }
        let e = self.cudd_e(node);
        let eval = self.cudd_estimate_cofactor(table, e.regular(), i, phase, &mut ptr_e);
        if eval == CUDD_OUT_OF_MEM {
            return CUDD_OUT_OF_MEM;
        }
        ptr_e = ptr_e.not_cond(e.is_complement());
        let val;
        if ptr_t == ptr_e {
            /* recombination */
            *ptr = ptr_t;
            val = tval;
            if self.node(node).ref_ > 1 {
                table.insert(node, *ptr);
            }
        } else {
            let complement = ptr_t.is_complement();
            if complement {
                ptr_t = ptr_t.regular();
                ptr_e = ptr_e.complement();
            }
            let found = if ptr_t != self.cudd_t(node) || ptr_e != self.cudd_e(node) {
                self.cudd_unique_lookup(index as i32, ptr_t, ptr_e)
            } else {
                None
            };
            match found {
                Some(p) => {
                    *ptr = p;
                    if self.node(p).next.is_complement() {
                        val = 0;
                    } else {
                        val = 1 + tval + eval;
                    }
                    if self.node(node).ref_ > 1 {
                        table.insert(node, *ptr);
                    }
                    if complement {
                        *ptr = ptr.complement();
                    }
                }
                None => {
                    *ptr = node;
                    val = 1 + tval + eval;
                }
            }
        }
        val
    }

    /// Port of `cuddUniqueLookup`: checks the unique table for the existence
    /// of an internal node. Returns the node if found; `None` otherwise.
    /// Does not create nodes; tolerates visited marks (complemented `next`
    /// fields) in the collision chains.
    #[doc(alias = "cuddUniqueLookup")]
    fn cudd_unique_lookup(&self, index: i32, t: DdNode, e: DdNode) -> Option<DdNode> {
        if index >= self.size {
            return None;
        }

        let level = self.perm[index as usize] as usize;
        let subtable = &self.subtables[level];

        let posn = dd_hash(uptr(t.ptr()), uptr(e.ptr()), subtable.shift) as usize;
        let mut looking = subtable.nodelist[posn];

        while t < self.cudd_t(looking) {
            looking = self.node(looking).next.regular();
        }
        while t == self.cudd_t(looking) && e < self.cudd_e(looking) {
            looking = self.node(looking).next.regular();
        }
        if self.cudd_t(looking) == t && self.cudd_e(looking) == e {
            return Some(looking);
        }

        None
    }

    /// Port of `cuddEstimateCofactorSimple`: performs the recursive step of
    /// `Cudd_EstimateCofactorSimple`. It uses the complement bit of `next`
    /// as visited flag; node is supposed to be regular.
    #[doc(alias = "cuddEstimateCofactorSimple")]
    fn cudd_estimate_cofactor_simple(&mut self, node: DdNode, i: i32) -> i32 {
        if self.node(node).next.is_complement() {
            return 0;
        }
        {
            let nd = self.node_mut(node);
            nd.next = nd.next.not();
        }
        if self.is_constant_int(node) {
            return 1;
        }
        let t = self.cudd_t(node);
        let tval = self.cudd_estimate_cofactor_simple(t, i);
        if self.node(node).index as i32 == i {
            return tval;
        }
        let e = self.cudd_e(node).regular();
        let eval = self.cudd_estimate_cofactor_simple(e, i);
        1 + tval + eval
    }

    /// Port of `ddEpdCountMintermAux`: performs the recursive step of
    /// `Cudd_EpdCountMinterm`. It is based on the identity |f| =
    /// (|f0|+|f1|)/2 where f0 and f1 are the two cofactors of f. Node is
    /// assumed to be regular. Returns `None` where C returns
    /// `CUDD_OUT_OF_MEM` (never, in practice).
    #[doc(alias = "ddEpdCountMintermAux")]
    fn dd_epd_count_minterm_aux(
        &self,
        node: DdNode,
        max: &EpDouble,
        table: &mut HashMap<DdNode, EpDouble>,
    ) -> Option<EpDouble> {
        let mut epd = EpDouble::default();

        /* node is assumed to be regular */
        if self.is_constant_int(node) {
            if node == self.background {
                epd_make_zero(&mut epd, 0);
            } else {
                epd_copy(max, &mut epd);
            }
            return Some(epd);
        }
        if self.node(node).ref_ != 1 {
            if let Some(res) = table.get(&node) {
                epd_copy(res, &mut epd);
                return Some(epd);
            }
        }

        let nt = self.cudd_t(node);
        let ne = self.cudd_e(node);

        let mut min_t = self.dd_epd_count_minterm_aux(nt, max, table)?;
        epd_multiply(&mut min_t, 0.5);
        let mut min_e = self.dd_epd_count_minterm_aux(ne.regular(), max, table)?;
        if ne.is_complement() {
            epd_subtract3(max, &min_e, &mut epd);
            let tmp = epd;
            epd_copy(&tmp, &mut min_e);
        }
        epd_multiply(&mut min_e, 0.5);
        epd_add3(&min_t, &min_e, &mut epd);

        if self.node(node).ref_ > 1 {
            table.insert(node, epd);
        }

        Some(epd)
    }

    /// Port of `ddLdblCountMintermAux`: performs the recursive step of
    /// `Cudd_LdblCountMinterm`. It is based on the identity |f| =
    /// (|f0|+|f1|)/2 where f0 and f1 are the two cofactors of f. Does not
    /// use the identity |f'| = max - |f|, to minimize loss of accuracy due
    /// to roundoff (except for complemented else edges, as in C).
    #[doc(alias = "ddLdblCountMintermAux")]
    fn dd_ldbl_count_minterm_aux(
        &self,
        node: DdNode,
        max: LongDouble,
        table: &mut HashMap<DdNode, LongDouble>,
    ) -> LongDouble {
        if self.is_constant_int(node) {
            if node == self.background {
                return LongDouble::ZERO;
            } else {
                return max;
            }
        }
        if self.node(node).ref_ != 1 {
            if let Some(&res) = table.get(&node) {
                return res;
            }
        }

        let t = self.cudd_t(node);
        let e = self.cudd_e(node);
        let mut min_t = self.dd_ldbl_count_minterm_aux(t, max, table);
        min_t = min_t.mul_pow2(-1);
        let mut min_e = self.dd_ldbl_count_minterm_aux(e.regular(), max, table);
        if e.is_complement() {
            min_e = max.sub(min_e);
        }
        min_e = min_e.mul_pow2(-1);
        let min = min_t.add(min_e);
        if self.node(node).ref_ != 1 {
            table.insert(node, min);
        }
        min
    }

    /// Port of `ddPickArbitraryMinterms`: performs the recursive step of
    /// `Cudd_bddPickArbitraryMinterms`. Returns 1 if successful; 0
    /// otherwise.
    #[doc(alias = "ddPickArbitraryMinterms")]
    fn dd_pick_arbitrary_minterms(&mut self, node: DdNode, nvars: i32, nminterms: i32, string: &mut [Vec<u8>]) -> i32 {
        /* The constant 0 function has no on-set cubes. */
        let one = self.dd_one();
        let bzero = one.not();
        if nminterms == 0 || node == bzero {
            return 1;
        }
        if node == one {
            return 1;
        }

        let (t, e) = branches(self, node);
        let index = self.node(node).index as usize;

        let min1 = self.count_minterm(t, nvars) / 2.0;
        if min1 == CUDD_OUT_OF_MEM as f64 {
            return 0;
        }
        let min2 = self.count_minterm(e, nvars) / 2.0;
        if min2 == CUDD_OUT_OF_MEM as f64 {
            return 0;
        }

        let tt = (nminterms as f64 * min1 / (min1 + min2) + 0.5) as i32;
        for s in string[..tt as usize].iter_mut() {
            s[index] = b'1';
        }
        for s in string[tt as usize..nminterms as usize].iter_mut() {
            s[index] = b'0';
        }

        let result = self.dd_pick_arbitrary_minterms(t, nvars, tt, &mut string[..]);
        if result == 0 {
            return 0;
        }
        self.dd_pick_arbitrary_minterms(e, nvars, nminterms - tt, &mut string[tt as usize..])
    }

    /// Port of `ddPickRepresentativeCube`: finds a representative cube of a
    /// BDD with the weight of each variable. From the top variable, if the
    /// weight is greater than or equal to 0.0, choose THEN branch unless the
    /// child is the constant 0. Otherwise, choose ELSE branch unless the
    /// child is the constant 0. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "ddPickRepresentativeCube")]
    fn dd_pick_representative_cube(&self, node: DdNode, weight: &[f64], string: &mut [u8]) -> i32 {
        let mut node = node;
        /* The constant 0 function has no on-set cubes. */
        let one = self.dd_one();
        let bzero = one.not();
        if node == bzero {
            return 0;
        }

        if node == self.dd_one() {
            return 1;
        }

        loop {
            let n = node.regular();
            if n == one {
                break;
            }
            let (t, e) = branches(self, node);
            let index = self.node(n).index as usize;
            if weight[index] >= 0.0 {
                if t == bzero {
                    node = e;
                    string[index] = b'0';
                } else {
                    node = t;
                    string[index] = b'1';
                }
            } else if e == bzero {
                node = t;
                string[index] = b'1';
            } else {
                node = e;
                string[index] = b'0';
            }
        }
        1
    }
}
