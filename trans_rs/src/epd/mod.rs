//! Extended precision double (EPD) arithmetic.
//!
//! This module provides extended precision floating-point arithmetic by storing
//! a floating-point significand and a separate integer exponent.

use std::cmp::Ordering;

/// Type of an extended precision double.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EpdType {
    /// Normal number
    Normal,
    /// Zero (positive or negative)
    Zero,
    /// Infinity (positive or negative)
    Infinity,
    /// Not a number
    NaN,
}

/// Extended precision double.
///
/// Represents a number as `significand * 2^exponent` where the significand
/// is a double-precision floating-point number in the range [1, 2).
#[derive(Clone, Debug)]
pub struct EpDouble {
    type_: EpdType,
    exponent: i32,
    significand: f64,
}

impl EpDouble {
    /// Create an EPD from a regular f64.
    pub fn from_f64(value: f64) -> Self {
        if value.is_nan() {
            return Self::nan();
        }
        if value.is_infinite() {
            return Self::infinity(value.is_sign_positive());
        }
        if value == 0.0 {
            return Self::zero(value.is_sign_positive());
        }

        // Extract exponent and significand using bit manipulation
        let bits = value.to_bits();
        let sign = (bits >> 63) != 0;
        let biased_exp = ((bits >> 52) & 0x7ff) as i32;
        let mantissa = bits & 0xfffffffffffff;

        let (exp, sig) = if biased_exp == 0 {
            // Denormal number
            let sig_bits = mantissa;
            let exp = -1022;
            (exp, f64::from_bits((sign as u64) << 63 | sig_bits))
        } else {
            // Normal number
            let sig_bits = mantissa | 0x10000000000000;
            let exp = biased_exp - 1023;
            (
                exp,
                f64::from_bits((sign as u64) << 63 | 0x3ff0000000000000 | (mantissa >> 1)),
            )
        };

        let mut result = Self {
            type_: EpdType::Normal,
            exponent: exp,
            significand: sig,
        };

        result.normalize();
        result
    }

    /// Convert to a regular f64.
    pub fn to_f64(&self) -> f64 {
        match self.type_ {
            EpdType::NaN => f64::NAN,
            EpdType::Zero => {
                if self.significand.is_sign_negative() {
                    -0.0
                } else {
                    0.0
                }
            }
            EpdType::Infinity => {
                if self.significand.is_sign_negative() {
                    f64::NEG_INFINITY
                } else {
                    f64::INFINITY
                }
            }
            EpdType::Normal => {
                // Reconstruct the f64 value
                self.significand * 2f64.powi(self.exponent)
            }
        }
    }

    /// Create a zero EPD.
    pub fn zero(positive: bool) -> Self {
        Self {
            type_: EpdType::Zero,
            exponent: 0,
            significand: if positive { 0.0 } else { -0.0 },
        }
    }

    /// Create an infinity EPD.
    pub fn infinity(positive: bool) -> Self {
        Self {
            type_: EpdType::Infinity,
            exponent: 0,
            significand: if positive {
                f64::INFINITY
            } else {
                f64::NEG_INFINITY
            },
        }
    }

    /// Create a NaN EPD.
    pub fn nan() -> Self {
        Self {
            type_: EpdType::NaN,
            exponent: 0,
            significand: f64::NAN,
        }
    }

    /// Check if this is NaN.
    pub fn is_nan(&self) -> bool {
        self.type_ == EpdType::NaN
    }

    /// Check if this is infinite.
    pub fn is_infinite(&self) -> bool {
        self.type_ == EpdType::Infinity
    }

    /// Check if this is zero.
    pub fn is_zero(&self) -> bool {
        self.type_ == EpdType::Zero
    }

    /// Check if this is normal.
    pub fn is_normal(&self) -> bool {
        self.type_ == EpdType::Normal
    }

    /// Get the sign of the number.
    pub fn is_negative(&self) -> bool {
        self.significand.is_sign_negative()
    }

    /// Normalize the representation.
    ///
    /// Ensures the significand is in the range [1, 2) for normal numbers.
    fn normalize(&mut self) {
        if self.type_ != EpdType::Normal {
            return;
        }

        let abs_sig = self.significand.abs();

        if abs_sig == 0.0 {
            self.type_ = EpdType::Zero;
            return;
        }

        if abs_sig.is_infinite() {
            self.type_ = EpdType::Infinity;
            return;
        }

        if abs_sig.is_nan() {
            self.type_ = EpdType::NaN;
            return;
        }

        // Normalize to [1, 2)
        while abs_sig >= 2.0 && self.exponent < i32::MAX {
            self.significand /= 2.0;
            self.exponent += 1;
        }

        while abs_sig < 1.0 && self.exponent > i32::MIN {
            self.significand *= 2.0;
            self.exponent -= 1;
        }
    }

    /// Add two EPDs.
    pub fn add(&self, other: &Self) -> Self {
        match (self.type_, other.type_) {
            (EpdType::NaN, _) | (_, EpdType::NaN) => Self::nan(),
            (EpdType::Infinity, EpdType::Infinity) => {
                if self.is_negative() == other.is_negative() {
                    Self::infinity(!self.is_negative())
                } else {
                    Self::nan() // Inf - Inf = NaN
                }
            }
            (EpdType::Infinity, _) => Self::infinity(!self.is_negative()),
            (_, EpdType::Infinity) => Self::infinity(!other.is_negative()),
            (EpdType::Zero, _) => other.clone(),
            (_, EpdType::Zero) => self.clone(),
            (EpdType::Normal, EpdType::Normal) => {
                // Align exponents
                let (mut sig1, mut sig2, exp) = if self.exponent > other.exponent {
                    let diff = (self.exponent - other.exponent).min(52);
                    (
                        self.significand,
                        other.significand / 2f64.powi(diff),
                        self.exponent,
                    )
                } else {
                    let diff = (other.exponent - self.exponent).min(52);
                    (
                        self.significand / 2f64.powi(diff),
                        other.significand,
                        other.exponent,
                    )
                };

                let sum = sig1 + sig2;
                let mut result = Self {
                    type_: EpdType::Normal,
                    exponent: exp,
                    significand: sum,
                };
                result.normalize();
                result
            }
        }
    }

