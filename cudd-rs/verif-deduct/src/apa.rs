//! Verus-annotated copy of the pure APA helpers of
//! `cudd/src/cudd/apa.rs` (port of `cuddApa.c`).
//!
//! Every exec function here is textually identical to the port once the
//! Verus annotations (`requires`/`ensures`/`invariant`/`decreases` clauses,
//! `proof { }` blocks, named returns, `it:` loop bindings) are erased;
//! `../check_sync.py` checks this.
use vstd::prelude::*;
use crate::apa_consts::*;
use crate::bignum::*;

verus! {

broadcast use lemma_apa_base;

/// Mask of a digit (`DD_APA_MASK`).
pub const DD_APA_MASK: DdApaDoubleDigit = DD_APA_BASE - 1;

/// Least significant digit of a double digit (`DD_LSDIGIT`).
fn dd_lsdigit(x: DdApaDoubleDigit) -> (r: DdApaDoubleDigit)
    ensures
        r == x % 0x1_0000_0000,
        r < 0x1_0000_0000,
{
    proof {
        assert(x & 0xffff_ffffu64 == x % 0x1_0000_0000) by (bit_vector);
    }
    x & DD_APA_MASK
}

/// Most significant digit of a double digit (`DD_MSDIGIT`).
fn dd_msdigit(x: DdApaDoubleDigit) -> (r: DdApaDoubleDigit)
    ensures
        r == x / 0x1_0000_0000,
{
    proof {
        assert(x >> 32i32 == x / 0x1_0000_0000) by (bit_vector);
    }
    x >> DD_APA_BITS
}

/// Adds two arbitrary precision integers into `sum`; returns the carry out
/// of the most significant digit.
pub fn apa_add(digits: i32, a: &[DdApaDigit], b: &[DdApaDigit], sum: &mut [DdApaDigit]) -> (carry: DdApaDigit)
    requires
        a.len() >= nd(digits),
        b.len() >= nd(digits),
        old(sum).len() >= nd(digits),
    ensures
        final(sum).len() == old(sum).len(),
        carry <= 1,
        val(final(sum)@.subrange(0, nd(digits))) + carry * bpow(nd(digits) as nat)
            == val(a@.subrange(0, nd(digits))) + val(b@.subrange(0, nd(digits))),
        forall|j: int| nd(digits) <= j < final(sum).len() ==> final(sum)[j] == old(sum)[j],
{
    let mut partial: DdApaDoubleDigit = 0;
    for i in it: (0..digits.max(0) as usize).rev()
        invariant
            a.len() >= nd(digits),
            b.len() >= nd(digits),
            sum.len() == old(sum).len(),
            sum.len() >= nd(digits),
            it.seq().len() == nd(digits),
            forall|k: int| 0 <= k < it.seq().len() ==> it.seq()[k] == nd(digits) - 1 - k,
            0 <= it.index() <= nd(digits),
            partial < 2 * 0x1_0000_0000,
            val(sum@.subrange(nd(digits) - it.index(), nd(digits))) + (partial / 0x1_0000_0000) * bpow(it.index() as nat)
                == val(a@.subrange(nd(digits) - it.index(), nd(digits))) + val(b@.subrange(nd(digits) - it.index(), nd(digits))),
            forall|j: int| nd(digits) <= j < sum.len() ==> sum[j] == old(sum)[j],
    {
        proof {
            assert(i == nd(digits) - 1 - it.index());
        }
        let ghost k = it.index();
        let ghost n = nd(digits);
        let ghost c = partial / 0x1_0000_0000;
        let ghost old_sum = sum@;
        partial = dd_msdigit(partial) + a[i] as DdApaDoubleDigit + b[i] as DdApaDoubleDigit;
        sum[i] = dd_lsdigit(partial) as DdApaDigit;
        proof {
            let p = partial as nat;
            let P = bpow(k as nat);
            let ii = i as int;
            assert(sum@.subrange(ii + 1, n) =~= old_sum.subrange(ii + 1, n));
            lemma_val_prepend(sum@, ii, n);
            lemma_val_prepend(a@, ii, n);
            lemma_val_prepend(b@, ii, n);
            assert(n - ii - 1 == k);
            lemma_bpow_succ(k as nat);
            assert((p % B()) * P + (p / B()) * (B() * P) == p * P) by (nonlinear_arith)
                requires
                    B() > 0,
            {
                assert(p == B() * (p / B()) + p % B());
            }
            assert(p * P == c * P + (a[ii] as nat) * P + (b[ii] as nat) * P) by (nonlinear_arith)
                requires
                    p == c + a[ii] as nat + b[ii] as nat,
            ;
        }
    }
    dd_msdigit(partial) as DdApaDigit
}

/// Subtracts `b` from `a` into `diff`; returns the borrow out of the most
/// significant digit (C returns `DD_MSDIGIT(partial) - 1` as a digit, i.e.
/// `0` or `0xffffffff`).
pub fn apa_subtract(
    digits: i32,
    a: &[DdApaDigit],
    b: &[DdApaDigit],
    diff: &mut [DdApaDigit],
) -> (borrow: DdApaDigit)
    requires
        a.len() >= nd(digits),
        b.len() >= nd(digits),
        old(diff).len() >= nd(digits),
    ensures
        final(diff).len() == old(diff).len(),
        borrow == 0 || borrow == 0xffff_ffff,
        val(final(diff)@.subrange(0, nd(digits))) + val(b@.subrange(0, nd(digits)))
            == val(a@.subrange(0, nd(digits))) + (if borrow == 0 { 0 } else { bpow(nd(digits) as nat) }),
        (borrow == 0) == (val(a@.subrange(0, nd(digits))) >= val(b@.subrange(0, nd(digits)))),
        forall|j: int| nd(digits) <= j < final(diff).len() ==> final(diff)[j] == old(diff)[j],
{
    let mut partial: DdApaDoubleDigit = DD_APA_BASE;
    proof {
        let n = nd(digits);
        assert(diff@.subrange(n, n) =~= Seq::<u32>::empty());
        assert(a@.subrange(n, n) =~= Seq::<u32>::empty());
        assert(b@.subrange(n, n) =~= Seq::<u32>::empty());
        assert(bpow(0) == 1);
        assert(partial / 0x1_0000_0000 == 1);
    }
    for i in it: (0..digits.max(0) as usize).rev()
        invariant
            a.len() >= nd(digits),
            b.len() >= nd(digits),
            diff.len() == old(diff).len(),
            diff.len() >= nd(digits),
            it.seq().len() == nd(digits),
            forall|k: int| 0 <= k < it.seq().len() ==> it.seq()[k] == nd(digits) - 1 - k,
            0 <= it.index() <= nd(digits),
            partial < 2 * 0x1_0000_0000,
            val(diff@.subrange(nd(digits) - it.index(), nd(digits))) + val(b@.subrange(nd(digits) - it.index(), nd(digits)))
                + (partial / 0x1_0000_0000) * bpow(it.index() as nat)
                == val(a@.subrange(nd(digits) - it.index(), nd(digits))) + bpow(it.index() as nat),
            forall|j: int| nd(digits) <= j < diff.len() ==> diff[j] == old(diff)[j],
    {
        proof {
            assert(i == nd(digits) - 1 - it.index());
        }
        let ghost k = it.index();
        let ghost n = nd(digits);
        let ghost c = partial / 0x1_0000_0000;
        let ghost old_diff = diff@;
        partial = (dd_msdigit(partial) + DD_APA_MASK + a[i] as DdApaDoubleDigit)
            .wrapping_sub(b[i] as DdApaDoubleDigit);
        diff[i] = dd_lsdigit(partial) as DdApaDigit;
        proof {
            let p = partial as nat;
            let P = bpow(k as nat);
            let ii = i as int;
            assert(p == c + 0xffff_ffff + a[ii] - b[ii]);
            assert(diff@.subrange(ii + 1, n) =~= old_diff.subrange(ii + 1, n));
            lemma_val_prepend(diff@, ii, n);
            lemma_val_prepend(a@, ii, n);
            lemma_val_prepend(b@, ii, n);
            assert(n - ii - 1 == k);
            lemma_bpow_succ(k as nat);
            assert((p % B()) * P + (p / B()) * (B() * P) == p * P) by (nonlinear_arith)
                requires
                    B() > 0,
            {
                assert(p == B() * (p / B()) + p % B());
            }
            assert(p * P + (b[ii] as nat) * P + P == (a[ii] as nat) * P + B() * P + c * P) by (nonlinear_arith)
                requires
                    p + b[ii] as nat + 1 == a[ii] as nat + B() + c,
            ;
        }
    }
    proof {
        let n = nd(digits);
        assert(a@.subrange(n - n, n) =~= a@.subrange(0, n));
        assert(b@.subrange(n - n, n) =~= b@.subrange(0, n));
        assert(diff@.subrange(n - n, n) =~= diff@.subrange(0, n));
        lemma_val_bound(diff@.subrange(0, n));
        lemma_val_bound(b@.subrange(0, n));
        lemma_val_bound(a@.subrange(0, n));
        assert((partial as nat / B()) * bpow(n as nat) == (if partial / 0x1_0000_0000 == 0 { 0 } else { bpow(n as nat) }));
    }
    (dd_msdigit(partial) as DdApaDigit).wrapping_sub(1)
}

/// Divides an arbitrary precision integer by a digit; the quotient goes in
/// `quotient` and the remainder is returned.
pub fn apa_short_division(
    digits: i32,
    dividend: &[DdApaDigit],
    divisor: DdApaDigit,
    quotient: &mut [DdApaDigit],
) -> (rem: DdApaDigit)
    requires
        dividend.len() >= nd(digits),
        old(quotient).len() >= nd(digits),
        nd(digits) > 0 ==> divisor > 0,
    ensures
        final(quotient).len() == old(quotient).len(),
        val(dividend@.subrange(0, nd(digits)))
            == val(final(quotient)@.subrange(0, nd(digits))) * divisor + rem,
        divisor > 0 ==> rem < divisor,
        forall|j: int| nd(digits) <= j < final(quotient).len() ==> final(quotient)[j] == old(quotient)[j],
{
    let mut remainder: DdApaDigit = 0;
    proof {
        assert(dividend@.subrange(0, 0) =~= Seq::<u32>::empty());
        assert(quotient@.subrange(0, 0) =~= Seq::<u32>::empty());
        assert(0 * (divisor as nat) == 0) by (nonlinear_arith);
    }
    for i in it: 0..digits.max(0) as usize
        invariant
            dividend.len() >= nd(digits),
            quotient.len() == old(quotient).len(),
            quotient.len() >= nd(digits),
            nd(digits) > 0 ==> divisor > 0,
            it.seq().len() == nd(digits),
            forall|k: int| 0 <= k < it.seq().len() ==> it.seq()[k] == k,
            0 <= it.index() <= nd(digits),
            divisor > 0 ==> remainder < divisor,
            val(dividend@.subrange(0, it.index() as int))
                == val(quotient@.subrange(0, it.index() as int)) * divisor + remainder,
            forall|j: int| nd(digits) <= j < quotient.len() ==> quotient[j] == old(quotient)[j],
    {
        let ghost k = it.index() as int;
        let ghost old_q = quotient@;
        let ghost r0 = remainder as nat;
        proof {
            assert(i == k);
            let r = remainder as nat;
            let x = dividend[k] as nat;
            assert(r * B() + x < B() * divisor) by (nonlinear_arith)
                requires
                    r + 1 <= divisor,
                    x < B(),
            ;
            assert(r * B() + x <= 0xffff_ffff_ffff_ffff) by (nonlinear_arith)
                requires
                    r < B(),
                    x < B(),
            ;
        }
        let partial = remainder as DdApaDoubleDigit * DD_APA_BASE + dividend[i] as DdApaDoubleDigit;
        proof {
            let p = partial as nat;
            assert(p / (divisor as nat) < B()) by (nonlinear_arith)
                requires
                    p < B() * divisor,
                    divisor > 0,
            ;
        }
        quotient[i] = (partial / divisor as DdApaDoubleDigit) as DdApaDigit;
        remainder = (partial % divisor as DdApaDoubleDigit) as DdApaDigit;
        proof {
            let p = partial as nat;
            let dv = divisor as nat;
            let q = quotient[k] as nat;
            let vq = val(old_q.subrange(0, k));
            assert(quotient@.subrange(0, k) =~= old_q.subrange(0, k));
            lemma_val_prefix_step(dividend@, k);
            lemma_val_prefix_step(quotient@, k);
            assert(p == q * dv + remainder) by (nonlinear_arith)
                requires
                    q == p / dv,
                    remainder as nat == p % dv,
                    dv > 0,
            ;
            assert((vq * dv + r0) * B() + dividend[k] as nat == (vq * B() + q) * dv + remainder) by (nonlinear_arith)
                requires
                    p == r0 * B() + dividend[k] as nat,
                    p == q * dv + remainder,
            ;
        }
    }
    remainder
}

/// Bit-level facts for one digit of `Cudd_ApaShiftRight`.
proof fn lemma_shift_digit(x: u32, y: u32)
    ensures
        ((x >> 1u32) | ((y & 1u32) << 31u32)) as nat == (x as nat) / 2 + ((y & 1u32) as nat) * 0x8000_0000,
        (x as nat) == 2 * ((x as nat) / 2) + (x & 1u32) as nat,
        (y & 1u32) <= 1,
{
    assert(((x >> 1u32) | ((y & 1u32) << 31u32)) == (x >> 1u32) + (y & 1u32) * 0x8000_0000u32) by (bit_vector);
    assert(x >> 1u32 == x / 2) by (bit_vector);
    assert(x == 2 * (x / 2) + (x & 1u32)) by (bit_vector);
    assert((y & 1u32) <= 1) by (bit_vector);
}

/// Shifts `a` right by one binary place into `b`; the most significant bit
/// of the result is taken from `in_`.
pub fn apa_shift_right(digits: i32, in_: DdApaDigit, a: &[DdApaDigit], b: &mut [DdApaDigit])
    requires
        digits >= 1,
        a.len() >= digits,
        old(b).len() >= digits,
    ensures
        final(b).len() == old(b).len(),
        2 * val(final(b)@.subrange(0, digits as int)) + (a[digits - 1] & 1) as nat
            == val(a@.subrange(0, digits as int)) + ((in_ & 1) as nat) * bpow(digits as nat),
        forall|j: int| digits <= j < final(b).len() ==> final(b)[j] == old(b)[j],
{
    let d = digits as isize;
    let mut i = d - 1;
    proof {
        let n = digits as int;
        assert(b@.subrange(n, n) =~= Seq::<u32>::empty());
        assert(a@.subrange(n, n) =~= Seq::<u32>::empty());
        assert(bpow(0) == 1);
        assert((a[n - 1] & 1u32) as nat * 1 == (a[n - 1] & 1u32) as nat);
    }
    while i > 0
        invariant
            d == digits,
            0 <= i < digits,
            a.len() >= digits,
            b.len() == old(b).len(),
            b.len() >= digits,
            2 * val(b@.subrange(i + 1, digits as int)) + (a[digits - 1] & 1) as nat
                == val(a@.subrange(i + 1, digits as int)) + ((a[i as int] & 1) as nat) * bpow((digits - 1 - i) as nat),
            forall|j: int| digits <= j < b.len() ==> b[j] == old(b)[j],
        decreases i,
    {
        let iu = i as usize;
        let ghost old_b = b@;
        b[iu] = (a[iu] >> 1) | ((a[iu - 1] & 1) << (DD_APA_BITS - 1));
        proof {
            let n = digits as int;
            let ii = iu as int;
            let k = (n - 1 - ii) as nat;
            let P = bpow(k);
            assert(b@.subrange(ii + 1, n) =~= old_b.subrange(ii + 1, n));
            lemma_shift_digit(a[ii], a[ii - 1]);
            lemma_val_prepend(b@, ii, n);
            lemma_val_prepend(a@, ii, n);
            lemma_bpow_succ(k);
            assert((n - 1 - (ii - 1)) as nat == k + 1);
            let x = a[ii] as nat;
            let lx = (a[ii] & 1u32) as nat;
            let ly = (a[ii - 1] & 1u32) as nat;
            let bi = b[ii] as nat;
            assert(2 * (bi * P) + lx * P == x * P + ly * (B() * P)) by (nonlinear_arith)
                requires
                    bi == x / 2 + ly * 0x8000_0000,
                    x == 2 * (x / 2) + lx,
                    B() == 0x1_0000_0000,
            ;
        }
        i -= 1;
    }
    let ghost old_b = b@;
    b[0] = (a[0] >> 1) | (in_ << (DD_APA_BITS - 1));
    proof {
        let n = digits as int;
        assert(i == 0);
        assert(b@.subrange(1, n) =~= old_b.subrange(1, n));
        let P = bpow((n - 1) as nat);
        let x0 = a[0];
        assert(((x0 >> 1u32) | (in_ << 31u32)) == ((x0 >> 1u32) | ((in_ & 1u32) << 31u32))) by (bit_vector);
        assert(b[0] == ((x0 >> 1u32) | (in_ << 31u32)));
        lemma_shift_digit(a[0], in_);
        lemma_val_prepend(b@, 0, n);
        lemma_val_prepend(a@, 0, n);
        lemma_bpow_succ((n - 1) as nat);
        assert(((n - 1) as nat + 1) as nat == n as nat);
        let x = a[0] as nat;
        let lx = (a[0] & 1u32) as nat;
        let ly = (in_ & 1u32) as nat;
        let bi = b[0] as nat;
        assert(2 * (bi * P) + lx * P == x * P + ly * (B() * P)) by (nonlinear_arith)
            requires
                bi == x / 2 + ly * 0x8000_0000,
                x == 2 * (x / 2) + lx,
                B() == 0x1_0000_0000,
        ;
    }
}

/// Sets an arbitrary precision integer to a one-digit literal.
pub fn apa_set_to_literal(digits: i32, number: &mut [DdApaDigit], literal: DdApaDigit)
    requires
        digits >= 1,
        old(number).len() >= digits,
    ensures
        final(number).len() == old(number).len(),
        val(final(number)@.subrange(0, digits as int)) == literal as nat,
        forall|j: int| digits <= j < final(number).len() ==> final(number)[j] == old(number)[j],
{
    for i in it: 0..(digits - 1).max(0) as usize
        invariant
            digits >= 1,
            number.len() == old(number).len(),
            number.len() >= digits,
            it.seq().len() == digits - 1,
            forall|k: int| 0 <= k < it.seq().len() ==> it.seq()[k] == k,
            0 <= it.index() <= digits - 1,
            forall|j: int| 0 <= j < it.index() ==> number[j] == 0,
            forall|j: int| digits <= j < number.len() ==> number[j] == old(number)[j],
    {
        proof {
            assert(i == it.index());
        }
        number[i] = 0;
    }
    number[(digits - 1) as usize] = literal;
    proof {
        let n = digits as int;
        lemma_val_skip_zeros(number@, n - 1, n);
        lemma_val_prepend(number@, n - 1, n);
        assert(number@.subrange(n, n) =~= Seq::<u32>::empty());
        assert(bpow(0) == 1);
        assert((literal as nat) * 1 == literal as nat);
    }
}

/// Compares two arbitrary precision integers: 1 if the first is larger, 0 if
/// equal, -1 if the second is larger.
pub fn apa_compare(
    digits_first: i32,
    first: &[DdApaDigit],
    digits_second: i32,
    second: &[DdApaDigit],
) -> (r: i32)
    requires
        0 <= digits_first <= first.len(),
        0 <= digits_second <= second.len(),
    ensures
        r == (if val(first@.subrange(0, digits_first as int)) > val(second@.subrange(0, digits_second as int)) {
            1i32
        } else if val(first@.subrange(0, digits_first as int)) == val(second@.subrange(0, digits_second as int)) {
            0i32
        } else {
            -1i32
        }),
{
    // Find first non-zero in both numbers.
    let mut first_nz = 0;
    while first_nz < digits_first
        invariant
            0 <= digits_first <= first.len(),
            0 <= first_nz <= digits_first,
            forall|j: int| 0 <= j < first_nz ==> first[j] == 0,
        ensures
            0 <= first_nz <= digits_first,
            forall|j: int| 0 <= j < first_nz ==> first[j] == 0,
            first_nz < digits_first ==> first[first_nz as int] != 0,
        decreases digits_first - first_nz,
    {
        if first[first_nz as usize] != 0 {
            break;
        }
        first_nz += 1;
    }
    let mut second_nz = 0;
    while second_nz < digits_second
        invariant
            0 <= digits_second <= second.len(),
            0 <= second_nz <= digits_second,
            forall|j: int| 0 <= j < second_nz ==> second[j] == 0,
        ensures
            0 <= second_nz <= digits_second,
            forall|j: int| 0 <= j < second_nz ==> second[j] == 0,
            second_nz < digits_second ==> second[second_nz as int] != 0,
        decreases digits_second - second_nz,
    {
        if second[second_nz as usize] != 0 {
            break;
        }
        second_nz += 1;
    }
    let ghost df = digits_first as int;
    let ghost ds = digits_second as int;
    let ghost fz = first_nz as int;
    let ghost sz = second_nz as int;
    proof {
        lemma_val_skip_zeros(first@, fz, df);
        lemma_val_skip_zeros(second@, sz, ds);
        lemma_val_bound(first@.subrange(fz, df));
        lemma_val_bound(second@.subrange(sz, ds));
        if fz < df {
            assert(first@.subrange(fz, df)[0] == first[fz]);
            lemma_val_lower(first@.subrange(fz, df));
        }
        if sz < ds {
            assert(second@.subrange(sz, ds)[0] == second[sz]);
            lemma_val_lower(second@.subrange(sz, ds));
        }
    }
    if digits_first - first_nz > digits_second - second_nz {
        proof {
            lemma_bpow_mono((ds - sz) as nat, (df - fz - 1) as nat);
        }
        return 1;
    } else if digits_first - first_nz < digits_second - second_nz {
        proof {
            lemma_bpow_mono((df - fz) as nat, (ds - sz - 1) as nat);
        }
        return -1;
    }
    for i in it: 0..(digits_first - first_nz)
        invariant
            0 <= digits_first <= first.len(),
            0 <= digits_second <= second.len(),
            fz == first_nz,
            sz == second_nz,
            df == digits_first,
            ds == digits_second,
            0 <= first_nz <= digits_first,
            0 <= second_nz <= digits_second,
            digits_first - first_nz == digits_second - second_nz,
            val(first@.subrange(0, df)) == val(first@.subrange(fz, df)),
            val(second@.subrange(0, ds)) == val(second@.subrange(sz, ds)),
            it.seq().len() == df - fz,
            forall|k: int| 0 <= k < it.seq().len() ==> it.seq()[k] == k,
            0 <= it.index() <= df - fz,
            forall|j: int| 0 <= j < it.index() ==> #[trigger] first[fz + j] == second[sz + j],
    {
        proof {
            assert(i == it.index());
        }
        let f = first[(first_nz + i) as usize];
        let s = second[(second_nz + i) as usize];
        if f > s {
            proof {
                lemma_val_first_diff(first@, fz, second@, sz, df - fz, i as int);
            }
            return 1;
        } else if f < s {
            proof {
                lemma_val_first_diff(second@, sz, first@, fz, df - fz, i as int);
            }
            return -1;
        }
    }
    proof {
        assert forall|j: int| 0 <= j < df - fz implies #[trigger] first@.subrange(fz, df)[j] == second@.subrange(sz, ds)[j] by {
            assert(first[fz + j] == second[sz + j]);
        }
        assert(first@.subrange(fz, df) =~= second@.subrange(sz, ds));
    }
    0
}

