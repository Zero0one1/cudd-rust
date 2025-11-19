//! Binary format serialization for decision diagrams.
//!
//! Binary format is more compact than text format and suitable for large diagrams.
//!
//! ## Binary Format Specification
//!
//! The binary format consists of a fixed-size header followed by variable-length data:
//!
//! ```text
//! Header (32 bytes):
//!   - Magic: "DDMP" (4 bytes)
//!   - Version: 0x0200 for v2.0 (2 bytes)
//!   - Mode: 'B' for binary (1 byte)
//!   - DD Type: 0=BDD, 1=ADD, 2=ZDD (1 byte)
//!   - VarInfo: 0=Default, 1=Ids, 2=Names (1 byte)
//!   - Reserved: (3 bytes)
//!   - nnodes: number of nodes (4 bytes u32)
//!   - nvars: total variables (4 bytes u32)
//!   - nsuppvars: support variables (4 bytes u32)
//!   - nroots: number of roots (4 bytes u32)
//!
//! Variable Info:
//!   - Support var IDs: [u32; nsuppvars]
//!   - Perm IDs: [u32; nsuppvars]
//!   - Aux IDs: [u32; nsuppvars]
//!   - Root IDs: [i32; nroots]
//!
//! Nodes (nnodes entries):
//!   Each node: 25 bytes
//!   - Node ID: u32 (4 bytes)
//!   - Node Type: u8 (1 byte)
//!     0 = Internal node
//!     1 = Terminal ZERO
//!     2 = Terminal ONE
//!     3 = ADD Constant
//!   - Var Index: u32 (4 bytes, only for internal)
//!   - Then ID: i32 (4 bytes, signed for complement)
//!   - Else ID: i32 (4 bytes, signed for complement)
//!   - Value: f64 (8 bytes, only for ADD constants)
//! ```

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;

use super::{DdType, DddmpHeader, VarInfo};
use crate::{CuddError, Result};
use crate::cudd::manager::DdManager;
use crate::cudd::node::NodeRef;

// Magic number for binary format
const MAGIC: &[u8; 4] = b"DDMP";
const VERSION: u16 = 0x0200; // Version 2.0

/// Save a BDD to a binary file.
///
/// Binary format is compact and efficient for large diagrams.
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
/// use cudd::dddmp::save_bdd_binary;
///
/// let mut mgr = DdManager::new();
/// let x = mgr.bdd_new_var().unwrap();
/// let y = mgr.bdd_new_var().unwrap();
/// let f = mgr.bdd_and(x, y).unwrap();
///
/// save_bdd_binary(&mgr, f, "output.bdd.bin").unwrap();
/// ```
pub fn save_bdd_binary<P: AsRef<Path>>(
    mgr: &DdManager,
    root: NodeRef,
    path: P,
) -> Result<()> {
    save_dd_binary(mgr, root, path, DdType::BDD)
}

/// Save an ADD to a binary file.
///
/// # Arguments
///
/// * `mgr` - The manager containing the ADD
/// * `root` - The root node of the ADD to save
/// * `path` - The file path to write to
pub fn save_add_binary<P: AsRef<Path>>(
    mgr: &DdManager,
    root: NodeRef,
    path: P,
) -> Result<()> {
    save_dd_binary(mgr, root, path, DdType::ADD)
}

/// Save a ZDD to a binary file.
///
/// Binary format is compact and efficient for large diagrams.
///
/// # Arguments
///
/// * `mgr` - The manager containing the ZDD
/// * `root` - The root node of the ZDD to save
/// * `path` - The file path to write to
///
/// # Example
///
/// ```rust
/// use cudd::DdManager;
/// use cudd::dddmp::save_zdd_binary;
///
/// let mut mgr = DdManager::new();
/// let x = mgr.zdd_ith_var(0).unwrap();
/// let y = mgr.zdd_ith_var(1).unwrap();
/// let f = mgr.zdd_union(x, y).unwrap();
///
/// save_zdd_binary(&mgr, f, "output.zdd.bin").unwrap();
/// ```
pub fn save_zdd_binary<P: AsRef<Path>>(
    mgr: &DdManager,
    root: NodeRef,
    path: P,
) -> Result<()> {
    save_dd_binary(mgr, root, path, DdType::ZDD)
}

