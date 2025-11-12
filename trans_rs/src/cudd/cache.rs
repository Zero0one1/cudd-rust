//! Computed table cache for memoization.
//!
//! The cache stores the results of previously computed operations to avoid
//! redundant computation.

use super::node::NodeRef;
use rustc_hash::FxHashMap;

/// Operation types for cache entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Operation {
    /// ITE (if-then-else) operation
    Ite,
    /// AND operation
    And,
    /// OR operation
    Or,
    /// XOR operation
    Xor,
    /// Existential quantification
    Exist,
    /// Universal quantification
    Forall,
    /// Composition
    Compose,
    /// AND with existential quantification
    AndAbstract,
    /// Other operations (identified by integer)
    Other(u32),
}

/// Key for cache lookups.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CacheKey {
    /// Operation type
    pub op: Operation,
    /// First operand
    pub f: NodeRef,
    /// Second operand
    pub g: NodeRef,
    /// Third operand
    pub h: NodeRef,
}

impl CacheKey {
    /// Create a new cache key for a unary operation.
    pub fn unary(op: Operation, f: NodeRef) -> Self {
        Self {
            op,
            f,
            g: NodeRef::ZERO,
            h: NodeRef::ZERO,
        }
    }

    /// Create a new cache key for a binary operation.
    pub fn binary(op: Operation, f: NodeRef, g: NodeRef) -> Self {
        Self {
            op,
            f,
            g,
            h: NodeRef::ZERO,
        }
    }

    /// Create a new cache key for a ternary operation.
    pub fn ternary(op: Operation, f: NodeRef, g: NodeRef, h: NodeRef) -> Self {
        Self { op, f, g, h }
    }
}

/// Entry in the computed cache.
#[derive(Clone, Debug)]
struct CacheEntry {
    _key: CacheKey,
    result: NodeRef,
    generation: u32,
}

/// Computed table cache.
#[derive(Debug)]
pub struct ComputedCache {
    /// Hash map storing cache entries.
    cache: FxHashMap<CacheKey, CacheEntry>,
    /// Current generation for invalidation.
    generation: u32,
    /// Maximum cache size.
    max_size: usize,
    /// Hit count (statistics).
    hits: u64,
    /// Miss count (statistics).
    misses: u64,
}

impl ComputedCache {
    /// Create a new cache with default size.
    pub fn new() -> Self {
        Self::with_capacity(super::constants::CUDD_CACHE_SLOTS)
    }

    /// Create a new cache with the specified capacity.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            cache: FxHashMap::with_capacity_and_hasher(capacity, Default::default()),
            generation: 0,
            max_size: capacity,
            hits: 0,
            misses: 0,
        }
    }

    /// Look up a result in the cache.
    pub fn lookup(&mut self, key: &CacheKey) -> Option<NodeRef> {
        if let Some(entry) = self.cache.get(key) {
            if entry.generation == self.generation {
                self.hits += 1;
                return Some(entry.result);
            }
        }
        self.misses += 1;
        None
    }

    /// Insert a result into the cache.
    pub fn insert(&mut self, key: CacheKey, result: NodeRef) {
        let entry = CacheEntry {
            _key: key.clone(),
            result,
            generation: self.generation,
        };

        self.cache.insert(key, entry);

        // If cache is too large, clear it
        if self.cache.len() > self.max_size {
            self.clear();
        }
    }

    /// Invalidate all cache entries.
    ///
    /// This is done by incrementing the generation number, making all
    /// existing entries stale without actually clearing the map.
    pub fn invalidate(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    /// Clear all entries from the cache.
    pub fn clear(&mut self) {
        self.cache.clear();
        self.generation = self.generation.wrapping_add(1);
    }

    /// Get cache hit rate.
    pub fn hit_rate(&self) -> f64 {
        let total = self.hits + self.misses;
        if total == 0 {
            0.0
        } else {
            self.hits as f64 / total as f64
        }
    }

    /// Get the number of entries in the cache.
    pub fn len(&self) -> usize {
        self.cache.len()
    }

    /// Check if the cache is empty.
    pub fn is_empty(&self) -> bool {
        self.cache.is_empty()
    }

    /// Reset statistics.
    pub fn reset_stats(&mut self) {
        self.hits = 0;
        self.misses = 0;
    }

    /// Convenience methods for specific operations

    /// Look up an ITE operation.
    pub fn lookup_ite(&mut self, f: NodeRef, g: NodeRef, h: NodeRef) -> Option<NodeRef> {
        self.lookup(&CacheKey::ternary(Operation::Ite, f, g, h))
    }

    /// Insert an ITE operation result.
    pub fn insert_ite(&mut self, f: NodeRef, g: NodeRef, h: NodeRef, result: NodeRef) {
        self.insert(CacheKey::ternary(Operation::Ite, f, g, h), result);
    }

    /// Look up an AND operation.
    pub fn lookup_and(&mut self, f: NodeRef, g: NodeRef) -> Option<NodeRef> {
        self.lookup(&CacheKey::binary(Operation::And, f, g))
    }

    /// Insert an AND operation result.
    pub fn insert_and(&mut self, f: NodeRef, g: NodeRef, result: NodeRef) {
        self.insert(CacheKey::binary(Operation::And, f, g), result);
    }
}

impl Default for ComputedCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::node::NodeId;

    #[test]
    fn test_cache_hit() {
        let mut cache = ComputedCache::new();

        let key = CacheKey::binary(Operation::And, NodeRef::ONE, NodeRef::ZERO);
        let result = NodeRef::ZERO;

        assert_eq!(cache.lookup(&key), None);
        cache.insert(key.clone(), result);
        assert_eq!(cache.lookup(&key), Some(result));
    }

    #[test]
    fn test_cache_invalidate() {
        let mut cache = ComputedCache::new();

        let key = CacheKey::binary(Operation::And, NodeRef::ONE, NodeRef::ZERO);
        cache.insert(key.clone(), NodeRef::ZERO);

        assert_eq!(cache.lookup(&key), Some(NodeRef::ZERO));

        cache.invalidate();

        assert_eq!(cache.lookup(&key), None);
    }

    #[test]
    fn test_ite_cache() {
        let mut cache = ComputedCache::new();

        let f = NodeRef::regular(NodeId::new(2));
        let g = NodeRef::ONE;
        let h = NodeRef::ZERO;
        let result = NodeRef::regular(NodeId::new(3));

        assert_eq!(cache.lookup_ite(f, g, h), None);
        cache.insert_ite(f, g, h, result);
        assert_eq!(cache.lookup_ite(f, g, h), Some(result));
    }

    #[test]
    fn test_hit_rate() {
        let mut cache = ComputedCache::new();
        let key = CacheKey::binary(Operation::And, NodeRef::ONE, NodeRef::ZERO);

        cache.lookup(&key); // Miss
        cache.insert(key.clone(), NodeRef::ZERO);
        cache.lookup(&key); // Hit
        cache.lookup(&key); // Hit

        assert_eq!(cache.hit_rate(), 2.0 / 3.0);
    }
}
