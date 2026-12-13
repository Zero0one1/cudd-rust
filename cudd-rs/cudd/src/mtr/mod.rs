//! Port of `mtr/` (`mtrBasic.c`, `mtrGroup.c`): multiway trees used to
//! describe variable groups for reordering.
//!
//! C links `MtrNode` structs with pointers. Here the nodes live in an arena,
//! [`MtrArena`], and a node handle [`MtrNode`] (a `u32` index) plays the role
//! of the C `MtrNode *`; `Option<MtrNode>` is a possibly-NULL pointer. One
//! arena can hold any number of trees (a manager can keep `tree` and `treeZ`
//! in the same arena, and `Mtr_CopyTree` copies within it). Node fields are
//! public and read/written with `arena[node].low` etc., as C code does with
//! `node->low`.
//!
//! Printing functions that write to `stdout` in C take a writer here. Where C
//! prints a pointer value (`Mtr_PrintTree`), the handle number is printed in
//! its place (`0x0` for NULL), so the output has the same shape and the same
//! linkage information.

mod group;

use std::io::{self, Write};
use std::num::NonZeroU32;
use std::ops::{Index, IndexMut};

/// Unsigned integer half the size of a pointer (`MtrHalfWord`, 64-bit build).
pub type MtrHalfWord = u32;

/// Default flags.
pub const MTR_DEFAULT: MtrHalfWord = 0x0000_0000;
/// Terminal node: its children are not part of the tree.
pub const MTR_TERMINAL: MtrHalfWord = 0x0000_0001;
/// Soft group.
pub const MTR_SOFT: MtrHalfWord = 0x0000_0002;
/// Fixed group: its members may not be reordered.
pub const MTR_FIXED: MtrHalfWord = 0x0000_0004;
/// Newly created node.
pub const MTR_NEWNODE: MtrHalfWord = 0x0000_0008;

/// Largest value of `low + size - 1` (`MTR_MAXHIGH`, 64-bit build), such that
/// a value can be cast to `int` without becoming negative.
pub const MTR_MAXHIGH: MtrHalfWord = MtrHalfWord::MAX >> 1;

/// Handle of a multiway tree node (the C `MtrNode *`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MtrNode(NonZeroU32);

impl MtrNode {
    /// Arena slot of the node.
    #[inline]
    fn slot(self) -> usize {
        (self.0.get() - 1) as usize
    }

    /// Number printed in place of the C pointer value.
    #[inline]
    pub fn id(self) -> u32 {
        self.0.get()
    }
}

impl std::fmt::Debug for MtrNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MtrNode({})", self.0.get())
    }
}

/// Multiway tree node (`struct MtrNode_`).
#[doc(alias = "MtrNode_")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MtrNodeData {
    /// Flags (`MTR_TERMINAL`, `MTR_SOFT`, `MTR_FIXED`, `MTR_NEWNODE`).
    pub flags: MtrHalfWord,
    /// First level of the group.
    pub low: MtrHalfWord,
    /// Number of levels in the group.
    pub size: MtrHalfWord,
    /// Variable index of the first variable of the group.
    pub index: MtrHalfWord,
    /// Parent node.
    pub parent: Option<MtrNode>,
    /// First child.
    pub child: Option<MtrNode>,
    /// Previous sibling.
    pub elder: Option<MtrNode>,
    /// Next sibling.
    pub younger: Option<MtrNode>,
}

impl MtrNodeData {
    /// `MTR_SET(node, flag)`
    #[doc(alias = "MTR_SET")]
    #[inline]
    pub fn set(&mut self, flag: MtrHalfWord) {
        self.flags |= flag;
    }

    /// `MTR_RESET(node, flag)`
    #[doc(alias = "MTR_RESET")]
    #[inline]
    pub fn reset(&mut self, flag: MtrHalfWord) {
        self.flags &= !flag;
    }

    /// `MTR_TEST(node, flag)` (non-zero iff any bit of `flag` is set).
    #[doc(alias = "MTR_TEST")]
    #[inline]
    pub fn test(&self, flag: MtrHalfWord) -> bool {
        self.flags & flag != 0
    }
}

