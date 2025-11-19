//! Decision diagram manager.
//!
//! The manager owns all nodes and coordinates all operations.

use super::cache::ComputedCache;
use super::constants::*;
use super::hooks::Hooks;
use super::node::{DdNode, NodeId, NodeRef};
use super::unique::{NodeKey, UniqueTable};
use crate::error::{CuddError, Result};
use crate::util::MemoryTracker;

/// Manager options and configuration.
#[derive(Clone, Debug)]
pub struct ManagerOptions {
    /// Initial number of variables.
    pub initial_vars: usize,
    /// Initial unique table size.
    pub unique_slots: usize,
    /// Initial cache size.
    pub cache_slots: usize,
    /// Maximum memory limit (in bytes), 0 for unlimited.
    pub max_memory: usize,
}

impl Default for ManagerOptions {
    fn default() -> Self {
        Self {
            initial_vars: 0,
            unique_slots: CUDD_UNIQUE_SLOTS,
            cache_slots: CUDD_CACHE_SLOTS,
            max_memory: 0, // Unlimited
        }
    }
}

/// Statistics about the manager's operation.
#[derive(Clone, Debug, Default)]
pub struct Statistics {
    /// Number of nodes allocated.
    pub nodes_allocated: u64,
    /// Number of nodes freed.
    pub nodes_freed: u64,
    /// Number of garbage collections.
    pub gc_count: u64,
    /// Number of unique table lookups.
    pub unique_lookups: u64,
    /// Number of cache hits.
    pub cache_hits: u64,
    /// Number of cache misses.
    pub cache_misses: u64,
}

/// Decision diagram manager.
///
/// This is the central data structure that owns all nodes and coordinates
/// all BDD/ADD/ZDD operations.
pub struct DdManager {
    /// All nodes stored in a vector.
    nodes: Vec<DdNode>,

    /// Free list of node IDs that can be reused.
    free_list: Vec<NodeId>,

    /// Unique table for node canonicalization.
    unique_table: UniqueTable,

    /// Computed cache for memoization.
    pub(crate) cache: ComputedCache,

    /// Constant nodes.
    zero: NodeRef,
    one: NodeRef,
    plus_infinity: NodeRef,
    minus_infinity: NodeRef,

    /// Variables (one BDD variable per entry).
    vars: Vec<NodeRef>,

    /// Variable permutation (index -> level).
    pub(crate) perm: Vec<usize>,

    /// Inverse permutation (level -> index).
    pub(crate) inv_perm: Vec<usize>,

    /// Manager options.
    options: ManagerOptions,

    /// Memory tracker.
    memory: MemoryTracker,

    /// Statistics.
    stats: Statistics,

    /// Hooks for customizing behavior.
    pub(crate) hooks: Hooks,

    /// Automatic dynamic reordering enabled flag.
    pub(crate) autodyn_enabled: bool,

    /// Node count threshold for next automatic reordering.
    pub(crate) autodyn_next_dyn: usize,

    /// Maximum growth factor before triggering reordering (default 1.2 = 20% growth).
    pub(crate) autodyn_max_growth: f64,
}

impl DdManager {
    /// Create a new manager with default options.
    pub fn new() -> Self {
        Self::with_options(ManagerOptions::default())
    }

    /// Create a new manager with the specified options.
    pub fn with_options(options: ManagerOptions) -> Self {
        let mut nodes = Vec::with_capacity(1024);

        // Create constant nodes
        // Node 0: constant 0
        nodes.push(DdNode::new_constant(0.0));
        // Node 1: constant 1
        nodes.push(DdNode::new_constant(1.0));

        let zero = NodeRef::regular(NodeId::ZERO);
        let one = NodeRef::regular(NodeId::ONE);

        // For ADDs, we need +infinity and -infinity
        // Node 2: +infinity
        nodes.push(DdNode::new_constant(f64::INFINITY));
        let plus_infinity = NodeRef::regular(NodeId::new(2));

        // Node 3: -infinity
        nodes.push(DdNode::new_constant(f64::NEG_INFINITY));
        let minus_infinity = NodeRef::regular(NodeId::new(3));

        let mut mgr = Self {
            nodes,
            free_list: Vec::new(),
            unique_table: UniqueTable::with_capacity(options.unique_slots),
            cache: ComputedCache::with_capacity(options.cache_slots),
            zero,
            one,
            plus_infinity,
            minus_infinity,
            vars: Vec::new(),
            perm: Vec::new(),
            inv_perm: Vec::new(),
            options,
            memory: MemoryTracker::new(),
            stats: Statistics::default(),
            hooks: Hooks::new(),
            autodyn_enabled: false,
            autodyn_next_dyn: 0,
            autodyn_max_growth: 1.2, // 20% growth
        };

        // Pre-allocate initial variables if requested
        for _ in 0..mgr.options.initial_vars {
            let _ = mgr.bdd_new_var();
        }

        mgr
    }

