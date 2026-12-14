//! Port of `mtr/mtrGroup.c`: group trees.
//!
//! C does unsigned (`unsigned int`) arithmetic on the `low`/`size` fields;
//! the same wrapping arithmetic is used here.

use std::io::{self, Read, Write};

use super::{
    MtrArena, MtrHalfWord, MtrNode, MTR_DEFAULT, MTR_FIXED, MTR_MAXHIGH, MTR_NEWNODE, MTR_SOFT,
    MTR_TERMINAL,
};

impl MtrArena {
    /// Allocates a new tree with one node, whose `low` and `size` fields are
    /// `lower` and `size`.
    #[doc(alias = "Mtr_InitGroupTree")]
    pub fn init_group_tree(&mut self, lower: i32, size: i32) -> MtrNode {
        let root = self.init_tree();
        let r = &mut self[root];
        r.flags = MTR_DEFAULT;
        r.low = lower as MtrHalfWord;
        r.size = size as MtrHalfWord;
        root
    }

    /// Allocates a group node with the given fields (the repeated
    /// initialisation block of `Mtr_MakeGroup`).
    #[allow(clippy::too_many_arguments)]
    fn new_group_node(
        &mut self,
        low: u32,
        size: u32,
        flags: u32,
        parent: MtrNode,
        elder: Option<MtrNode>,
        younger: Option<MtrNode>,
        child: Option<MtrNode>,
    ) -> MtrNode {
        let newn = self.alloc_node();
        let n = &mut self[newn];
        n.low = low;
        n.size = size;
        n.flags = flags;
        n.parent = Some(parent);
        n.elder = elder;
        n.younger = younger;
        n.child = child;
        newn
    }

    /// Makes a new group with `size` leaves starting at `low`. If the new
    /// group intersects an existing group, it must either contain it or be
    /// contained by it. Returns the root of the new group (or of the existing
    /// group if it already exists), or `None` for an invalid request.
    #[doc(alias = "Mtr_MakeGroup")]
    pub fn make_group(&mut self, root: MtrNode, low: u32, size: u32, flags: u32) -> Option<MtrNode> {
        // Sanity check.
        if size == 0 {
            return None;
        }
        let high = low.wrapping_add(size);
        // Check whether current group includes new group.
        {
            let r = &self[root];
            if low < r.low || high > r.low.wrapping_add(r.size) {
                return None;
            }
        }
        // Root has no children: create a new group.
        if self[root].child.is_none() {
            let newn = self.new_group_node(low, size, flags, root, None, None, None);
            self[root].child = Some(newn);
            return Some(newn);
        }
        // Root has children: find all children of root that are included in
        // the new group.
        let mut previous: Option<MtrNode> = None;
        let mut first = self[root].child; // guaranteed to be non-NULL
        while let Some(f) = first {
            if low >= self[f].low.wrapping_add(self[f].size) {
                previous = first;
                first = self[f].younger;
            } else {
                break;
            }
        }
        let Some(first) = first else {
            // Append a new child at the end of the list; previous points to
            // the last child of root.
            let newn = self.new_group_node(low, size, flags, root, previous, None, None);
            let p = previous.expect("root has children");
            self[p].younger = Some(newn);
            return Some(newn);
        };
        // Here low < first->low + first->size.
        let (flow, fsize) = (self[first].low, self[first].size);
        let fhigh = flow.wrapping_add(fsize);
        if low >= flow && high <= fhigh {
            // The new group is contained in the group of first.
            return self.make_group(first, low, size, flags);
        } else if high <= flow {
            // The new group is entirely contained in the gap between previous
            // and first.
            let newn = self.new_group_node(low, size, flags, root, previous, Some(first), None);
            self[first].elder = Some(newn);
            match previous {
                Some(p) => self[p].younger = Some(newn),
                None => self[root].child = Some(newn),
            }
            return Some(newn);
        } else if low < flow && high < fhigh {
            // Trying to cut an existing group: not allowed.
            return None;
        } else if low > flow {
            // Neither contained in first nor containing it.
            return None;
        }
        // First holds the first child contained in the new group. Here
        // low <= first->low and low + size >= first->low + first->size.
        let mut last = first;
        while let Some(y) = self[last].younger {
            if self[y].low.wrapping_add(self[y].size) <= high {
                last = y;
            } else {
                break;
            }
        }
        // (C has an unreachable `if (last == NULL)` branch here: `last`
        // starts at `first`, which is not NULL.)

        // Here low + size <= last->low + last->size.
        {
            let l = &self[last];
            if high.wrapping_sub(1) >= l.low && high < l.low.wrapping_add(l.size) {
                // Trying to cut an existing group: not allowed.
                return None;
            }
        }
        // Make all children of root between first and last children of the
        // new node.
        let last_younger = self[last].younger;
        let newn = self.new_group_node(low, size, flags, root, previous, last_younger, Some(first));
        match previous {
            None => self[root].child = Some(newn),
            Some(p) => self[p].younger = Some(newn),
        }
        if let Some(y) = last_younger {
            self[y].elder = Some(newn);
        }
        self[last].younger = None;
        self[first].elder = None;
        let mut node = Some(first);
        while let Some(n) = node {
            self[n].parent = Some(newn);
            node = self[n].younger;
        }
        Some(newn)
    }

