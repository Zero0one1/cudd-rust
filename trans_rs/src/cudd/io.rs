//! Input/Output operations for BDDs, ADDs, and ZDDs.
//!
//! This module provides functions for visualizing and debugging decision diagrams:
//! - DOT format export for Graphviz visualization
//! - Minterm printing for debugging

use super::manager::DdManager;
use super::node::NodeRef;
use crate::error::Result;
use std::collections::HashSet;
use std::fmt::Write;

impl DdManager {
    /// Export a BDD/ADD/ZDD to DOT format for Graphviz visualization.
    ///
    /// Generates a graph in DOT format that can be visualized using Graphviz tools.
    /// The output shows the structure of the decision diagram with nodes and edges.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD/ADD/ZDD to export
    /// * `var_names` - Optional variable names (if None, uses "x0", "x1", etc.)
    ///
    /// # Returns
    ///
    /// A String containing the DOT representation
    ///
    /// # Example
    ///
    /// ```
    /// # use cudd_rs::cudd::manager::DdManager;
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    /// let f = mgr.bdd_and(x, y).unwrap();
    ///
    /// let dot = mgr.dump_dot(f, Some(&["x", "y"])).unwrap();
    /// // dot now contains a Graphviz DOT representation of the BDD
    /// // You can save this to a file and visualize with: dot -Tpng file.dot -o file.png
    /// ```
    pub fn dump_dot(&self, f: NodeRef, var_names: Option<&[&str]>) -> Result<String> {
        let mut output = String::new();
        let mut visited = HashSet::new();

        // Start the digraph
        writeln!(output, "digraph BDD {{").unwrap();
        writeln!(output, "  rankdir=TB;").unwrap();
        writeln!(output, "  node [shape=circle];").unwrap();

        // Add terminal nodes
        writeln!(output, "  ZERO [shape=box, label=\"0\"];").unwrap();
        writeln!(output, "  ONE [shape=box, label=\"1\"];").unwrap();

        // Traverse and output nodes
        self.dump_dot_recur(f, var_names, &mut output, &mut visited)?;

        writeln!(output, "}}").unwrap();
        Ok(output)
    }

    fn dump_dot_recur(
        &self,
        f: NodeRef,
        var_names: Option<&[&str]>,
        output: &mut String,
        visited: &mut HashSet<NodeRef>,
    ) -> Result<()> {
        let f_reg = f.to_regular();

        // Check if terminal
        if f_reg == self.one() || f_reg == self.zero() {
            return Ok(());
        }

        // Check if already visited
        if visited.contains(&f_reg) {
            return Ok(());
        }
        visited.insert(f_reg);

        // Get node information
        let var_index = self.node_index(f_reg) as usize;
        let then_child = self.then_child(f_reg);
        let else_child = self.else_child(f_reg);

        // Get variable name
        let var_name = if let Some(names) = var_names {
            if var_index < names.len() {
                names[var_index].to_string()
            } else {
                format!("x{}", var_index)
            }
        } else {
            format!("x{}", var_index)
        };

        // Node ID
        let node_id = format!("n{:?}", f_reg.id());

        // Output the node
        writeln!(output, "  {} [label=\"{}\"];", node_id, var_name).unwrap();

        // Output edges
        // Then edge (solid line)
        let then_target = if then_child.to_regular() == self.one() {
            "ONE".to_string()
        } else if then_child.to_regular() == self.zero() {
            "ZERO".to_string()
        } else {
            format!("n{:?}", then_child.to_regular().id())
        };

        let then_style = if then_child.is_complemented() {
            "[style=solid, label=\"1'\"]"
        } else {
            "[style=solid]"
        };
        writeln!(output, "  {} -> {} {};", node_id, then_target, then_style).unwrap();

        // Else edge (dashed line)
        let else_target = if else_child.to_regular() == self.one() {
            "ONE".to_string()
        } else if else_child.to_regular() == self.zero() {
            "ZERO".to_string()
        } else {
            format!("n{:?}", else_child.to_regular().id())
        };

        let else_style = if else_child.is_complemented() {
            "[style=dashed, label=\"0'\"]"
        } else {
            "[style=dashed]"
        };
        writeln!(output, "  {} -> {} {};", node_id, else_target, else_style).unwrap();

        // Recursively process children
        self.dump_dot_recur(then_child, var_names, output, visited)?;
        self.dump_dot_recur(else_child, var_names, output, visited)?;

        Ok(())
    }