    /// Multiply two EPDs.
    pub fn multiply(&self, other: &Self) -> Self {
        match (self.type_, other.type_) {
            (EpdType::NaN, _) | (_, EpdType::NaN) => Self::nan(),
            (EpdType::Infinity, EpdType::Zero) | (EpdType::Zero, EpdType::Infinity) => {
                Self::nan()
            }
            (EpdType::Infinity, _) | (_, EpdType::Infinity) => {
                let sign = self.is_negative() ^ other.is_negative();
                Self::infinity(!sign)
            }
            (EpdType::Zero, _) | (_, EpdType::Zero) => {
                let sign = self.is_negative() ^ other.is_negative();
                Self::zero(!sign)
            }
            (EpdType::Normal, EpdType::Normal) => {
                let mut result = Self {
                    type_: EpdType::Normal,
                    exponent: self.exponent + other.exponent,
                    significand: self.significand * other.significand,
                };
                result.normalize();
                result
            }
        }
    }

    /// Negate the EPD.
    pub fn negate(&self) -> Self {
        Self {
            type_: self.type_,
            exponent: self.exponent,
            significand: -self.significand,
        }
    }

    /// Compare two EPDs.
    pub fn compare(&self, other: &Self) -> Ordering {
        match (self.type_, other.type_) {
            (EpdType::NaN, _) | (_, EpdType::NaN) => Ordering::Equal, // NaN == NaN for our purposes
            (EpdType::Infinity, EpdType::Infinity) => {
                self.significand.partial_cmp(&other.significand).unwrap()
            }
            (EpdType::Infinity, _) => {
                if self.is_negative() {
                    Ordering::Less
                } else {
                    Ordering::Greater
                }
            }
            (_, EpdType::Infinity) => {
                if other.is_negative() {
                    Ordering::Greater
                } else {
                    Ordering::Less
                }
            }
            (EpdType::Zero, EpdType::Zero) => Ordering::Equal,
            (EpdType::Zero, EpdType::Normal) => {
                if other.is_negative() {
                    Ordering::Greater
                } else {
                    Ordering::Less
                }
            }
            (EpdType::Normal, EpdType::Zero) => {
                if self.is_negative() {
                    Ordering::Less
                } else {
                    Ordering::Greater
                }
            }
            (EpdType::Normal, EpdType::Normal) => {
                // Compare sign first
                match (self.is_negative(), other.is_negative()) {
                    (true, false) => Ordering::Less,
                    (false, true) => Ordering::Greater,
                    (neg, _) => {
                        // Same sign, compare exponents
                        let exp_cmp = self.exponent.cmp(&other.exponent);
                        if exp_cmp != Ordering::Equal {
                            if neg {
                                exp_cmp.reverse()
                            } else {
                                exp_cmp
                            }
                        } else {
                            // Same exponent, compare significands
                            self.significand.partial_cmp(&other.significand).unwrap()
                        }
                    }
                }
            }
        }
    }
}

impl std::fmt::Display for EpDouble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.type_ {
            EpdType::NaN => write!(f, "NaN"),
            EpdType::Infinity => {
                if self.is_negative() {
                    write!(f, "-Inf")
                } else {
                    write!(f, "+Inf")
                }
            }
            EpdType::Zero => {
                if self.is_negative() {
                    write!(f, "-0.0")
                } else {
                    write!(f, "+0.0")
                }
            }
            EpdType::Normal => write!(f, "{}e{}", self.significand, self.exponent),
        }
    }
}

impl PartialEq for EpDouble {
    fn eq(&self, other: &Self) -> bool {
        self.compare(other) == Ordering::Equal
    }
}

impl PartialOrd for EpDouble {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.compare(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_f64() {
        let epd = EpDouble::from_f64(1.0);
        assert!(epd.is_normal());
        assert!(!epd.is_negative());

        let epd_zero = EpDouble::from_f64(0.0);
        assert!(epd_zero.is_zero());

        let epd_inf = EpDouble::from_f64(f64::INFINITY);
        assert!(epd_inf.is_infinite());

        let epd_nan = EpDouble::from_f64(f64::NAN);
        assert!(epd_nan.is_nan());
    }

    #[test]
    fn test_multiply() {
        let a = EpDouble::from_f64(2.0);
        let b = EpDouble::from_f64(3.0);
        let result = a.multiply(&b);

        assert!((result.to_f64() - 6.0).abs() < 1e-10);
    }

    #[test]
    fn test_add() {
        let a = EpDouble::from_f64(2.0);
        let b = EpDouble::from_f64(3.0);
        let result = a.add(&b);

        assert!((result.to_f64() - 5.0).abs() < 1e-10);
    }

    #[test]
    fn test_special_values() {
        let zero = EpDouble::zero(true);
        let inf = EpDouble::infinity(true);
        let nan = EpDouble::nan();

        assert!(zero.is_zero());
        assert!(inf.is_infinite());
        assert!(nan.is_nan());
    }

    #[test]
    fn test_compare() {
        let a = EpDouble::from_f64(2.0);
        let b = EpDouble::from_f64(3.0);

        assert_eq!(a.compare(&b), Ordering::Less);
        assert_eq!(b.compare(&a), Ordering::Greater);
        assert_eq!(a.compare(&a), Ordering::Equal);
    }
}
