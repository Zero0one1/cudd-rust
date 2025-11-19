//! Iterator operations for BDD/ADD/ZDD.
//!
//! This module provides iteration over cubes, prime implicants, and nodes.

use super::manager::DdManager;
use super::node::NodeRef;
use crate::error::Result;

/// Cube encoding for iteration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CubeValue {
    /// Variable is false (0)
    False = 0,
    /// Variable is true (1)
    True = 1,
    /// Variable is don't care (2)
    DontCare = 2,
}

impl From<u8> for CubeValue {
    fn from(v: u8) -> Self {
        match v {
            0 => CubeValue::False,
            1 => CubeValue::True,
            _ => CubeValue::DontCare,
        }
    }
}

impl From<CubeValue> for u8 {
    fn from(v: CubeValue) -> Self {
        v as u8
    }
}

/// State for cube generation.
///
/// This maintains the state needed to iterate through all satisfying
/// assignments (cubes) of a BDD or ADD.
///
/// For most use cases, prefer using `cube_iterator()` which provides
/// a more idiomatic Rust iterator interface.
pub struct CubeGen {
    /// Stack of nodes for DFS traversal
    stack: Vec<NodeRef>,
    /// Current cube values (0=false, 1=true, 2=don't care)
    cube: Vec<u8>,
    /// Finished flag
    finished: bool,
    /// The ADD/BDD value for the current cube (always 1.0 for BDDs)
    value: f64,
}

impl CubeGen {
    /// Create a new cube generator.
    pub(crate) fn new(nvars: usize) -> Self {
        Self {
            stack: Vec::with_capacity(nvars + 1),
            cube: vec![CubeValue::DontCare as u8; nvars],
            finished: false,
            value: 0.0,
        }
    }

    /// Check if iteration is finished.
    pub(crate) fn is_finished(&self) -> bool {
        self.finished
    }

    /// Get the current cube.
    pub(crate) fn cube(&self) -> &[u8] {
        &self.cube
    }

    /// Get the current value.
    pub(crate) fn value(&self) -> f64 {
        self.value
    }
}

impl DdManager {
    /// Start iteration over cubes (satisfying assignments).
    ///
    /// This finds the first cube in the onset of the BDD/ADD. For BDDs,
    /// the value is always 1.0. For ADDs, it's the value at that cube.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD or ADD to iterate over
    /// * `gen` - The generator state to initialize
    ///
    /// # Returns
    ///
    /// `Ok(true)` if a cube was found, `Ok(false)` if the function is zero
    ///
    /// # Example
    ///
    /// ```
    /// # use cudd::cudd::manager::DdManager;
    /// # use cudd::cudd::iter::CubeGen;
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    /// let f = mgr.bdd_and(x, y).unwrap();
    ///
    /// let mut gen = CubeGen::new(mgr.num_vars());
    /// if mgr.first_cube(f, &mut gen).unwrap() {
    ///     // Found first cube: [1, 1]
    ///     assert_eq!(gen.cube()[0], 1);
    ///     assert_eq!(gen.cube()[1], 1);
    /// }
    /// ```
    pub fn first_cube(&mut self, f: NodeRef, gen: &mut CubeGen) -> Result<bool> {
        let nvars = self.num_vars();
        let zero = self.zero();
        let one = self.one();

        // Check if f is the zero function
        if f == zero || f == one.complement() {
            gen.finished = true;
            return Ok(false);
        }

        // Initialize the generator
        gen.stack.clear();
        gen.cube.clear();
        gen.cube.resize(nvars, CubeValue::DontCare as u8);
        gen.finished = false;
        gen.value = 0.0;

        // Start DFS from root
        gen.stack.push(f);

        // Find the first cube
        self.find_next_cube(gen)
    }

    /// Continue to the next cube.
    ///
    /// This advances the iteration to the next satisfying assignment.
    ///
    /// # Arguments
    ///
    /// * `gen` - The generator state from the previous call
    ///
    /// # Returns
    ///
    /// `Ok(true)` if another cube was found, `Ok(false)` if iteration is complete
    ///
    /// # Example
    ///
    /// ```
    /// # use cudd::cudd::manager::DdManager;
    /// # use cudd::cudd::iter::CubeGen;
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    /// let f = mgr.bdd_or(x, y).unwrap();
    ///
    /// let mut gen = CubeGen::new(mgr.num_vars());
    /// mgr.first_cube(f, &mut gen).unwrap();
    ///
    /// // Iterate through remaining cubes
    /// while mgr.next_cube(&mut gen).unwrap() {
    ///     println!("Cube: {:?}", gen.cube());
    /// }
    /// ```
    pub fn next_cube(&mut self, gen: &mut CubeGen) -> Result<bool> {
        if gen.finished {
            return Ok(false);
        }

        // Backtrack from the previously reached terminal node
        if !self.backtrack_cube(gen) {
            gen.finished = true;
            return Ok(false);
        }

        // Find the next cube
        self.find_next_cube(gen)
    }

    /// Internal: Find the next cube by DFS traversal.
    fn find_next_cube(&mut self, gen: &mut CubeGen) -> Result<bool> {
        let zero = self.zero();
        let one = self.one();

        loop {
            if gen.stack.is_empty() {
                gen.finished = true;
                return Ok(false);
            }

            let top = *gen.stack.last().unwrap();
            let top_node = self.node(top);

            // Check if we reached a terminal
            if top_node.is_constant() {
                // Check if it's ONE (or !ZERO for complemented edge)
                if top == one || top == zero.complement() {
                    gen.value = 1.0; // For BDDs, value is always 1.0
                    return Ok(true);
                } else {
                    // It's ZERO or background - backtrack
                    if !self.backtrack_cube(gen) {
                        gen.finished = true;
                        return Ok(false);
                    }
                    continue;
                }
            }

            // Not a constant - descend
            let var_index = top_node.index() as usize;

            // Take the ELSE branch first (set to 0)
            gen.cube[var_index] = CubeValue::False as u8;
            let else_child = self.else_child(top);
            gen.stack.push(else_child);
        }
    }

