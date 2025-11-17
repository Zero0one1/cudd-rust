//! Text format serialization for decision diagrams.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::Path;

use super::{DdType, DddmpHeader, VarInfo};
use crate::{CuddError, Result};
use crate::cudd::manager::DdManager;
use crate::cudd::node::NodeRef;

/// Save a BDD to a text file.
///
/// # Arguments
///
/// * `mgr` - The manager containing the BDD
/// * `root` - The root node of the BDD to save
/// * `path` - The file path to write to
///
/// # Example
///
/// ```rust
/// use cudd::DdManager;
/// use cudd::dddmp::save_bdd_text;
///
/// let mut mgr = DdManager::new();
/// let x = mgr.bdd_new_var().unwrap();
/// let y = mgr.bdd_new_var().unwrap();
/// let f = mgr.bdd_and(x, y).unwrap();
///
/// save_bdd_text(&mgr, f, "output.bdd").unwrap();
/// ```
pub fn save_bdd_text<P: AsRef<Path>>(
    mgr: &DdManager,
    root: NodeRef,
    path: P,
) -> Result<()> {
    save_dd_text(mgr, root, path, DdType::BDD)
}

/// Save an ADD to a text file.
///
/// # Arguments
///
/// * `mgr` - The manager containing the ADD
/// * `root` - The root node of the ADD to save
/// * `path` - The file path to write to
pub fn save_add_text<P: AsRef<Path>>(
    mgr: &DdManager,
    root: NodeRef,
    path: P,
) -> Result<()> {
    save_dd_text(mgr, root, path, DdType::ADD)
}

/// Internal function to save a decision diagram in text format.
fn save_dd_text<P: AsRef<Path>>(
    mgr: &DdManager,
    root: NodeRef,
    path: P,
    dd_type: DdType,
) -> Result<()> {
    let file = File::create(path).map_err(|e| {
        CuddError::Io(format!("Failed to create file: {}", e))
    })?;
    let mut writer = BufWriter::new(file);

    // Collect all reachable nodes
    let (nodes_list, node_to_id) = collect_nodes(mgr, root);

    // Build variable info
    let nvars = mgr.num_vars();
    let mut support_vars = HashSet::new();

    for &node_ref in &nodes_list {
        let node_id = node_ref.to_regular().id();
        if node_id.get() >= 4 {
            let node = &mgr.nodes()[node_id.get() as usize];
            if !node.is_constant() {
                support_vars.insert(node.index());
            }
        }
    }

    let mut support_vec: Vec<u32> = support_vars.into_iter().collect();
    support_vec.sort_unstable();

    // Build header
    let mut header = DddmpHeader::default();
    header.dd_type = dd_type;
    header.nnodes = nodes_list.len();
    header.nvars = nvars;
    header.nsuppvars = support_vec.len();

    // Create variable names
    header.suppvarnames = support_vec.iter()
        .map(|&i| format!("v{}", i))
        .collect();
    header.ids = support_vec.iter().map(|&i| i as usize).collect();
    header.permids = header.ids.clone();
    header.auxids = header.ids.clone();
    header.nroots = 1;

    let root_id = if root.is_complemented() {
        -(node_to_id[&root.to_regular()] as isize)
    } else {
        node_to_id[&root] as isize
    };
    header.rootids = vec![root_id];

    // Write header
    write_header(&mut writer, &header)?;

    // Write nodes
    writeln!(writer, ".nodes").map_err(|e| {
        CuddError::Io(format!("Failed to write nodes section: {}", e))
    })?;

    for node_ref in nodes_list {
        let node_id = node_ref.to_regular().id();
        let node = &mgr.nodes()[node_id.get() as usize];
        let id = node_to_id[&node_ref];

        if node.is_constant() {
            // Terminal node
            let value = node.value();
            if value == 0.0 {
                // ZERO terminal: use level=0 to distinguish from ONE
                writeln!(writer, "{} T 0 0 0", id).map_err(|e| {
                    CuddError::Io(format!("Failed to write node: {}", e))
                })?;
            } else if value == 1.0 {
                // ONE terminal: use level=1 to distinguish from ZERO
                writeln!(writer, "{} T 1 0 0", id).map_err(|e| {
                    CuddError::Io(format!("Failed to write node: {}", e))
                })?;
            } else {
                // ADD constant with specific value
                writeln!(writer, "{} C 1 {} {}", id, value, value).map_err(|e| {
                    CuddError::Io(format!("Failed to write node: {}", e))
                })?;
            }
        } else {
            // Internal node
            let var_index = node.index();
            let level = mgr.perm()[var_index as usize];
            let then_child = node.then_child();
            let else_child = node.else_child();

            let then_id = get_node_id(&node_to_id, then_child);
            let else_id = get_node_id(&node_to_id, else_child);

            writeln!(writer, "{} {} {} {} {}", id, var_index, level, then_id, else_id)
                .map_err(|e| {
                    CuddError::Io(format!("Failed to write node: {}", e))
                })?;
        }
    }

    writeln!(writer, ".end").map_err(|e| {
        CuddError::Io(format!("Failed to write end marker: {}", e))
    })?;

    Ok(())
}