/// Arena holding multiway tree nodes.
#[derive(Clone, Debug, Default)]
pub struct MtrArena {
    nodes: Vec<Option<MtrNodeData>>,
    free: Vec<u32>,
}

impl Index<MtrNode> for MtrArena {
    type Output = MtrNodeData;

    #[inline]
    fn index(&self, n: MtrNode) -> &MtrNodeData {
        self.nodes[n.slot()].as_ref().expect("use of a freed MtrNode")
    }
}

impl IndexMut<MtrNode> for MtrArena {
    #[inline]
    fn index_mut(&mut self, n: MtrNode) -> &mut MtrNodeData {
        self.nodes[n.slot()].as_mut().expect("use of a freed MtrNode")
    }
}

/// Writes the C representation of a possibly-NULL node pointer value.
#[inline]
fn ptr_val(n: Option<MtrNode>) -> u32 {
    n.map_or(0, |n| n.id())
}

impl MtrArena {
    /// Creates an empty arena.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of live nodes in the arena.
    pub fn live_nodes(&self) -> usize {
        self.nodes.len() - self.free.len()
    }

    /// Whether `node` refers to a live node of this arena.
    pub fn is_live(&self, node: MtrNode) -> bool {
        self.nodes.get(node.slot()).is_some_and(|n| n.is_some())
    }

    /// Allocates a new tree node with `flags`, `low`, `size` and `index` set
    /// to 0 (C leaves the pointer fields uninitialised; here they are NULL).
    #[doc(alias = "Mtr_AllocNode")]
    pub fn alloc_node(&mut self) -> MtrNode {
        let data = MtrNodeData::default();
        let slot = match self.free.pop() {
            Some(s) => {
                self.nodes[s as usize] = Some(data);
                s
            }
            None => {
                self.nodes.push(Some(data));
                (self.nodes.len() - 1) as u32
            }
        };
        MtrNode(NonZeroU32::new(slot + 1).expect("arena index fits in u32"))
    }

    /// Deallocates a tree node.
    #[doc(alias = "Mtr_DeallocNode")]
    pub fn dealloc_node(&mut self, node: MtrNode) {
        let slot = node.slot();
        assert!(self.nodes[slot].is_some(), "double free of an MtrNode");
        self.nodes[slot] = None;
        self.free.push(slot as u32);
    }

    /// Initializes a tree with one node.
    #[doc(alias = "Mtr_InitTree")]
    pub fn init_tree(&mut self) -> MtrNode {
        self.alloc_node()
    }

    /// Disposes of the tree rooted at `node`, including the younger siblings
    /// of `node` (as C does). Children of terminal nodes are not freed.
    #[doc(alias = "Mtr_FreeTree")]
    pub fn free_tree(&mut self, node: Option<MtrNode>) {
        let Some(node) = node else { return };
        if !self[node].test(MTR_TERMINAL) {
            let child = self[node].child;
            self.free_tree(child);
        }
        let younger = self[node].younger;
        self.free_tree(younger);
        self.dealloc_node(node);
    }

    /// Makes a copy of the tree rooted at `node` (with its younger siblings).
    /// If `expansion` is greater than 1, `low`, `size` and `index` are
    /// multiplied by it. Returns `None` if `node` is `None` or `expansion < 1`.
    #[doc(alias = "Mtr_CopyTree")]
    pub fn copy_tree(&mut self, node: Option<MtrNode>, expansion: i32) -> Option<MtrNode> {
        self.copy_tree_aux(None, node, expansion)
    }

    /// Like [`copy_tree`](Self::copy_tree), but copies a tree of another
    /// arena into this one.
    pub fn copy_tree_from(
        &mut self,
        src: &MtrArena,
        node: Option<MtrNode>,
        expansion: i32,
    ) -> Option<MtrNode> {
        self.copy_tree_aux(Some(src), node, expansion)
    }

