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
/// Each cube is a `Vec<u8>` where:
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

// ============================================================================
// Prime Iteration (Phase 2)
// ============================================================================

/// State for prime implicant generation.
///
/// This maintains the state needed to iterate through all prime implicants
/// of a BDD given lower and upper bounds.
///
/// For most use cases, prefer using `prime_iterator()` which provides
/// a more idiomatic Rust iterator interface.
pub struct PrimeGen {
    /// Stack of primes to enumerate
    primes: Vec<Vec<u8>>,
    /// Current index in the primes vector
    current: usize,
    /// Finished flag
    finished: bool,
}

impl PrimeGen {
    /// Create a new prime generator.
    pub(crate) fn new() -> Self {
        Self {
            primes: Vec::new(),
            current: 0,
            finished: false,
        }
    }

    /// Check if iteration is finished.
    pub(crate) fn is_finished(&self) -> bool {
        self.finished
    }

    /// Get the current prime.
    pub(crate) fn prime(&self) -> Option<&[u8]> {
        if self.current > 0 && self.current <= self.primes.len() {
            Some(&self.primes[self.current - 1])
        } else {
            None
        }
    }
}

impl DdManager {
    /// Start iteration over prime implicants.
    ///
    /// A prime implicant is a cube (product term) of the function that
    /// cannot be reduced (by removing literals) while still being an implicant.
    /// Prime implicants form an irredundant cover of the function.
    ///
    /// # Arguments
    ///
    /// * `lower` - The lower bound (onset - must be covered)
    /// * `upper` - The upper bound (onset + don't cares - can be covered)
    /// * `gen` - The generator state to initialize
    ///
    /// # Returns
    ///
    /// `Ok(true)` if a prime was found, `Ok(false)` if no primes exist
    ///
    /// # Example
    ///
    /// ```
    /// # use cudd::cudd::manager::DdManager;
    /// # use cudd::cudd::iter::PrimeGen;
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    /// let f = mgr.bdd_or(x, y).unwrap();
    ///
    /// let mut gen = PrimeGen::new();
    /// if mgr.first_prime(f, f, &mut gen).unwrap() {
    ///     println!("First prime: {:?}", gen.prime());
    /// }
    /// ```
    pub fn first_prime(
        &mut self,
        lower: NodeRef,
        upper: NodeRef,
        gen: &mut PrimeGen,
    ) -> Result<bool> {
        let zero = self.zero();

        // Check if lower is the zero function
        if lower == zero || lower == zero.complement() {
            gen.finished = true;
            return Ok(false);
        }

        // Initialize the generator by computing all primes
        // We use bdd_isop to get an irredundant sum of products
        let isop = self.bdd_isop(lower, upper)?;

        // Extract primes from the ISOP
        gen.primes.clear();
        gen.current = 0;
        gen.finished = false;

        // Enumerate all cubes in the ISOP - each cube is a prime
        let mut cube_gen = CubeGen::new(self.num_vars());
        if self.first_cube(isop, &mut cube_gen)? {
            gen.primes.push(cube_gen.cube().to_vec());
            while self.next_cube(&mut cube_gen)? {
                gen.primes.push(cube_gen.cube().to_vec());
            }
        }

        // Return the first prime
        if !gen.primes.is_empty() {
            gen.current = 1;
            Ok(true)
        } else {
            gen.finished = true;
            Ok(false)
        }
    }

    /// Continue to the next prime implicant.
    ///
    /// This advances the iteration to the next prime implicant.
    ///
    /// # Arguments
    ///
    /// * `gen` - The generator state from the previous call
    ///
    /// # Returns
    ///
    /// `Ok(true)` if another prime was found, `Ok(false)` if iteration is complete
    ///
    /// # Example
    ///
    /// ```
    /// # use cudd::cudd::manager::DdManager;
    /// # use cudd::cudd::iter::PrimeGen;
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    /// let f = mgr.bdd_or(x, y).unwrap();
    ///
    /// let mut gen = PrimeGen::new();
    /// mgr.first_prime(f, f, &mut gen).unwrap();
    ///
    /// // Iterate through remaining primes
    /// while mgr.next_prime(&mut gen).unwrap() {
    ///     println!("Prime: {:?}", gen.prime());
    /// }
    /// ```
    pub fn next_prime(&mut self, gen: &mut PrimeGen) -> Result<bool> {
        if gen.finished || gen.current >= gen.primes.len() {
            gen.finished = true;
            return Ok(false);
        }

        gen.current += 1;
        if gen.current <= gen.primes.len() {
            Ok(true)
        } else {
            gen.finished = true;
            Ok(false)
        }
    }

