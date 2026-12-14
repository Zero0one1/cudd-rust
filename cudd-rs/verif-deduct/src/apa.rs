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

} // verus!