    /// Merges the children of `group` with the children of its parent and
    /// disposes of `group`. Returns the parent, or `None` if `group` is the
    /// root, terminal, or has no children.
    #[doc(alias = "Mtr_DissolveGroup")]
    pub fn dissolve_group(&mut self, group: MtrNode) -> Option<MtrNode> {
        let parent = self[group].parent?;
        if self[group].test(MTR_TERMINAL) || self[group].child.is_none() {
            return None;
        }
        let gchild = self[group].child.expect("checked above");
        // Make all children of group children of its parent, and make last
        // point to the last child of group.
        let mut last = gchild;
        while let Some(y) = self[last].younger {
            self[last].parent = Some(parent);
            last = y;
        }
        self[last].parent = Some(parent);

        let (gyounger, gelder) = (self[group].younger, self[group].elder);
        self[last].younger = gyounger;
        if let Some(y) = gyounger {
            self[y].elder = Some(last);
        }
        self[gchild].elder = gelder;
        if self[parent].child == Some(group) {
            self[parent].child = Some(gchild);
        } else {
            let e = gelder.expect("non-first child has an elder sibling");
            self[e].younger = Some(gchild);
        }
        self.dealloc_node(group);
        Some(parent)
    }

    /// Finds the group with `size` leaves starting at `low`, if it exists.
    ///
    /// Deviation: when the sought range falls after the last child of a
    /// node, C walks off the end of the sibling list (NULL dereference);
    /// here `None` is returned.
    #[doc(alias = "Mtr_FindGroup")]
    pub fn find_group(&self, root: MtrNode, low: u32, size: u32) -> Option<MtrNode> {
        // Sanity check.
        if size < 1 {
            return None;
        }
        let high = low.wrapping_add(size);
        let r = &self[root];
        if low < r.low || high > r.low.wrapping_add(r.size) {
            return None;
        }
        if r.size == size && r.low == low {
            return Some(root);
        }
        let mut node = r.child?;
        while low >= self[node].low.wrapping_add(self[node].size) {
            node = self[node].younger?;
        }
        if high <= self[node].low.wrapping_add(self[node].size) {
            // The group is contained in the group of node.
            self.find_group(node, low, size)
        } else {
            None
        }
    }

    /// Swaps two adjacent children of a tree node (`first` may be the younger
    /// sibling of `second`) and adjusts the `low` fields of the two nodes and
    /// their descendants. Returns 1 on success, 0 otherwise.
    #[doc(alias = "Mtr_SwapGroups")]
    pub fn swap_groups(&mut self, first: MtrNode, second: MtrNode) -> i32 {
        let (first, second) = if self[second].younger == Some(first) {
            // make first first
            (second, first)
        } else if self[first].younger != Some(second) {
            // non-adjacent
            return 0;
        } else {
            (first, second)
        };
        let size_first = self[first].size as i32;
        let size_second = self[second].size as i32;

        // Swap the two nodes.
        let parent = self[first].parent;
        let Some(parent) = parent else { return 0 };
        if self[second].parent != Some(parent) {
            return 0;
        }
        if self[parent].child == Some(first) {
            self[parent].child = Some(second);
        } else {
            let e = self[first].elder.expect("first->elder != NULL");
            self[e].younger = Some(second);
        }
        if let Some(y) = self[second].younger {
            self[y].elder = Some(first);
        }
        self[first].younger = self[second].younger;
        self[second].elder = self[first].elder;
        self[first].elder = Some(second);
        self[second].younger = Some(first);

        // Adjust the high and low fields.
        if self.mtr_shift_hl(first, size_second) == 0 {
            return 0;
        }
        if self.mtr_shift_hl(second, size_first.wrapping_neg()) == 0 {
            return 0;
        }
        1
    }