/// Internal function to save a decision diagram in binary format.
fn save_dd_binary<P: AsRef<Path>>(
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
    header.mode = 'B'; // Binary mode
    header.dd_type = dd_type;
    header.nnodes = nodes_list.len();
    header.nvars = nvars;
    header.nsuppvars = support_vec.len();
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
    write_binary_header(&mut writer, &header)?;

    // Write nodes
    for node_ref in nodes_list {
        let node_id = node_ref.to_regular().id();
        let node = &mgr.nodes()[node_id.get() as usize];
        let id = node_to_id[&node_ref];

        write_binary_node(&mut writer, id, node, mgr, &node_to_id)?;
    }

    writer.flush().map_err(|e| {
        CuddError::Io(format!("Failed to flush writer: {}", e))
    })?;

    Ok(())
}

/// Write binary header to file.
fn write_binary_header<W: Write>(writer: &mut W, header: &DddmpHeader) -> Result<()> {
    // Magic number
    writer.write_all(MAGIC).map_err(|e| {
        CuddError::Io(format!("Failed to write magic: {}", e))
    })?;

    // Version
    writer.write_all(&VERSION.to_le_bytes()).map_err(|e| {
        CuddError::Io(format!("Failed to write version: {}", e))
    })?;

    // Mode
    writer.write_all(&[header.mode as u8]).map_err(|e| {
        CuddError::Io(format!("Failed to write mode: {}", e))
    })?;

    // DD Type
    let dd_type_byte = match header.dd_type {
        DdType::BDD => 0u8,
        DdType::ADD => 1u8,
        DdType::ZDD => 2u8,
    };
    writer.write_all(&[dd_type_byte]).map_err(|e| {
        CuddError::Io(format!("Failed to write dd_type: {}", e))
    })?;

    // VarInfo
    let varinfo_byte = match header.varinfo {
        VarInfo::Default => 0u8,
        VarInfo::Ids => 1u8,
        VarInfo::Names => 2u8,
    };
    writer.write_all(&[varinfo_byte]).map_err(|e| {
        CuddError::Io(format!("Failed to write varinfo: {}", e))
    })?;

    // Reserved (3 bytes)
    writer.write_all(&[0u8; 3]).map_err(|e| {
        CuddError::Io(format!("Failed to write reserved: {}", e))
    })?;

    // Counts
    writer.write_all(&(header.nnodes as u32).to_le_bytes()).map_err(|e| {
        CuddError::Io(format!("Failed to write nnodes: {}", e))
    })?;
    writer.write_all(&(header.nvars as u32).to_le_bytes()).map_err(|e| {
        CuddError::Io(format!("Failed to write nvars: {}", e))
    })?;
    writer.write_all(&(header.nsuppvars as u32).to_le_bytes()).map_err(|e| {
        CuddError::Io(format!("Failed to write nsuppvars: {}", e))
    })?;
    writer.write_all(&(header.nroots as u32).to_le_bytes()).map_err(|e| {
        CuddError::Io(format!("Failed to write nroots: {}", e))
    })?;

    // Variable IDs
    for &id in &header.ids {
        writer.write_all(&(id as u32).to_le_bytes()).map_err(|e| {
            CuddError::Io(format!("Failed to write id: {}", e))
        })?;
    }

    // Perm IDs
    for &id in &header.permids {
        writer.write_all(&(id as u32).to_le_bytes()).map_err(|e| {
            CuddError::Io(format!("Failed to write permid: {}", e))
        })?;
    }

    // Aux IDs
    for &id in &header.auxids {
        writer.write_all(&(id as u32).to_le_bytes()).map_err(|e| {
            CuddError::Io(format!("Failed to write auxid: {}", e))
        })?;
    }

    // Root IDs
    for &id in &header.rootids {
        writer.write_all(&(id as i32).to_le_bytes()).map_err(|e| {
            CuddError::Io(format!("Failed to write rootid: {}", e))
        })?;
    }

    Ok(())
}

