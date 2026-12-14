//! Specification of arbitrary-precision numbers: the value of a big-endian
//! digit sequence (`s[0]` most significant), base 2^32, as an unbounded
//! natural number, plus the lemmas the APA proofs need.
//!
//! This file is pure specification and proof (ghost code); it has no
//! counterpart in the port.
use vstd::prelude::*;

verus! {

/// The digit base, 2^32.
pub open spec fn B() -> nat {
    0x1_0000_0000
}

/// `B()^k`.
pub open spec fn bpow(k: nat) -> nat
    decreases k,
{
    if k == 0 {
        1
    } else {
        B() * bpow((k - 1) as nat)
    }
}

/// Value of a big-endian digit sequence.
pub open spec fn val(s: Seq<u32>) -> nat
    decreases s.len(),
{
    if s.len() == 0 {
        0
    } else {
        (s[0] as nat) * bpow((s.len() - 1) as nat) + val(s.drop_first())
    }
}

/// `digits.max(0)` as a mathematical integer (the number of digits the C
/// loops actually visit).
pub open spec fn nd(digits: i32) -> int {
    if digits > 0 {
        digits as int
    } else {
        0
    }
}

pub proof fn lemma_bpow_pos(k: nat)
    ensures
        bpow(k) >= 1,
    decreases k,
{
    if k > 0 {
        lemma_bpow_pos((k - 1) as nat);
        assert(B() * bpow((k - 1) as nat) >= 1) by (nonlinear_arith)
            requires
                bpow((k - 1) as nat) >= 1,
        ;
    }
}

pub proof fn lemma_bpow_succ(k: nat)
    ensures
        bpow(k + 1) == B() * bpow(k),
{
    assert(((k + 1) - 1) as nat == k);
}

pub proof fn lemma_bpow_mono(i: nat, j: nat)
    requires
        i <= j,
    ensures
        bpow(i) <= bpow(j),
    decreases j - i,
{
    if i < j {
        lemma_bpow_mono(i, (j - 1) as nat);
        lemma_bpow_pos((j - 1) as nat);
        let p = bpow((j - 1) as nat);
        assert(B() * p >= p) by (nonlinear_arith)
            requires
                p >= 1,
        ;
    }
}

/// One step of the definition, phrased on a window `s[i..n]`.
pub proof fn lemma_val_prepend(s: Seq<u32>, i: int, n: int)
    requires
        0 <= i < n <= s.len(),
    ensures
        val(s.subrange(i, n)) == (s[i] as nat) * bpow((n - i - 1) as nat) + val(
            s.subrange(i + 1, n),
        ),
{
    assert(s.subrange(i, n).drop_first() =~= s.subrange(i + 1, n));
}

/// `val(s) < B^len`.
pub proof fn lemma_val_bound(s: Seq<u32>)
    ensures
        val(s) < bpow(s.len()),
    decreases s.len(),
{
    if s.len() > 0 {
        let n = s.len();
        lemma_val_bound(s.drop_first());
        let p = bpow((n - 1) as nat);
        let d = s[0] as nat;
        let r = val(s.drop_first());
        assert(d * p + r < B() * p) by (nonlinear_arith)
            requires
                d < B(),
                r < p,
        ;
        assert(((n - 1) as nat + 1) == n);
        lemma_bpow_succ((n - 1) as nat);
    }
}

/// `s[0] != 0` implies `val(s) >= B^(len-1)`.
pub proof fn lemma_val_lower(s: Seq<u32>)
    requires
        s.len() > 0,
        s[0] != 0,
    ensures
        val(s) >= bpow((s.len() - 1) as nat),
{
    let p = bpow((s.len() - 1) as nat);
    let d = s[0] as nat;
    assert(d * p >= p) by (nonlinear_arith)
        requires
            d >= 1,
    ;
}

/// Appending a digit: `val(s ++ [x]) = val(s) * B + x`.
pub proof fn lemma_val_append(s: Seq<u32>, x: u32)
    ensures
        val(s.push(x)) == val(s) * B() + x,
    decreases s.len(),
{
    if s.len() == 0 {
        assert(s.push(x).drop_first() =~= s);
    } else {
        let n = s.len();
        let t = s.drop_first();
        assert(s.push(x).drop_first() =~= t.push(x));
        lemma_val_append(t, x);
        lemma_bpow_succ((n - 1) as nat);
        let p = bpow((n - 1) as nat);
        let d = s[0] as nat;
        let vt = val(t);
        assert(s.push(x).len() == n + 1);
        assert(s.push(x)[0] == s[0]);
        assert(((n + 1) - 1) as nat == n);
        assert(((n - 1) as nat + 1) as nat == n);
        assert(bpow(n) == B() * p);
        assert(val(s.push(x)) == d * bpow(n) + val(t.push(x)));
        assert(val(s) == d * p + vt);
        assert(d * (B() * p) + (vt * B() + x) == (d * p + vt) * B() + x) by (nonlinear_arith);
    }
}

/// `val(s[0..i+1]) = val(s[0..i]) * B + s[i]`.
pub proof fn lemma_val_prefix_step(s: Seq<u32>, i: int)
    requires
        0 <= i < s.len(),
    ensures
        val(s.subrange(0, i + 1)) == val(s.subrange(0, i)) * B() + s[i],
{
    assert(s.subrange(0, i + 1) =~= s.subrange(0, i).push(s[i]));
    lemma_val_append(s.subrange(0, i), s[i]);
}

/// Leading zero digits do not change the value.
pub proof fn lemma_val_skip_zeros(s: Seq<u32>, i: int, n: int)
    requires
        0 <= i <= n <= s.len(),
        forall|j: int| 0 <= j < i ==> s[j] == 0,
    ensures
        val(s.subrange(0, n)) == val(s.subrange(i, n)),
    decreases i,
{
    if i > 0 {
        lemma_val_skip_zeros(s, i - 1, n);
        lemma_val_prepend(s, i - 1, n);
    }
}

/// Splitting: `val(s[i..n]) = val(s[i..k]) * B^(n-k) + val(s[k..n])`.
pub proof fn lemma_val_split(s: Seq<u32>, i: int, k: int, n: int)
    requires
        0 <= i <= k <= n <= s.len(),
    ensures
        val(s.subrange(i, n)) == val(s.subrange(i, k)) * bpow((n - k) as nat) + val(
            s.subrange(k, n),
        ),
    decreases k - i,
{
    if i < k {
        lemma_val_split(s, i + 1, k, n);
        lemma_val_prepend(s, i, n);
        lemma_val_prepend(s, i, k);
        let d = s[i] as nat;
        let p = bpow((n - k) as nat);
        let q = bpow((k - i - 1) as nat);
        // B^(n-i-1) = B^(k-i-1) * B^(n-k)
        lemma_bpow_add((k - i - 1) as nat, (n - k) as nat);
        assert(((k - i - 1) as nat + (n - k) as nat) as nat == (n - i - 1) as nat);
        let a = val(s.subrange(i + 1, k));
        let r = val(s.subrange(k, n));
        assert(d * (q * p) + (a * p + r) == (d * q + a) * p + r) by (nonlinear_arith);
    } else {
        assert(s.subrange(i, k) =~= Seq::<u32>::empty());
        assert(val(s.subrange(i, k)) == 0);
    }
}

pub proof fn lemma_bpow_add(i: nat, j: nat)
    ensures
        bpow(i + j) == bpow(i) * bpow(j),
    decreases i,
{
    if i > 0 {
        let im = (i - 1) as nat;
        lemma_bpow_add(im, j);
        assert((im + j) as nat + 1 == i + j);
        lemma_bpow_succ((im + j) as nat);
        lemma_bpow_succ(im);
        assert(im + 1 == i);
        let a = bpow(im);
        let b = bpow(j);
        assert(bpow(i + j) == B() * bpow((im + j) as nat));
        assert(bpow(i) == B() * a);
        assert(bpow((im + j) as nat) == a * b);
        assert(B() * (a * b) == (B() * a) * b) by (nonlinear_arith);
        assert(bpow(i + j) == bpow(i) * b);
    } else {
        assert(bpow(i) == 1);
        assert(i + j == j);
        assert(bpow(i) * bpow(j) == bpow(j)) by (nonlinear_arith)
            requires
                bpow(i) == 1,
        ;
    }
}

/// Equal-length windows that agree up to position `k` and differ there
/// compare like the digits at `k`.
pub proof fn lemma_val_first_diff(a: Seq<u32>, ia: int, b: Seq<u32>, ib: int, len: int, k: int)
    requires
        0 <= ia,
        ia + len <= a.len(),
        0 <= ib,
        ib + len <= b.len(),
        0 <= k < len,
        forall|j: int| 0 <= j < k ==> #[trigger] a[ia + j] == b[ib + j],
        a[ia + k] > b[ib + k],
    ensures
        val(a.subrange(ia, ia + len)) > val(b.subrange(ib, ib + len)),
{
    lemma_val_split(a, ia, ia + k, ia + len);
    lemma_val_split(b, ib, ib + k, ib + len);
    assert forall|j: int| 0 <= j < k implies #[trigger] a.subrange(ia, ia + k)[j] == b.subrange(ib, ib + k)[j] by {
        assert(a[ia + j] == b[ib + j]);
    }
    assert(a.subrange(ia, ia + k) =~= b.subrange(ib, ib + k));
    lemma_val_prepend(a, ia + k, ia + len);
    lemma_val_prepend(b, ib + k, ib + len);
    lemma_val_bound(b.subrange(ib + k + 1, ib + len));
    let p = bpow((len - k - 1) as nat);
    let da = a[ia + k] as nat;
    let db = b[ib + k] as nat;
    let ra = val(a.subrange(ia + k + 1, ia + len));
    let rb = val(b.subrange(ib + k + 1, ib + len));
    assert(b.subrange(ib + k + 1, ib + len).len() == (len - k - 1) as nat);
    assert(da * p + ra > db * p + rb) by (nonlinear_arith)
        requires
            da >= db + 1,
            rb < p,
            ra >= 0,
    ;
    let pre = val(a.subrange(ia, ia + k));
    let q = bpow((len - k) as nat);
    assert(pre * q + (da * p + ra) > pre * q + (db * p + rb));
}

} // verus!
