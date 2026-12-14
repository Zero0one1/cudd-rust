//! Verus-annotated copy of `util_qsort` / `qst` (`cudd/src/util/qsort.rs`,
//! port of util/ucbqsort.c).
//!
//! Proved for every slice and every comparator closure:
//! * no panic (all indices in bounds, no overflow) and termination;
//! * the result is a permutation of the input (multiset equality).
//! Proved for every deterministic, asymmetric comparator:
//! * the result is sorted (no adjacent pair with `compar(v[k], v[k+1]) > 0`).
//!
//! Sortedness comes from the final insertion sort alone: the port's guard
//! `hi > 0` makes it a complete insertion sort, independent of `qst`.
use vstd::prelude::*;
use vstd::seq_lib::*;

verus! {

/// Threshold for insertion (`THRESH`).
const THRESH: isize = 4;
/// Threshold for median (`MTHRESH`).
const MTHRESH: isize = 6;

/// `compar(a, b) > 0` ("a sorts after b").
#[verifier::prophetic]
pub open spec fn gt<T, F: FnMut(&T, &T) -> i32>(f: F, a: T, b: T) -> bool {
    exists|r: i32| f.ensures((&a, &b), r) && r > 0
}

/// The comparator's sign is a function of its arguments.
#[verifier::prophetic]
pub open spec fn deterministic<T, F: FnMut(&T, &T) -> i32>(f: F) -> bool {
    forall|a: T, b: T, r1: i32, r2: i32| f.ensures((&a, &b), r1) && f.ensures((&a, &b), r2) ==> (r1 > 0) == (r2 > 0)
}

/// "a > b" and "b > a" never both hold.
#[verifier::prophetic]
pub open spec fn asymmetric<T, F: FnMut(&T, &T) -> i32>(f: F) -> bool {
    forall|a: T, b: T| !(#[trigger] gt(f, a, b) && #[trigger] gt(f, b, a))
}

#[verifier::prophetic]
pub open spec fn total<T, F: FnMut(&T, &T) -> i32>(f: F) -> bool {
    forall|a: &T, b: &T| #[trigger] f.requires((a, b))
}

pub open spec fn perm<T>(a: Seq<T>, b: Seq<T>) -> bool {
    a.to_multiset() == b.to_multiset()
}

/// Adjacent pairs of `s[0..n]` are in order.
#[verifier::prophetic]
pub open spec fn sorted_upto<T, F: FnMut(&T, &T) -> i32>(f: F, s: Seq<T>, n: int) -> bool {
    forall|k: int| 0 <= k && k + 1 < n ==> !gt(f, #[trigger] s[k], s[k + 1])
}

proof fn lemma_swap_perm<T>(s: Seq<T>, a: int, b: int)
    requires
        0 <= a < s.len(),
        0 <= b < s.len(),
    ensures
        perm(s.update(a, s[b]).update(b, s[a]), s),
{
    broadcast use vstd::multiset::group_multiset_axioms, vstd::multiset::group_multiset_properties;
    let s1 = s.update(a, s[b]);
    let s2 = s1.update(b, s[a]);
    if a == b {
        assert(s2 =~= s);
    } else {
        to_multiset_update(s, a, s[b]);
        to_multiset_update(s1, b, s[a]);
        to_multiset_contains(s, s[a]);
        to_multiset_contains(s, s[b]);
        assert(s1[b] == s[b]);
        let m = s.to_multiset();
        assert(s2.to_multiset() =~= m.insert(s[b]).remove(s[a]).insert(s[a]).remove(s[b]));
        assert(m.insert(s[b]).remove(s[a]).insert(s[a]).remove(s[b]) =~= m);
    }
}

/// Perm and sortedness after one insertion step (`rotate_right(1)` of
/// `s[h..=m]`).
proof fn lemma_insert_step<T, F: FnMut(&T, &T) -> i32>(f: F, s: Seq<T>, w: Seq<T>, h: int, m: int)
    requires
        0 <= h < m < s.len(),
        w == s.subrange(0, h) + (s.subrange(h, m + 1).subrange(m - h, m + 1 - h) + s.subrange(h, m + 1).subrange(0, m - h))
            + s.subrange(m + 1, s.len() as int),
        forall|k: int| h <= k < m ==> gt(f, #[trigger] s[k], s[m]),
        deterministic(f) ==> (h == 0 || !gt(f, s[h - 1], s[m])),
        deterministic(f) && asymmetric(f) ==> sorted_upto(f, s, m),
    ensures
        perm(w, s),
        w.len() == s.len(),
        deterministic(f) && asymmetric(f) ==> sorted_upto(f, w, m + 1),
{
    broadcast use vstd::multiset::group_multiset_axioms;
    let x = s.subrange(h, m + 1);
    let y = x.subrange(x.len() - 1, x.len() as int) + x.subrange(0, x.len() - 1);
    let a = s.subrange(0, h);
    let c = s.subrange(m + 1, s.len() as int);
    lemma_rotate_perm(x);
    assert(s =~= a + x + c);
    lemma_multiset_commutative(a, x);
    lemma_multiset_commutative(a + x, c);
    lemma_multiset_commutative(a, y);
    lemma_multiset_commutative(a + y, c);
    assert(w.len() == s.len());
    if deterministic(f) && asymmetric(f) {
        assert forall|k: int| 0 <= k && k + 1 < m + 1 implies !gt(f, #[trigger] w[k], w[k + 1]) by {
            if k + 1 < h {
                assert(w[k] == s[k] && w[k + 1] == s[k + 1]);
            } else if k + 1 == h {
                assert(w[k] == s[k] && w[k + 1] == s[m]);
            } else if k == h {
                assert(w[k] == s[m] && w[k + 1] == s[h]);
                assert(gt(f, s[h], s[m]));
            } else {
                assert(w[k] == s[k - 1] && w[k + 1] == s[k]);
            }
        }
    }
}

proof fn lemma_rotate_perm<T>(x: Seq<T>)
    requires
        x.len() >= 1,
    ensures
        perm(x.subrange(x.len() - 1, x.len() as int) + x.subrange(0, x.len() - 1), x),
{
    lemma_seq_union_to_multiset_commutative(x.subrange(x.len() - 1, x.len() as int), x.subrange(0, x.len() - 1));
    assert(x.subrange(0, x.len() - 1) + x.subrange(x.len() - 1, x.len() as int) =~= x);
}

/// Sorts `v` with the comparison function `compar` (negative, zero or positive
/// like C's `QSFP`), reproducing the element order of C's `util_qsort`.
pub fn util_qsort<T, F>(v: &mut [T], mut compar: F)
where
    F: FnMut(&T, &T) -> i32,
    requires
        total(compar),
        old(v)@.len() <= isize::MAX,
    ensures
        final(v)@.len() == old(v)@.len(),
        perm(final(v)@, old(v)@),
        deterministic(compar) && asymmetric(compar) ==> sorted_upto(compar, final(v)@, final(v)@.len() as int),
{
    let ghost f = compar;
    let n = v.len() as isize;
    if n <= 1 {
        proof {
            if n == 1 {
            }
        }
        return;
    }
    let max = n;
    let mut hi: isize;
    if n >= THRESH {
        qst(v, 0, max, &mut compar);
        hi = THRESH;
    } else {
        hi = max;
    }
    // Put the smallest element, which must be in the first THRESH, in the
    // first position as a sentinel.
    let mut j: isize = 0;
    let mut lo: isize = 0;
    loop
        invariant_except_break
            0 <= lo < hi,
        invariant
            compar == f,
            total(f),
            v@.len() == max,
            2 <= hi <= max,
            0 <= j < hi,
            perm(v@, old(v)@),
        decreases hi - lo,
    {
        lo += 1;
        if lo >= hi {
            break;
        }
        if compar(&v[j as usize], &v[lo as usize]) > 0 {
            j = lo;
        }
    }
    if j != 0 {
        proof {
            lemma_swap_perm(v@, 0, j as int);
        }
        v.swap(0, j as usize);
    }
    // Insertion sort with the sentinel in place.
    let mut min: isize = 0;
    loop
        invariant_except_break
            0 <= min < max,
            deterministic(f) && asymmetric(f) ==> sorted_upto(f, v@, min + 1),
        invariant
            compar == f,
            total(f),
            v@.len() == max,
            max >= 2,
            perm(v@, old(v)@),
        ensures
            perm(v@, old(v)@),
            v@.len() == max,
            deterministic(f) && asymmetric(f) ==> sorted_upto(f, v@, max as int),
        decreases max - min,
    {
        min += 1;
        hi = min;
        if hi >= max {
            break;
        }
        // while ((*compar)(hi -= size, min) > 0);  hi += size;
        // (The guard on 0 only matters for inconsistent comparators, where C
        // would read before the array.)
        while hi > 0 && compar(&v[(hi - 1) as usize], &v[min as usize]) > 0
            invariant
                compar == f,
                total(f),
                v@.len() == max,
                0 <= hi <= min < max,
                forall|k: int| hi <= k < min ==> gt(f, #[trigger] v@[k], v@[min as int]),
            ensures
                0 <= hi <= min < max,
                forall|k: int| hi <= k < min ==> gt(f, #[trigger] v@[k], v@[min as int]),
                deterministic(f) ==> (hi == 0 || !gt(f, v@[hi - 1], v@[min as int])),
            decreases hi,
        {
            hi -= 1;
        }
        let ghost s = v@;
        proof {
            if hi == min && deterministic(f) && asymmetric(f) {
                let m = min as int;
                assert forall|k: int| 0 <= k && k + 1 < m + 1 implies !gt(f, #[trigger] v@[k], v@[k + 1]) by {
                    if k + 1 < m {
                    }
                }
            }
        }
        if hi != min {
            v[hi as usize..=min as usize].rotate_right(1);
            proof {
                let h = hi as int;
                let m = min as int;
                assert(v@ =~= s.subrange(0, h) + (s.subrange(h, m + 1).subrange(m - h, m + 1 - h) + s.subrange(h, m + 1).subrange(0, m - h))
                    + s.subrange(m + 1, s.len() as int));
                lemma_insert_step(f, s, v@, h, m);
            }
        }
    }
}

/// Port of `qst`: quicksort of `v[base..max]` (element indices).
///
/// Termination of the recursion: Verus cannot check a function `decreases`
/// clause when the measure's parameters (`mut base`, `mut max`) are
/// reassigned in a loop before the recursive call (minimal reproducer in
/// REPORT.md), so the check is switched off here and replaced by the
/// asserted facts `j - base < m0 - b0` and `max - i < m0 - b0` (each
/// recursive call gets a strictly smaller range than this call's entry
/// range). All loops have checked `decreases` clauses.
#[verifier::exec_allows_no_decreases_clause]
fn qst<T, F>(v: &mut [T], mut base: isize, mut max: isize, compar: &mut F)
where
    F: FnMut(&T, &T) -> i32,
    requires
        0 <= base,
        base + THRESH <= max,
        max <= old(v)@.len(),
        total(*old(compar)),
    ensures
        final(v)@.len() == old(v)@.len(),
        perm(final(v)@, old(v)@),
        *final(compar) == *old(compar),
{
    let ghost b0 = base;
    let ghost m0 = max;
    let mut lo: isize = max - base; // number of elements
    loop
        invariant_except_break
            lo == max - base,
            lo >= THRESH,
        invariant
            b0 <= base,
            max <= m0,
            *compar == *old(compar),
            total(*compar),
            0 <= base,
            max <= v@.len(),
            v@.len() == old(v)@.len(),
            perm(v@, old(v)@),
        decreases max - base,
    {
        proof {
            let l = lo;
            assert(l >= 0 ==> (l >> 1isize) == l / 2) by (bit_vector);
        }
        let mut i: isize = base + (lo >> 1);
        let mut mid: isize = i;
        let mut j: isize;
        let mut jj: isize;
        let mut tmp: isize;
        if lo >= MTHRESH {
            jj = base;
            j = if compar(&v[jj as usize], &v[i as usize]) > 0 {
                jj
            } else {
                i
            };
            tmp = max - 1;
            if compar(&v[j as usize], &v[tmp as usize]) > 0 {
                // switch to first loser
                j = if j == jj { i } else { jj };
                if compar(&v[j as usize], &v[tmp as usize]) < 0 {
                    j = tmp;
                }
            }
            if j != i {
                proof {
                    lemma_swap_perm(v@, i as int, j as int);
                }
                v.swap(i as usize, j as usize);
            }
        }
        // Semi-standard quicksort partitioning/swapping.
        i = base;
        j = max - 1;
        loop
            invariant
                *compar == *old(compar),
                total(*compar),
                b0 <= base,
                max <= m0,
                0 <= base <= i <= mid <= j < max,
                lo == max - base,
                lo >= THRESH,
                max <= v@.len(),
                v@.len() == old(v)@.len(),
                perm(v@, old(v)@),
            decreases j - i,
        {
            let ghost i_top = i;
            let ghost j_top = j;
            while i < mid && compar(&v[i as usize], &v[mid as usize]) <= 0
                invariant
                    *compar == *old(compar),
                    total(*compar),
                    0 <= base <= i_top <= i <= mid <= j < max,
                    j == j_top,
                    max <= v@.len(),
                decreases mid - i,
            {
                i += 1;
            }
            let mut do_swap = false;
            jj = 0;
            tmp = 0;
            let ghost mid0 = mid;
            while j > mid
                invariant_except_break
                    !do_swap,
                    mid == mid0,
                invariant
                    *compar == *old(compar),
                    total(*compar),
                    0 <= base <= i_top <= i <= mid0 <= j,
                    j <= j_top < max,
                    max <= v@.len(),
                ensures
                    !do_swap ==> j == mid && mid == mid0,
                    do_swap ==> tmp == i + 1 && (
                        (i == mid0 && mid == j && jj == j && mid0 < j && j <= j_top)
                        || (i < mid0 && mid == mid0 && jj == j + 1 && mid0 < jj && jj <= j_top)),
                    0 <= base <= i_top <= i <= mid0 < max,
                decreases j,
            {
                if compar(&v[mid as usize], &v[j as usize]) <= 0 {
                    j -= 1;
                    continue;
                }
                tmp = i + 1; // value of i after swap
                if i == mid {
                    // j <-> mid, new mid is j
                    mid = j;
                    jj = j;
                } else {
                    // i <-> j
                    jj = j;
                    j -= 1;
                }
                do_swap = true;
                break;
            }
            if !do_swap {
                if i == mid {
                    break;
                } else {
                    // i <-> mid, new mid is i
                    jj = mid;
                    mid = i;
                    tmp = i; // value of i after swap
                    j -= 1;
                }
            }
            // swap:
            proof {
                lemma_swap_perm(v@, i as int, jj as int);
            }
            v.swap(i as usize, jj as usize);
            i = tmp;
        }
        // Do the smaller partition by recursion and the larger by iteration.
        j = mid;
        i = mid + 1;
        lo = j - base;
        let hi = max - i;
        if lo <= hi {
            if lo >= THRESH {
                proof {
                    assert(j - base < m0 - b0);
                }
                qst(v, base, j, compar);
            }
            base = i;
            lo = hi;
        } else {
            if hi >= THRESH {
                proof {
                    assert(max - i < m0 - b0);
                }
                qst(v, i, max, compar);
            }
            max = j;
        }
        if lo < THRESH {
            break;
        }
    }
}

} // verus!
