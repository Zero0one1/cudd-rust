//! Port of `cudd/cuddApa.c`: arbitrary-precision unsigned integers.
//!
//! A `DdApaNumber` is a big-endian array of 32-bit digits (`number[0]` is the
//! most significant). The functions take the number of digits and slices, as
//! in C. C callers often pass the same array as input and output
//! (`Cudd_ApaAdd(d, a, b, b)`, `Cudd_ApaShortDivision(d, w, 10, w)`); all
//! these functions are element-wise safe under such aliasing, and the
//! `*_in_place` variants below provide those call shapes in Rust.
//!
//! The minterm-counting functions (`Cudd_ApaCountMinterm`,
//! `Cudd_ApaPrintMinterm`, `Cudd_ApaPrintMintermExp`, `Cudd_ApaPrintDensity`)
//! walk a decision diagram. They are written against the small trait
//! [`ApaDdView`], which the manager implements, so that this module does not
//! depend on the core data structures.

use std::io::Write;

use crate::st::{st_ptrcmp, st_ptrhash, StKeyBits, StTable};

/// Type of digits of arbitrary-precision integers (`DdApaDigit`).
pub type DdApaDigit = u32;
/// Type used for intermediate results (`DdApaDoubleDigit`).
pub type DdApaDoubleDigit = u64;
/// Arbitrary-precision integer (`DdApaNumber`).
pub type DdApaNumber = Vec<DdApaDigit>;

/// Number of bits in a digit (`DD_APA_BITS`).
pub const DD_APA_BITS: i32 = 32;
/// Base of the digits (`DD_APA_BASE`).
pub const DD_APA_BASE: DdApaDoubleDigit = 1 << DD_APA_BITS;
/// Mask of a digit (`DD_APA_MASK`).
pub const DD_APA_MASK: DdApaDoubleDigit = DD_APA_BASE - 1;

/// Least significant digit of a double digit (`DD_LSDIGIT`).
#[doc(alias = "DD_LSDIGIT")]
#[inline]
fn dd_lsdigit(x: DdApaDoubleDigit) -> DdApaDoubleDigit {
    x & DD_APA_MASK
}

/// Most significant digit of a double digit (`DD_MSDIGIT`).
#[doc(alias = "DD_MSDIGIT")]
#[inline]
fn dd_msdigit(x: DdApaDoubleDigit) -> DdApaDoubleDigit {
    x >> DD_APA_BITS
}

/// C conversion of a `double` to `unsigned int` as compiled for x86-64
/// (`cvttsd2si` to a 64-bit register, keep the low 32 bits): out-of-range
/// values and NaN give 0.
#[inline]
fn c_double_to_uint(x: f64) -> u32 {
    const TWO_63: f64 = 9_223_372_036_854_775_808.0; // 2^63, exact
    if x.is_nan() || !(-TWO_63..TWO_63).contains(&x) {
        0
    } else {
        (x as i64) as u32
    }
}

/// Number of decimal digits allotted for a number of `digits` digits
/// (`(int) (digits * log10((double) DD_APA_BASE))`).
#[inline]
fn decimal_digits_base(digits: i32) -> i32 {
    (digits as f64 * (DD_APA_BASE as f64).log10()) as i32
}

/// Returns the number of digits for an arbitrary precision integer with
/// `binary_digits` binary digits.
#[doc(alias = "Cudd_ApaNumberOfDigits")]
pub fn apa_number_of_digits(binary_digits: i32) -> i32 {
    let mut digits = binary_digits / DD_APA_BITS;
    if digits * DD_APA_BITS != binary_digits {
        digits += 1;
    }
    digits
}

/// Allocates an arbitrary precision integer of `digits` digits (C leaves
/// the digits uninitialised; here they are 0). `Cudd_FreeApaNumber` is
/// `drop`.
#[doc(alias = "Cudd_NewApaNumber", alias = "Cudd_FreeApaNumber")]
pub fn new_apa_number(digits: i32) -> DdApaNumber {
    vec![0; digits.max(0) as usize]
}