/// C conversion of a `double` to `unsigned int` as compiled for x86-64
/// (`cvttsd2si` to a 64-bit register, keep the low 32 bits): out-of-range
/// values and NaN give 0.
///
/// Verus has no IEEE-754 semantics for `f64` arithmetic or comparisons, so
/// this helper is trusted (`external_body`); it is panic-free in Rust by
/// construction (`as` casts saturate, `contains` and `is_nan` never panic).
#[verifier::external_body]
fn c_double_to_uint(x: f64) -> u32 {
    const TWO_63: f64 = 9_223_372_036_854_775_808.0; // 2^63, exact
    if x.is_nan() || !(-TWO_63..TWO_63).contains(&x) {
        0
    } else {
        (x as i64) as u32
    }
}

/// Divides an arbitrary precision integer by an unsigned int using `double`
/// arithmetic (deprecated in C: inexact for large divisors, reproduced as
/// is). Returns the remainder.
///
/// Proved here: memory safety and panic freedom only (no functional spec,
/// see REPORT.md).
pub fn apa_int_division(
    digits: i32,
    dividend: &[DdApaDigit],
    divisor: u32,
    quotient: &mut [DdApaDigit],
) -> u32
    requires
        dividend.len() >= nd(digits),
        old(quotient).len() >= nd(digits),
    ensures
        final(quotient).len() == old(quotient).len(),
        forall|j: int| nd(digits) <= j < final(quotient).len() ==> final(quotient)[j] == old(quotient)[j],
{
    let mut remainder: u32 = 0;
    let ddiv = divisor as f64;
    for i in it: 0..digits.max(0) as usize
        invariant
            dividend.len() >= nd(digits),
            quotient.len() == old(quotient).len(),
            quotient.len() >= nd(digits),
            it.seq().len() == nd(digits),
            forall|k: int| 0 <= k < it.seq().len() ==> it.seq()[k] == k,
            forall|j: int| nd(digits) <= j < quotient.len() ==> quotient[j] == old(quotient)[j],
    {
        let partial = remainder as f64 * DD_APA_BASE as f64 + dividend[i] as f64;
        quotient[i] = c_double_to_uint(partial / ddiv);
        remainder = c_double_to_uint(partial - (quotient[i] as f64 * ddiv));
    }
    remainder
}

