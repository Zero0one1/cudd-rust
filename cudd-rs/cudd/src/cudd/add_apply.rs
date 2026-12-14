//! Apply functions for ADDs and their operators (port of `cuddAddApply.c`).
//!
//! C passes the operators as function pointers (`DD_AOP`, `DD_MAOP`) and
//! uses the function address as the computed-table key. Here the operators
//! are the enums [`DdAop`] and [`DdMaop`]; each variant dispatches to the
//! ported operator function (`Cudd_addPlus` -> [`DdManager::add_plus`], ...)
//! and owns a distinct `CacheOp` tag, so cache keys are unique per
//! operator exactly as in C.

use super::cache::CacheOp;
use super::cudd_int::*;

/// Binary ADD operator for [`DdManager::add_apply`] (C type `DD_AOP`).
///
/// Each variant stands for the C function of the same name
/// (`Cudd_addPlus`, `Cudd_addTimes`, ...).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum DdAop {
    /// `Cudd_addPlus`.
    Plus,
    /// `Cudd_addTimes`.
    Times,
    /// `Cudd_addThreshold`.
    Threshold,
    /// `Cudd_addSetNZ`.
    SetNZ,
    /// `Cudd_addDivide`.
    Divide,
    /// `Cudd_addMinus`.
    Minus,
    /// `Cudd_addMinimum`.
    Minimum,
    /// `Cudd_addMaximum`.
    Maximum,
    /// `Cudd_addOneZeroMaximum`.
    OneZeroMaximum,
    /// `Cudd_addDiff`.
    Diff,
    /// `Cudd_addAgreement`.
    Agreement,
    /// `Cudd_addOr`.
    Or,
    /// `Cudd_addNand`.
    Nand,
    /// `Cudd_addNor`.
    Nor,
    /// `Cudd_addXor`.
    Xor,
    /// `Cudd_addXnor`.
    Xnor,
}

impl DdAop {
    /// All operators, in the order of `cuddAddApply.c`.
    pub const ALL: [DdAop; 16] = [
        DdAop::Plus,
        DdAop::Times,
        DdAop::Threshold,
        DdAop::SetNZ,
        DdAop::Divide,
        DdAop::Minus,
        DdAop::Minimum,
        DdAop::Maximum,
        DdAop::OneZeroMaximum,
        DdAop::Diff,
        DdAop::Agreement,
        DdAop::Or,
        DdAop::Nand,
        DdAop::Nor,
        DdAop::Xor,
        DdAop::Xnor,
    ];

    /// Computed-table tag (`(DD_CTFP) op` in C).
    pub(crate) fn cache_op(self) -> CacheOp {
        match self {
            DdAop::Plus => CacheOp::AddPlus,
            DdAop::Times => CacheOp::AddTimes,
            DdAop::Threshold => CacheOp::AddThreshold,
            DdAop::SetNZ => CacheOp::AddSetNZ,
            DdAop::Divide => CacheOp::AddDivide,
            DdAop::Minus => CacheOp::AddMinus,
            DdAop::Minimum => CacheOp::AddMinimum,
            DdAop::Maximum => CacheOp::AddMaximum,
            DdAop::OneZeroMaximum => CacheOp::AddOneZeroMaximum,
            DdAop::Diff => CacheOp::AddDiff,
            DdAop::Agreement => CacheOp::AddAgreement,
            DdAop::Or => CacheOp::AddOr,
            DdAop::Nand => CacheOp::AddNand,
            DdAop::Nor => CacheOp::AddNor,
            DdAop::Xor => CacheOp::AddXor,
            DdAop::Xnor => CacheOp::AddXnor,
        }
    }
}

/// Monadic ADD operator for [`DdManager::add_monadic_apply`] (C type
/// `DD_MAOP`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum DdMaop {
    /// `Cudd_addLog`.
    Log,
}

impl DdMaop {
    /// Computed-table tag (`op` in C).
    pub(crate) fn cache_op(self) -> CacheOp {
        match self {
            DdMaop::Log => CacheOp::AddLog,
        }
    }
}

