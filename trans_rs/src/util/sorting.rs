//! Sorting utilities.
//!
//! Provides sorting functions compatible with CUDD's C implementation.
//! In most cases, these are thin wrappers around Rust's standard library
//! sorting functions, which are already highly optimized.

use std::cmp::Ordering;

/// Sort a slice using a custom comparison function.
///
/// This is equivalent to C's qsort or CUDD's cuddSort.
/// Rust's sort is already stable and efficient.
pub fn cudd_sort<T, F>(slice: &mut [T], mut compare: F)
where
    F: FnMut(&T, &T) -> Ordering,
{
    slice.sort_by(&mut compare);
}

/// Stable sort a slice using a custom comparison function.
///
/// This is equivalent to CUDD's stable sort operations.
/// Rust's sort_by is already stable, so this is the same as cudd_sort.
pub fn cudd_stable_sort<T, F>(slice: &mut [T], mut compare: F)
where
    F: FnMut(&T, &T) -> Ordering,
{
    slice.sort_by(&mut compare);
}

/// Sort a slice using a key extraction function.
pub fn cudd_sort_by_key<T, K, F>(slice: &mut [T], mut f: F)
where
    F: FnMut(&T) -> K,
    K: Ord,
{
    slice.sort_by_key(&mut f);
}

/// Sort a slice in ascending order.
pub fn cudd_sort_ascending<T: Ord>(slice: &mut [T]) {
    slice.sort();
}

/// Sort a slice in descending order.
pub fn cudd_sort_descending<T: Ord>(slice: &mut [T]) {
    slice.sort_by(|a, b| b.cmp(a));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sort_ascending() {
        let mut data = vec![5, 2, 8, 1, 9, 3];
        cudd_sort_ascending(&mut data);
        assert_eq!(data, vec![1, 2, 3, 5, 8, 9]);
    }

    #[test]
    fn test_sort_descending() {
        let mut data = vec![5, 2, 8, 1, 9, 3];
        cudd_sort_descending(&mut data);
        assert_eq!(data, vec![9, 8, 5, 3, 2, 1]);
    }

    #[test]
    fn test_sort_with_comparator() {
        let mut data = vec![5, 2, 8, 1, 9, 3];
        cudd_sort(&mut data, |a, b| a.cmp(b));
        assert_eq!(data, vec![1, 2, 3, 5, 8, 9]);
    }

    #[test]
    fn test_sort_by_key() {
        let mut data = vec![(2, "b"), (1, "a"), (3, "c")];
        cudd_sort_by_key(&mut data, |&(k, _)| k);
        assert_eq!(data, vec![(1, "a"), (2, "b"), (3, "c")]);
    }

    #[test]
    fn test_stable_sort() {
        let mut data = vec![(1, 'a'), (2, 'b'), (1, 'c'), (2, 'd')];
        cudd_stable_sort(&mut data, |a, b| a.0.cmp(&b.0));
        assert_eq!(data, vec![(1, 'a'), (1, 'c'), (2, 'b'), (2, 'd')]);
    }
}