/// Makes a copy of an arbitrary precision integer.
#[doc(alias = "Cudd_ApaCopy")]
pub fn apa_copy(digits: i32, source: &[DdApaDigit], dest: &mut [DdApaDigit]) {
    for i in 0..digits.max(0) as usize {
        dest[i] = source[i];
    }
}

/// Adds two arbitrary precision integers into `sum`; returns the carry out
/// of the most significant digit.
#[doc(alias = "Cudd_ApaAdd")]
pub fn apa_add(digits: i32, a: &[DdApaDigit], b: &[DdApaDigit], sum: &mut [DdApaDigit]) -> DdApaDigit {
    let mut partial: DdApaDoubleDigit = 0;
    for i in (0..digits.max(0) as usize).rev() {
        partial = dd_msdigit(partial) + a[i] as DdApaDoubleDigit + b[i] as DdApaDoubleDigit;
        sum[i] = dd_lsdigit(partial) as DdApaDigit;
    }
    dd_msdigit(partial) as DdApaDigit
}

/// `Cudd_ApaAdd(digits, a, sum, sum)`: adds `a` to `sum` in place.
pub fn apa_add_in_place(digits: i32, a: &[DdApaDigit], sum: &mut [DdApaDigit]) -> DdApaDigit {
    let mut partial: DdApaDoubleDigit = 0;
    for i in (0..digits.max(0) as usize).rev() {
        partial = dd_msdigit(partial) + a[i] as DdApaDoubleDigit + sum[i] as DdApaDoubleDigit;
        sum[i] = dd_lsdigit(partial) as DdApaDigit;
    }
    dd_msdigit(partial) as DdApaDigit
}

/// Subtracts `b` from `a` into `diff`; returns the borrow out of the most
/// significant digit (C returns `DD_MSDIGIT(partial) - 1` as a digit, i.e.
/// `0` or `0xffffffff`).
#[doc(alias = "Cudd_ApaSubtract")]
pub fn apa_subtract(
    digits: i32,
    a: &[DdApaDigit],
    b: &[DdApaDigit],
    diff: &mut [DdApaDigit],
) -> DdApaDigit {
    let mut partial: DdApaDoubleDigit = DD_APA_BASE;
    for i in (0..digits.max(0) as usize).rev() {
        partial = (dd_msdigit(partial) + DD_APA_MASK + a[i] as DdApaDoubleDigit)
            .wrapping_sub(b[i] as DdApaDoubleDigit);
        diff[i] = dd_lsdigit(partial) as DdApaDigit;
    }
    (dd_msdigit(partial) as DdApaDigit).wrapping_sub(1)
}

/// Divides an arbitrary precision integer by a digit; the quotient goes in
/// `quotient` and the remainder is returned.
#[doc(alias = "Cudd_ApaShortDivision")]
pub fn apa_short_division(
    digits: i32,
    dividend: &[DdApaDigit],
    divisor: DdApaDigit,
    quotient: &mut [DdApaDigit],
) -> DdApaDigit {
    let mut remainder: DdApaDigit = 0;
    for i in 0..digits.max(0) as usize {
        let partial = remainder as DdApaDoubleDigit * DD_APA_BASE + dividend[i] as DdApaDoubleDigit;
        quotient[i] = (partial / divisor as DdApaDoubleDigit) as DdApaDigit;
        remainder = (partial % divisor as DdApaDoubleDigit) as DdApaDigit;
    }
    remainder
}

/// `Cudd_ApaShortDivision(digits, number, divisor, number)`.
pub fn apa_short_division_in_place(digits: i32, number: &mut [DdApaDigit], divisor: DdApaDigit) -> DdApaDigit {
    let mut remainder: DdApaDigit = 0;
    for i in 0..digits.max(0) as usize {
        let partial = remainder as DdApaDoubleDigit * DD_APA_BASE + number[i] as DdApaDoubleDigit;
        number[i] = (partial / divisor as DdApaDoubleDigit) as DdApaDigit;
        remainder = (partial % divisor as DdApaDoubleDigit) as DdApaDigit;
    }
    remainder
}

