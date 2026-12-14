//! Operator overloads of the C++ classes `BDD`, `ADD` and `ZDD`.
//!
//! Every binary operator works on all four combinations of owned values and
//! references (`&f & &g`, `f & &g`, `&f & g`, `f & g`), and has an assigning form
//! (`f &= &g`, `f &= g`). On failure they panic with the C++ error message; use the
//! named methods (`and`, `plus`, ...) to get a `Result`.

use std::cmp::Ordering;
use std::ops::{
    Add as AddOp, AddAssign, BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Mul, MulAssign, Neg, Not,
    Sub, SubAssign,
};

use super::{Add, Bdd, Result, Zdd};

fn unwrap_op<T>(r: Result<T>) -> T {
    match r {
        Ok(v) => v,
        Err(e) => panic!("{}", e),
    }
}

macro_rules! binop {
    ($t:ident, $tr:ident, $m:ident, $atr:ident, $am:ident, $cxx:literal, $f:expr, #[$op:meta], #[$aop:meta]) => {
        impl<'a, 'b> $tr<&'b $t> for &'a $t {
            type Output = $t;
            #[doc = concat!("Port of `", $cxx, "`.")]
            #[$op]
            fn $m(self, rhs: &'b $t) -> $t {
                let f: fn(&$t, &$t) -> Result<$t> = $f;
                unwrap_op(f(self, rhs))
            }
        }
        impl<'b> $tr<&'b $t> for $t {
            type Output = $t;
            fn $m(self, rhs: &'b $t) -> $t {
                (&self).$m(rhs)
            }
        }
        impl<'a> $tr<$t> for &'a $t {
            type Output = $t;
            fn $m(self, rhs: $t) -> $t {
                self.$m(&rhs)
            }
        }
        impl $tr<$t> for $t {
            type Output = $t;
            fn $m(self, rhs: $t) -> $t {
                (&self).$m(&rhs)
            }
        }
        impl<'b> $atr<&'b $t> for $t {
            #[doc = concat!("Port of `", $cxx, "=`: the result is built before the old value is dropped.")]
            #[$aop]
            fn $am(&mut self, rhs: &'b $t) {
                *self = (&*self).$m(rhs);
            }
        }
        impl $atr<$t> for $t {
            fn $am(&mut self, rhs: $t) {
                *self = (&*self).$m(&rhs);
            }
        }
    };
}

// BDD: `*` and `&` are conjunction, `+` and `|` disjunction, `^` exclusive or,
// `-` is `f & !g`.
binop!(
    Bdd,
    BitAnd,
    bitand,
    BitAndAssign,
    bitand_assign,
    "BDD::operator&",
    |f, g| f.and(g),
    #[doc(alias = "BDD::operator&")],
    #[doc(alias = "BDD::operator&=")]
);
binop!(
    Bdd,
    Mul,
    mul,
    MulAssign,
    mul_assign,
    "BDD::operator*",
    |f, g| f.and(g),
    #[doc(alias = "BDD::operator*")],
    #[doc(alias = "BDD::operator*=")]
);
binop!(
    Bdd,
    BitOr,
    bitor,
    BitOrAssign,
    bitor_assign,
    "BDD::operator|",
    |f, g| f.or(g),
    #[doc(alias = "BDD::operator|")],
    #[doc(alias = "BDD::operator|=")]
);
binop!(
    Bdd,
    AddOp,
    add,
    AddAssign,
    add_assign,
    "BDD::operator+",
    |f, g| f.or(g),
    #[doc(alias = "BDD::operator+")],
    #[doc(alias = "BDD::operator+=")]
);
binop!(
    Bdd,
    BitXor,
    bitxor,
    BitXorAssign,
    bitxor_assign,
    "BDD::operator^",
    |f, g| f.xor(g),
    #[doc(alias = "BDD::operator^")],
    #[doc(alias = "BDD::operator^=")]
);
binop!(
    Bdd,
    Sub,
    sub,
    SubAssign,
    sub_assign,
    "BDD::operator-",
    |f, g| f.and_not(g),
    #[doc(alias = "BDD::operator-")],
    #[doc(alias = "BDD::operator-=")]
);

// ZDD: `*` and `&` are intersection, `+` and `|` union, `-` difference.
binop!(
    Zdd,
    Mul,
    mul,
    MulAssign,
    mul_assign,
    "ZDD::operator*",
    |f, g| f.intersect(g),
    #[doc(alias = "ZDD::operator*")],
    #[doc(alias = "ZDD::operator*=")]
);
binop!(
    Zdd,
    BitAnd,
    bitand,
    BitAndAssign,
    bitand_assign,
    "ZDD::operator&",
    |f, g| f.intersect(g),
    #[doc(alias = "ZDD::operator&")],
    #[doc(alias = "ZDD::operator&=")]
);
binop!(
    Zdd,
    AddOp,
    add,
    AddAssign,
    add_assign,
    "ZDD::operator+",
    |f, g| f.union(g),
    #[doc(alias = "ZDD::operator+")],
    #[doc(alias = "ZDD::operator+=")]
);
binop!(
    Zdd,
    BitOr,
    bitor,
    BitOrAssign,
    bitor_assign,
    "ZDD::operator|",
    |f, g| f.union(g),
    #[doc(alias = "ZDD::operator|")],
    #[doc(alias = "ZDD::operator|=")]
);
binop!(
    Zdd,
    Sub,
    sub,
    SubAssign,
    sub_assign,
    "ZDD::operator-",
    |f, g| f.diff(g),
    #[doc(alias = "ZDD::operator-")],
    #[doc(alias = "ZDD::operator-=")]
);