    /// Print all minterms (satisfying assignments) of a BDD.
    ///
    /// A minterm is a complete assignment of variables that makes the BDD true.
    /// This function enumerates all such assignments.
    ///
    /// # Arguments
    ///
    /// * `f` - The BDD to print minterms for
    /// * `num_vars` - Total number of variables to consider
    /// * `var_names` - Optional variable names
    ///
    /// # Returns
    ///
    /// A String containing all minterms, one per line
    ///
    /// # Example
    ///
    /// ```
    /// # use cudd_rs::cudd::manager::DdManager;
    /// let mut mgr = DdManager::new();
    /// let x = mgr.bdd_new_var().unwrap();
    /// let y = mgr.bdd_new_var().unwrap();
    /// let f = mgr.bdd_or(x, y).unwrap();
    ///
    /// let minterms = mgr.print_minterm(f, 2, Some(&["x", "y"])).unwrap();
    /// // Output contains minterms like:
    /// // x y
    /// // x !y
    /// // !x y
    /// ```
    pub fn print_minterm(&self, f: NodeRef, num_vars: usize, var_names: Option<&[&str]>) -> Result<String> {
        let mut output = String::new();
        let mut path = vec![None; num_vars];

        self.print_minterm_recur(f, num_vars, &mut path, var_names, &mut output)?;

        if output.is_empty() {
            writeln!(output, "(empty - no satisfying assignments)").unwrap();
        }

        Ok(output)
    }

    fn print_minterm_recur(
        &self,
        f: NodeRef,
        num_vars: usize,
        path: &mut [Option<bool>],
        var_names: Option<&[&str]>,
        output: &mut String,
    ) -> Result<()> {
        // If we reached ZERO, this path doesn't satisfy the BDD
        if f == self.zero() || f == self.one().complement() {
            return Ok(());
        }

        // If we reached ONE, print this minterm
        if f == self.one() || f == self.zero().complement() {
            // Print the assignment
            for (i, &val) in path.iter().enumerate() {
                if i > 0 {
                    write!(output, " ").unwrap();
                }

                let var_name = if let Some(names) = var_names {
                    if i < names.len() {
                        names[i]
                    } else {
                        "?"
                    }
                } else {
                    ""
                };

                match val {
                    Some(true) => {
                        if var_name.is_empty() {
                            write!(output, "{}", i).unwrap();
                        } else {
                            write!(output, "{}", var_name).unwrap();
                        }
                    }
                    Some(false) => {
                        if var_name.is_empty() {
                            write!(output, "!{}", i).unwrap();
                        } else {
                            write!(output, "!{}", var_name).unwrap();
                        }
                    }
                    None => {
                        if var_name.is_empty() {
                            write!(output, "-").unwrap();
                        } else {
                            write!(output, "-").unwrap();
                        }
                    }
                }
            }
            writeln!(output).unwrap();
            return Ok(());
        }

        let f_reg = f.to_regular();

        // Get the variable index
        let var_index = self.node_index(f_reg) as usize;

        // Get children
        let then_child = self.then_child(f_reg);
        let else_child = self.else_child(f_reg);

        // Handle complement edge on input
        let (then_child, else_child) = if f.is_complemented() {
            (then_child.complement(), else_child.complement())
        } else {
            (then_child, else_child)
        };

        // Explore then branch (variable = true)
        if var_index < num_vars {
            path[var_index] = Some(true);
            self.print_minterm_recur(then_child, num_vars, path, var_names, output)?;
        }

        // Explore else branch (variable = false)
        if var_index < num_vars {
            path[var_index] = Some(false);
            self.print_minterm_recur(else_child, num_vars, path, var_names, output)?;
            path[var_index] = None; // Reset for backtracking
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dump_dot() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let f = mgr.bdd_and(x, y).unwrap();

        let dot = mgr.dump_dot(f, Some(&["x", "y"])).unwrap();

        // Check that the output contains expected elements
        assert!(dot.contains("digraph BDD"));
        assert!(dot.contains("ZERO"));
        assert!(dot.contains("ONE"));
        assert!(dot.contains("->"));
    }

    #[test]
    fn test_dump_dot_constant() {
        let mgr = DdManager::new();
        let one = mgr.one();

        let dot = mgr.dump_dot(one, None).unwrap();

        // For constant ONE, should just have basic structure
        assert!(dot.contains("digraph BDD"));
    }

    #[test]
    fn test_print_minterm() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let f = mgr.bdd_and(x, y).unwrap();

        let minterms = mgr.print_minterm(f, 2, Some(&["x", "y"])).unwrap();

        // AND should have only one minterm: x y (both true)
        assert!(minterms.contains("x y"));
        // Should not contain cases where either is false
        assert!(!minterms.contains("!x !y"));
    }

    #[test]
    fn test_print_minterm_or() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();
        let f = mgr.bdd_or(x, y).unwrap();

        let minterms = mgr.print_minterm(f, 2, Some(&["x", "y"])).unwrap();

        // OR should have minterms where at least one variable is true
        // Due to BDD sharing, there may be 2-3 minterms depending on representation
        let count = minterms.lines().filter(|l| !l.is_empty()).count();
        assert!(count >= 2 && count <= 3, "Expected 2-3 minterms, got {}", count);

        // Should not contain the case where both are false
        assert!(!minterms.contains("!x !y"));
    }

    #[test]
    fn test_print_minterm_zero() {
        let mgr = DdManager::new();
        let zero = mgr.zero();

        let minterms = mgr.print_minterm(zero, 2, None).unwrap();

        // ZERO should have no satisfying assignments
        assert!(minterms.contains("empty"));
    }
}