/// Write a single node in binary format.
fn write_binary_node<W: Write>(
    writer: &mut W,
    id: usize,
    node: &crate::cudd::node::DdNode,
    _mgr: &DdManager,
    node_to_id: &HashMap<NodeRef, usize>,
) -> Result<()> {
    // Node ID
    writer.write_all(&(id as u32).to_le_bytes()).map_err(|e| {
        CuddError::Io(format!("Failed to write node id: {}", e))
    })?;

    if node.is_constant() {
        let value = node.value();
        if value == 0.0 {
            // Terminal ZERO
            writer.write_all(&[1u8]).map_err(|e| {
                CuddError::Io(format!("Failed to write node type: {}", e))
            })?;
            // Padding for uniform node size
            writer.write_all(&[0u8; 20]).map_err(|e| {
                CuddError::Io(format!("Failed to write padding: {}", e))
            })?;
        } else if value == 1.0 {
            // Terminal ONE
            writer.write_all(&[2u8]).map_err(|e| {
                CuddError::Io(format!("Failed to write node type: {}", e))
            })?;
            // Padding
            writer.write_all(&[0u8; 20]).map_err(|e| {
                CuddError::Io(format!("Failed to write padding: {}", e))
            })?;
        } else {
            // ADD constant
            writer.write_all(&[3u8]).map_err(|e| {
                CuddError::Io(format!("Failed to write node type: {}", e))
            })?;
            // Padding before value
            writer.write_all(&[0u8; 12]).map_err(|e| {
                CuddError::Io(format!("Failed to write padding: {}", e))
            })?;
            // Constant value
            writer.write_all(&value.to_le_bytes()).map_err(|e| {
                CuddError::Io(format!("Failed to write constant value: {}", e))
            })?;
        }
    } else {
        // Internal node
        writer.write_all(&[0u8]).map_err(|e| {
            CuddError::Io(format!("Failed to write node type: {}", e))
        })?;

        // Variable index
        let var_index = node.index();
        writer.write_all(&var_index.to_le_bytes()).map_err(|e| {
            CuddError::Io(format!("Failed to write var index: {}", e))
        })?;

        // Then and else children
        let then_child = node.then_child();
        let else_child = node.else_child();

        let then_id = get_node_id(node_to_id, then_child);
        let else_id = get_node_id(node_to_id, else_child);

        writer.write_all(&(then_id as i32).to_le_bytes()).map_err(|e| {
            CuddError::Io(format!("Failed to write then id: {}", e))
        })?;
        writer.write_all(&(else_id as i32).to_le_bytes()).map_err(|e| {
            CuddError::Io(format!("Failed to write else id: {}", e))
        })?;

        // Padding to maintain uniform node size
        writer.write_all(&[0u8; 8]).map_err(|e| {
            CuddError::Io(format!("Failed to write padding: {}", e))
        })?;
    }

    Ok(())
}

/// Load a BDD from a binary file.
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
/// use cudd::dddmp::load_bdd_binary;
///
/// let (mut mgr, root) = load_bdd_binary("input.bdd.bin").unwrap();
/// ```
pub fn load_bdd_binary<P: AsRef<Path>>(path: P) -> Result<(DdManager, NodeRef)> {
    load_dd_binary(path, DdType::BDD)
}

/// Load an ADD from a binary file.
///
/// Returns a new manager and the root node.
///
/// # Arguments
///
/// * `path` - The file path to read from
pub fn load_add_binary<P: AsRef<Path>>(path: P) -> Result<(DdManager, NodeRef)> {
    load_dd_binary(path, DdType::ADD)
}

/// Load a ZDD from a binary file.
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
/// use cudd::dddmp::load_zdd_binary;
///
/// let (mut mgr, root) = load_zdd_binary("input.zdd.bin").unwrap();
/// ```
pub fn load_zdd_binary<P: AsRef<Path>>(path: P) -> Result<(DdManager, NodeRef)> {
    load_dd_binary(path, DdType::ZDD)
}