/// Divides an arbitrary precision integer by an unsigned int using `double`
/// arithmetic (deprecated in C: inexact for large divisors, reproduced as
/// is). Returns the remainder.
#[doc(alias = "Cudd_ApaIntDivision")]
pub fn apa_int_division(
    digits: i32,
    dividend: &[DdApaDigit],
    divisor: u32,
    quotient: &mut [DdApaDigit],
) -> u32 {
    let mut remainder: u32 = 0;
    let ddiv = divisor as f64;
    for i in 0..digits.max(0) as usize {
        let partial = remainder as f64 * DD_APA_BASE as f64 + dividend[i] as f64;
        quotient[i] = c_double_to_uint(partial / ddiv);
        remainder = c_double_to_uint(partial - (quotient[i] as f64 * ddiv));
    }
    remainder
}

/// Shifts `a` right by one binary place into `b`; the most significant bit
/// of the result is taken from `in_`.
#[doc(alias = "Cudd_ApaShiftRight")]
pub fn apa_shift_right(digits: i32, in_: DdApaDigit, a: &[DdApaDigit], b: &mut [DdApaDigit]) {
    let d = digits as isize;
    let mut i = d - 1;
    while i > 0 {
        let iu = i as usize;
        b[iu] = (a[iu] >> 1) | ((a[iu - 1] & 1) << (DD_APA_BITS - 1));
        i -= 1;
    }
    b[0] = (a[0] >> 1) | (in_ << (DD_APA_BITS - 1));
}

/// `Cudd_ApaShiftRight(digits, in, number, number)`.
pub fn apa_shift_right_in_place(digits: i32, in_: DdApaDigit, number: &mut [DdApaDigit]) {
    let d = digits as isize;
    let mut i = d - 1;
    while i > 0 {
        let iu = i as usize;
        number[iu] = (number[iu] >> 1) | ((number[iu - 1] & 1) << (DD_APA_BITS - 1));
        i -= 1;
    }
    number[0] = (number[0] >> 1) | (in_ << (DD_APA_BITS - 1));
}

/// Sets an arbitrary precision integer to a one-digit literal.
#[doc(alias = "Cudd_ApaSetToLiteral")]
pub fn apa_set_to_literal(digits: i32, number: &mut [DdApaDigit], literal: DdApaDigit) {
    for i in 0..(digits - 1).max(0) as usize {
        number[i] = 0;
    }
    number[(digits - 1) as usize] = literal;
}

/// Sets an arbitrary precision integer to a power of two; to 0 if the power
/// is too large to be represented.
#[doc(alias = "Cudd_ApaPowerOfTwo")]
pub fn apa_power_of_two(digits: i32, number: &mut [DdApaDigit], power: i32) {
    for i in 0..digits.max(0) as usize {
        number[i] = 0;
    }
    let i = digits - 1 - power / DD_APA_BITS;
    if i < 0 {
        return;
    }
    let index = power & (DD_APA_BITS - 1);
    number[i as usize] = (1 as DdApaDigit) << index;
}

/// Compares two arbitrary precision integers: 1 if the first is larger, 0 if
/// equal, -1 if the second is larger.
#[doc(alias = "Cudd_ApaCompare")]
pub fn apa_compare(
    digits_first: i32,
    first: &[DdApaDigit],
    digits_second: i32,
    second: &[DdApaDigit],
) -> i32 {
    // Find first non-zero in both numbers.
    let mut first_nz = 0;
    while first_nz < digits_first {
        if first[first_nz as usize] != 0 {
            break;
        }
        first_nz += 1;
    }
    let mut second_nz = 0;
    while second_nz < digits_second {
        if second[second_nz as usize] != 0 {
            break;
        }
        second_nz += 1;
    }
    if digits_first - first_nz > digits_second - second_nz {
        return 1;
    } else if digits_first - first_nz < digits_second - second_nz {
        return -1;
    }
    for i in 0..(digits_first - first_nz) {
        let f = first[(first_nz + i) as usize];
        let s = second[(second_nz + i) as usize];
        if f > s {
            return 1;
        } else if f < s {
            return -1;
        }
    }
    0
}