    /// Body of `Mtr_CopyTree`; `src == None` means this arena.
    fn copy_tree_aux(
        &mut self,
        src: Option<&MtrArena>,
        node: Option<MtrNode>,
        expansion: i32,
    ) -> Option<MtrNode> {
        let node = node?;
        if expansion < 1 {
            return None;
        }
        let data = match src {
            Some(s) => s[node],
            None => self[node],
        };
        let copy = self.alloc_node();
        if data.child.is_some() {
            let c = self.copy_tree_aux(src, data.child, expansion);
            self[copy].child = c;
        }
        if data.younger.is_some() {
            let y = self.copy_tree_aux(src, data.younger, expansion);
            self[copy].younger = y;
        }
        let e = expansion as MtrHalfWord;
        {
            let c = &mut self[copy];
            c.flags = data.flags;
            c.low = data.low.wrapping_mul(e);
            c.size = data.size.wrapping_mul(e);
            c.index = data.index.wrapping_mul(e);
        }
        if let Some(y) = self[copy].younger {
            self[y].elder = Some(copy);
        }
        let mut auxnode = self[copy].child;
        while let Some(a) = auxnode {
            self[a].parent = Some(copy);
            auxnode = self[a].younger;
        }
        Some(copy)
    }

    /// Makes `child` the first child of `parent`.
    #[doc(alias = "Mtr_MakeFirstChild")]
    pub fn make_first_child(&mut self, parent: MtrNode, child: MtrNode) {
        let old_first = self[parent].child;
        {
            let c = &mut self[child];
            c.parent = Some(parent);
            c.younger = old_first;
            c.elder = None;
        }
        if let Some(f) = old_first {
            debug_assert!(self[f].elder.is_none());
            self[f].elder = Some(child);
        }
        self[parent].child = Some(child);
    }

    /// Makes `child` the last child of `parent`.
    #[doc(alias = "Mtr_MakeLastChild")]
    pub fn make_last_child(&mut self, parent: MtrNode, child: MtrNode) {
        self[child].younger = None;
        match self[parent].child {
            None => {
                self[parent].child = Some(child);
                self[child].elder = None;
            }
            Some(mut node) => {
                while let Some(y) = self[node].younger {
                    node = y;
                }
                self[node].younger = Some(child);
                self[child].elder = Some(node);
            }
        }
        self[child].parent = Some(parent);
    }

    /// Creates a new node and makes it the first child of `parent`.
    #[doc(alias = "Mtr_CreateFirstChild")]
    pub fn create_first_child(&mut self, parent: MtrNode) -> MtrNode {
        let child = self.alloc_node();
        self[child].child = None;
        self.make_first_child(parent, child);
        child
    }

    /// Creates a new node and makes it the last child of `parent`.
    #[doc(alias = "Mtr_CreateLastChild")]
    pub fn create_last_child(&mut self, parent: MtrNode) -> MtrNode {
        let child = self.alloc_node();
        self[child].child = None;
        self.make_last_child(parent, child);
        child
    }

    /// Makes `second` the next sibling of `first`; `second` becomes a child
    /// of the parent of `first`.
    #[doc(alias = "Mtr_MakeNextSibling")]
    pub fn make_next_sibling(&mut self, first: MtrNode, second: MtrNode) {
        let (fparent, fyounger) = (self[first].parent, self[first].younger);
        {
            let s = &mut self[second];
            s.parent = fparent;
            s.elder = Some(first);
            s.younger = fyounger;
        }
        if let Some(y) = fyounger {
            self[y].elder = Some(second);
        }
        self[first].younger = Some(second);
    }

    /// Prints a tree, one node per line (C prints to `stdout`). Node handles
    /// are printed where C prints pointer values.
    #[doc(alias = "Mtr_PrintTree")]
    pub fn print_tree(&self, node: Option<MtrNode>, fp: &mut dyn Write) -> io::Result<()> {
        let Some(node) = node else { return Ok(()) };
        let n = &self[node];
        writeln!(
            fp,
            "N=0x{:<8x} C=0x{:<8x} Y=0x{:<8x} E=0x{:<8x} P=0x{:<8x} F={:x} L={} S={}",
            node.id(),
            ptr_val(n.child),
            ptr_val(n.younger),
            ptr_val(n.elder),
            ptr_val(n.parent),
            n.flags,
            n.low,
            n.size
        )?;
        if !n.test(MTR_TERMINAL) {
            self.print_tree(n.child, fp)?;
        }
        self.print_tree(n.younger, fp)
    }
}
