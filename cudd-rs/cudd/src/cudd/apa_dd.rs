//! Binds the generic APA minterm functions of [`super::apa`] (P0-support) to
//! [`DdManager`]: `impl ApaDdView for DdManager` and thin `DdManager::apa_*`
//! wrappers with the C argument order (minus the manager).

use std::collections::HashSet;
use std::io::Write;

use super::apa::{self, ApaDdView, DdApaNumber};
use super::cudd_int::{DdManager, DdNode, CUDD_CONST_INDEX};

impl ApaDdView for DdManager {
    type Node = DdNode;

    fn regular(&self, n: DdNode) -> DdNode {
        n.regular()
    }
    fn is_complement(&self, n: DdNode) -> bool {
        n.is_complement()
    }
    fn not(&self, n: DdNode) -> DdNode {
        n.not()
    }
    fn is_constant(&self, n: DdNode) -> bool {
        self.nodes[n.idx()].index == CUDD_CONST_INDEX
    }
    fn then_child(&self, n: DdNode) -> DdNode {
        self.nodes[n.idx()].t
    }
    fn else_child(&self, n: DdNode) -> DdNode {
        self.nodes[n.idx()].e
    }
    fn ref_count(&self, n: DdNode) -> u32 {
        self.nodes[n.idx()].ref_
    }
    fn background(&self) -> DdNode {
        self.background
    }
    fn one(&self) -> DdNode {
        self.one
    }
    /// `Cudd_DagSize` without the visited-flag trick (the trait takes
    /// `&self`); counts the same set of nodes.
    fn dag_size(&self, n: DdNode) -> i32 {
        let mut seen: HashSet<DdNode> = HashSet::new();
        let mut stack = vec![n.regular()];
        while let Some(f) = stack.pop() {
            if !seen.insert(f) {
                continue;
            }
            let nd = &self.nodes[f.idx()];
            if nd.index != CUDD_CONST_INDEX {
                stack.push(nd.t);
                stack.push(nd.e.regular());
            }
        }
        seen.len() as i32
    }
}

impl DdManager {
    /// Port of `Cudd_ApaCountMinterm` (wrapper around
    /// [`apa::apa_count_minterm`]). Returns the count and its number of
    /// digits, or `None` where C returns NULL.
    pub fn apa_count_minterm(&self, node: DdNode, nvars: i32) -> Option<(DdApaNumber, i32)> {
        apa::apa_count_minterm(self, node, nvars)
    }

    /// Port of `Cudd_ApaPrintMinterm(fp, dd, node, nvars)`.
    pub fn apa_print_minterm(&self, fp: &mut dyn Write, node: DdNode, nvars: i32) -> i32 {
        apa::apa_print_minterm(fp, self, node, nvars)
    }

    /// Port of `Cudd_ApaPrintMintermExp(fp, dd, node, nvars, precision)`.
    pub fn apa_print_minterm_exp(&self, fp: &mut dyn Write, node: DdNode, nvars: i32, precision: i32) -> i32 {
        apa::apa_print_minterm_exp(fp, self, node, nvars, precision)
    }

    /// Port of `Cudd_ApaPrintDensity(fp, dd, node, nvars)`.
    pub fn apa_print_density(&self, fp: &mut dyn Write, node: DdNode, nvars: i32) -> i32 {
        apa::apa_print_density(fp, self, node, nvars)
    }
}