/// Write the DDDMP header to a file.
fn write_header<W: Write>(writer: &mut W, header: &DddmpHeader) -> Result<()> {
    writeln!(writer, ".ver {}", header.version).map_err(|e| {
        CuddError::Io(format!("Failed to write version: {}", e))
    })?;

    writeln!(writer, ".mode {}", header.mode).map_err(|e| {
        CuddError::Io(format!("Failed to write mode: {}", e))
    })?;

    let ddtype_str = match header.dd_type {
        DdType::BDD => "BDD",
        DdType::ADD => "ADD",
        DdType::ZDD => "ZDD",
    };
    writeln!(writer, ".ddtype {}", ddtype_str).map_err(|e| {
        CuddError::Io(format!("Failed to write ddtype: {}", e))
    })?;

    let varinfo_code = match header.varinfo {
        VarInfo::Default => 0,
        VarInfo::Ids => 1,
        VarInfo::Names => 2,
    };
    writeln!(writer, ".varinfo {}", varinfo_code).map_err(|e| {
        CuddError::Io(format!("Failed to write varinfo: {}", e))
    })?;

    writeln!(writer, ".nnodes {}", header.nnodes).map_err(|e| {
        CuddError::Io(format!("Failed to write nnodes: {}", e))
    })?;

    writeln!(writer, ".nvars {}", header.nvars).map_err(|e| {
        CuddError::Io(format!("Failed to write nvars: {}", e))
    })?;

    writeln!(writer, ".nsuppvars {}", header.nsuppvars).map_err(|e| {
        CuddError::Io(format!("Failed to write nsuppvars: {}", e))
    })?;

    if !header.suppvarnames.is_empty() {
        write!(writer, ".suppvarnames").map_err(|e| {
            CuddError::Io(format!("Failed to write suppvarnames: {}", e))
        })?;
        for name in &header.suppvarnames {
            write!(writer, " {}", name).map_err(|e| {
                CuddError::Io(format!("Failed to write varname: {}", e))
            })?;
        }
        writeln!(writer).map_err(|e| {
            CuddError::Io(format!("Failed to write newline: {}", e))
        })?;
    }

    if !header.ids.is_empty() {
        write!(writer, ".ids").map_err(|e| {
            CuddError::Io(format!("Failed to write ids: {}", e))
        })?;
        for &id in &header.ids {
            write!(writer, " {}", id).map_err(|e| {
                CuddError::Io(format!("Failed to write id: {}", e))
            })?;
        }
        writeln!(writer).map_err(|e| {
            CuddError::Io(format!("Failed to write newline: {}", e))
        })?;
    }

    if !header.permids.is_empty() {
        write!(writer, ".permids").map_err(|e| {
            CuddError::Io(format!("Failed to write permids: {}", e))
        })?;
        for &id in &header.permids {
            write!(writer, " {}", id).map_err(|e| {
                CuddError::Io(format!("Failed to write permid: {}", e))
            })?;
        }
        writeln!(writer).map_err(|e| {
            CuddError::Io(format!("Failed to write newline: {}", e))
        })?;
    }

    if !header.auxids.is_empty() {
        write!(writer, ".auxids").map_err(|e| {
            CuddError::Io(format!("Failed to write auxids: {}", e))
        })?;
        for &id in &header.auxids {
            write!(writer, " {}", id).map_err(|e| {
                CuddError::Io(format!("Failed to write auxid: {}", e))
            })?;
        }
        writeln!(writer).map_err(|e| {
            CuddError::Io(format!("Failed to write newline: {}", e))
        })?;
    }

    writeln!(writer, ".nroots {}", header.nroots).map_err(|e| {
        CuddError::Io(format!("Failed to write nroots: {}", e))
    })?;

    if !header.rootids.is_empty() {
        write!(writer, ".rootids").map_err(|e| {
            CuddError::Io(format!("Failed to write rootids: {}", e))
        })?;
        for &id in &header.rootids {
            write!(writer, " {}", id).map_err(|e| {
                CuddError::Io(format!("Failed to write rootid: {}", e))
            })?;
        }
        writeln!(writer).map_err(|e| {
            CuddError::Io(format!("Failed to write newline: {}", e))
        })?;
    }

    Ok(())
}