    /// Get the constant zero node.
    pub fn zero(&self) -> NodeRef {
        self.zero
    }

    /// Get the constant one node.
    pub fn one(&self) -> NodeRef {
        self.one
    }

    /// Get the +infinity constant.
    pub fn plus_infinity(&self) -> NodeRef {
        self.plus_infinity
    }

    /// Get the -infinity constant.
    pub fn minus_infinity(&self) -> NodeRef {
        self.minus_infinity
    }

    /// Get the number of variables.
    pub fn num_vars(&self) -> usize {
        self.vars.len()
    }

    /// Get a variable by index.
    pub fn var(&self, index: usize) -> Option<NodeRef> {
        self.vars.get(index).copied()
    }

    /// Create a new BDD variable.
    ///
    /// Returns a reference to the new variable node.
    pub fn bdd_new_var(&mut self) -> Result<NodeRef> {
        let index = self.vars.len() as u32;

        // Create the variable node: if x then 1 else 0
        let var_node = self.unique(index, self.one, self.zero)?;

        // Permanently reference it
        self.ref_node(var_node);

        // Add to variables list
        self.vars.push(var_node);

        // Update permutations
        self.perm.push(self.perm.len());
        self.inv_perm.push(self.inv_perm.len());

        Ok(var_node)
    }

    /// Get the then (high) child of a node.
    pub fn then_child(&self, node: NodeRef) -> NodeRef {
        let id = node.to_regular().id();
        let child = self.nodes[id.get() as usize].then_child;

        if node.is_complemented() {
            child.complement()
        } else {
            child
        }
    }

    /// Get the else (low) child of a node.
    pub fn else_child(&self, node: NodeRef) -> NodeRef {
        let id = node.to_regular().id();
        let child = self.nodes[id.get() as usize].else_child;

        if node.is_complemented() {
            child.complement()
        } else {
            child
        }
    }

    /// Get the level (position in variable order) of a node.
    pub fn node_level(&self, node: NodeRef) -> usize {
        let id = node.to_regular().id();
        let index = self.nodes[id.get() as usize].index;

        if index == CUDD_CONST_INDEX {
            usize::MAX // Constants are at the bottom
        } else {
            self.perm[index as usize]
        }
    }

    /// Get the index of a node.
    pub fn node_index(&self, node: NodeRef) -> u32 {
        let id = node.to_regular().id();
        self.nodes[id.get() as usize].index
    }

    /// Get or create a unique node.
    ///
    /// This is the fundamental operation for creating BDD nodes.
    /// It ensures that only one node exists for each unique (index, then, else) triple.
    ///
    /// Implements the canonical form for complement edges: the else child is never complemented.
    /// If the else child would be complemented, we complement both children and return
    /// a complemented reference to the node.
    pub fn unique(&mut self, index: u32, then: NodeRef, else_: NodeRef) -> Result<NodeRef> {
        // Normalization: if then == else, return then
        if then == else_ {
            return Ok(then);
        }

        // Check for semantic equality of constant nodes
        // NOT(1) == 0 and NOT(0) == 1
        if then.is_constant() && else_.is_constant() {
            let then_value = if then == self.one || then == self.zero.complement() {
                1
            } else {
                0
            };
            let else_value = if else_ == self.one || else_ == self.zero.complement() {
                1
            } else {
                0
            };
            if then_value == else_value {
                // Both children are semantically equal, return the canonical form
                return Ok(if then_value == 1 { self.one } else { self.zero });
            }
        }

        // Canonical form: ensure else child is not complemented
        // This is the standard BDD complement edge normalization rule
        let (then_norm, else_norm, complement_result) = if else_.is_complemented() {
            // If else is complemented, complement both children and mark result as complemented
            (then.complement(), else_.complement(), true)
        } else if then.is_complemented() && !then.is_constant() && else_ == self.one {
            // Special normalization: ITE(x, !T, 1) == NOT(ITE(x, T, 0))
            // Transform to ITE(x, T, 0) and complement the result
            (then.complement(), self.zero, true)
        } else if then.is_complemented() && !then.is_constant() && else_ == self.zero {
            // Special normalization: ITE(x, !T, 0) == NOT(ITE(x, T, 1))
            // Transform to ITE(x, T, 1) and complement the result
            (then.complement(), self.one, true)
        } else {
            (then, else_, false)
        };

        // Create the key for lookup
        let key = NodeKey::new(index, then_norm, else_norm);

        // Check if it already exists in the unique table
        self.stats.unique_lookups += 1;

        if let Some(existing_id) = self.unique_table.lookup(&key) {
            let node_ref = NodeRef::regular(existing_id);
            return Ok(if complement_result {
                node_ref.complement()
            } else {
                node_ref
            });
        }

        // Allocate a new node
        let node_id = self.alloc_node(index, then_norm, else_norm)?;

        // Insert into unique table
        self.unique_table.insert(key, node_id);

        let node_ref = NodeRef::regular(node_id);
        Ok(if complement_result {
            node_ref.complement()
        } else {
            node_ref
        })
    }