/// Internal function to load a decision diagram from binary format.
fn load_dd_binary<P: AsRef<Path>>(
    path: P,
    expected_type: DdType,
) -> Result<(DdManager, NodeRef)> {
    let file = File::open(path).map_err(|e| {
        CuddError::Io(format!("Failed to open file: {}", e))
    })?;
    let mut reader = BufReader::new(file);

    // Read header
    let header = read_binary_header(&mut reader)?;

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

    for _ in 0..header.nnodes {
        let (id, node_ref) = read_binary_node(&mut reader, &id_to_node, &mut mgr)?;
        id_to_node.insert(id, node_ref);
    }

    // Get root node
    let root_id = header.rootids[0];
    let root = get_node_by_id(&id_to_node, root_id, &mgr)?;

    Ok((mgr, root))
}

/// Read binary header from file.
fn read_binary_header<R: Read>(reader: &mut R) -> Result<DddmpHeader> {
    // Magic number
    let mut magic = [0u8; 4];
    reader.read_exact(&mut magic).map_err(|e| {
        CuddError::Io(format!("Failed to read magic: {}", e))
    })?;
    if &magic != MAGIC {
        return Err(CuddError::InvalidArgument(format!(
            "Invalid magic number: expected {:?}, got {:?}",
            MAGIC, magic
        )));
    }

    // Version
    let mut version_bytes = [0u8; 2];
    reader.read_exact(&mut version_bytes).map_err(|e| {
        CuddError::Io(format!("Failed to read version: {}", e))
    })?;
    let version = u16::from_le_bytes(version_bytes);
    if version != VERSION {
        return Err(CuddError::InvalidArgument(format!(
            "Unsupported version: {:#06x}",
            version
        )));
    }

    // Mode
    let mut mode_byte = [0u8; 1];
    reader.read_exact(&mut mode_byte).map_err(|e| {
        CuddError::Io(format!("Failed to read mode: {}", e))
    })?;
    let mode = mode_byte[0] as char;

    // DD Type
    let mut dd_type_byte = [0u8; 1];
    reader.read_exact(&mut dd_type_byte).map_err(|e| {
        CuddError::Io(format!("Failed to read dd_type: {}", e))
    })?;
    let dd_type = match dd_type_byte[0] {
        0 => DdType::BDD,
        1 => DdType::ADD,
        2 => DdType::ZDD,
        _ => return Err(CuddError::InvalidArgument(format!(
            "Invalid DD type: {}",
            dd_type_byte[0]
        ))),
    };

    // VarInfo
    let mut varinfo_byte = [0u8; 1];
    reader.read_exact(&mut varinfo_byte).map_err(|e| {
        CuddError::Io(format!("Failed to read varinfo: {}", e))
    })?;
    let varinfo = match varinfo_byte[0] {
        0 => VarInfo::Default,
        1 => VarInfo::Ids,
        2 => VarInfo::Names,
        _ => VarInfo::Default,
    };

    // Reserved (3 bytes)
    let mut reserved = [0u8; 3];
    reader.read_exact(&mut reserved).map_err(|e| {
        CuddError::Io(format!("Failed to read reserved: {}", e))
    })?;

    // Counts
    let nnodes = read_u32(reader)?;
    let nvars = read_u32(reader)?;
    let nsuppvars = read_u32(reader)?;
    let nroots = read_u32(reader)?;

    // Variable IDs
    let mut ids = Vec::with_capacity(nsuppvars as usize);
    for _ in 0..nsuppvars {
        ids.push(read_u32(reader)? as usize);
    }

    // Perm IDs
    let mut permids = Vec::with_capacity(nsuppvars as usize);
    for _ in 0..nsuppvars {
        permids.push(read_u32(reader)? as usize);
    }

    // Aux IDs
    let mut auxids = Vec::with_capacity(nsuppvars as usize);
    for _ in 0..nsuppvars {
        auxids.push(read_u32(reader)? as usize);
    }

    // Root IDs
    let mut rootids = Vec::with_capacity(nroots as usize);
    for _ in 0..nroots {
        rootids.push(read_i32(reader)? as isize);
    }

    Ok(DddmpHeader {
        version: format!("DDDMP-{}.{}", version >> 8, version & 0xFF),
        mode,
        dd_type,
        varinfo,
        nnodes: nnodes as usize,
        nvars: nvars as usize,
        nsuppvars: nsuppvars as usize,
        suppvarnames: Vec::new(),
        orderedvarnames: None,
        ids,
        permids,
        auxids,
        nroots: nroots as usize,
        rootids,
        rootnames: None,
    })
}

