//! `Cudd_Prime` (`cudd/src/cudd/table.rs`, verbatim copy).
//!
//! C accepts a candidate `c` when it is odd and no odd `i >= 3` with
//! `i * i <= c` divides it (`c_accepts`). So 1 is "prime" and 2 is skipped.
//! Proved for every `p <= P_MAX`, where `P_MAX = 4294836197` is the largest
//! prime below `65535^2`:
//! * there is no u32 wrap: `i <= 65535`, so `i * i` and `i += 2` do not
//!   overflow;
//! * the result is the first accepted candidate `>= p`;
//! * for `p >= 2` that means the smallest odd prime `>= p`, and for
//!   `p <= 1` the result is 1.
use vstd::prelude::*;
use vstd::arithmetic::div_mod::lemma_mod_multiples_basic;

verus! {

pub open spec fn prime(n: int) -> bool {
    n >= 2 && forall|d: int| 2 <= d < n ==> #[trigger] (n % d) != 0
}

/// No odd `j` with `lo <= j` and `j * j <= n` divides `n`.
pub open spec fn no_odd_div_from(n: int, lo: int) -> bool {
    forall|j: int| lo <= j && j % 2 == 1 && #[trigger] (j * j) <= n ==> n % j != 0
}

/// The candidate test of Cudd_Prime's loop body, without wrapping.
pub open spec fn c_accepts(n: int) -> bool {
    n % 2 == 1 && no_odd_div_from(n, 3)
}

pub const P_MAX: u32 = 4294836197;

/// Executable-in-spec form of the test, for `by (compute)`.
pub open spec fn nod(n: int, i: int, hi: int) -> bool
    decreases hi - i + 1,
{
    if i >= hi || i * i > n {
        true
    } else {
        n % i != 0 && nod(n, i + 2, hi)
    }
}

proof fn lemma_nod(n: int, i: int, hi: int)
    requires
        nod(n, i, hi),
        i >= 1,
        i % 2 == 1,
    ensures
        forall|j: int| i <= j < hi && j % 2 == 1 && #[trigger] (j * j) <= n ==> n % j != 0,
    decreases hi - i + 1,
{
    if i >= hi || i * i > n {
        assert forall|j: int| i <= j < hi && j % 2 == 1 && #[trigger] (j * j) <= n implies n % j != 0 by {
            if i <= j && j * j <= n {
                assert(i * i <= j * j) by (nonlinear_arith)
                    requires
                        1 <= i <= j,
                ;
            }
        }
    } else {
        lemma_nod(n, i + 2, hi);
        assert forall|j: int| i <= j < hi && j % 2 == 1 && #[trigger] (j * j) <= n implies n % j != 0 by {
            if j != i {
                assert(i + 2 <= j);
            }
        }
    }
}

