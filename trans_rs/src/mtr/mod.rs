//! Multi-way tree for variable grouping.
//!
//! This module provides a tree structure used for grouping variables during
//! reordering operations. The tree represents the hierarchy of variable groups.

use bitflags::bitflags;

bitflags! {
    /// Flags for multi-way tree nodes.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct MtrFlags: u32 {
        /// Default flags
        const DEFAULT = 0x00;
        /// Terminal node
        const TERMINAL = 0x01;
        /// Soft group constraint
        const SOFT = 0x02;
        /// Fixed group (cannot be reordered)
        const FIXED = 0x04;
        /// Newly created node
        const NEWNODE = 0x08;
    }
}

/// ID for a node in the multi-way tree.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct MtrNodeId(usize);

/// A node in the multi-way tree.
#[derive(Clone, Debug)]
pub struct MtrNode {
    /// Variable index
    pub index: u16,
    /// Lower bound of the variable range
    pub low: u16,
    /// Size of the variable range
    pub size: u16,
    /// Node flags
    pub flags: MtrFlags,
    /// Parent node
    pub parent: Option<MtrNodeId>,
    /// First child node
    pub child: Option<MtrNodeId>,
    /// Older sibling (to the left)
    pub elder_sibling: Option<MtrNodeId>,
    /// Younger sibling (to the right)
    pub younger_sibling: Option<MtrNodeId>,
}

impl MtrNode {
    /// Create a new MTR node.
    fn new() -> Self {
        Self {
            index: 0,
            low: 0,
            size: 0,
            flags: MtrFlags::DEFAULT,
            parent: None,
            child: None,
            elder_sibling: None,
            younger_sibling: None,
        }
    }

    /// Check if this is a terminal node.
    pub fn is_terminal(&self) -> bool {
        self.flags.contains(MtrFlags::TERMINAL)
    }

    /// Check if this is a soft group.
    pub fn is_soft(&self) -> bool {
        self.flags.contains(MtrFlags::SOFT)
    }

    /// Check if this is a fixed group.
    pub fn is_fixed(&self) -> bool {
        self.flags.contains(MtrFlags::FIXED)
    }
}

/// Multi-way tree for variable grouping.
#[derive(Debug)]
pub struct MtrTree {
    nodes: Vec<MtrNode>,
    root: Option<MtrNodeId>,
    free_list: Vec<MtrNodeId>,
}