/// Collect all reachable nodes from a root in post-order.
///
/// Returns (list of nodes in order, map from NodeRef to ID).
fn collect_nodes(mgr: &DdManager, root: NodeRef) -> (Vec<NodeRef>, HashMap<NodeRef, usize>) {
    let mut nodes_list = Vec::new();
    let mut node_to_id = HashMap::new();
    let mut visited = HashSet::new();

    fn dfs(
        mgr: &DdManager,
        node_ref: NodeRef,
        visited: &mut HashSet<NodeRef>,
        nodes_list: &mut Vec<NodeRef>,
        node_to_id: &mut HashMap<NodeRef, usize>,
    ) {
        let regular_ref = node_ref.to_regular();

        if visited.contains(&regular_ref) {
            return;
        }
        visited.insert(regular_ref);

        let node_id = regular_ref.id();

        // Don't traverse constant nodes further
        if node_id.get() < 4 {
            if !node_to_id.contains_key(&regular_ref) {
                let id = nodes_list.len() + 1;
                nodes_list.push(regular_ref);
                node_to_id.insert(regular_ref, id);
            }
            return;
        }

        let node = &mgr.nodes()[node_id.get() as usize];

        if !node.is_constant() {
            // Visit children first (post-order)
            dfs(mgr, node.then_child(), visited, nodes_list, node_to_id);
            dfs(mgr, node.else_child(), visited, nodes_list, node_to_id);
        }

        // Then add this node
        let id = nodes_list.len() + 1;
        nodes_list.push(regular_ref);
        node_to_id.insert(regular_ref, id);
    }

    dfs(mgr, root, &mut visited, &mut nodes_list, &mut node_to_id);

    (nodes_list, node_to_id)
}

/// Get the node ID for a node reference, handling complementation.
fn get_node_id(node_to_id: &HashMap<NodeRef, usize>, node_ref: NodeRef) -> isize {
    let regular_ref = node_ref.to_regular();
    let id = node_to_id[&regular_ref] as isize;
    if node_ref.is_complemented() {
        -id
    } else {
        id
    }
}

/// Load a BDD from a text file.
///
/// Returns a new manager and the root node.
///
/// # Arguments
///
/// * `path` - The file path to read from
///
/// # Example
///
/// ```rust,no_run
/// use cudd::dddmp::load_bdd_text;
///
/// let (mut mgr, root) = load_bdd_text("input.bdd").unwrap();
/// ```
pub fn load_bdd_text<P: AsRef<Path>>(path: P) -> Result<(DdManager, NodeRef)> {
    load_dd_text(path, DdType::BDD)
}