/// Outcome of an operator's terminal-case check inside the apply recursions.
///
/// C's operators return NULL both for "not a terminal case" and when the
/// terminal computation itself fails (`Cudd_addMinus` calls
/// `cuddAddNegateRecur`, which returns NULL when a reordering, a timeout or
/// a termination request interrupts it; `cuddUniqueConst` returns NULL on a
/// timeout, a termination request or a failed allocation).
/// `cuddAddApplyRecur` and `cuddAddMonadicApplyRecur` read every NULL as
/// "not terminal" and keep recursing. Where that is undefined in C, the port
/// reports `Failed` and the recursion returns NULL, so the `reordered` retry
/// loop of the caller recomputes the result (see PROGRESS.md, Deviations,
/// G3-add):
/// * a failed `cuddUniqueConst` on two constants (C recurses into the
///   "children" of constants and crashes);
/// * a negation in Minus aborted by a reordering, or with G constant
///   (C builds nodes in the old order / crashes).
///
/// A negation that fails without reordering on a non-constant G stays
/// `NotTerminal`, exactly as in C: the recursion continues and can finish
/// with a correct result while the error code stays set.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum AopTerm {
    /// Terminal case: the result.
    Terminal(DdNode),
    /// Not a terminal case (C: NULL).
    NotTerminal,
    /// The terminal computation failed (C: also NULL).
    Failed,
}

impl AopTerm {
    /// The C return value of the operator function.
    #[inline]
    fn into_c(self) -> Option<DdNode> {
        match self {
            AopTerm::Terminal(r) => Some(r),
            AopTerm::NotTerminal | AopTerm::Failed => None,
        }
    }

    /// For operators whose terminal cases cannot fail.
    #[inline]
    fn from_infallible(r: Option<DdNode>) -> AopTerm {
        match r {
            Some(r) => AopTerm::Terminal(r),
            None => AopTerm::NotTerminal,
        }
    }

    /// For a terminal case computed by a function that returns NULL only on
    /// failure.
    #[inline]
    fn computed(r: Option<DdNode>) -> AopTerm {
        match r {
            Some(r) => AopTerm::Terminal(r),
            None => AopTerm::Failed,
        }
    }
}

impl DdManager {
    /// `(*op)(dd,&f,&g)`: calls the operator function, keeping failures
    /// apart from non-terminal cases (see [`AopTerm`]).
    #[inline]
    pub(crate) fn add_op_call(&mut self, op: DdAop, f: &mut DdNode, g: &mut DdNode) -> AopTerm {
        match op {
            DdAop::Plus => self.add_plus_term(f, g),
            DdAop::Times => self.add_times_term(f, g),
            DdAop::Threshold => AopTerm::from_infallible(self.add_threshold(f, g)),
            DdAop::SetNZ => AopTerm::from_infallible(self.add_set_nz(f, g)),
            DdAop::Divide => self.add_divide_term(f, g),
            DdAop::Minus => self.add_minus_term(f, g),
            DdAop::Minimum => AopTerm::from_infallible(self.add_minimum(f, g)),
            DdAop::Maximum => AopTerm::from_infallible(self.add_maximum(f, g)),
            DdAop::OneZeroMaximum => AopTerm::from_infallible(self.add_one_zero_maximum(f, g)),
            DdAop::Diff => AopTerm::from_infallible(self.add_diff(f, g)),
            DdAop::Agreement => AopTerm::from_infallible(self.add_agreement(f, g)),
            DdAop::Or => AopTerm::from_infallible(self.add_or(f, g)),
            DdAop::Nand => AopTerm::from_infallible(self.add_nand(f, g)),
            DdAop::Nor => AopTerm::from_infallible(self.add_nor(f, g)),
            DdAop::Xor => AopTerm::from_infallible(self.add_xor(f, g)),
            DdAop::Xnor => AopTerm::from_infallible(self.add_xnor(f, g)),
        }
    }

    /// `(*op)(dd,f)`: calls the monadic operator function (see [`AopTerm`]).
    #[inline]
    pub(crate) fn add_maop_call(&mut self, op: DdMaop, f: DdNode) -> AopTerm {
        match op {
            DdMaop::Log => self.add_log_term(f),
        }
    }