/// Compares the ratios of two arbitrary precision integers to two unsigned
/// ints: 1 if the first is larger, 0 if equal, -1 if the second is larger.
#[doc(alias = "Cudd_ApaCompareRatios")]
pub fn apa_compare_ratios(
    digits_first: i32,
    first_num: &[DdApaDigit],
    first_den: u32,
    digits_second: i32,
    second_num: &[DdApaDigit],
    second_den: u32,
) -> i32 {
    let mut first = new_apa_number(digits_first);
    let first_rem = apa_int_division(digits_first, first_num, first_den, &mut first);
    let mut second = new_apa_number(digits_second);
    let second_rem = apa_int_division(digits_second, second_num, second_den, &mut second);
    let result = apa_compare(digits_first, &first, digits_second, &second);
    if result == 0 {
        let r1 = first_rem as f64 / first_den as f64;
        let r2 = second_rem as f64 / second_den as f64;
        if r1 > r2 {
            return 1;
        } else if r1 < r2 {
            return -1;
        }
    }
    result
}

/// Prints an arbitrary precision integer in hexadecimal format (8 hex
/// digits per digit). Returns 1 if successful, 0 otherwise.
#[doc(alias = "Cudd_ApaPrintHex")]
pub fn apa_print_hex(fp: &mut dyn Write, digits: i32, number: &[DdApaDigit]) -> i32 {
    for i in 0..digits.max(0) as usize {
        if write!(fp, "{:08x}", number[i]).is_err() {
            return 0;
        }
    }
    1
}

/// Converts to decimal digits, most significant first (the conversion loop
/// shared by the decimal printing functions).
fn to_decimal(digits: i32, number: &[DdApaDigit], decimal_digits: i32) -> Vec<u8> {
    let mut work = new_apa_number(digits);
    apa_copy(digits, number, &mut work);
    let mut decimal = vec![0u8; decimal_digits.max(0) as usize];
    for i in (0..decimal_digits.max(0) as usize).rev() {
        let remainder = apa_short_division_in_place(digits, &mut work, 10);
        decimal[i] = remainder as u8;
    }
    decimal
}

/// Prints an arbitrary precision integer in decimal format. Returns 1 if
/// successful, 0 otherwise.
#[doc(alias = "Cudd_ApaPrintDecimal")]
pub fn apa_print_decimal(fp: &mut dyn Write, digits: i32, number: &[DdApaDigit]) -> i32 {
    let decimal_digits = decimal_digits_base(digits) + 1;
    let decimal = to_decimal(digits, number, decimal_digits);
    let mut leadingzero = true;
    for i in 0..decimal_digits as usize {
        leadingzero = leadingzero && decimal[i] == 0;
        if (!leadingzero || i == (decimal_digits - 1) as usize) && write!(fp, "{}", decimal[i]).is_err() {
            return 0;
        }
    }
    1
}

/// Converts an arbitrary precision integer to a string in decimal format.
#[doc(alias = "Cudd_ApaStringDecimal")]
pub fn apa_string_decimal(digits: i32, number: &[DdApaDigit]) -> String {
    let decimal_digits = decimal_digits_base(digits) + 1;
    let decimal = to_decimal(digits, number, decimal_digits);
    // Find first significant digit.
    let mut fsd = 0;
    while fsd < decimal_digits - 1 {
        if decimal[fsd as usize] != 0 {
            break;
        }
        fsd += 1;
    }
    decimal[fsd as usize..]
        .iter()
        .map(|&d| (d + b'0') as char)
        .collect()
}