/// Load an ADD from a text file.
///
/// Returns a new manager and the root node.
///
/// # Arguments
///
/// * `path` - The file path to read from
pub fn load_add_text<P: AsRef<Path>>(path: P) -> Result<(DdManager, NodeRef)> {
    load_dd_text(path, DdType::ADD)
}

/// Internal function to load a decision diagram from text format.
fn load_dd_text<P: AsRef<Path>>(
    path: P,
    expected_type: DdType,
) -> Result<(DdManager, NodeRef)> {
    let file = File::open(path).map_err(|e| {
        CuddError::Io(format!("Failed to open file: {}", e))
    })?;
    let reader = BufReader::new(file);

    let mut lines = reader.lines();
    let header = read_header(&mut lines)?;

    // Verify type matches
    if header.dd_type != expected_type {
        return Err(CuddError::InvalidArgument(format!(
            "Expected {:?} but file contains {:?}",
            expected_type, header.dd_type
        )));
    }

    // Create a new manager with enough variables
    let mut mgr = DdManager::new();

    // Pre-create all variables we'll need
    let max_var = header.ids.iter().max().copied().unwrap_or(0);
    for _ in 0..=max_var {
        mgr.bdd_new_var()?;
    }

    // Read nodes
    let mut id_to_node: HashMap<usize, NodeRef> = HashMap::new();

    // Note: read_header() already consumed up to and including the ".nodes" line,
    // so we can start reading node lines immediately.

    // Read node lines
    for line_result in &mut lines {
        let line = line_result.map_err(|e| {
            CuddError::Io(format!("Failed to read line: {}", e))
        })?;
        let line = line.trim();

        if line.is_empty() {
            continue;
        }
        if line == ".end" {
            break;
        }

        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 {
            return Err(CuddError::InvalidArgument(format!(
                "Invalid node line: {}",
                line
            )));
        }

        let id: usize = parts[0].parse().map_err(|_| {
            CuddError::InvalidArgument(format!("Invalid node ID: {}", parts[0]))
        })?;

        let node_ref = if parts[1] == "T" || parts[1] == "C" {
            // Terminal node
            if parts[1] == "T" {
                // BDD terminal (0 or 1)
                // The level field (parts[2]) indicates which terminal: 0=ZERO, 1=ONE
                let level: u32 = parts[2].parse().map_err(|_| {
                    CuddError::InvalidArgument(format!("Invalid terminal level: {}", parts[2]))
                })?;
                if level == 0 {
                    mgr.zero()
                } else {
                    mgr.one()
                }
            } else {
                // ADD constant
                let value: f64 = parts[3].parse().map_err(|_| {
                    CuddError::InvalidArgument(format!("Invalid constant value: {}", parts[3]))
                })?;
                mgr.add_const(value)?
            }
        } else {
            // Internal node
            let var_index: u32 = parts[1].parse().map_err(|_| {
                CuddError::InvalidArgument(format!("Invalid variable index: {}", parts[1]))
            })?;

            let then_id: isize = parts[3].parse().map_err(|_| {
                CuddError::InvalidArgument(format!("Invalid then ID: {}", parts[3]))
            })?;

            let else_id: isize = parts[4].parse().map_err(|_| {
                CuddError::InvalidArgument(format!("Invalid else ID: {}", parts[4]))
            })?;

            let then_child = get_node_by_id(&id_to_node, then_id, &mgr)?;
            let else_child = get_node_by_id(&id_to_node, else_id, &mgr)?;

            mgr.unique(var_index, then_child, else_child)?
        };

        id_to_node.insert(id, node_ref);
    }

    // Get root node
    let root_id = header.rootids[0];
    let root = get_node_by_id(&id_to_node, root_id, &mgr)?;

    Ok((mgr, root))
}