    /// Port of `Cudd_addApply`: applies op to the corresponding discriminants
    /// of f and g.
    ///
    /// Returns the result if successful; `None` otherwise.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cudd::{DdManager, CUDD_CACHE_SLOTS, CUDD_UNIQUE_SLOTS};
    /// use cudd::DdAop;
    /// # let mut dd = DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0).unwrap();
    /// let x = dd.add_ith_var(0).unwrap(); // the 0/1 ADD of variable 0
    /// dd.ref_(x);
    /// let two = dd.add_const(2.0).unwrap();
    /// dd.ref_(two);
    /// let f = dd.add_apply(DdAop::Plus, x, two).unwrap(); // x + 2
    /// dd.ref_(f);
    /// let g = dd.add_apply(DdAop::Times, f, f).unwrap(); // (x + 2)^2
    /// dd.ref_(g);
    /// assert_eq!(dd.v(dd.eval(g, &[0])), 4.0);
    /// assert_eq!(dd.v(dd.eval(g, &[1])), 9.0);
    /// for n in [x, two, f, g] {
    ///     dd.recursive_deref(n);
    /// }
    /// # assert_eq!(dd.check_zero_ref(), 0);
    /// ```
    #[doc(alias = "Cudd_addApply")]
    pub fn add_apply(&mut self, op: DdAop, f: DdNode, g: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_add_apply_recur(op, f, g);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_addPlus`: integer and floating point addition.
    ///
    /// Returns `None` if not a terminal case; f+g otherwise.
    #[doc(alias = "Cudd_addPlus")]
    pub fn add_plus(&mut self, f: &mut DdNode, g: &mut DdNode) -> Option<DdNode> {
        self.add_plus_term(f, g).into_c()
    }

    /// Body of [`DdManager::add_plus`] (see [`AopTerm`]).
    fn add_plus_term(&mut self, f: &mut DdNode, g: &mut DdNode) -> AopTerm {
        let (ff, gg) = (*f, *g);
        if ff == self.dd_zero() {
            return AopTerm::Terminal(gg);
        }
        if gg == self.dd_zero() {
            return AopTerm::Terminal(ff);
        }
        if self.is_constant_int(ff) && self.is_constant_int(gg) {
            let value = self.cudd_v(ff) + self.cudd_v(gg);
            return AopTerm::computed(self.cudd_unique_const(value));
        }
        if ff > gg {
            /* swap f and g */
            *f = gg;
            *g = ff;
        }
        AopTerm::NotTerminal
    }

    /// Port of `Cudd_addTimes`: integer and floating point multiplication.
    ///
    /// This function can be used also to take the AND of two 0-1 ADDs.
    /// Returns `None` if not a terminal case; f * g otherwise.
    #[doc(alias = "Cudd_addTimes")]
    pub fn add_times(&mut self, f: &mut DdNode, g: &mut DdNode) -> Option<DdNode> {
        self.add_times_term(f, g).into_c()
    }

    /// Body of [`DdManager::add_times`] (see [`AopTerm`]).
    fn add_times_term(&mut self, f: &mut DdNode, g: &mut DdNode) -> AopTerm {
        let (ff, gg) = (*f, *g);
        if ff == self.dd_zero() || gg == self.dd_zero() {
            return AopTerm::Terminal(self.dd_zero());
        }
        if ff == self.dd_one() {
            return AopTerm::Terminal(gg);
        }
        if gg == self.dd_one() {
            return AopTerm::Terminal(ff);
        }
        if self.is_constant_int(ff) && self.is_constant_int(gg) {
            let value = self.cudd_v(ff) * self.cudd_v(gg);
            return AopTerm::computed(self.cudd_unique_const(value));
        }
        if ff > gg {
            /* swap f and g */
            *f = gg;
            *g = ff;
        }
        AopTerm::NotTerminal
    }

    /// Port of `Cudd_addThreshold`: f if f&ge;g; 0 if f&lt;g.
    ///
    /// Returns `None` if not a terminal case; f op g otherwise.
    #[doc(alias = "Cudd_addThreshold")]
    pub fn add_threshold(&mut self, f: &mut DdNode, g: &mut DdNode) -> Option<DdNode> {
        let (ff, gg) = (*f, *g);
        if ff == gg || ff == self.plusinfinity {
            return Some(ff);
        }
        if self.is_constant_int(ff) && self.is_constant_int(gg) {
            if self.cudd_v(ff) >= self.cudd_v(gg) {
                return Some(ff);
            } else {
                return Some(self.dd_zero());
            }
        }
        None
    }

    /// Port of `Cudd_addSetNZ`: sets f to the value of g wherever g != 0.
    ///
    /// Returns `None` if not a terminal case; f op g otherwise.
    #[doc(alias = "Cudd_addSetNZ")]
    pub fn add_set_nz(&mut self, f: &mut DdNode, g: &mut DdNode) -> Option<DdNode> {
        let (ff, gg) = (*f, *g);
        if ff == gg {
            return Some(ff);
        }
        if ff == self.dd_zero() {
            return Some(gg);
        }
        if gg == self.dd_zero() {
            return Some(ff);
        }
        if self.is_constant_int(gg) {
            return Some(gg);
        }
        None
    }

    /// Port of `Cudd_addDivide`: integer and floating point division.
    ///
    /// Returns `None` if not a terminal case; f / g otherwise.
    #[doc(alias = "Cudd_addDivide")]
    pub fn add_divide(&mut self, f: &mut DdNode, g: &mut DdNode) -> Option<DdNode> {
        self.add_divide_term(f, g).into_c()
    }

    /// Body of [`DdManager::add_divide`] (see [`AopTerm`]).
    fn add_divide_term(&mut self, f: &mut DdNode, g: &mut DdNode) -> AopTerm {
        let (ff, gg) = (*f, *g);
        /* We would like to use F == G -> F/G == 1, but F and G may
        ** contain zeroes. */
        if ff == self.dd_zero() {
            return AopTerm::Terminal(self.dd_zero());
        }
        if gg == self.dd_one() {
            return AopTerm::Terminal(ff);
        }
        if self.is_constant_int(ff) && self.is_constant_int(gg) {
            let value = self.cudd_v(ff) / self.cudd_v(gg);
            return AopTerm::computed(self.cudd_unique_const(value));
        }
        AopTerm::NotTerminal
    }

    /// Port of `Cudd_addMinus`: integer and floating point subtraction.
    ///
    /// Returns `None` if not a terminal case; f - g otherwise.
    #[doc(alias = "Cudd_addMinus")]
    pub fn add_minus(&mut self, f: &mut DdNode, g: &mut DdNode) -> Option<DdNode> {
        self.add_minus_term(f, g).into_c()
    }

    /// Body of [`DdManager::add_minus`] (see [`AopTerm`]).
    ///
    /// When `cuddAddNegateRecur` returns NULL, C reads it as "not a terminal
    /// case" and keeps recursing. The port does the same, except where C
    /// then works on an invalid state:
    /// * a reordering happened inside the negation (`reordered == 1`, or a
    ///   reordering followed by a termination request / timeout, which C
    ///   reports with `reordered == 0`): the pending recursion levels would
    ///   build nodes with the old variable order (C segfaults);
    /// * G is a constant: the failed call was `cuddUniqueConst`, and C
    ///   would recurse into the "children" of two constants.
    ///
    /// Both are reported as failures, so the caller's `reordered` retry
    /// loop recomputes (or the error code is returned with NULL). A timeout
    /// or termination without reordering on a non-constant G keeps C's
    /// behaviour: the recursion continues and may finish with a correct
    /// result while the error code stays set.
    fn add_minus_term(&mut self, f: &mut DdNode, g: &mut DdNode) -> AopTerm {
        let (ff, gg) = (*f, *g);
        if ff == gg {
            return AopTerm::Terminal(self.dd_zero());
        }
        if ff == self.dd_zero() {
            let reorderings = self.reorderings;
            return match self.cudd_add_negate_recur(gg) {
                Some(r) => AopTerm::Terminal(r),
                None if self.reordered == 1 || self.reorderings != reorderings || self.is_constant_int(gg) => {
                    AopTerm::Failed
                }
                None => AopTerm::NotTerminal,
            };
        }
        if gg == self.dd_zero() {
            return AopTerm::Terminal(ff);
        }
        if self.is_constant_int(ff) && self.is_constant_int(gg) {
            let value = self.cudd_v(ff) - self.cudd_v(gg);
            return AopTerm::computed(self.cudd_unique_const(value));
        }
        AopTerm::NotTerminal
    }

    /// Port of `Cudd_addMinimum`: integer and floating point min.
    ///
    /// Returns `None` if not a terminal case; min(f,g) otherwise.
    #[doc(alias = "Cudd_addMinimum")]
    pub fn add_minimum(&mut self, f: &mut DdNode, g: &mut DdNode) -> Option<DdNode> {
        let (ff, gg) = (*f, *g);
        if ff == self.plusinfinity {
            return Some(gg);
        }
        if gg == self.plusinfinity {
            return Some(ff);
        }
        if ff == gg {
            return Some(ff);
        }
        if self.is_constant_int(ff) && self.is_constant_int(gg) {
            if self.cudd_v(ff) <= self.cudd_v(gg) {
                return Some(ff);
            } else {
                return Some(gg);
            }
        }
        if ff > gg {
            /* swap f and g */
            *f = gg;
            *g = ff;
        }
        None
    }

    /// Port of `Cudd_addMaximum`: integer and floating point max.
    ///
    /// Returns `None` if not a terminal case; max(f,g) otherwise.
    #[doc(alias = "Cudd_addMaximum")]
    pub fn add_maximum(&mut self, f: &mut DdNode, g: &mut DdNode) -> Option<DdNode> {
        let (ff, gg) = (*f, *g);
        if ff == gg {
            return Some(ff);
        }
        if ff == self.minusinfinity {
            return Some(gg);
        }
        if gg == self.minusinfinity {
            return Some(ff);
        }
        if self.is_constant_int(ff) && self.is_constant_int(gg) {
            if self.cudd_v(ff) >= self.cudd_v(gg) {
                return Some(ff);
            } else {
                return Some(gg);
            }
        }
        if ff > gg {
            /* swap f and g */
            *f = gg;
            *g = ff;
        }
        None
    }

    /// Port of `Cudd_addOneZeroMaximum`: returns 1 if f &gt; g and 0
    /// otherwise.
    ///
    /// Returns `None` if not a terminal case.
    #[doc(alias = "Cudd_addOneZeroMaximum")]
    pub fn add_one_zero_maximum(&mut self, f: &mut DdNode, g: &mut DdNode) -> Option<DdNode> {
        if *f == *g {
            return Some(self.dd_zero());
        }
        if *g == self.plusinfinity {
            return Some(self.dd_zero());
        }
        if self.is_constant_int(*f) && self.is_constant_int(*g) {
            if self.cudd_v(*f) > self.cudd_v(*g) {
                return Some(self.dd_one());
            } else {
                return Some(self.dd_zero());
            }
        }
        None
    }

    /// Port of `Cudd_addDiff`: returns plusinfinity if f=g; returns min(f,g)
    /// if f!=g.
    ///
    /// Returns `None` if not a terminal case.
    #[doc(alias = "Cudd_addDiff")]
    pub fn add_diff(&mut self, f: &mut DdNode, g: &mut DdNode) -> Option<DdNode> {
        let (ff, gg) = (*f, *g);
        if ff == gg {
            return Some(self.plusinfinity);
        }
        if ff == self.plusinfinity {
            return Some(gg);
        }
        if gg == self.plusinfinity {
            return Some(ff);
        }
        if self.is_constant_int(ff) && self.is_constant_int(gg) {
            if self.cudd_v(ff) != self.cudd_v(gg) {
                if self.cudd_v(ff) < self.cudd_v(gg) {
                    return Some(ff);
                } else {
                    return Some(gg);
                }
            } else {
                return Some(self.plusinfinity);
            }
        }
        None
    }

    /// Port of `Cudd_addAgreement`: f if f==g; background if f!=g.
    ///
    /// Returns `None` if not a terminal case.
    #[doc(alias = "Cudd_addAgreement")]
    pub fn add_agreement(&mut self, f: &mut DdNode, g: &mut DdNode) -> Option<DdNode> {
        let (ff, gg) = (*f, *g);
        if ff == gg {
            return Some(ff);
        }
        if ff == self.background {
            return Some(ff);
        }
        if gg == self.background {
            return Some(gg);
        }
        if self.is_constant_int(ff) && self.is_constant_int(gg) {
            return Some(self.background);
        }
        None
    }

    /// Port of `Cudd_addOr`: disjunction of two 0-1 ADDs.
    ///
    /// Returns `None` if not a terminal case; f OR g otherwise.
    #[doc(alias = "Cudd_addOr")]
    pub fn add_or(&mut self, f: &mut DdNode, g: &mut DdNode) -> Option<DdNode> {
        let (ff, gg) = (*f, *g);
        if ff == self.dd_one() || gg == self.dd_one() {
            return Some(self.dd_one());
        }
        if self.is_constant_int(ff) {
            return Some(gg);
        }
        if self.is_constant_int(gg) {
            return Some(ff);
        }
        if ff == gg {
            return Some(ff);
        }
        if ff > gg {
            /* swap f and g */
            *f = gg;
            *g = ff;
        }
        None
    }

    /// Port of `Cudd_addNand`: NAND of two 0-1 ADDs.
    ///
    /// Returns `None` if not a terminal case; f NAND g otherwise.
    #[doc(alias = "Cudd_addNand")]
    pub fn add_nand(&mut self, f: &mut DdNode, g: &mut DdNode) -> Option<DdNode> {
        let (ff, gg) = (*f, *g);
        if ff == self.dd_zero() || gg == self.dd_zero() {
            return Some(self.dd_one());
        }
        if self.is_constant_int(ff) && self.is_constant_int(gg) {
            return Some(self.dd_zero());
        }
        if ff > gg {
            /* swap f and g */
            *f = gg;
            *g = ff;
        }
        None
    }

    /// Port of `Cudd_addNor`: NOR of two 0-1 ADDs.
    ///
    /// Returns `None` if not a terminal case; f NOR g otherwise.
    #[doc(alias = "Cudd_addNor")]
    pub fn add_nor(&mut self, f: &mut DdNode, g: &mut DdNode) -> Option<DdNode> {
        let (ff, gg) = (*f, *g);
        if ff == self.dd_one() || gg == self.dd_one() {
            return Some(self.dd_zero());
        }
        if self.is_constant_int(ff) && self.is_constant_int(gg) {
            return Some(self.dd_one());
        }
        if ff > gg {
            /* swap f and g */
            *f = gg;
            *g = ff;
        }
        None
    }

    /// Port of `Cudd_addXor`: XOR of two 0-1 ADDs.
    ///
    /// Returns `None` if not a terminal case; f XOR g otherwise.
    #[doc(alias = "Cudd_addXor")]
    pub fn add_xor(&mut self, f: &mut DdNode, g: &mut DdNode) -> Option<DdNode> {
        let (ff, gg) = (*f, *g);
        let (one, zero) = (self.dd_one(), self.dd_zero());
        if ff == gg {
            return Some(zero);
        }
        if ff == one && gg == zero {
            return Some(one);
        }
        if gg == one && ff == zero {
            return Some(one);
        }
        if self.is_constant_int(ff) && self.is_constant_int(gg) {
            return Some(zero);
        }
        if ff > gg {
            /* swap f and g */
            *f = gg;
            *g = ff;
        }
        None
    }

    /// Port of `Cudd_addXnor`: XNOR of two 0-1 ADDs.
    ///
    /// Returns `None` if not a terminal case; f XNOR g otherwise.
    #[doc(alias = "Cudd_addXnor")]
    pub fn add_xnor(&mut self, f: &mut DdNode, g: &mut DdNode) -> Option<DdNode> {
        let (ff, gg) = (*f, *g);
        let (one, zero) = (self.dd_one(), self.dd_zero());
        if ff == gg {
            return Some(one);
        }
        if ff == one && gg == one {
            return Some(one);
        }
        if gg == zero && ff == zero {
            return Some(one);
        }
        if self.is_constant_int(ff) && self.is_constant_int(gg) {
            return Some(zero);
        }
        if ff > gg {
            /* swap f and g */
            *f = gg;
            *g = ff;
        }
        None
    }

    /// Port of `Cudd_addMonadicApply`: applies op to the discriminants of f.
    ///
    /// Returns the result if successful; `None` otherwise.
    #[doc(alias = "Cudd_addMonadicApply")]
    pub fn add_monadic_apply(&mut self, op: DdMaop, f: DdNode) -> Option<DdNode> {
        let mut res;
        loop {
            self.reordered = 0;
            res = self.cudd_add_monadic_apply_recur(op, f);
            if self.reordered != 1 {
                break;
            }
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_addLog`: natural logarithm of an ADD.
    ///
    /// The discriminants of f must be positive doubles. Returns `None` if not
    /// a terminal case; log(f) otherwise.
    #[doc(alias = "Cudd_addLog")]
    pub fn add_log(&mut self, f: DdNode) -> Option<DdNode> {
        self.add_log_term(f).into_c()
    }

    /// Body of [`DdManager::add_log`] (see [`AopTerm`]).
    fn add_log_term(&mut self, f: DdNode) -> AopTerm {
        if self.is_constant_int(f) {
            let value = self.cudd_v(f).ln();
            return AopTerm::computed(self.cudd_unique_const(value));
        }
        AopTerm::NotTerminal
    }

    /// Port of `cuddAddApplyRecur`: performs the recursive step of
    /// `Cudd_addApply`.
    ///
    /// Returns the result if successful; `None` otherwise.
    #[doc(alias = "cuddAddApplyRecur")]
    pub(crate) fn cudd_add_apply_recur(&mut self, op: DdAop, f: DdNode, g: DdNode) -> Option<DdNode> {
        let (mut f, mut g) = (f, g);

        /* Check terminal cases. Op may swap f and g to increase the
         * cache hit rate.
         */
        match self.add_op_call(op, &mut f, &mut g) {
            AopTerm::Terminal(res) => return Some(res),
            AopTerm::Failed => return None,
            AopTerm::NotTerminal => {}
        }

        /* Check cache. */
        let cache_op = op.cache_op();
        if let Some(res) = self.cudd_cache_lookup2(cache_op, f, g) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Recursive step. */
        let ford = self.cudd_i(self.index_of(f));
        let gord = self.cudd_i(self.index_of(g));
        let index;
        let (fv, fvn);
        if ford <= gord {
            index = self.index_of(f);
            fv = self.cudd_t(f);
            fvn = self.cudd_e(f);
        } else {
            index = self.index_of(g);
            fv = f;
            fvn = f;
        }
        let (gv, gvn);
        if gord <= ford {
            gv = self.cudd_t(g);
            gvn = self.cudd_e(g);
        } else {
            gv = g;
            gvn = g;
        }

        let t = self.cudd_add_apply_recur(op, fv, gv)?;
        self.cudd_ref(t);

        let e = match self.cudd_add_apply_recur(op, fvn, gvn) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);

        let res = if t == e { Some(t) } else { self.cudd_unique_inter(index as i32, t, e) };
        let res = match res {
            Some(r) => r,
            None => {
                self.recursive_deref(t);
                self.recursive_deref(e);
                return None;
            }
        };
        self.cudd_deref(t);
        self.cudd_deref(e);

        /* Store result. */
        self.cudd_cache_insert2(cache_op, f, g, res);

        Some(res)
    }