    /// Internal: Backtrack to find the next unexplored THEN branch.
    fn backtrack_cube(&mut self, gen: &mut CubeGen) -> bool {
        loop {
            if gen.stack.len() <= 1 {
                // No more nodes to explore
                return false;
            }

            let top = gen.stack.pop().unwrap();
            let prev = *gen.stack.last().unwrap();
            let prev_node = self.node(prev);

            if prev_node.is_constant() {
                continue;
            }

            let var_index = prev_node.index() as usize;
            let then_child = self.then_child(prev);

            // Check if we came from the ELSE branch
            if self.else_child(prev) == top {
                // Try the THEN branch next
                gen.cube[var_index] = CubeValue::True as u8;
                gen.stack.push(then_child);
                return true;
            } else {
                // We came from the THEN branch - reset to don't care and continue backtracking
                gen.cube[var_index] = CubeValue::DontCare as u8;
            }
        }
    }

    /// Create an iterator over cubes.
    ///
    /// This returns a Rust iterator that yields all satisfying assignments
    /// of the BDD/ADD as vectors of u8 (0=false, 1=true, 2=don't care).
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD or ADD to iterate over
    ///
    /// # Returns
    ///
    /// A `CubeIterator` that can be used with Rust's iterator combinators
    ///
    /// # Example
    ///
    /// ```
    /// # use cudd::cudd::manager::DdManager;
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    /// let f = mgr.bdd_or(x, y).unwrap();
    ///
    /// // Iterate through all cubes
    /// for cube in mgr.cube_iterator(f).unwrap() {
    ///     println!("Cube: {:?}", cube);
    /// }
    ///
    /// // Use iterator combinators
    /// let first_5: Vec<_> = mgr.cube_iterator(f).unwrap().take(5).collect();
    /// ```
    pub fn cube_iterator(&mut self, f: NodeRef) -> Result<CubeIterator<'_>> {
        Ok(CubeIterator {
            mgr: self,
            node: f,
            gen: None,
            started: false,
        })
    }
}

/// Iterator over cubes (satisfying assignments).
///
/// This iterator yields all cubes in the onset of a BDD or ADD.
/// Each cube is a Vec<u8> where:
/// - 0 = variable is false
/// - 1 = variable is true
/// - 2 = variable is don't care
pub struct CubeIterator<'a> {
    mgr: &'a mut DdManager,
    node: NodeRef,
    gen: Option<CubeGen>,
    started: bool,
}

impl<'a> Iterator for CubeIterator<'a> {
    type Item = Vec<u8>;

    fn next(&mut self) -> Option<Self::Item> {
        if !self.started {
            // First call - initialize generator
            self.started = true;
            let mut gen = CubeGen::new(self.mgr.num_vars());

            match self.mgr.first_cube(self.node, &mut gen) {
                Ok(true) => {
                    let cube = gen.cube().to_vec();
                    self.gen = Some(gen);
                    Some(cube)
                }
                Ok(false) => {
                    self.gen = None;
                    None
                }
                Err(_) => None,
            }
        } else if let Some(ref mut gen) = self.gen {
            // Subsequent calls
            match self.mgr.next_cube(gen) {
                Ok(true) => Some(gen.cube().to_vec()),
                Ok(false) => {
                    self.gen = None;
                    None
                }
                Err(_) => {
                    self.gen = None;
                    None
                }
            }
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cube_gen_basic() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let mut gen = CubeGen::new(mgr.num_vars());

        // x has one cube: [1, 2, 2, ...]
        assert!(mgr.first_cube(x, &mut gen).unwrap());
        assert_eq!(gen.cube()[0], 1);

        // No more cubes
        assert!(!mgr.next_cube(&mut gen).unwrap());
    }

    #[test]
    fn test_cube_iterator_simple() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let f = mgr.bdd_and(x, y).unwrap();

        // x AND y has one cube: [1, 1, 2, ...]
        let cubes: Vec<_> = mgr.cube_iterator(f).unwrap().collect();
        assert_eq!(cubes.len(), 1);
        assert_eq!(cubes[0][0], 1);
        assert_eq!(cubes[0][1], 1);
    }

    #[test]
    fn test_cube_iterator_or() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let f = mgr.bdd_or(x, y).unwrap();

        // x OR y has two cubes in BDD representation: [0,1], [1,*]
        // (not three minterms - BDD uses don't-care optimization)
        let cubes: Vec<_> = mgr.cube_iterator(f).unwrap().collect();
        assert_eq!(cubes.len(), 2);

        // First cube: x=0, y=1
        assert_eq!(cubes[0][0], 0);
        assert_eq!(cubes[0][1], 1);

        // Second cube: x=1, y=don't care
        assert_eq!(cubes[1][0], 1);
        assert_eq!(cubes[1][1], 2); // 2 = don't care
    }

    #[test]
    fn test_cube_iterator_zero() {
        let mut mgr = DdManager::new();
        let zero = mgr.zero();

        // ZERO has no cubes
        let cubes: Vec<_> = mgr.cube_iterator(zero).unwrap().collect();
        assert_eq!(cubes.len(), 0);
    }

    #[test]
    fn test_cube_iterator_one() {
        let mut mgr = DdManager::new();
        let one = mgr.one();

        // ONE has one cube (all don't cares)
        let cubes: Vec<_> = mgr.cube_iterator(one).unwrap().collect();
        assert_eq!(cubes.len(), 1);
    }
}
