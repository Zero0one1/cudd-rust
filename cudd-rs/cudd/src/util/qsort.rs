//! Port of `util/ucbqsort.c`: the portable quicksort used by CUDD.
//!
//! CUDD sorts with `util_qsort` in several reordering procedures, and the
//! relative order of elements that compare equal decides which variable is
//! moved first. `std`'s sorts give a different order for ties, so the UCB
//! algorithm is ported literally (median-of-three quicksort down to partitions
//! of fewer than `THRESH` elements, then a sentinel insertion sort). The C code
//! works on byte offsets; every offset there is a multiple of the element size,
//! so here the same algorithm runs on element indices.

/// Threshold for insertion (`THRESH`).
const THRESH: isize = 4;
/// Threshold for median (`MTHRESH`).
const MTHRESH: isize = 6;

/// Sorts `v` with the comparison function `compar` (negative, zero or positive
/// like C's `QSFP`), reproducing the element order of C's `util_qsort`.
///
/// C origin: `util_qsort` (same name).
pub fn util_qsort<T, F>(v: &mut [T], mut compar: F)
where
    F: FnMut(&T, &T) -> i32,
{
    let n = v.len() as isize;
    if n <= 1 {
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
    loop {
        lo += 1;
        if lo >= hi {
            break;
        }
        if compar(&v[j as usize], &v[lo as usize]) > 0 {
            j = lo;
        }
    }
    if j != 0 {
        v.swap(0, j as usize);
    }
    // Insertion sort with the sentinel in place.
    let mut min: isize = 0;
    loop {
        min += 1;
        hi = min;
        if hi >= max {
            break;
        }
        // while ((*compar)(hi -= size, min) > 0);  hi += size;
        // (The guard on 0 only matters for inconsistent comparators, where C
        // would read before the array.)
        while hi > 0 && compar(&v[(hi - 1) as usize], &v[min as usize]) > 0 {
            hi -= 1;
        }
        if hi != min {
            v[hi as usize..=min as usize].rotate_right(1);
        }
    }
}

/// Port of `qst`: quicksort of `v[base..max]` (element indices).
///
/// C origin: static `qst` (same name).
fn qst<T, F>(v: &mut [T], mut base: isize, mut max: isize, compar: &mut F)
where
    F: FnMut(&T, &T) -> i32,
{
    let mut lo: isize = max - base; // number of elements
    loop {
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
                v.swap(i as usize, j as usize);
            }
        }
        // Semi-standard quicksort partitioning/swapping.
        i = base;
        j = max - 1;
        loop {
            while i < mid && compar(&v[i as usize], &v[mid as usize]) <= 0 {
                i += 1;
            }
            let mut do_swap = false;
            jj = 0;
            tmp = 0;
            while j > mid {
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
                qst(v, base, j, compar);
            }
            base = i;
            lo = hi;
        } else {
            if hi >= THRESH {
                qst(v, i, max, compar);
            }
            max = j;
        }
        if lo < THRESH {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts() {
        let mut seed: u64 = 12345;
        for n in 0..200usize {
            let mut v: Vec<i32> = (0..n)
                .map(|_| {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    ((seed >> 33) % 17) as i32
                })
                .collect();
            let mut w = v.clone();
            util_qsort(&mut v, |a, b| a - b);
            w.sort();
            assert_eq!(v, w);
        }
    }
}
