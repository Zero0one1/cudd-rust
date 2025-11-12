//! Unique table for node canonicalization.
//!
//! The unique table ensures that there is only one node for each unique
//! (index, then, else) triple, enabling efficient equality checking.

use super::node::{NodeId, NodeRef};
use rustc_hash::FxHashMap;

/// Key for looking up nodes in the unique table.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NodeKey {
    /// Variable index
    pub index: u32,
    /// Then (high) child reference
    pub then_child: NodeRef,
    /// Else (low) child reference
    pub else_child: NodeRef,
}

impl NodeKey {
    /// Create a new node key.
    pub fn new(index: u32, then_child: NodeRef, else_child: NodeRef) -> Self {
        Self {
            index,
            then_child,
            else_child,
        }
    }
}

/// Unique table for a single variable level.
#[derive(Debug)]
pub struct UniqueTable {
    /// Hash map from node keys to node IDs.
    table: FxHashMap<NodeKey, NodeId>,
}

impl UniqueTable {
    /// Create a new unique table.
    pub fn new() -> Self {
        Self {
            table: FxHashMap::default(),
        }
    }

    /// Create a new unique table with the specified capacity.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            table: FxHashMap::with_capacity_and_hasher(capacity, Default::default()),
        }
    }

    /// Look up a node by its key.
    pub fn lookup(&self, key: &NodeKey) -> Option<NodeId> {
        self.table.get(key).copied()
    }

    /// Insert a new node into the table.
    ///
    /// Returns `true` if the node was newly inserted, `false` if it already existed.
    pub fn insert(&mut self, key: NodeKey, id: NodeId) -> bool {
        self.table.insert(key, id).is_none()
    }

    /// Remove a node from the table.
    pub fn remove(&mut self, key: &NodeKey) -> Option<NodeId> {
        self.table.remove(key)
    }

    /// Get the number of entries in the table.
    pub fn len(&self) -> usize {
        self.table.len()
    }

    /// Check if the table is empty.
    pub fn is_empty(&self) -> bool {
        self.table.is_empty()
    }

    /// Clear all entries from the table.
    pub fn clear(&mut self) {
        self.table.clear();
    }

    /// Get the capacity of the table.
    pub fn capacity(&self) -> usize {
        self.table.capacity()
    }
}

impl Default for UniqueTable {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unique_table() {
        let mut table = UniqueTable::new();

        let key1 = NodeKey::new(0, NodeRef::ONE, NodeRef::ZERO);
        let key2 = NodeKey::new(1, NodeRef::ONE, NodeRef::ZERO);

        assert!(table.insert(key1.clone(), NodeId::new(10)));
        assert!(table.insert(key2.clone(), NodeId::new(11)));

        assert_eq!(table.lookup(&key1), Some(NodeId::new(10)));
        assert_eq!(table.lookup(&key2), Some(NodeId::new(11)));

        let key3 = NodeKey::new(2, NodeRef::ONE, NodeRef::ZERO);
        assert_eq!(table.lookup(&key3), None);
    }

    #[test]
    fn test_remove() {
        let mut table = UniqueTable::new();
        let key = NodeKey::new(0, NodeRef::ONE, NodeRef::ZERO);

        table.insert(key.clone(), NodeId::new(10));
        assert_eq!(table.len(), 1);

        assert_eq!(table.remove(&key), Some(NodeId::new(10)));
        assert_eq!(table.len(), 0);
        assert_eq!(table.lookup(&key), None);
    }
}