/// `Cudd_ApaAdd(digits, a, sum, sum)`: adds `a` to `sum` in place.
pub fn apa_add_in_place(digits: i32, a: &[DdApaDigit], sum: &mut [DdApaDigit]) -> (carry: DdApaDigit)
    requires
        a.len() >= nd(digits),
        old(sum).len() >= nd(digits),
    ensures
        final(sum).len() == old(sum).len(),
        carry <= 1,
        val(final(sum)@.subrange(0, nd(digits))) + carry * bpow(nd(digits) as nat)
            == val(a@.subrange(0, nd(digits))) + val(old(sum)@.subrange(0, nd(digits))),
        forall|j: int| nd(digits) <= j < final(sum).len() ==> final(sum)[j] == old(sum)[j],
{
    let mut partial: DdApaDoubleDigit = 0;
    for i in it: (0..digits.max(0) as usize).rev()
        invariant
            a.len() >= nd(digits),
            sum.len() == old(sum).len(),
            sum.len() >= nd(digits),
            it.seq().len() == nd(digits),
            forall|k: int| 0 <= k < it.seq().len() ==> it.seq()[k] == nd(digits) - 1 - k,
            0 <= it.index() <= nd(digits),
            partial < 2 * 0x1_0000_0000,
            val(sum@.subrange(nd(digits) - it.index(), nd(digits))) + (partial / 0x1_0000_0000) * bpow(it.index() as nat)
                == val(a@.subrange(nd(digits) - it.index(), nd(digits))) + val(old(sum)@.subrange(nd(digits) - it.index(), nd(digits))),
            forall|j: int| 0 <= j < nd(digits) - it.index() ==> sum[j] == old(sum)[j],
            forall|j: int| nd(digits) <= j < sum.len() ==> sum[j] == old(sum)[j],
    {
        proof {
            assert(i == nd(digits) - 1 - it.index());
        }
        let ghost k = it.index();
        let ghost n = nd(digits);
        let ghost c = partial / 0x1_0000_0000;
        let ghost old_sum = sum@;
        let ghost s_i = sum[i as int];
        partial = dd_msdigit(partial) + a[i] as DdApaDoubleDigit + sum[i] as DdApaDoubleDigit;
        sum[i] = dd_lsdigit(partial) as DdApaDigit;
        proof {
            let p = partial as nat;
            let P = bpow(k as nat);
            let ii = i as int;
            assert(s_i == old(sum)[ii]);
            assert(sum@.subrange(ii + 1, n) =~= old_sum.subrange(ii + 1, n));
            lemma_val_prepend(sum@, ii, n);
            lemma_val_prepend(a@, ii, n);
            lemma_val_prepend(old(sum)@, ii, n);
            assert(n - ii - 1 == k);
            lemma_bpow_succ(k as nat);
            assert((p % B()) * P + (p / B()) * (B() * P) == p * P) by (nonlinear_arith)
                requires
                    B() > 0,
            {
                assert(p == B() * (p / B()) + p % B());
            }
            assert(p * P == c * P + (a[ii] as nat) * P + (s_i as nat) * P) by (nonlinear_arith)
                requires
                    p == c + a[ii] as nat + s_i as nat,
            ;
        }
    }
    dd_msdigit(partial) as DdApaDigit
}