    /// Fixes the variable tree at the end of tree sifting: sets the `low` of
    /// `treenode`, its younger siblings and all their descendants to
    /// `permutation[index]` and sorts each sibling list by `low` (insertion
    /// sort).
    #[doc(alias = "Mtr_ReorderGroups")]
    pub fn reorder_groups(&mut self, treenode: MtrNode, permutation: &[i32]) {
        // Initialize sorted list to first element.
        let mut sorted = treenode;
        let idx = self[sorted].index as usize;
        self[sorted].low = permutation[idx] as MtrHalfWord;
        if let Some(c) = self[sorted].child {
            self.reorder_groups(c, permutation);
        }

        let mut auxnode = self[treenode].younger;
        while let Some(aux) = auxnode {
            let moving = aux;
            let idx = self[aux].index as usize;
            self[aux].low = permutation[idx] as MtrHalfWord;
            if let Some(c) = self[aux].child {
                self.reorder_groups(c, permutation);
            }
            let mut rightplace = self[aux].elder;
            // Find insertion point.
            while let Some(rp) = rightplace {
                if self[aux].low < self[rp].low {
                    rightplace = self[rp].elder;
                } else {
                    break;
                }
            }
            auxnode = self[aux].younger;
            let moving_elder = self[moving].elder.expect("moving node has an elder");
            match auxnode {
                Some(a) => {
                    self[a].elder = Some(moving_elder);
                    self[moving_elder].younger = Some(a);
                }
                None => self[moving_elder].younger = None,
            }
            match rightplace {
                None => {
                    // Move to head of sorted list.
                    self[sorted].elder = Some(moving);
                    self[moving].elder = None;
                    self[moving].younger = Some(sorted);
                    sorted = moving;
                }
                Some(rp) => {
                    // Splice.
                    let rp_younger = self[rp].younger;
                    self[moving].elder = Some(rp);
                    self[moving].younger = rp_younger;
                    if let Some(y) = rp_younger {
                        self[y].elder = Some(moving);
                    }
                    self[rp].younger = Some(moving);
                }
            }
        }
        // Fix parent.
        if let Some(p) = self[sorted].parent {
            self[p].child = Some(sorted);
        }
    }

    /// Prints the groups as a parenthesized list (C prints to `stdout`).
    /// After each group, its flags are printed after a `|`: `F` (fixed),
    /// `N` (new node), `S` (soft). If `silent` is non-zero, only the syntax
    /// of the tree is checked.
    #[doc(alias = "Mtr_PrintGroups")]
    pub fn print_groups(&self, root: MtrNode, silent: i32, fp: &mut dyn Write) -> io::Result<()> {
        let r = &self[root];
        debug_assert!(r.younger.is_none_or(|y| self[y].elder == Some(root)));
        debug_assert!(r.elder.is_none_or(|e| self[e].younger == Some(root)));
        let silent = silent != 0;
        if !silent {
            write!(fp, "({}", r.low)?;
        }
        if r.test(MTR_TERMINAL) || r.child.is_none() {
            if !silent {
                write!(fp, ",")?;
            }
        } else {
            let mut node = r.child;
            while let Some(n) = node {
                debug_assert!(
                    self[n].low >= r.low
                        && (self[n].low.wrapping_add(self[n].size) as i32)
                            <= (r.low.wrapping_add(r.size) as i32)
                );
                debug_assert!(self[n].parent == Some(root));
                self.print_groups(n, silent as i32, fp)?;
                node = self[n].younger;
            }
        }
        if !silent {
            write!(fp, "{}", r.low.wrapping_add(r.size).wrapping_sub(1))?;
            if r.flags != MTR_DEFAULT {
                write!(fp, "|")?;
                if r.test(MTR_FIXED) {
                    write!(fp, "F")?;
                }
                if r.test(MTR_NEWNODE) {
                    write!(fp, "N")?;
                }
                if r.test(MTR_SOFT) {
                    write!(fp, "S")?;
                }
            }
            write!(fp, ")")?;
            if r.parent.is_none() {
                writeln!(fp)?;
            }
        }
        debug_assert!(r.flags & !(MTR_TERMINAL | MTR_SOFT | MTR_FIXED | MTR_NEWNODE) == 0);
        Ok(())
    }