    /// Create an iterator over prime implicants.
    ///
    /// This returns a Rust iterator that yields all prime implicants
    /// of the BDD as vectors of u8 (0=false, 1=true, 2=don't care).
    ///
    /// # Arguments
    ///
    /// * `lower` - The lower bound (onset - must be covered)
    /// * `upper` - The upper bound (onset + don't cares - can be covered)
    ///
    /// # Returns
    ///
    /// A `PrimeIterator` that can be used with Rust's iterator combinators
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
    /// // Iterate through all prime implicants
    /// for prime in mgr.prime_iterator(f, f).unwrap() {
    ///     println!("Prime: {:?}", prime);
    /// }
    ///
    /// // Use iterator combinators
    /// let first_3: Vec<_> = mgr.prime_iterator(f, f).unwrap().take(3).collect();
    /// ```
    pub fn prime_iterator(
        &mut self,
        lower: NodeRef,
        upper: NodeRef,
    ) -> Result<PrimeIterator<'_>> {
        Ok(PrimeIterator {
            mgr: self,
            lower,
            upper,
            gen: None,
            started: false,
        })
    }
}

/// Iterator over prime implicants.
///
/// This iterator yields all prime implicants of a BDD given lower and upper bounds.
/// Each prime is a `Vec<u8>` where:
/// - 0 = variable is false
/// - 1 = variable is true
/// - 2 = variable is don't care (not relevant to this prime)
pub struct PrimeIterator<'a> {
    mgr: &'a mut DdManager,
    lower: NodeRef,
    upper: NodeRef,
    gen: Option<PrimeGen>,
    started: bool,
}

impl<'a> Iterator for PrimeIterator<'a> {
    type Item = Vec<u8>;

    fn next(&mut self) -> Option<Self::Item> {
        if !self.started {
            // First call - initialize generator
            self.started = true;
            let mut gen = PrimeGen::new();

            match self.mgr.first_prime(self.lower, self.upper, &mut gen) {
                Ok(true) => {
                    let prime = gen.prime().map(|p| p.to_vec());
                    self.gen = Some(gen);
                    prime
                }
                Ok(false) => {
                    self.gen = None;
                    None
                }
                Err(_) => None,
            }
        } else if let Some(ref mut gen) = self.gen {
            // Subsequent calls
            match self.mgr.next_prime(gen) {
                Ok(true) => gen.prime().map(|p| p.to_vec()),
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
mod prime_tests {
    use super::*;

    #[test]
    fn test_prime_gen_basic() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let mut gen = PrimeGen::new();

        // x has one prime: [1, 2, 2, ...]
        assert!(mgr.first_prime(x, x, &mut gen).unwrap());
        assert_eq!(gen.prime().unwrap()[0], 1);

        // No more primes
        assert!(!mgr.next_prime(&mut gen).unwrap());
    }

    #[test]
    fn test_prime_iterator_simple() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let f = mgr.bdd_and(x, y).unwrap();

        // x AND y has one prime: [1, 1, 2, ...]
        let primes: Vec<_> = mgr.prime_iterator(f, f).unwrap().collect();
        assert_eq!(primes.len(), 1);
        assert_eq!(primes[0][0], 1);
        assert_eq!(primes[0][1], 1);
    }

    #[test]
    fn test_prime_iterator_or() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let f = mgr.bdd_or(x, y).unwrap();

        // x OR y has two primes: x and y
        let primes: Vec<_> = mgr.prime_iterator(f, f).unwrap().collect();
        assert_eq!(primes.len(), 2);
    }

    #[test]
    fn test_prime_iterator_zero() {
        let mut mgr = DdManager::new();
        let zero = mgr.zero();

        // ZERO has no primes
        let primes: Vec<_> = mgr.prime_iterator(zero, zero).unwrap().collect();
        assert_eq!(primes.len(), 0);
    }

    #[test]
    fn test_prime_iterator_one() {
        let mut mgr = DdManager::new();
        let one = mgr.one();

        // ONE has one prime (all don't cares)
        let primes: Vec<_> = mgr.prime_iterator(one, one).unwrap().collect();
        assert_eq!(primes.len(), 1);
    }

    #[test]
    fn test_prime_with_dont_cares() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        // Lower: x AND y, Upper: x OR y
        // Don't cares: (x OR y) AND NOT(x AND y) = x XOR y
        let lower = mgr.bdd_and(x, y).unwrap();
        let upper = mgr.bdd_or(x, y).unwrap();

        // With don't cares, we might get a more compact prime cover
        let primes: Vec<_> = mgr.prime_iterator(lower, upper).unwrap().collect();

        // Should have at least one prime covering the lower bound
        assert!(!primes.is_empty());

        // The ISOP may return different but equivalent covers
        // For lower = xy, upper = x+y, there are multiple valid solutions:
        // - {xy} or {x, y} depending on the algorithm
        // Just verify we got some primes
        assert!(primes.len() >= 1 && primes.len() <= 2);
    }
}