/// `P_MAX` is accepted (and prime): trial division in 64 chunks.
proof fn lemma_p_max_accepted()
    ensures
        c_accepts(P_MAX as int),
{
    let n = P_MAX as int;
    assert(n == 4294836197);
    assert(nod(4294836197, 3, 1027)) by (compute);
    lemma_nod(n, 3, 1027);
    assert(nod(4294836197, 1027, 2051)) by (compute);
    lemma_nod(n, 1027, 2051);
    assert(nod(4294836197, 2051, 3075)) by (compute);
    lemma_nod(n, 2051, 3075);
    assert(nod(4294836197, 3075, 4099)) by (compute);
    lemma_nod(n, 3075, 4099);
    assert(nod(4294836197, 4099, 5123)) by (compute);
    lemma_nod(n, 4099, 5123);
    assert(nod(4294836197, 5123, 6147)) by (compute);
    lemma_nod(n, 5123, 6147);
    assert(nod(4294836197, 6147, 7171)) by (compute);
    lemma_nod(n, 6147, 7171);
    assert(nod(4294836197, 7171, 8195)) by (compute);
    lemma_nod(n, 7171, 8195);
    assert(nod(4294836197, 8195, 9219)) by (compute);
    lemma_nod(n, 8195, 9219);
    assert(nod(4294836197, 9219, 10243)) by (compute);
    lemma_nod(n, 9219, 10243);
    assert(nod(4294836197, 10243, 11267)) by (compute);
    lemma_nod(n, 10243, 11267);
    assert(nod(4294836197, 11267, 12291)) by (compute);
    lemma_nod(n, 11267, 12291);
    assert(nod(4294836197, 12291, 13315)) by (compute);
    lemma_nod(n, 12291, 13315);
    assert(nod(4294836197, 13315, 14339)) by (compute);
    lemma_nod(n, 13315, 14339);
    assert(nod(4294836197, 14339, 15363)) by (compute);
    lemma_nod(n, 14339, 15363);
    assert(nod(4294836197, 15363, 16387)) by (compute);
    lemma_nod(n, 15363, 16387);
    assert(nod(4294836197, 16387, 17411)) by (compute);
    lemma_nod(n, 16387, 17411);
    assert(nod(4294836197, 17411, 18435)) by (compute);
    lemma_nod(n, 17411, 18435);
    assert(nod(4294836197, 18435, 19459)) by (compute);
    lemma_nod(n, 18435, 19459);
    assert(nod(4294836197, 19459, 20483)) by (compute);
    lemma_nod(n, 19459, 20483);
    assert(nod(4294836197, 20483, 21507)) by (compute);
    lemma_nod(n, 20483, 21507);
    assert(nod(4294836197, 21507, 22531)) by (compute);
    lemma_nod(n, 21507, 22531);
    assert(nod(4294836197, 22531, 23555)) by (compute);
    lemma_nod(n, 22531, 23555);
    assert(nod(4294836197, 23555, 24579)) by (compute);
    lemma_nod(n, 23555, 24579);
    assert(nod(4294836197, 24579, 25603)) by (compute);
    lemma_nod(n, 24579, 25603);
    assert(nod(4294836197, 25603, 26627)) by (compute);
    lemma_nod(n, 25603, 26627);
    assert(nod(4294836197, 26627, 27651)) by (compute);
    lemma_nod(n, 26627, 27651);
    assert(nod(4294836197, 27651, 28675)) by (compute);
    lemma_nod(n, 27651, 28675);
    assert(nod(4294836197, 28675, 29699)) by (compute);
    lemma_nod(n, 28675, 29699);
    assert(nod(4294836197, 29699, 30723)) by (compute);
    lemma_nod(n, 29699, 30723);
    assert(nod(4294836197, 30723, 31747)) by (compute);
    lemma_nod(n, 30723, 31747);
    assert(nod(4294836197, 31747, 32771)) by (compute);
    lemma_nod(n, 31747, 32771);
    assert(nod(4294836197, 32771, 33795)) by (compute);
    lemma_nod(n, 32771, 33795);
    assert(nod(4294836197, 33795, 34819)) by (compute);
    lemma_nod(n, 33795, 34819);
    assert(nod(4294836197, 34819, 35843)) by (compute);
    lemma_nod(n, 34819, 35843);
    assert(nod(4294836197, 35843, 36867)) by (compute);
    lemma_nod(n, 35843, 36867);
    assert(nod(4294836197, 36867, 37891)) by (compute);
    lemma_nod(n, 36867, 37891);
    assert(nod(4294836197, 37891, 38915)) by (compute);
    lemma_nod(n, 37891, 38915);
    assert(nod(4294836197, 38915, 39939)) by (compute);
    lemma_nod(n, 38915, 39939);
    assert(nod(4294836197, 39939, 40963)) by (compute);
    lemma_nod(n, 39939, 40963);
    assert(nod(4294836197, 40963, 41987)) by (compute);
    lemma_nod(n, 40963, 41987);
    assert(nod(4294836197, 41987, 43011)) by (compute);
    lemma_nod(n, 41987, 43011);
    assert(nod(4294836197, 43011, 44035)) by (compute);
    lemma_nod(n, 43011, 44035);
    assert(nod(4294836197, 44035, 45059)) by (compute);
    lemma_nod(n, 44035, 45059);
    assert(nod(4294836197, 45059, 46083)) by (compute);
    lemma_nod(n, 45059, 46083);
    assert(nod(4294836197, 46083, 47107)) by (compute);
    lemma_nod(n, 46083, 47107);
    assert(nod(4294836197, 47107, 48131)) by (compute);
    lemma_nod(n, 47107, 48131);
    assert(nod(4294836197, 48131, 49155)) by (compute);
    lemma_nod(n, 48131, 49155);
    assert(nod(4294836197, 49155, 50179)) by (compute);
    lemma_nod(n, 49155, 50179);
    assert(nod(4294836197, 50179, 51203)) by (compute);
    lemma_nod(n, 50179, 51203);
    assert(nod(4294836197, 51203, 52227)) by (compute);
    lemma_nod(n, 51203, 52227);
    assert(nod(4294836197, 52227, 53251)) by (compute);
    lemma_nod(n, 52227, 53251);
    assert(nod(4294836197, 53251, 54275)) by (compute);
    lemma_nod(n, 53251, 54275);
    assert(nod(4294836197, 54275, 55299)) by (compute);
    lemma_nod(n, 54275, 55299);
    assert(nod(4294836197, 55299, 56323)) by (compute);
    lemma_nod(n, 55299, 56323);
    assert(nod(4294836197, 56323, 57347)) by (compute);
    lemma_nod(n, 56323, 57347);
    assert(nod(4294836197, 57347, 58371)) by (compute);
    lemma_nod(n, 57347, 58371);
    assert(nod(4294836197, 58371, 59395)) by (compute);
    lemma_nod(n, 58371, 59395);
    assert(nod(4294836197, 59395, 60419)) by (compute);
    lemma_nod(n, 59395, 60419);
    assert(nod(4294836197, 60419, 61443)) by (compute);
    lemma_nod(n, 60419, 61443);
    assert(nod(4294836197, 61443, 62467)) by (compute);
    lemma_nod(n, 61443, 62467);
    assert(nod(4294836197, 62467, 63491)) by (compute);
    lemma_nod(n, 62467, 63491);
    assert(nod(4294836197, 63491, 64515)) by (compute);
    lemma_nod(n, 63491, 64515);
    assert(nod(4294836197, 64515, 65539)) by (compute);
    lemma_nod(n, 64515, 65539);
    assert forall|j: int| 3 <= j && j % 2 == 1 && #[trigger] (j * j) <= n implies n % j != 0 by {
        if j >= 65539 {
            assert(j * j >= 65539 * 65539) by (nonlinear_arith)
                requires
                    j >= 65539,
            ;
        }
    }
}

