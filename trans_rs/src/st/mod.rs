//! Symbol table (hash table) implementation.
//!
//! This module provides a generic hash table implementation used throughout CUDD
//! for caching and symbol lookup. It wraps Rust's standard HashMap with an API
//! compatible with the original C implementation.

use rustc_hash::FxHashMap;
use std::hash::Hash;

/// A symbol table (hash table) for storing key-value pairs.
///
/// This is a wrapper around `FxHashMap` (fast hash map using the FxHash algorithm)
/// which is optimized for small keys like integers and pointers.
#[derive(Clone, Debug)]
pub struct StTable<K, V> {
    map: FxHashMap<K, V>,
}

impl<K, V> StTable<K, V>
where
    K: Hash + Eq,
{
    /// Create a new empty symbol table.
    pub fn new() -> Self {
        Self {
            map: FxHashMap::default(),
        }
    }

    /// Create a new symbol table with the specified capacity.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            map: FxHashMap::with_capacity_and_hasher(capacity, Default::default()),
        }
    }

    /// Insert a key-value pair into the table.
    ///
    /// Returns `true` if the key was newly inserted, `false` if it already existed.
    pub fn insert(&mut self, key: K, value: V) -> bool {
        self.map.insert(key, value).is_none()
    }

    /// Look up a value by key.
    ///
    /// Returns `Some(&value)` if the key exists, `None` otherwise.
    pub fn lookup(&self, key: &K) -> Option<&V> {
        self.map.get(key)
    }

    /// Look up a mutable value by key.
    pub fn lookup_mut(&mut self, key: &K) -> Option<&mut V> {
        self.map.get_mut(key)
    }

    /// Delete a key-value pair from the table.
    ///
    /// Returns the value if the key existed, `None` otherwise.
    pub fn delete(&mut self, key: &K) -> Option<V> {
        self.map.remove(key)
    }

    /// Check if the table contains a key.
    pub fn contains(&self, key: &K) -> bool {
        self.map.contains_key(key)
    }

    /// Get the number of entries in the table.
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Check if the table is empty.
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Clear all entries from the table.
    pub fn clear(&mut self) {
        self.map.clear();
    }

    /// Iterate over all key-value pairs.
    pub fn foreach<F>(&self, mut f: F)
    where
        F: FnMut(&K, &V),
    {
        for (k, v) in &self.map {
            f(k, v);
        }
    }

    /// Iterate over all key-value pairs with the option to stop early.
    ///
    /// Returns `false` if the iteration was stopped early by the function
    /// returning `false`, `true` otherwise.
    pub fn foreach_until<F>(&self, mut f: F) -> bool
    where
        F: FnMut(&K, &V) -> bool,
    {
        for (k, v) in &self.map {
            if !f(k, v) {
                return false;
            }
        }
        true
    }

    /// Get an iterator over the keys.
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.map.keys()
    }

    /// Get an iterator over the values.
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.map.values()
    }

    /// Get an iterator over mutable values.
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.map.values_mut()
    }

    /// Get an iterator over key-value pairs.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.map.iter()
    }

    /// Get a mutable iterator over key-value pairs.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&K, &mut V)> {
        self.map.iter_mut()
    }

    /// Get the capacity of the table.
    pub fn capacity(&self) -> usize {
        self.map.capacity()
    }

    /// Reserve capacity for at least `additional` more elements.
    pub fn reserve(&mut self, additional: usize) {
        self.map.reserve(additional);
    }
}

impl<K, V> Default for StTable<K, V>
where
    K: Hash + Eq,
{
    fn default() -> Self {
        Self::new()
    }
}

// Conversion from iterator
impl<K, V> FromIterator<(K, V)> for StTable<K, V>
where
    K: Hash + Eq,
{
    fn from_iter<T: IntoIterator<Item = (K, V)>>(iter: T) -> Self {
        Self {
            map: iter.into_iter().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_insert_and_lookup() {
        let mut table = StTable::new();

        assert!(table.insert(1, "one"));
        assert!(table.insert(2, "two"));
        assert!(!table.insert(1, "ONE")); // Duplicate key

        assert_eq!(table.lookup(&1), Some(&"ONE"));
        assert_eq!(table.lookup(&2), Some(&"two"));
        assert_eq!(table.lookup(&3), None);
    }

    #[test]
    fn test_delete() {
        let mut table = StTable::new();
        table.insert(1, "one");
        table.insert(2, "two");

        assert_eq!(table.delete(&1), Some("one"));
        assert_eq!(table.delete(&1), None); // Already deleted
        assert_eq!(table.lookup(&1), None);
        assert_eq!(table.lookup(&2), Some(&"two"));
    }

    #[test]
    fn test_len_and_is_empty() {
        let mut table = StTable::new();
        assert!(table.is_empty());
        assert_eq!(table.len(), 0);

        table.insert(1, "one");
        assert!(!table.is_empty());
        assert_eq!(table.len(), 1);

        table.insert(2, "two");
        assert_eq!(table.len(), 2);

        table.clear();
        assert!(table.is_empty());
        assert_eq!(table.len(), 0);
    }

    #[test]
    fn test_foreach() {
        let mut table = StTable::new();
        table.insert(1, "one");
        table.insert(2, "two");
        table.insert(3, "three");

        let mut sum = 0;
        table.foreach(|k, _| sum += k);
        assert_eq!(sum, 6);
    }

    #[test]
    fn test_foreach_until() {
        let mut table = StTable::new();
        table.insert(1, "one");
        table.insert(2, "two");
        table.insert(3, "three");

        let mut count = 0;
        let completed = table.foreach_until(|_, _| {
            count += 1;
            count < 2
        });

        assert!(!completed); // Should stop early
        assert_eq!(count, 2);
    }

    #[test]
    fn test_iteration() {
        let mut table = StTable::new();
        table.insert(1, "one");
        table.insert(2, "two");
        table.insert(3, "three");

        let sum: i32 = table.keys().sum();
        assert_eq!(sum, 6);

        let count = table.values().count();
        assert_eq!(count, 3);
    }

    #[test]
    fn test_from_iterator() {
        let pairs = vec![(1, "one"), (2, "two"), (3, "three")];
        let table: StTable<_, _> = pairs.into_iter().collect();

        assert_eq!(table.len(), 3);
        assert_eq!(table.lookup(&2), Some(&"two"));
    }
}