    /// Allocate a new node.
    fn alloc_node(&mut self, index: u32, then: NodeRef, else_: NodeRef) -> Result<NodeId> {
        // Check memory limit
        if self.options.max_memory > 0 {
            let current = self.memory.current_usage();
            if current > self.options.max_memory {
                return Err(CuddError::MaxMemoryExceeded {
                    current,
                    max: self.options.max_memory,
                });
            }
        }

        let node_id = if let Some(id) = self.free_list.pop() {
            // Reuse a free node
            self.nodes[id.get() as usize] = DdNode::new_var(index, then, else_);
            id
        } else {
            // Allocate a new node
            let id = NodeId::new(self.nodes.len() as u32);
            self.nodes.push(DdNode::new_var(index, then, else_));
            id
        };

        // Track memory
        self.memory
            .record_alloc(std::mem::size_of::<DdNode>());
        self.stats.nodes_allocated += 1;

        Ok(node_id)
    }

    /// Increment the reference count of a node.
    pub fn ref_node(&mut self, node: NodeRef) {
        let id = node.to_regular().id();
        self.nodes[id.get() as usize].inc_ref();
    }

    /// Decrement the reference count of a node.
    pub fn deref_node(&mut self, node: NodeRef) {
        self.deref_node_internal(node.to_regular().id());
    }

    /// Internal recursive dereference.
    fn deref_node_internal(&mut self, id: NodeId) {
        let node_idx = id.get() as usize;

        if node_idx < 4 {
            // Don't deref constants
            return;
        }

        let should_free = self.nodes[node_idx].dec_ref();

        if should_free {
            // Recursively deref children
            let then_child = self.nodes[node_idx].then_child.to_regular().id();
            let else_child = self.nodes[node_idx].else_child.to_regular().id();

            self.deref_node_internal(then_child);
            self.deref_node_internal(else_child);

            // Add to free list
            self.free_list.push(id);
            self.stats.nodes_freed += 1;
            self.memory
                .record_dealloc(std::mem::size_of::<DdNode>());

            // Remove from unique table
            let index = self.nodes[node_idx].index;
            let then = self.nodes[node_idx].then_child;
            let else_ = self.nodes[node_idx].else_child;
            let key = NodeKey::new(index, then, else_);
            self.unique_table.remove(&key);
        }
    }

    /// Perform garbage collection.
    pub fn garbage_collect(&mut self) {
        // Call pre-GC hooks
        self.hooks.call_pre_gc_hooks();

        // This is called automatically when memory pressure is high
        // In Rust, most cleanup happens automatically via reference counting
        self.stats.gc_count += 1;
        self.cache.invalidate();

        // Call post-GC hooks
        self.hooks.call_post_gc_hooks();
    }

    /// Get statistics about the manager.
    pub fn stats(&self) -> &Statistics {
        &self.stats
    }

    /// Get the number of nodes currently allocated.
    pub fn node_count(&self) -> usize {
        self.nodes.len() - self.free_list.len()
    }

    /// Get the number of dead nodes (in free list).
    pub fn dead_count(&self) -> usize {
        self.free_list.len()
    }

    /// Get cache statistics.
    pub fn cache_hit_rate(&self) -> f64 {
        self.cache.hit_rate()
    }