/// `Cudd_ApaShortDivision(digits, number, divisor, number)`.
pub fn apa_short_division_in_place(digits: i32, number: &mut [DdApaDigit], divisor: DdApaDigit) -> (rem: DdApaDigit)
    requires
        old(number).len() >= nd(digits),
        nd(digits) > 0 ==> divisor > 0,
    ensures
        final(number).len() == old(number).len(),
        val(old(number)@.subrange(0, nd(digits)))
            == val(final(number)@.subrange(0, nd(digits))) * divisor + rem,
        divisor > 0 ==> rem < divisor,
        forall|j: int| nd(digits) <= j < final(number).len() ==> final(number)[j] == old(number)[j],
{
    let mut remainder: DdApaDigit = 0;
    proof {
        assert(old(number)@.subrange(0, 0) =~= Seq::<u32>::empty());
        assert(number@.subrange(0, 0) =~= Seq::<u32>::empty());
        assert(0 * (divisor as nat) == 0) by (nonlinear_arith);
    }
    for i in it: 0..digits.max(0) as usize
        invariant
            number.len() == old(number).len(),
            number.len() >= nd(digits),
            nd(digits) > 0 ==> divisor > 0,
            it.seq().len() == nd(digits),
            forall|k: int| 0 <= k < it.seq().len() ==> it.seq()[k] == k,
            0 <= it.index() <= nd(digits),
            divisor > 0 ==> remainder < divisor,
            val(old(number)@.subrange(0, it.index() as int))
                == val(number@.subrange(0, it.index() as int)) * divisor + remainder,
            forall|j: int| it.index() <= j < number.len() ==> number[j] == old(number)[j],
    {
        let ghost k = it.index() as int;
        let ghost old_q = number@;
        let ghost r0 = remainder as nat;
        proof {
            assert(i == k);
            let r = remainder as nat;
            let x = number[k] as nat;
            assert(r * B() + x < B() * divisor) by (nonlinear_arith)
                requires
                    r + 1 <= divisor,
                    x < B(),
            ;
            assert(r * B() + x <= 0xffff_ffff_ffff_ffff) by (nonlinear_arith)
                requires
                    r < B(),
                    x < B(),
            ;
        }
        let partial = remainder as DdApaDoubleDigit * DD_APA_BASE + number[i] as DdApaDoubleDigit;
        proof {
            let p = partial as nat;
            assert(p / (divisor as nat) < B()) by (nonlinear_arith)
                requires
                    p < B() * divisor,
                    divisor > 0,
            ;
        }
        number[i] = (partial / divisor as DdApaDoubleDigit) as DdApaDigit;
        remainder = (partial % divisor as DdApaDoubleDigit) as DdApaDigit;
        proof {
            let p = partial as nat;
            let dv = divisor as nat;
            let q = number[k] as nat;
            let vq = val(old_q.subrange(0, k));
            assert(number@.subrange(0, k) =~= old_q.subrange(0, k));
            lemma_val_prefix_step(old(number)@, k);
            lemma_val_prefix_step(number@, k);
            assert(p == q * dv + remainder) by (nonlinear_arith)
                requires
                    q == p / dv,
                    remainder as nat == p % dv,
                    dv > 0,
            ;
            let xk = old(number)[k] as nat;
            assert((vq * dv + r0) * B() + xk == (vq * B() + q) * dv + remainder) by (nonlinear_arith)
                requires
                    p == r0 * B() + xk,
                    p == q * dv + remainder,
            ;
        }
    }
    remainder
}