/// Prints an arbitrary precision integer in exponential format with
/// `precision` significant digits (as an integer if all digits fit; rounding
/// to nearest with ties to even otherwise). Returns 1 if successful, 0
/// otherwise.
///
/// Deviation: for `precision <= 0` C reads `decimal[last]` and
/// `decimal[last - 1]` with `last = first + precision`, which can be before
/// the start of the array (undefined behaviour). Here digits outside the
/// array read as 0 (the in-range digits before `first` are 0 as well), so the
/// function never panics: it prints only the exponent (`e+NN`) and returns
/// 1, as C does whenever its out-of-bounds reads happen to be 0.
#[doc(alias = "Cudd_ApaPrintExponential")]
pub fn apa_print_exponential(fp: &mut dyn Write, digits: i32, number: &[DdApaDigit], precision: i32) -> i32 {
    // We add an extra digit to have room for rounding up.
    let decimal_digits = decimal_digits_base(digits) + 2;
    // Convert to decimal, keeping track of the most significant non-zero.
    let mut work = new_apa_number(digits);
    apa_copy(digits, number, &mut work);
    let mut decimal = vec![0u8; decimal_digits as usize];
    let mut first = decimal_digits - 1;
    for i in (0..decimal_digits).rev() {
        let remainder = apa_short_division_in_place(digits, &mut work, 10);
        decimal[i as usize] = remainder as u8;
        if remainder != 0 {
            first = i;
        }
    }
    let mut last = first.saturating_add(precision).min(decimal_digits);
    // Digit `i`, or 0 outside the array (C reads out of bounds there).
    let dig = |decimal: &[u8], i: i32| -> u8 {
        if i >= 0 && (i as usize) < decimal.len() {
            decimal[i as usize]
        } else {
            0
        }
    };

    // See if we can print as integer.
    if decimal_digits - first <= precision {
        for i in first..last {
            if write!(fp, "{}", decimal[i as usize]).is_err() {
                return 0;
            }
        }
        return 1;
    }

    // If we get here we need to print an exponent. Take care of rounding.
    let carry: u8 = if last == decimal_digits {
        0
    } else if dig(&decimal, last) < 5 {
        0
    } else if dig(&decimal, last) == 5 {
        let non_zero = ((last + 1)..decimal_digits).any(|i| dig(&decimal, i) > 0);
        if non_zero {
            1
        } else if dig(&decimal, last - 1) & 1 != 0 {
            // odd
            1
        } else {
            0
        }
    } else {
        1
    };

    // Add carry.
    let mut i = last - 1;
    while i >= 0 && (i as usize) < decimal.len() {
        let tmp = decimal[i as usize] + carry;
        if tmp < 10 {
            decimal[i as usize] = tmp;
            break;
        } else {
            decimal[i as usize] = tmp - 10;
        }
        i -= 1;
    }

    // Don't print trailing zeros.
    while last > first && decimal[(last - 1) as usize] == 0 {
        last -= 1;
    }

    // Print.
    for i in first..last {
        if write!(fp, "{}{}", if i == first + 1 { "." } else { "" }, decimal[i as usize]).is_err() {
            return 0;
        }
    }
    if write!(fp, "e+{:02}", decimal_digits - first - 1).is_err() {
        return 0;
    }
    1
}

/// The view of a decision diagram needed by the minterm-counting functions
/// of `cuddApa.c`. The manager implements it; `Node` is the edge handle
/// (C `DdNode *`, possibly complemented).
pub trait ApaDdView {
    /// Edge handle (C `DdNode *`). Its [`StKeyBits`] value is used as the
    /// pointer value for the `st_ptrhash` visited table.
    type Node: Copy + Eq + StKeyBits + 'static;

    /// `Cudd_Regular(n)`
    fn regular(&self, n: Self::Node) -> Self::Node;
    /// `Cudd_IsComplement(n)`
    fn is_complement(&self, n: Self::Node) -> bool;
    /// `Cudd_Not(n)`
    fn not(&self, n: Self::Node) -> Self::Node;
    /// `cuddIsConstant(n)` of a regular node.
    fn is_constant(&self, n: Self::Node) -> bool;
    /// `cuddT(n)` of a regular internal node.
    fn then_child(&self, n: Self::Node) -> Self::Node;
    /// `cuddE(n)` of a regular internal node.
    fn else_child(&self, n: Self::Node) -> Self::Node;
    /// `n->ref` of a regular node.
    fn ref_count(&self, n: Self::Node) -> u32;
    /// `manager->background`
    fn background(&self) -> Self::Node;
    /// `manager->one`
    fn one(&self) -> Self::Node;
    /// `Cudd_DagSize(n)`
    fn dag_size(&self, n: Self::Node) -> i32;
}