// ADD: `+`, `*`, `-` are arithmetic; `&` is times and `|` is `Cudd_addOr`.
binop!(
    Add,
    AddOp,
    add,
    AddAssign,
    add_assign,
    "ADD::operator+",
    |f, g| f.plus(g),
    #[doc(alias = "ADD::operator+")],
    #[doc(alias = "ADD::operator+=")]
);
binop!(
    Add,
    Mul,
    mul,
    MulAssign,
    mul_assign,
    "ADD::operator*",
    |f, g| f.times(g),
    #[doc(alias = "ADD::operator*")],
    #[doc(alias = "ADD::operator*=")]
);
binop!(
    Add,
    Sub,
    sub,
    SubAssign,
    sub_assign,
    "ADD::operator-",
    |f, g| f.minus(g),
    #[doc(alias = "ADD::operator-")],
    #[doc(alias = "ADD::operator-=")]
);
binop!(
    Add,
    BitAnd,
    bitand,
    BitAndAssign,
    bitand_assign,
    "ADD::operator&",
    |f, g| f.times(g),
    #[doc(alias = "ADD::operator&")],
    #[doc(alias = "ADD::operator&=")]
);
binop!(
    Add,
    BitOr,
    bitor,
    BitOrAssign,
    bitor_assign,
    "ADD::operator|",
    |f, g| f.or(g),
    #[doc(alias = "ADD::operator|")],
    #[doc(alias = "ADD::operator|=")]
);

impl Not for &Bdd {
    type Output = Bdd;
    /// Port of `BDD::operator!` (and `operator~`).
    fn not(self) -> Bdd {
        Bdd::not(self)
    }
}

impl Not for Bdd {
    type Output = Bdd;
    fn not(self) -> Bdd {
        Bdd::not(&self)
    }
}

impl Not for &Add {
    type Output = Add;
    /// Port of `ADD::operator~` (`Cudd_addCmpl`).
    #[doc(alias = "ADD::operator~")]
    fn not(self) -> Add {
        unwrap_op(self.cmpl())
    }
}

impl Not for Add {
    type Output = Add;
    fn not(self) -> Add {
        unwrap_op(self.cmpl())
    }
}

impl Neg for &Add {
    type Output = Add;
    /// Port of unary `ADD::operator-` (`Cudd_addNegate`).
    #[doc(alias = "ADD::operator-()")]
    fn neg(self) -> Add {
        unwrap_op(self.negate())
    }
}

impl Neg for Add {
    type Output = Add;
    fn neg(self) -> Add {
        unwrap_op(self.negate())
    }
}

macro_rules! partial_ord {
    ($t:ident, $cxx:literal, #[$aliases:meta]) => {
        impl PartialOrd for $t {
            /// `Less` if `self < other` (strictly contained), `Greater` for the
            /// converse, `None` if incomparable or if the DDs belong to
            /// different managers (C++ throws).
            #[$aliases]
            fn partial_cmp(&self, other: &$t) -> Option<Ordering> {
                if !self.mgr.same(&other.mgr) {
                    None
                } else if self == other {
                    Some(Ordering::Equal)
                } else if self.leq(other) {
                    Some(Ordering::Less)
                } else if other.leq(self) {
                    Some(Ordering::Greater)
                } else {
                    None
                }
            }
            #[doc = concat!("Port of `", $cxx, "::operator<`: `self != other && self <= other`; `false` for DDs of different managers.")]
            fn lt(&self, other: &$t) -> bool {
                self.mgr.same(&other.mgr) && self.node != other.node && self.leq(other)
            }
            #[doc = concat!("Port of `", $cxx, "::operator<=`; `false` for DDs of different managers.")]
            fn le(&self, other: &$t) -> bool {
                self.mgr.same(&other.mgr) && self.leq(other)
            }
            #[doc = concat!("Port of `", $cxx, "::operator>`; `false` for DDs of different managers.")]
            fn gt(&self, other: &$t) -> bool {
                self.mgr.same(&other.mgr) && self.node != other.node && other.leq(self)
            }
            #[doc = concat!("Port of `", $cxx, "::operator>=`; `false` for DDs of different managers.")]
            fn ge(&self, other: &$t) -> bool {
                self.mgr.same(&other.mgr) && other.leq(self)
            }
        }
    };
}

partial_ord!(
    Bdd,
    "BDD",
    #[doc(alias = "BDD::operator<=", alias = "BDD::operator>=", alias = "BDD::operator<", alias = "BDD::operator>")]
);
partial_ord!(
    Add,
    "ADD",
    #[doc(alias = "ADD::operator<=", alias = "ADD::operator>=", alias = "ADD::operator<", alias = "ADD::operator>")]
);
// ZDD: `<=` is set inclusion (`Cudd_zddDiffConst(f, g) == zero`).
partial_ord!(
    Zdd,
    "ZDD",
    #[doc(alias = "ZDD::operator<=", alias = "ZDD::operator>=", alias = "ZDD::operator<", alias = "ZDD::operator>")]
);