impl MtrTree {
    /// Create a new empty tree.
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            root: None,
            free_list: Vec::new(),
        }
    }

    /// Initialize a tree with a single root node covering the given range.
    pub fn init_group_tree(low: u16, size: u16) -> Self {
        let mut tree = Self::new();
        let root = tree.alloc_node();
        {
            let node = tree.get_node_mut(root);
            node.low = low;
            node.size = size;
            node.flags = MtrFlags::DEFAULT;
        }
        tree.root = Some(root);
        tree
    }

    /// Allocate a new node.
    pub fn alloc_node(&mut self) -> MtrNodeId {
        if let Some(id) = self.free_list.pop() {
            // Reuse a free node
            self.nodes[id.0] = MtrNode::new();
            id
        } else {
            // Allocate a new node
            let id = MtrNodeId(self.nodes.len());
            self.nodes.push(MtrNode::new());
            id
        }
    }

    /// Deallocate a node (add to free list).
    pub fn dealloc_node(&mut self, id: MtrNodeId) {
        self.free_list.push(id);
    }

    /// Get a reference to a node.
    pub fn get_node(&self, id: MtrNodeId) -> &MtrNode {
        &self.nodes[id.0]
    }

    /// Get a mutable reference to a node.
    pub fn get_node_mut(&mut self, id: MtrNodeId) -> &mut MtrNode {
        &mut self.nodes[id.0]
    }

    /// Get the root node ID.
    pub fn root(&self) -> Option<MtrNodeId> {
        self.root
    }

    /// Set the root node.
    pub fn set_root(&mut self, root: Option<MtrNodeId>) {
        self.root = root;
    }

    /// Make a node the first child of a parent.
    pub fn make_first_child(&mut self, parent: MtrNodeId, child: MtrNodeId) {
        // Get the current first child
        let old_child = self.get_node(parent).child;

        // Set the new child as the first child
        self.get_node_mut(parent).child = Some(child);
        self.get_node_mut(child).parent = Some(parent);
        self.get_node_mut(child).elder_sibling = None;
        self.get_node_mut(child).younger_sibling = old_child;

        // Update the old first child's elder sibling
        if let Some(old_child_id) = old_child {
            self.get_node_mut(old_child_id).elder_sibling = Some(child);
        }
    }

    /// Make a node the last child of a parent.
    pub fn make_last_child(&mut self, parent: MtrNodeId, child: MtrNodeId) {
        let first_child = self.get_node(parent).child;

        if first_child.is_none() {
            // No children yet, make this the first child
            self.make_first_child(parent, child);
            return;
        }

        // Find the last child
        let mut last = first_child.unwrap();
        while let Some(younger) = self.get_node(last).younger_sibling {
            last = younger;
        }

        // Add as younger sibling of the last child
        self.get_node_mut(last).younger_sibling = Some(child);
        self.get_node_mut(child).elder_sibling = Some(last);
        self.get_node_mut(child).younger_sibling = None;
        self.get_node_mut(child).parent = Some(parent);
    }

    /// Create a new group in the tree.
    ///
    /// Returns the ID of the newly created group node.
    pub fn make_group(
        &mut self,
        root: MtrNodeId,
        low: u16,
        high: u16,
        flags: MtrFlags,
    ) -> MtrNodeId {
        let group = self.alloc_node();
        {
            let node = self.get_node_mut(group);
            node.low = low;
            node.size = high - low + 1;
            node.flags = flags;
        }

        // Find where to insert this group
        self.insert_group(root, group);

        group
    }

    /// Insert a group node into the tree at the appropriate location.
    fn insert_group(&mut self, root: MtrNodeId, group: MtrNodeId) {
        let group_low = self.get_node(group).low;
        let group_high = group_low + self.get_node(group).size - 1;

        // Check if this group should be a child of root
        if let Some(mut child) = self.get_node(root).child {
            loop {
                let child_low = self.get_node(child).low;
                let child_high = child_low + self.get_node(child).size - 1;

                // Check if group fits within this child
                if group_low >= child_low && group_high <= child_high {
                    // Recursively insert into child
                    self.insert_group(child, group);
                    return;
                }

                // Move to next sibling
                if let Some(younger) = self.get_node(child).younger_sibling {
                    child = younger;
                } else {
                    break;
                }
            }
        }

        // Group should be a child of root
        self.make_last_child(root, group);
    }

    /// Find a group that contains the given range.
    pub fn find_group(&self, root: MtrNodeId, low: u16, high: u16) -> Option<MtrNodeId> {
        let node = self.get_node(root);
        let node_low = node.low;
        let node_high = node_low + node.size - 1;

        // Check if this node contains the range
        if low >= node_low && high <= node_high {
            // Check children first
            if let Some(mut child) = node.child {
                loop {
                    if let Some(found) = self.find_group(child, low, high) {
                        return Some(found);
                    }

                    // Move to next sibling
                    if let Some(younger) = self.get_node(child).younger_sibling {
                        child = younger;
                    } else {
                        break;
                    }
                }
            }

            // No child contains it, so this node is the answer
            if node_low == low && node_high == high {
                return Some(root);
            }
        }

        None
    }

    /// Print the tree structure (for debugging).
    pub fn print_tree(&self, root: MtrNodeId, depth: usize) {
        let node = self.get_node(root);
        let indent = "  ".repeat(depth);

        println!(
            "{}Node[{}-{}] size={} flags={:?}",
            indent,
            node.low,
            node.low + node.size - 1,
            node.size,
            node.flags
        );

        // Print children
        if let Some(mut child) = node.child {
            loop {
                self.print_tree(child, depth + 1);

                if let Some(younger) = self.get_node(child).younger_sibling {
                    child = younger;
                } else {
                    break;
                }
            }
        }
    }
}

impl Default for MtrTree {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_alloc_node() {
        let mut tree = MtrTree::new();
        let node1 = tree.alloc_node();
        let node2 = tree.alloc_node();
        assert_ne!(node1, node2);
    }

    #[test]
    fn test_init_group_tree() {
        let tree = MtrTree::init_group_tree(0, 10);
        assert!(tree.root().is_some());

        let root = tree.root().unwrap();
        let node = tree.get_node(root);
        assert_eq!(node.low, 0);
        assert_eq!(node.size, 10);
    }

    #[test]
    fn test_make_first_child() {
        let mut tree = MtrTree::new();
        let parent = tree.alloc_node();
        let child1 = tree.alloc_node();
        let child2 = tree.alloc_node();

        tree.make_first_child(parent, child1);
        assert_eq!(tree.get_node(parent).child, Some(child1));
        assert_eq!(tree.get_node(child1).parent, Some(parent));

        tree.make_first_child(parent, child2);
        assert_eq!(tree.get_node(parent).child, Some(child2));
        assert_eq!(tree.get_node(child2).younger_sibling, Some(child1));
        assert_eq!(tree.get_node(child1).elder_sibling, Some(child2));
    }

    #[test]
    fn test_make_group() {
        let mut tree = MtrTree::init_group_tree(0, 20);
        let root = tree.root().unwrap();

        let group1 = tree.make_group(root, 0, 9, MtrFlags::DEFAULT);
        let group2 = tree.make_group(root, 10, 19, MtrFlags::DEFAULT);

        assert_eq!(tree.get_node(group1).low, 0);
        assert_eq!(tree.get_node(group1).size, 10);
        assert_eq!(tree.get_node(group2).low, 10);
        assert_eq!(tree.get_node(group2).size, 10);
    }

    #[test]
    fn test_find_group() {
        let mut tree = MtrTree::init_group_tree(0, 20);
        let root = tree.root().unwrap();

        let group = tree.make_group(root, 5, 14, MtrFlags::DEFAULT);

        let found = tree.find_group(root, 5, 14);
        assert_eq!(found, Some(group));

        let not_found = tree.find_group(root, 5, 15);
        assert!(not_found.is_some()); // Should find root instead
    }
}