proof fn lemma_odd_factor(n: int, d: int, e: int)
    requires
        n == d * e,
        n % 2 == 1,
    ensures
        d % 2 == 1 || d % 2 == -1,
{
    if d % 2 == 0 {
        let k = d / 2;
        assert(n == (k * e) * 2) by (nonlinear_arith)
            requires
                n == d * e,
                d == 2 * k,
        ;
        lemma_mod_multiples_basic(k * e, 2);
    }
}

/// For `n >= 2`, C's test accepts exactly the odd primes.
pub proof fn lemma_accepts_iff_odd_prime(n: int)
    requires
        n >= 2,
    ensures
        c_accepts(n) <==> (n % 2 == 1 && prime(n)),
{
    if n % 2 == 1 && prime(n) {
        assert forall|j: int| 3 <= j && j % 2 == 1 && #[trigger] (j * j) <= n implies n % j != 0 by {
            assert(j < n) by (nonlinear_arith)
                requires
                    3 <= j,
                    j * j <= n,
            ;
            assert(2 <= j < n);
        }
    }
    if c_accepts(n) {
        assert forall|d: int| 2 <= d < n implies #[trigger] (n % d) != 0 by {
            if n % d == 0 {
                let e = n / d;
                assert(n == d * e) by (nonlinear_arith)
                    requires
                        d > 0,
                        n % d == 0,
                        e == n / d,
                ;
                assert(e >= 2) by (nonlinear_arith)
                    requires
                        n == d * e,
                        2 <= d < n,
                ;
                lemma_odd_factor(n, d, e);
                assert(n == e * d) by (nonlinear_arith)
                    requires
                        n == d * e,
                ;
                lemma_odd_factor(n, e, d);
                let m = if d <= e { d } else { e };
                assert(m * m <= n) by (nonlinear_arith)
                    requires
                        n == d * e,
                        m == d || m == e,
                        m <= d,
                        m <= e,
                        m >= 0,
                ;
                if m == e {
                    lemma_mod_multiples_basic(d, e);
                    assert(n == d * e);
                }
                assert(n % m == 0);
                assert(m * m <= n && m >= 3 && m % 2 == 1);
            }
        }
    }
}