/// Counts the number of minterms of a DD that depends on `nvars` variables.
/// Returns the count and its number of digits (C: return value and the
/// `digits` out-parameter), or `None` where C returns NULL.
#[doc(alias = "Cudd_ApaCountMinterm")]
pub fn apa_count_minterm<M: ApaDdView + ?Sized>(
    manager: &M,
    node: M::Node,
    nvars: i32,
) -> Option<(DdApaNumber, i32)> {
    let digits = apa_number_of_digits(nvars + 1);
    let mut mmax = new_apa_number(digits);
    apa_power_of_two(digits, &mut mmax, nvars);
    let mut mmin = new_apa_number(digits);
    apa_set_to_literal(digits, &mut mmin, 0);
    let mut table: StTable<M::Node, DdApaNumber> =
        StTable::init_table(|a: &M::Node, b: &M::Node| st_ptrcmp(a, b), |k: &M::Node, m| st_ptrhash(k, m));
    let i = cudd_apa_count_minterm_aux(manager, manager.regular(node), digits, &mmax, &mmin, &mut table)?;
    let mut count = new_apa_number(digits);
    if manager.is_complement(node) {
        apa_subtract(digits, &mmax, &i, &mut count);
    } else {
        apa_copy(digits, &i, &mut count);
    }
    Some((count, digits))
}

/// Prints the number of minterms of a BDD or ADD using arbitrary precision
/// arithmetic, followed by a newline. Returns 1 if successful, 0 otherwise.
#[doc(alias = "Cudd_ApaPrintMinterm")]
pub fn apa_print_minterm<M: ApaDdView + ?Sized>(fp: &mut dyn Write, dd: &M, node: M::Node, nvars: i32) -> i32 {
    let Some((count, digits)) = apa_count_minterm(dd, node, nvars) else {
        return 0;
    };
    let result = apa_print_decimal(fp, digits, &count);
    if writeln!(fp).is_err() {
        return 0;
    }
    result
}

/// Prints the number of minterms of a BDD or ADD in exponential format with
/// `precision` significant digits, followed by a newline. Returns 1 if
/// successful, 0 otherwise.
#[doc(alias = "Cudd_ApaPrintMintermExp")]
pub fn apa_print_minterm_exp<M: ApaDdView + ?Sized>(
    fp: &mut dyn Write,
    dd: &M,
    node: M::Node,
    nvars: i32,
    precision: i32,
) -> i32 {
    let Some((count, digits)) = apa_count_minterm(dd, node, nvars) else {
        return 0;
    };
    let result = apa_print_exponential(fp, digits, &count, precision);
    if writeln!(fp).is_err() {
        return 0;
    }
    result
}

/// Prints the density (minterms per node) of a BDD or ADD using arbitrary
/// precision arithmetic. Returns 1 if successful, 0 otherwise.
#[doc(alias = "Cudd_ApaPrintDensity")]
pub fn apa_print_density<M: ApaDdView + ?Sized>(fp: &mut dyn Write, dd: &M, node: M::Node, nvars: i32) -> i32 {
    let Some((count, digits)) = apa_count_minterm(dd, node, nvars) else {
        return 0;
    };
    let size = dd.dag_size(node) as u32;
    let mut density = new_apa_number(digits);
    let remainder = apa_int_division(digits, &count, size, &mut density);
    let result = apa_print_decimal(fp, digits, &density);
    let fractional = c_double_to_uint(remainder as f64 / size as f64 * 1_000_000.0);
    if writeln!(fp, ".{}", fractional).is_err() {
        return 0;
    }
    result
}