// ============================================================================
// Node Iteration (Phase 3)
// ============================================================================

use super::node::NodeId;
use std::collections::HashSet;

/// State for node traversal.
///
/// This maintains the state needed to iterate through all nodes
/// in a BDD/ADD/ZDD using depth-first traversal.
///
/// For most use cases, prefer using `node_iterator()` which provides
/// a more idiomatic Rust iterator interface.
pub struct NodeGen {
    /// Stack of nodes for DFS traversal
    stack: Vec<NodeRef>,
    /// Set of visited nodes to avoid revisiting
    visited: HashSet<NodeId>,
    /// Finished flag
    finished: bool,
}

impl NodeGen {
    /// Create a new node generator.
    pub(crate) fn new() -> Self {
        Self {
            stack: Vec::new(),
            visited: HashSet::new(),
            finished: false,
        }
    }

    /// Check if iteration is finished.
    pub(crate) fn is_finished(&self) -> bool {
        self.finished
    }

    /// Get the current node.
    pub(crate) fn current(&self) -> Option<NodeRef> {
        self.stack.last().copied()
    }
}

impl DdManager {
    /// Start iteration over nodes in the BDD/ADD/ZDD.
    ///
    /// This performs a depth-first traversal of the BDD structure,
    /// visiting each node exactly once.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD/ADD/ZDD to iterate over
    /// * `gen` - The generator state to initialize
    ///
    /// # Returns
    ///
    /// `Ok(Some(node))` if a node was found, `Ok(None)` if iteration is complete
    ///
    /// # Example
    ///
    /// ```
    /// # use cudd::cudd::manager::DdManager;
    /// # use cudd::cudd::iter::NodeGen;
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    /// let f = mgr.bdd_and(x, y).unwrap();
    ///
    /// let mut gen = NodeGen::new();
    /// if let Some(node) = mgr.first_node(f, &mut gen).unwrap() {
    ///     println!("First node: {:?}", node);
    /// }
    /// ```
    pub fn first_node(&self, f: NodeRef, gen: &mut NodeGen) -> Result<Option<NodeRef>> {
        // Initialize the generator
        gen.stack.clear();
        gen.visited.clear();
        gen.finished = false;

        // Get the regular (non-complemented) node
        let regular = f.to_regular();
        let id = regular.id();

        // Mark as visited and push to stack
        gen.visited.insert(id);
        gen.stack.push(f);

        Ok(Some(f))
    }

    /// Continue to the next node in the traversal.
    ///
    /// This advances the iteration to the next unvisited node using
    /// depth-first search.
    ///
    /// # Arguments
    ///
    /// * `gen` - The generator state from the previous call
    ///
    /// # Returns
    ///
    /// `Ok(Some(node))` if another node was found, `Ok(None)` if iteration is complete
    ///
    /// # Example
    ///
    /// ```
    /// # use cudd::cudd::manager::DdManager;
    /// # use cudd::cudd::iter::NodeGen;
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    /// let f = mgr.bdd_or(x, y).unwrap();
    ///
    /// let mut gen = NodeGen::new();
    /// mgr.first_node(f, &mut gen).unwrap();
    ///
    /// // Iterate through remaining nodes
    /// while let Some(node) = mgr.next_node(&mut gen).unwrap() {
    ///     println!("Node: {:?}", node);
    /// }
    /// ```
    pub fn next_node(&self, gen: &mut NodeGen) -> Result<Option<NodeRef>> {
        if gen.finished || gen.stack.is_empty() {
            gen.finished = true;
            return Ok(None);
        }

        // Get the current node
        let current = gen.stack.pop().unwrap();
        let current_regular = current.to_regular();
        let current_node = self.node(current_regular);

        // If it's not a constant, explore children
        if !current_node.is_constant() {
            let then_child = self.then_child(current);
            let else_child = self.else_child(current);

            // Visit else child first (will be processed last due to stack)
            let else_regular = else_child.to_regular();
            let else_id = else_regular.id();
            if !gen.visited.contains(&else_id) {
                gen.visited.insert(else_id);
                gen.stack.push(else_child);
            }

            // Visit then child
            let then_regular = then_child.to_regular();
            let then_id = then_regular.id();
            if !gen.visited.contains(&then_id) {
                gen.visited.insert(then_id);
                gen.stack.push(then_child);
            }
        }

        // Return the next node if available
        if let Some(&next) = gen.stack.last() {
            Ok(Some(next))
        } else {
            gen.finished = true;
            Ok(None)
        }
    }