    /// Prints the variable order as a parenthesized list, using `invperm` to
    /// map levels to variable indices. Returns 1 if successful, 0 otherwise.
    ///
    /// Deviation (C undefined behaviour, C_DEFECTS CD-072): a group may
    /// cover levels past the end of `invperm` (groups made before their
    /// variables, or a root whose `low` was moved by `bddFixTree` /
    /// `zddFixTree` after realignment); C then reads `invperm` out of bounds
    /// and prints garbage. The port prints the level itself for such levels
    /// (the "position == index" convention of `Cudd_MakeTreeNode` for
    /// variables that do not exist yet) instead of panicking. Levels inside
    /// `invperm` print as in C.
    #[doc(alias = "Mtr_PrintGroupedOrder")]
    pub fn print_grouped_order(&self, root: MtrNode, invperm: &[i32], fp: &mut dyn Write) -> i32 {
        match self.print_grouped_order_aux(root, invperm, fp) {
            Ok(r) => r,
            Err(_) => 0,
        }
    }

    fn print_grouped_order_aux(
        &self,
        root: MtrNode,
        invperm: &[i32],
        fp: &mut dyn Write,
    ) -> io::Result<i32> {
        let r = &self[root];
        debug_assert!(r.younger.is_none_or(|y| self[y].elder == Some(root)));
        debug_assert!(r.elder.is_none_or(|e| self[e].younger == Some(root)));
        let top = r.low.wrapping_add(r.size); // root->low + root->size
        write!(fp, "(")?;
        let mut level: MtrHalfWord = r.low;
        let mut child = r.child;
        while let Some(c) = child {
            let cd = &self[c];
            debug_assert!(cd.low >= r.low && cd.low.wrapping_add(cd.size) <= top);
            debug_assert!(cd.parent == Some(root));
            while level < cd.low {
                write!(
                    fp,
                    "{}{}",
                    invperm.get(level as usize).copied().unwrap_or(level as i32),
                    if level < top.wrapping_sub(1) { "," } else { "" }
                )?;
                level += 1;
            }
            if self.print_grouped_order_aux(c, invperm, fp)? == 0 {
                return Ok(0);
            }
            level = level.wrapping_add(cd.size);
            if level < top.wrapping_sub(1) {
                write!(fp, ",")?;
            }
            child = cd.younger;
        }
        while level < top {
            write!(
                fp,
                "{}{}",
                invperm.get(level as usize).copied().unwrap_or(level as i32),
                if level < top.wrapping_sub(1) { "," } else { "" }
            )?;
            level += 1;
        }
        if r.flags != MTR_DEFAULT {
            write!(fp, "|")?;
            if r.test(MTR_FIXED) {
                write!(fp, "F")?;
            }
            if r.test(MTR_NEWNODE) {
                write!(fp, "N")?;
            }
            if r.test(MTR_SOFT) {
                write!(fp, "S")?;
            }
        }
        write!(fp, ")")?;
        if r.parent.is_none() {
            writeln!(fp)?;
        }
        debug_assert!(r.flags & !(MTR_SOFT | MTR_FIXED | MTR_NEWNODE) == 0);
        Ok(1)
    }

    /// Reads groups from `fp` and creates a group tree with `nleaves`
    /// leaves. Each group is given by three whitespace-separated fields,
    /// `low size flags`, where flags is a string of `D` (default), `F`
    /// (fixed), `N` (new node), `S` (soft), `T` (terminal). Returns the root
    /// of the tree, or `None` on errors (C reads with `fscanf("%d %d %s")`;
    /// the same token rules are applied here).
    ///
    /// On an unknown flag character C returns NULL without freeing the
    /// partial tree; here the partial tree is freed.
    #[doc(alias = "Mtr_ReadGroups")]
    pub fn read_groups(&mut self, fp: &mut dyn Read, nleaves: i32) -> Option<MtrNode> {
        let root = self.init_group_tree(0, nleaves);
        let mut input = Vec::new();
        if fp.read_to_end(&mut input).is_err() {
            self.free_tree(Some(root));
            return None;
        }
        let mut sc = Scanner { buf: &input, pos: 0 };
        loop {
            // Read a triple and check for consistency.
            let (low, size, attrib) = match sc.scan_triple() {
                ScanResult::Eof => break,
                ScanResult::Short => {
                    self.free_tree(Some(root));
                    return None;
                }
                ScanResult::Triple(l, s, a) => (l, s, a),
            };
            if low < 0 || low.wrapping_add(size) > nleaves || size < 1 {
                self.free_tree(Some(root));
                return None;
            }
            // C's string ends at its first NUL (`strlen`, `*c != 0`).
            let attrib = match attrib.iter().position(|&b| b == 0) {
                Some(k) => &attrib[..k],
                None => attrib,
            };
            if attrib.len() > 8 * std::mem::size_of::<MtrHalfWord>() {
                // Not enough bits in the flags word to store these many
                // attributes.
                self.free_tree(Some(root));
                return None;
            }
            // Parse the flag string.
            let mut flags = MTR_DEFAULT;
            for &c in attrib {
                match c {
                    b'D' => {}
                    b'F' => flags |= MTR_FIXED,
                    b'N' => flags |= MTR_NEWNODE,
                    b'S' => flags |= MTR_SOFT,
                    b'T' => flags |= MTR_TERMINAL,
                    _ => {
                        self.free_tree(Some(root));
                        return None;
                    }
                }
            }
            let node = self.make_group(root, low as MtrHalfWord, size as MtrHalfWord, flags);
            if node.is_none() {
                self.free_tree(Some(root));
                return None;
            }
        }
        Some(root)
    }