/// Recursive step of `Cudd_ApaCountMinterm`, based on
/// `|f| = (|f0| + |f1|) / 2` and `|f'| = mmax - |f|`. `node` is regular.
/// Results are cached only for nodes with reference count greater than 1,
/// as in C. (C hands out shared or fresh arrays and frees the fresh ones
/// based on reference counts; here every call returns its own copy, so the
/// `cuddApaStCountfree` callback that freed the table entries is `drop`.)
#[doc(alias = "cuddApaCountMintermAux", alias = "cuddApaStCountfree")]
fn cudd_apa_count_minterm_aux<M: ApaDdView + ?Sized>(
    manager: &M,
    node: M::Node,
    digits: i32,
    mmax: &[DdApaDigit],
    mmin: &[DdApaDigit],
    table: &mut StTable<M::Node, DdApaNumber>,
) -> Option<DdApaNumber> {
    if manager.is_constant(node) {
        if node == manager.background() || node == manager.not(manager.one()) {
            return Some(mmin[..digits as usize].to_vec());
        } else {
            return Some(mmax[..digits as usize].to_vec());
        }
    }
    if manager.ref_count(node) > 1 {
        if let Some(mint) = table.lookup(&node) {
            return Some(mint.clone());
        }
    }
    let nt = manager.then_child(node);
    let ne = manager.else_child(node);

    let mint1 = cudd_apa_count_minterm_aux(manager, nt, digits, mmax, mmin, table)?;
    let mint2 = cudd_apa_count_minterm_aux(manager, manager.regular(ne), digits, mmax, mmin, table)?;
    let mut mint = new_apa_number(digits);
    let carryout = if manager.is_complement(ne) {
        apa_subtract(digits, mmax, &mint2, &mut mint);
        apa_add_in_place(digits, &mint1, &mut mint)
    } else {
        apa_add(digits, &mint1, &mint2, &mut mint)
    };
    apa_shift_right_in_place(digits, carryout, &mut mint);

    if manager.ref_count(node) > 1 {
        table.insert(node, mint.clone());
    }
    Some(mint)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s<F: FnOnce(&mut Vec<u8>) -> i32>(f: F) -> String {
        let mut v = Vec::new();
        assert_eq!(f(&mut v), 1);
        String::from_utf8(v).unwrap()
    }

    #[test]
    fn exponential_with_out_of_range_precision_does_not_panic() {
        let mut an = new_apa_number(3);
        apa_set_to_literal(3, &mut an, 1283805);
        for p in [0, -1, -5, -20, -1000, i32::MIN] {
            assert_eq!(s(|f| apa_print_exponential(f, 3, &an, p)), "e+06", "precision {}", p);
        }
        assert_eq!(s(|f| apa_print_exponential(f, 3, &an, i32::MAX)), "1283805");
        let zero = new_apa_number(2);
        assert_eq!(s(|f| apa_print_exponential(f, 2, &zero, -3)), "e+00");
    }

    #[test]
    fn testextra_apa() {
        // The APA part of cudd/testextra.c (testApa).
        let mut an = new_apa_number(3);
        apa_set_to_literal(3, &mut an, 0x0fa5);
        let a = an.clone();
        apa_add(3, &a, &a, &mut an);
        assert_eq!(s(|f| apa_print_hex(f, 3, &an)), "000000000000000000001f4a");
        let numbers: [DdApaDigit; 5] = [1283805, 1283815, 15983557, 1598354, 15999999];
        let expect = [
            ("1283805", "1.2838e+06"),
            ("1283815", "1.28382e+06"),
            ("15983557", "1.59836e+07"),
            ("1598354", "1.59835e+06"),
            ("15999999", "1.6e+07"),
        ];
        for (n, (d, e)) in numbers.iter().zip(expect) {
            apa_set_to_literal(3, &mut an, *n);
            assert_eq!(s(|f| apa_print_decimal(f, 3, &an)), d);
            assert_eq!(s(|f| apa_print_exponential(f, 3, &an, 6)), e);
        }
    }
}