/// Read a single node from binary format.
fn read_binary_node<R: Read>(
    reader: &mut R,
    id_to_node: &HashMap<usize, NodeRef>,
    mgr: &mut DdManager,
) -> Result<(usize, NodeRef)> {
    // Node ID
    let id = read_u32(reader)? as usize;

    // Node type
    let mut node_type = [0u8; 1];
    reader.read_exact(&mut node_type).map_err(|e| {
        CuddError::Io(format!("Failed to read node type: {}", e))
    })?;

    let node_ref = match node_type[0] {
        1 => {
            // Terminal ZERO
            // Skip padding
            let mut padding = [0u8; 20];
            reader.read_exact(&mut padding).map_err(|e| {
                CuddError::Io(format!("Failed to read padding: {}", e))
            })?;
            mgr.zero()
        }
        2 => {
            // Terminal ONE
            // Skip padding
            let mut padding = [0u8; 20];
            reader.read_exact(&mut padding).map_err(|e| {
                CuddError::Io(format!("Failed to read padding: {}", e))
            })?;
            mgr.one()
        }
        3 => {
            // ADD constant
            // Skip padding before value
            let mut padding = [0u8; 12];
            reader.read_exact(&mut padding).map_err(|e| {
                CuddError::Io(format!("Failed to read padding: {}", e))
            })?;
            let value = read_f64(reader)?;
            mgr.add_const(value)?
        }
        0 => {
            // Internal node
            let var_index = read_u32(reader)?;
            let then_id = read_i32(reader)? as isize;
            let else_id = read_i32(reader)? as isize;

            // Skip padding
            let mut padding = [0u8; 8];
            reader.read_exact(&mut padding).map_err(|e| {
                CuddError::Io(format!("Failed to read padding: {}", e))
            })?;

            let then_child = get_node_by_id(id_to_node, then_id, mgr)?;
            let else_child = get_node_by_id(id_to_node, else_id, mgr)?;

            mgr.unique(var_index, then_child, else_child)?
        }
        _ => {
            return Err(CuddError::InvalidArgument(format!(
                "Invalid node type: {}",
                node_type[0]
            )));
        }
    };

    Ok((id, node_ref))
}

// Helper functions for reading binary data

fn read_u32<R: Read>(reader: &mut R) -> Result<u32> {
    let mut bytes = [0u8; 4];
    reader.read_exact(&mut bytes).map_err(|e| {
        CuddError::Io(format!("Failed to read u32: {}", e))
    })?;
    Ok(u32::from_le_bytes(bytes))
}

fn read_i32<R: Read>(reader: &mut R) -> Result<i32> {
    let mut bytes = [0u8; 4];
    reader.read_exact(&mut bytes).map_err(|e| {
        CuddError::Io(format!("Failed to read i32: {}", e))
    })?;
    Ok(i32::from_le_bytes(bytes))
}

fn read_f64<R: Read>(reader: &mut R) -> Result<f64> {
    let mut bytes = [0u8; 8];
    reader.read_exact(&mut bytes).map_err(|e| {
        CuddError::Io(format!("Failed to read f64: {}", e))
    })?;
    Ok(f64::from_le_bytes(bytes))
}

// Helper functions from text.rs

/// Collect all reachable nodes from a root in post-order.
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