    /// Print manager statistics.
    pub fn print_stats(&self) {
        println!("CUDD Manager Statistics:");
        println!("  Nodes allocated: {}", self.stats.nodes_allocated);
        println!("  Nodes freed: {}", self.stats.nodes_freed);
        println!("  Live nodes: {}", self.node_count());
        println!("  Dead nodes: {}", self.dead_count());
        println!("  GC count: {}", self.stats.gc_count);
        println!("  Cache hit rate: {:.2}%", self.cache_hit_rate() * 100.0);
        println!(
            "  Memory usage: {} bytes (peak: {})",
            self.memory.current_usage(),
            self.memory.peak_usage()
        );
    }

    /// Check if a node is a constant.
    pub fn is_constant(&self, node: NodeRef) -> bool {
        let id = node.to_regular().id();
        self.nodes[id.get() as usize].is_constant()
    }

    /// Get the constant value of a node.
    ///
    /// # Panics
    ///
    /// Panics if the node is not a constant.
    pub fn get_const_value(&self, node: NodeRef) -> f64 {
        let id = node.to_regular().id();
        self.nodes[id.get() as usize].value()
    }

    /// Allocate a new node (for internal use by ADD/BDD modules).
    pub(crate) fn allocate_node(&mut self, node: DdNode) -> Result<NodeId> {
        // Check memory limit
        if self.options.max_memory > 0 {
            let current = self.memory.current_usage();
            if current > self.options.max_memory {
                return Err(CuddError::MaxMemoryExceeded {
                    current,
                    max: self.options.max_memory,
                });
            }
        }

        let node_id = if let Some(id) = self.free_list.pop() {
            // Reuse a free node
            self.nodes[id.get() as usize] = node;
            id
        } else {
            // Allocate a new node
            let id = NodeId::new(self.nodes.len() as u32);
            self.nodes.push(node);
            id
        };

        // Track memory
        self.memory.record_alloc(std::mem::size_of::<DdNode>());
        self.stats.nodes_allocated += 1;

        Ok(node_id)
    }

    /// Access to vars for internal crate use.
    pub(crate) fn vars_mut(&mut self) -> &mut Vec<NodeRef> {
        &mut self.vars
    }

    /// Access to perm for internal crate use.
    pub(crate) fn perm_mut(&mut self) -> &mut Vec<usize> {
        &mut self.perm
    }

    /// Access to inv_perm for internal crate use.
    pub(crate) fn inv_perm_mut(&mut self) -> &mut Vec<usize> {
        &mut self.inv_perm
    }

    /// Get the variable permutation array (index -> level).
    pub fn perm(&self) -> &[usize] {
        &self.perm
    }

    /// Get the inverse permutation array (level -> index).
    pub fn inv_perm(&self) -> &[usize] {
        &self.inv_perm
    }

    /// Access to nodes for internal crate use (readonly).
    pub(crate) fn nodes(&self) -> &[DdNode] {
        &self.nodes
    }

    /// Get a reference to a single node (internal use).
    pub(crate) fn node(&self, node_ref: NodeRef) -> &DdNode {
        &self.nodes[node_ref.id().get() as usize]
    }

    /// Get a reference to the hooks.
    pub fn hooks(&self) -> &Hooks {
        &self.hooks
    }

    /// Get a mutable reference to the hooks.
    pub fn hooks_mut(&mut self) -> &mut Hooks {
        &mut self.hooks
    }
}

impl Default for DdManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_manager() {
        let mgr = DdManager::new();
        assert_eq!(mgr.zero(), NodeRef::ZERO);
        assert_eq!(mgr.one(), NodeRef::ONE);
    }

    #[test]
    fn test_new_var() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        assert_ne!(x, y);
        assert_eq!(mgr.num_vars(), 2);
    }

    #[test]
    fn test_unique() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();

        // Creating the same node twice should return the same reference
        let node1 = mgr.unique(0, mgr.one(), mgr.zero()).unwrap();
        let node2 = mgr.unique(0, mgr.one(), mgr.zero()).unwrap();

        assert_eq!(node1, node2);
    }

    #[test]
    fn test_ref_counting() {
        let mut mgr = DdManager::new();
        let node = mgr.unique(0, mgr.one(), mgr.zero()).unwrap();

        let initial_count = mgr.node_count();

        mgr.ref_node(node);
        mgr.ref_node(node);

        mgr.deref_node(node);
        assert_eq!(mgr.node_count(), initial_count);

        mgr.deref_node(node);
        // Node should still exist because of unique table
    }
}