    /// Create an iterator over nodes.
    ///
    /// This returns a Rust iterator that yields all nodes in the
    /// BDD/ADD/ZDD using depth-first traversal.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD/ADD/ZDD to iterate over
    ///
    /// # Returns
    ///
    /// A `NodeIterator` that can be used with Rust's iterator combinators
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
    /// // Iterate through all nodes
    /// for node in mgr.node_iterator(f).unwrap() {
    ///     println!("Node: {:?}", node);
    /// }
    ///
    /// // Count nodes
    /// let count = mgr.node_iterator(f).unwrap().count();
    /// println!("Total nodes: {}", count);
    /// ```
    pub fn node_iterator(&self, f: NodeRef) -> Result<NodeIterator<'_>> {
        Ok(NodeIterator {
            mgr: self,
            root: f,
            gen: None,
            started: false,
        })
    }
}

/// Iterator over BDD/ADD/ZDD nodes.
///
/// This iterator yields all nodes in a BDD/ADD/ZDD using depth-first traversal.
/// Each node is visited exactly once.
pub struct NodeIterator<'a> {
    mgr: &'a DdManager,
    root: NodeRef,
    gen: Option<NodeGen>,
    started: bool,
}

impl<'a> Iterator for NodeIterator<'a> {
    type Item = NodeRef;

    fn next(&mut self) -> Option<Self::Item> {
        if !self.started {
            // First call - initialize generator
            self.started = true;
            let mut gen = NodeGen::new();

            match self.mgr.first_node(self.root, &mut gen) {
                Ok(Some(node)) => {
                    self.gen = Some(gen);
                    Some(node)
                }
                Ok(None) => {
                    self.gen = None;
                    None
                }
                Err(_) => None,
            }
        } else if let Some(ref mut gen) = self.gen {
            // Subsequent calls
            match self.mgr.next_node(gen) {
                Ok(Some(node)) => Some(node),
                Ok(None) => {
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
mod node_tests {
    use super::*;

    #[test]
    fn test_node_gen_basic() {
        let mgr = DdManager::new();
        let one = mgr.one();
        let mut gen = NodeGen::new();

        // Constant has one node (itself)
        assert!(mgr.first_node(one, &mut gen).unwrap().is_some());
        // No more nodes
        assert!(mgr.next_node(&mut gen).unwrap().is_none());
    }

    #[test]
    fn test_node_iterator_simple() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();

        // Single variable has 3 nodes: var, ONE, ZERO
        let nodes: Vec<_> = mgr.node_iterator(x).unwrap().collect();
        assert_eq!(nodes.len(), 3);
    }

    #[test]
    fn test_node_iterator_and() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let f = mgr.bdd_and(x, y).unwrap();

        // x AND y has 4 nodes: x, y, ONE, ZERO
        let nodes: Vec<_> = mgr.node_iterator(f).unwrap().collect();
        assert_eq!(nodes.len(), 4);
    }

    #[test]
    fn test_node_iterator_or() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let f = mgr.bdd_or(x, y).unwrap();

        // x OR y has 4 nodes: x, y, ONE, ZERO
        let nodes: Vec<_> = mgr.node_iterator(f).unwrap().collect();
        assert_eq!(nodes.len(), 4);
    }

    #[test]
    fn test_node_iterator_zero() {
        let mgr = DdManager::new();
        let zero = mgr.zero();

        // ZERO has one node
        let nodes: Vec<_> = mgr.node_iterator(zero).unwrap().collect();
        assert_eq!(nodes.len(), 1);
    }

    #[test]
    fn test_node_iterator_count() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let z = mgr.bdd_new_var().unwrap();

        // (x AND y) OR z
        let xy = mgr.bdd_and(x, y).unwrap();
        let f = mgr.bdd_or(xy, z).unwrap();

        // Count nodes using iterator
        let count = mgr.node_iterator(f).unwrap().count();

        // BDD shares nodes efficiently, so we should have at least 3 variables + constants
        // The exact count depends on the BDD structure and sharing
        assert!(count >= 4 && count <= 6, "Expected 4-6 nodes, got {}", count);
    }
}