/// Cudd_Prime: returns the next prime >= p (verbatim copy).
pub fn cudd_prime(p: u32) -> (r: u32)
    requires
        p <= P_MAX,
    ensures
        r >= p,
        c_accepts(r as int),
        forall|c: int| p <= c < r ==> !c_accepts(c),
{
    proof {
        lemma_p_max_accepted();
    }
    let ghost p0 = p as int;
    let ghost mut q: int = p as int;
    let mut p = p.wrapping_sub(1);
    loop
        invariant_except_break
            p0 <= q <= P_MAX,
            q == (p as int + 1) % 0x1_0000_0000,
            c_accepts(P_MAX as int),
            forall|c: int| p0 <= c < q ==> !c_accepts(c),
        ensures
            p0 <= p,
            c_accepts(p as int),
            forall|c: int| p0 <= c < p ==> !c_accepts(c),
        decreases P_MAX - q,
    {
        p = p.wrapping_add(1);
        proof {
            assert(p == q);
        }
        let mut pn;
        if p & 1 != 0 {
            pn = true;
            let mut i: u32 = 3;
            proof {
                assert(p % 2 == 1) by (bit_vector)
                    requires
                        p & 1u32 != 0u32,
                ;
            }
            while i.wrapping_mul(i) <= p
                invariant_except_break
                    pn,
                invariant
                    p == q,
                    q <= P_MAX,
                    p % 2 == 1,
                    3 <= i <= 65535,
                    i % 2 == 1,
                    (i as int) * (i as int) <= 65535 * 65535,
                    forall|j: int| 3 <= j < i && j % 2 == 1 && #[trigger] (j * j) <= p ==> (p as int) % j != 0,
                ensures
                    3 <= i <= 65535,
                    pn ==> (i as int) * (i as int) > p,
                    pn ==> forall|j: int| 3 <= j < i && j % 2 == 1 && #[trigger] (j * j) <= p ==> (p as int) % j != 0,
                    !pn ==> !c_accepts(p as int),
                decreases 65535 - i,
            {
                if p % i == 0 {
                    pn = false;
                    proof {
                        assert((i as int) * (i as int) <= p as int && (p as int) % (i as int) == 0);
                        assert(!no_odd_div_from(p as int, 3));
                    }
                    break;
                }
                proof {
                    assert(i <= 65533) by (nonlinear_arith)
                        requires
                            i * i <= 4294836197,
                            i % 2 == 1,
                            i >= 0,
                    ;
                }
                i += 2;
                proof {
                    assert((i as int) * (i as int) <= 65535 * 65535) by (nonlinear_arith)
                        requires
                            0 <= i <= 65535,
                    ;
                }
            }
            proof {
                if pn {
                    assert forall|j: int| 3 <= j && j % 2 == 1 && #[trigger] (j * j) <= p implies (p as int) % j != 0 by {
                        if j >= i {
                            assert(j * j >= i * i) by (nonlinear_arith)
                                requires
                                    j >= i,
                                    i >= 0,
                            ;
                        }
                    }
                }
            }
        } else {
            pn = false;
            proof {
                assert(p % 2 == 0) by (bit_vector)
                    requires
                        p & 1u32 == 0u32,
                ;
            }
        }
        if pn {
            break;
        }
        proof {
            q = q + 1;
        }
    }
    p
}

/// The result in terms of primes: for `2 <= p <= P_MAX`, the smallest odd
/// prime `>= p`; for `p <= 1`, 1.
pub fn law_cudd_prime(p: u32)
    requires
        p <= P_MAX,
{
    let r = cudd_prime(p);
    proof {
        if p >= 2 {
            lemma_accepts_iff_odd_prime(r as int);
            assert forall|c: int| p <= c < r implies !(c % 2 == 1 && prime(c)) by {
                lemma_accepts_iff_odd_prime(c);
            }
        } else {
            assert(c_accepts(1)) by {
                assert forall|j: int| 3 <= j && j % 2 == 1 && #[trigger] (j * j) <= 1 implies 1int % j != 0 by {
                    assert(j * j >= 9) by (nonlinear_arith)
                        requires
                            j >= 3,
                    ;
                }
            }
            assert(!c_accepts(0));
        }
    }
    assert(p >= 2 ==> r % 2 == 1 && prime(r as int));
    assert(p >= 2 ==> forall|c: int| p <= c < r ==> !(c % 2 == 1 && #[trigger] prime(c)));
    assert(p <= 1 ==> r == 1);
}

} // verus!