    /// Adjusts the `low` fields of a node and its descendants by `shift`.
    /// Returns 1 on success, 0 if an out-of-bounds value would result.
    #[doc(alias = "mtrShiftHL")]
    fn mtr_shift_hl(&mut self, node: MtrNode, shift: i32) -> i32 {
        let low = (self[node].low as i32).wrapping_add(shift);
        if low < 0
            || low.wrapping_add(self[node].size.wrapping_sub(1) as i32) > MTR_MAXHIGH as i32
        {
            return 0;
        }
        self[node].low = low as MtrHalfWord;
        if !self[node].test(MTR_TERMINAL) {
            if let Some(first) = self[node].child {
                let mut auxnode = Some(first);
                while let Some(a) = auxnode {
                    if self.mtr_shift_hl(a, shift) == 0 {
                        return 0;
                    }
                    auxnode = self[a].younger;
                }
            }
        }
        1
    }
}

/// Outcome of one `fscanf(fp, "%d %d %s", ...)` call.
enum ScanResult<'a> {
    /// `EOF`: end of input before the first conversion.
    Eof,
    /// Fewer than three conversions (matching failure or early end).
    Short,
    /// Three successful conversions.
    Triple(i32, i32, &'a [u8]),
}

/// C `isspace` in the "C" locale (`fscanf` separators): unlike
/// `u8::is_ascii_whitespace`, it includes `'\v'`.
fn c_isspace(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// Minimal `fscanf` for the `"%d %d %s"` format.
struct Scanner<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Scanner<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.buf.len() && c_isspace(self.buf[self.pos]) {
            self.pos += 1;
        }
    }

    /// `%d`: `None` on end of input (`Err(true)`) or matching failure
    /// (`Err(false)`).
    fn scan_int(&mut self) -> Result<i32, bool> {
        self.skip_ws();
        if self.pos >= self.buf.len() {
            return Err(true);
        }
        let start = self.pos;
        let mut p = self.pos;
        if p < self.buf.len() && (self.buf[p] == b'+' || self.buf[p] == b'-') {
            p += 1;
        }
        let digits_start = p;
        while p < self.buf.len() && self.buf[p].is_ascii_digit() {
            p += 1;
        }
        if p == digits_start {
            return Err(false);
        }
        self.pos = p;
        let s = std::str::from_utf8(&self.buf[start..p]).expect("ASCII digits");
        // strtol saturates on overflow; scanf then stores the low bits.
        let v: i64 = s.parse().unwrap_or(if s.starts_with('-') { i64::MIN } else { i64::MAX });
        Ok(v as i32)
    }

    /// `%s`
    fn scan_str(&mut self) -> Result<&'a [u8], bool> {
        self.skip_ws();
        if self.pos >= self.buf.len() {
            return Err(true);
        }
        let start = self.pos;
        while self.pos < self.buf.len() && !c_isspace(self.buf[self.pos]) {
            self.pos += 1;
        }
        Ok(&self.buf[start..self.pos])
    }

    fn scan_triple(&mut self) -> ScanResult<'a> {
        let low = match self.scan_int() {
            Ok(v) => v,
            Err(true) => return ScanResult::Eof,
            Err(false) => return ScanResult::Short,
        };
        let Ok(size) = self.scan_int() else {
            return ScanResult::Short;
        };
        let Ok(attrib) = self.scan_str() else {
            return ScanResult::Short;
        };
        ScanResult::Triple(low, size, attrib)
    }
}
