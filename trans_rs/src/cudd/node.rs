//! Node representation for decision diagrams.

use std::fmt;

/// A type-safe identifier for a node.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct NodeId(pub(crate) u32);

impl NodeId {
    /// Create a new node ID.
    pub const fn new(id: u32) -> Self {
        Self(id)
    }

    /// Get the raw ID value.
    pub const fn get(self) -> u32 {
        self.0
    }

    /// The ID of the zero constant node.
    pub const ZERO: Self = Self(0);

    /// The ID of the one constant node.
    pub const ONE: Self = Self(1);
}

/// A reference to a node, possibly complemented.
///
/// This is the main type used to represent BDD nodes. The complement bit is
/// packed into the high bit of the u32, allowing the entire NodeRef to fit
/// in 4 bytes instead of 8.
///
/// Layout: [complement_bit (1 bit)][node_id (31 bits)]
#[derive(Copy, Clone, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct NodeRef(u32);

impl NodeRef {
    /// Bit mask for the complement bit (high bit).
    const COMPLEMENT_BIT: u32 = 0x8000_0000;

    /// Bit mask for the node ID (low 31 bits).
    const ID_MASK: u32 = 0x7FFF_FFFF;

    /// Create a new node reference.
    pub const fn new(id: NodeId, complemented: bool) -> Self {
        // Pack the ID and complement bit together
        let bits = id.0 | (if complemented { Self::COMPLEMENT_BIT } else { 0 });
        Self(bits)
    }

    /// Create a regular (non-complemented) node reference.
    pub const fn regular(id: NodeId) -> Self {
        Self(id.0)
    }

    /// Get the node ID (without complement information).
    pub const fn id(self) -> NodeId {
        NodeId(self.0 & Self::ID_MASK)
    }

    /// Get the regular (non-complemented) version of this reference.
    pub const fn to_regular(self) -> Self {
        Self(self.0 & Self::ID_MASK)
    }

    /// Get the complement of this reference.
    pub const fn complement(self) -> Self {
        Self(self.0 ^ Self::COMPLEMENT_BIT)
    }

    /// Check if this reference is complemented.
    pub const fn is_complemented(self) -> bool {
        (self.0 & Self::COMPLEMENT_BIT) != 0
    }

    /// Check if this is a constant node (zero or one).
    pub const fn is_constant(self) -> bool {
        let id = self.0 & Self::ID_MASK;
        matches!(id, 0 | 1)
    }

    /// The zero constant.
    pub const ZERO: Self = Self::regular(NodeId::ZERO);

    /// The one constant.
    pub const ONE: Self = Self::regular(NodeId::ONE);
}

impl fmt::Debug for NodeRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NodeRef")
            .field("id", &self.id())
            .field("complemented", &self.is_complemented())
            .finish()
    }
}

impl fmt::Display for NodeRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_complemented() {
            write!(f, "!{}", self.id().0)
        } else {
            write!(f, "{}", self.id().0)
        }
    }
}

/// A node in a decision diagram.
///
/// Each node represents either:
/// - A constant value (for terminal nodes)
/// - A decision on a variable (for internal nodes)
#[derive(Clone, Debug)]
pub struct DdNode {
    /// Variable index (CUDD_CONST_INDEX for constants).
    pub(crate) index: u32,

    /// Reference count for garbage collection.
    pub(crate) ref_count: u32,

    /// Then (high) child.
    pub(crate) then_child: NodeRef,

    /// Else (low) child.
    pub(crate) else_child: NodeRef,

    /// Value for ADD/ZDD constant nodes.
    pub(crate) value: f64,
}

impl DdNode {
    /// Create a new variable node.
    pub(crate) fn new_var(index: u32, then_child: NodeRef, else_child: NodeRef) -> Self {
        Self {
            index,
            ref_count: 0,
            then_child,
            else_child,
            value: 0.0,
        }
    }

    /// Create a new constant node.
    pub(crate) fn new_constant(value: f64) -> Self {
        use super::constants::CUDD_CONST_INDEX;
        Self {
            index: CUDD_CONST_INDEX,
            ref_count: super::constants::CUDD_MAXREF, // Constants are permanent
            then_child: NodeRef::ZERO,
            else_child: NodeRef::ZERO,
            value,
        }
    }

    /// Check if this is a constant node.
    pub fn is_constant(&self) -> bool {
        self.index == super::constants::CUDD_CONST_INDEX
    }

    /// Get the variable index.
    pub fn index(&self) -> u32 {
        self.index
    }

    /// Get the then (high) child.
    pub fn then_child(&self) -> NodeRef {
        self.then_child
    }

    /// Get the else (low) child.
    pub fn else_child(&self) -> NodeRef {
        self.else_child
    }

    /// Get the value for constant nodes.
    pub fn value(&self) -> f64 {
        self.value
    }

    /// Get the reference count.
    pub fn ref_count(&self) -> u32 {
        self.ref_count
    }

    /// Increment the reference count.
    pub(crate) fn inc_ref(&mut self) {
        if self.ref_count != super::constants::CUDD_MAXREF {
            self.ref_count = self.ref_count.saturating_add(1);
        }
    }

    /// Decrement the reference count.
    ///
    /// Returns true if the count reached zero.
    pub(crate) fn dec_ref(&mut self) -> bool {
        if self.ref_count == super::constants::CUDD_MAXREF {
            false // Permanent node
        } else if self.ref_count > 0 {
            self.ref_count -= 1;
            self.ref_count == 0
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_node_ref_complement() {
        let node = NodeRef::regular(NodeId::new(5));
        assert!(!node.is_complemented());

        let comp = node.complement();
        assert!(comp.is_complemented());
        assert_eq!(comp.id(), node.id());

        let double_comp = comp.complement();
        assert_eq!(double_comp, node);
    }

    #[test]
    fn test_node_ref_constants() {
        assert_eq!(NodeRef::ZERO.id(), NodeId::ZERO);
        assert_eq!(NodeRef::ONE.id(), NodeId::ONE);
        assert!(!NodeRef::ZERO.is_complemented());
        assert!(!NodeRef::ONE.is_complemented());
    }

    #[test]
    fn test_dd_node_constant() {
        let node = DdNode::new_constant(1.0);
        assert!(node.is_constant());
        assert_eq!(node.value(), 1.0);
    }

    #[test]
    fn test_dd_node_ref_count() {
        let mut node = DdNode::new_var(0, NodeRef::ONE, NodeRef::ZERO);
        assert_eq!(node.ref_count(), 0);

        node.inc_ref();
        assert_eq!(node.ref_count(), 1);

        node.inc_ref();
        assert_eq!(node.ref_count(), 2);

        assert!(!node.dec_ref());
        assert_eq!(node.ref_count(), 1);

        assert!(node.dec_ref());
        assert_eq!(node.ref_count(), 0);
    }
}