/// Read the DDDMP header from a file.
fn read_header<B: BufRead>(lines: &mut std::io::Lines<B>) -> Result<DddmpHeader> {
    let mut header = DddmpHeader::default();

    for line_result in lines {
        let line = line_result.map_err(|e| {
            CuddError::Io(format!("Failed to read line: {}", e))
        })?;
        let line = line.trim();

        if line.is_empty() {
            continue;
        }

        if line == ".nodes" {
            // Put this line back by breaking (caller will handle it)
            break;
        }

        if let Some(value) = line.strip_prefix(".ver ") {
            header.version = value.to_string();
        } else if let Some(value) = line.strip_prefix(".mode ") {
            header.mode = value.chars().next().unwrap_or('A');
        } else if let Some(value) = line.strip_prefix(".ddtype ") {
            header.dd_type = match value.trim() {
                "BDD" => DdType::BDD,
                "ADD" => DdType::ADD,
                "ZDD" => DdType::ZDD,
                _ => DdType::BDD, // Default to BDD for unknown types
            };
        } else if let Some(value) = line.strip_prefix(".varinfo ") {
            let code: u32 = value.parse().map_err(|_| {
                CuddError::InvalidArgument(format!("Invalid varinfo: {}", value))
            })?;
            header.varinfo = match code {
                0 => VarInfo::Default,
                1 => VarInfo::Ids,
                2 => VarInfo::Names,
                _ => VarInfo::Default,
            };
        } else if let Some(value) = line.strip_prefix(".nnodes ") {
            header.nnodes = value.parse().map_err(|_| {
                CuddError::InvalidArgument(format!("Invalid nnodes: {}", value))
            })?;
        } else if let Some(value) = line.strip_prefix(".nvars ") {
            header.nvars = value.parse().map_err(|_| {
                CuddError::InvalidArgument(format!("Invalid nvars: {}", value))
            })?;
        } else if let Some(value) = line.strip_prefix(".nsuppvars ") {
            header.nsuppvars = value.parse().map_err(|_| {
                CuddError::InvalidArgument(format!("Invalid nsuppvars: {}", value))
            })?;
        } else if let Some(value) = line.strip_prefix(".suppvarnames ") {
            header.suppvarnames = value.split_whitespace()
                .map(|s| s.to_string())
                .collect();
        } else if let Some(value) = line.strip_prefix(".ids ") {
            header.ids = value.split_whitespace()
                .map(|s| s.parse().unwrap_or(0))
                .collect();
        } else if let Some(value) = line.strip_prefix(".permids ") {
            header.permids = value.split_whitespace()
                .map(|s| s.parse().unwrap_or(0))
                .collect();
        } else if let Some(value) = line.strip_prefix(".auxids ") {
            header.auxids = value.split_whitespace()
                .map(|s| s.parse().unwrap_or(0))
                .collect();
        } else if let Some(value) = line.strip_prefix(".nroots ") {
            header.nroots = value.parse().map_err(|_| {
                CuddError::InvalidArgument(format!("Invalid nroots: {}", value))
            })?;
        } else if let Some(value) = line.strip_prefix(".rootids ") {
            header.rootids = value.split_whitespace()
                .map(|s| s.parse().unwrap_or(0))
                .collect();
        }
    }

    // Note: dd_type defaults to BDD in DddmpHeader::default() and is set if .ddtype is present
    Ok(header)
}

/// Get a node by its ID from the map, handling negative IDs (complementation).
fn get_node_by_id(
    id_to_node: &HashMap<usize, NodeRef>,
    id: isize,
    mgr: &DdManager,
) -> Result<NodeRef> {
    if id == 0 {
        return Ok(mgr.zero());
    }

    let (actual_id, complemented) = if id < 0 {
        ((-id) as usize, true)
    } else {
        (id as usize, false)
    };

    let node_ref = id_to_node.get(&actual_id).copied().ok_or_else(|| {
        CuddError::InvalidArgument(format!("Node ID {} not found", actual_id))
    })?;

    if complemented {
        Ok(node_ref.complement())
    } else {
        Ok(node_ref)
    }
}