/// `Cudd_ApaShiftRight(digits, in, number, number)`.
pub fn apa_shift_right_in_place(digits: i32, in_: DdApaDigit, number: &mut [DdApaDigit])
    requires
        digits >= 1,
        old(number).len() >= digits,
    ensures
        final(number).len() == old(number).len(),
        2 * val(final(number)@.subrange(0, digits as int)) + (old(number)[digits - 1] & 1) as nat
            == val(old(number)@.subrange(0, digits as int)) + ((in_ & 1) as nat) * bpow(digits as nat),
        forall|j: int| digits <= j < final(number).len() ==> final(number)[j] == old(number)[j],
{
    let d = digits as isize;
    let mut i = d - 1;
    proof {
        let n = digits as int;
        assert(number@.subrange(n, n) =~= Seq::<u32>::empty());
        assert(old(number)@.subrange(n, n) =~= Seq::<u32>::empty());
        assert(bpow(0) == 1);
        assert((old(number)[n - 1] & 1u32) as nat * 1 == (old(number)[n - 1] & 1u32) as nat);
    }
    while i > 0
        invariant
            d == digits,
            0 <= i < digits,
            number.len() == old(number).len(),
            number.len() >= digits,
            forall|j: int| 0 <= j <= i ==> number[j] == old(number)[j],
            2 * val(number@.subrange(i + 1, digits as int)) + (old(number)[digits - 1] & 1) as nat
                == val(old(number)@.subrange(i + 1, digits as int)) + ((old(number)[i as int] & 1) as nat) * bpow((digits - 1 - i) as nat),
            forall|j: int| digits <= j < number.len() ==> number[j] == old(number)[j],
        decreases i,
    {
        let iu = i as usize;
        let ghost old_b = number@;
        number[iu] = (number[iu] >> 1) | ((number[iu - 1] & 1) << (DD_APA_BITS - 1));
        proof {
            let a = old(number)@;
            let n = digits as int;
            let ii = iu as int;
            let k = (n - 1 - ii) as nat;
            let P = bpow(k);
            assert(number@.subrange(ii + 1, n) =~= old_b.subrange(ii + 1, n));
            lemma_shift_digit(a[ii], a[ii - 1]);
            lemma_val_prepend(number@, ii, n);
            lemma_val_prepend(a, ii, n);
            lemma_bpow_succ(k);
            assert((n - 1 - (ii - 1)) as nat == k + 1);
            let x = a[ii] as nat;
            let lx = (a[ii] & 1u32) as nat;
            let ly = (a[ii - 1] & 1u32) as nat;
            let bi = number[ii] as nat;
            assert(2 * (bi * P) + lx * P == x * P + ly * (B() * P)) by (nonlinear_arith)
                requires
                    bi == x / 2 + ly * 0x8000_0000,
                    x == 2 * (x / 2) + lx,
                    B() == 0x1_0000_0000,
            ;
        }
        i -= 1;
    }
    let ghost old_b = number@;
    number[0] = (number[0] >> 1) | (in_ << (DD_APA_BITS - 1));
    proof {
        let a = old(number)@;
        let n = digits as int;
        assert(i == 0);
        assert(number@.subrange(1, n) =~= old_b.subrange(1, n));
        let P = bpow((n - 1) as nat);
        let x0 = a[0];
        assert(((x0 >> 1u32) | (in_ << 31u32)) == ((x0 >> 1u32) | ((in_ & 1u32) << 31u32))) by (bit_vector);
        assert(number[0] == ((x0 >> 1u32) | (in_ << 31u32)));
        lemma_shift_digit(a[0], in_);
        lemma_val_prepend(number@, 0, n);
        lemma_val_prepend(a, 0, n);
        lemma_bpow_succ((n - 1) as nat);
        assert(((n - 1) as nat + 1) as nat == n as nat);
        let x = a[0] as nat;
        let lx = (a[0] & 1u32) as nat;
        let ly = (in_ & 1u32) as nat;
        let bi = number[0] as nat;
        assert(2 * (bi * P) + lx * P == x * P + ly * (B() * P)) by (nonlinear_arith)
            requires
                bi == x / 2 + ly * 0x8000_0000,
                x == 2 * (x / 2) + lx,
                B() == 0x1_0000_0000,
        ;
    }
}