    /// Port of `cuddAddMonadicApplyRecur`: performs the recursive step of
    /// `Cudd_addMonadicApply`.
    ///
    /// Returns the result if successful; `None` otherwise.
    #[doc(alias = "cuddAddMonadicApplyRecur")]
    pub(crate) fn cudd_add_monadic_apply_recur(&mut self, op: DdMaop, f: DdNode) -> Option<DdNode> {
        /* Check terminal cases. */
        match self.add_maop_call(op, f) {
            AopTerm::Terminal(res) => return Some(res),
            AopTerm::Failed => return None,
            AopTerm::NotTerminal => {}
        }

        /* Check cache. */
        let cache_op = op.cache_op();
        if let Some(res) = self.cudd_cache_lookup1(cache_op, f) {
            return Some(res);
        }

        if self.check_whether_to_give_up() {
            return None;
        }

        /* Recursive step. */
        let index = self.index_of(f);
        let ft = self.cudd_t(f);
        let fe = self.cudd_e(f);

        let t = self.cudd_add_monadic_apply_recur(op, ft)?;
        self.cudd_ref(t);

        let e = match self.cudd_add_monadic_apply_recur(op, fe) {
            Some(e) => e,
            None => {
                self.recursive_deref(t);
                return None;
            }
        };
        self.cudd_ref(e);

        let res = if t == e { Some(t) } else { self.cudd_unique_inter(index as i32, t, e) };
        let res = match res {
            Some(r) => r,
            None => {
                self.recursive_deref(t);
                self.recursive_deref(e);
                return None;
            }
        };
        self.cudd_deref(t);
        self.cudd_deref(e);

        /* Store result. */
        self.cudd_cache_insert1(cache_op, f, res);

        Some(res)
    }
}