/// `B^k = 2^(32k)`.
proof fn lemma_bpow_pow2(k: nat)
    ensures
        bpow(k) == vstd::arithmetic::power2::pow2(32 * k),
    decreases k,
{
    vstd::arithmetic::power2::lemma2_to64();
    if k > 0 {
        lemma_bpow_pow2((k - 1) as nat);
        vstd::arithmetic::power2::lemma_pow2_adds(32, 32 * (k - 1) as nat);
        assert(32 + 32 * (k - 1) as nat == 32 * k);
    } else {
        assert(bpow(0) == 1);
    }
}

/// Sets an arbitrary precision integer to a power of two; to 0 if the power
/// is too large to be represented.
pub fn apa_power_of_two(digits: i32, number: &mut [DdApaDigit], power: i32)
    requires
        digits >= 0,
        power >= 0,
        old(number).len() >= digits,
    ensures
        final(number).len() == old(number).len(),
        val(final(number)@.subrange(0, digits as int))
            == (if power < 32 * digits { vstd::arithmetic::power2::pow2(power as nat) } else { 0 }),
        forall|j: int| digits <= j < final(number).len() ==> final(number)[j] == old(number)[j],
{
    for i in it: 0..digits.max(0) as usize
        invariant
            digits >= 0,
            number.len() == old(number).len(),
            number.len() >= digits,
            it.seq().len() == digits,
            forall|k: int| 0 <= k < it.seq().len() ==> it.seq()[k] == k,
            0 <= it.index() <= digits,
            forall|j: int| 0 <= j < it.index() ==> number[j] == 0,
            forall|j: int| digits <= j < number.len() ==> number[j] == old(number)[j],
    {
        proof {
            assert(i == it.index());
        }
        number[i] = 0;
    }
    let i = digits - 1 - power / DD_APA_BITS;
    if i < 0 {
        proof {
            let n = digits as int;
            lemma_val_skip_zeros(number@, n, n);
            assert(number@.subrange(n, n) =~= Seq::<u32>::empty());
            assert(power >= 32 * digits);
        }
        return;
    }
    let index = power & (DD_APA_BITS - 1);
    proof {
        let p = power;
        assert(p >= 0 ==> (p & 31i32) == p % 32 && 0 <= (p & 31i32) < 32) by (bit_vector);
        vstd::bits::lemma_u32_pow2_no_overflow(index as nat);
        vstd::bits::lemma_u32_shl_is_mul(1u32, index as u32);
    }
    let ghost before = number@;
    number[i as usize] = (1 as DdApaDigit) << index;
    proof {
        let n = digits as int;
        let ii = i as int;
        let t = number@;
        assert(number[ii] == (1u32 << (index as u32)));
        assert(number[ii] as nat == vstd::arithmetic::power2::pow2(index as nat));
        // val = val(t[0..ii]) * B^(n-ii) + val(t[ii..n]), with zeros around
        lemma_val_split(t, 0, ii, n);
        lemma_val_skip_zeros(t, ii, ii);
        assert(t.subrange(ii, ii) =~= Seq::<u32>::empty());
        lemma_val_prepend(t, ii, n);
        let rest = t.subrange(ii + 1, n);
        assert forall|j: int| 0 <= j < rest.len() implies #[trigger] rest[j] == 0 by {
            assert(rest[j] == t[ii + 1 + j]);
        }
        lemma_val_skip_zeros(rest, rest.len() as int, rest.len() as int);
        assert(rest.subrange(0, rest.len() as int) =~= rest);
        assert(rest.subrange(rest.len() as int, rest.len() as int) =~= Seq::<u32>::empty());
        let k = (n - ii - 1) as nat;
        assert(k == (power / 32) as nat);
        lemma_bpow_pow2(k);
        vstd::arithmetic::power2::lemma_pow2_adds(index as nat, 32 * k);
        assert(index as nat + 32 * k == power as nat);
        assert(val(t.subrange(0, ii)) == 0);
        assert(0 * bpow((n - ii) as nat) == 0) by (nonlinear_arith);
        assert(power < 32 * digits);
    }
}

} // verus!
