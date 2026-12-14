//! Port of `nanotrav/bnet.c` and `bnet.h`: a simple-minded package to read a
//! blif file into a boolean network and build the BDDs of its nodes.
//!
//! Representation notes (see `PROGRESS.md`, G7 deviations):
//! - C's linked list of `BnetNode`s becomes the arena `BnetNetwork::nodes`;
//!   the list order is the vector order (nodes are only ever appended), and a
//!   `BnetNode *` is an index into the arena.
//! - `st_table *hash` maps a node name to its arena index.
//! - The tokenizer state of `readString`/`readList` (`BuffLine`, `CurPos` and
//!   the hidden state of `strtok`) is static in C and survives across calls
//!   to `Bnet_ReadNetwork`; it is a thread-local here, with the same effect.
//! - Names are Rust `String`s; bytes that are not valid UTF-8 are replaced by
//!   U+FFFD when a token is read.

use std::cell::{Cell, RefCell};
use std::fs::File;
use std::io::{BufRead, Write};

use cudd::st::StTable;
use cudd::util::util_qsort;
use cudd::{DdManager, DdNode};

use crate::cio::{fscanf_word, null_str, ScanResult};
use crate::{eprintf, printf};

/*---------------------------------------------------------------------------*/
/* Constant declarations                                                     */
/*---------------------------------------------------------------------------*/

/// Different types of nodes. (Used in the "BnetNode" type.)
pub const BNET_CONSTANT_NODE: i32 = 0;
pub const BNET_INPUT_NODE: i32 = 1;
pub const BNET_PRESENT_STATE_NODE: i32 = 2;
pub const BNET_INTERNAL_NODE: i32 = 3;
pub const BNET_OUTPUT_NODE: i32 = 4;
#[allow(dead_code)] // defined by bnet.h, unused by nanotrav
pub const BNET_NEXT_STATE_NODE: i32 = 5;

/// Type of DD of a node.
pub const BNET_LOCAL_DD: i32 = 0;
pub const BNET_GLOBAL_DD: i32 = 1;

/// C `TRUE`/`FALSE`.
pub const TRUE: i32 = 1;
pub const FALSE: i32 = 0;

const MAXLENGTH: usize = 131072;

/*---------------------------------------------------------------------------*/
/* Type declarations                                                         */
/*---------------------------------------------------------------------------*/

/// Type to store a line of the truth table of a node (`BnetTabline`).
///
/// The entire truth table is a vector of these (C: a linked list).
#[derive(Clone, Debug)]
pub struct BnetTabline {
    /// String of 1, 0, and - (`NULL` for constant nodes).
    pub values: Option<String>,
}

/// Node of the boolean network (`BnetNode`).
///
/// There is one node in the network for each primary input and for each
/// .names directive. The field `dd` holds the DD of the node function, in
/// terms of either the primary inputs or the local inputs. The field `var`
/// stores the variable index associated with the node, and `active` says
/// whether the association is currently valid.
#[derive(Clone, Debug)]
pub struct BnetNode {
    /// Name of the output signal.
    pub name: String,
    /// Input, internal, constant, ...
    pub type_: i32,
    /// Number of inputs to the node.
    pub ninp: usize,
    /// Number of fanout nodes for this node.
    pub nfo: i32,
    /// Input names.
    pub inputs: Vec<String>,
    /// Truth table for this node (C: `NULL` == empty).
    pub f: Vec<BnetTabline>,
    /// f is the onset (0) or the offset (1).
    pub polarity: i32,
    /// Node has variable associated to it (1) or not (0).
    pub active: i32,
    /// DD variable index associated to this node.
    pub var: i32,
    /// Decision diagram for the function of this node (C: `NULL` == `None`).
    pub dd: Option<DdNode>,
    /// Whether an exdc node or not.
    pub exdc_flag: i32,
    /// Index of the exdc node of this node.
    pub exdc: Option<usize>,
    /// Auxiliary field for DD dropping.
    pub count: i32,
    /// Maximum distance from the inputs.
    pub level: i32,
    /// Flag for search.
    pub visited: i32,
}

impl BnetNode {
    /// `memset(newnode, 0, sizeof(BnetNode))`.
    fn zeroed() -> BnetNode {
        BnetNode {
            name: String::new(),
            type_: 0,
            ninp: 0,
            nfo: 0,
            inputs: Vec::new(),
            f: Vec::new(),
            polarity: 0,
            active: FALSE,
            var: 0,
            dd: None,
            exdc_flag: 0,
            exdc: None,
            count: 0,
            level: 0,
            visited: 0,
        }
    }
}

/// Very simple boolean network data structure (`BnetNetwork`).
pub struct BnetNetwork {
    /// Network name: from the .model directive (C: may be `NULL`).
    pub name: Option<String>,
    /// Number of primary inputs.
    pub npis: i32,
    /// Number of inputs.
    pub ninputs: i32,
    /// Primary input names (then present state names).
    pub inputs: Vec<String>,
    /// Number of primary outputs.
    pub npos: i32,
    /// Number of outputs.
    pub noutputs: i32,
    /// Primary output names (then next state names).
    pub outputs: Vec<String>,
    /// Number of latches.
    pub nlatches: i32,
    /// Latches: next state, present state, initial value.
    pub latches: Vec<[String; 3]>,
    /// The nodes, in list order.
    pub nodes: Vec<BnetNode>,
    /// Symbol table to access nodes by name.
    pub hash: StTable<String, usize>,
    /// wire_load_slope.
    pub slope: Option<String>,
}

impl BnetNetwork {
    /// `st_lookup(net->hash, name, &node)`: the arena index of the node
    /// named `name`.
    pub fn lookup(&self, name: &str) -> Option<usize> {
        self.hash.lookup(&name.to_string()).copied()
    }

    /// The model name as C's `printf("%s", net->name)` prints it.
    pub fn name_str(&self) -> &str {
        null_str(&self.name)
    }
}

/*---------------------------------------------------------------------------*/
/* Variable declarations                                                     */
/*---------------------------------------------------------------------------*/

/// State of the tokenizer: C's `BuffLine`, `CurPos` and the hidden state of
/// `strtok`.
struct Lexer {
    /// Contents of `BuffLine` as `strtok` sees them.
    line: Vec<u8>,
    /// Position where `strtok(NULL, ...)` resumes.
    saved: usize,
    /// `CurPos`: the current token, or `NULL`.
    cur_pos: Option<String>,
}

thread_local! {
    static LEXER: RefCell<Lexer> = const {
        RefCell::new(Lexer { line: Vec::new(), saved: 0, cur_pos: None })
    };
    static NEW_NAME_NUMBER: Cell<i32> = const { Cell::new(0) };
}

fn is_delim(c: u8) -> bool {
    c == b' ' || c == b'\t'
}

impl Lexer {
    /// `fgets(BuffLine, MAXLENGTH, fp)` followed by
    /// `BuffLine[strlen(BuffLine) - 1] = '\0'`. Returns false if `fgets`
    /// returns `NULL`.
    fn fgets(&mut self, fp: &mut dyn BufRead) -> bool {
        let mut buf: Vec<u8> = Vec::new();
        let limit = MAXLENGTH - 1;
        while buf.len() < limit {
            let (consumed, done) = {
                let avail = match fp.fill_buf() {
                    Ok(a) => a,
                    Err(_) => break,
                };
                if avail.is_empty() {
                    break;
                }
                let room = limit - buf.len();
                let take = avail.len().min(room);
                match avail[..take].iter().position(|&c| c == b'\n') {
                    Some(p) => {
                        buf.extend_from_slice(&avail[..=p]);
                        (p + 1, true)
                    }
                    None => {
                        buf.extend_from_slice(&avail[..take]);
                        (take, false)
                    }
                }
            };
            fp.consume(consumed);
            if done {
                break;
            }
        }
        if buf.is_empty() {
            return false;
        }
        // strlen stops at the first NUL; then the last character is chopped.
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        buf.truncate(len.saturating_sub(1));
        self.line = buf;
        self.saved = 0;
        true
    }

    /// `strtok(s, " \t")` starting at byte `from` of the line.
    fn strtok_from(&mut self, from: usize) -> Option<String> {
        let len = self.line.len();
        let mut i = from.min(len);
        while i < len && is_delim(self.line[i]) {
            i += 1;
        }
        if i >= len {
            self.saved = len;
            return None;
        }
        let start = i;
        while i < len && !is_delim(self.line[i]) {
            i += 1;
        }
        let tok = String::from_utf8_lossy(&self.line[start..i]).into_owned();
        self.saved = if i < len { i + 1 } else { i };
        Some(tok)
    }

    /// `strtok(BuffLine, " \t")`.
    fn strtok_first(&mut self) -> Option<String> {
        self.strtok_from(0)
    }

    /// `strtok(NULL, " \t")`.
    fn strtok_next(&mut self) -> Option<String> {
        self.strtok_from(self.saved)
    }

    /// Port of `readString`: reads a string from a file.
    ///
    /// Returns the next token, skipping lines whose first token starts with
    /// `#`; `None` at end of file.
    fn read_string(&mut self, fp: &mut dyn BufRead) -> Option<String> {
        while self.cur_pos.is_none() {
            if !self.fgets(fp) {
                return None;
            }
            self.cur_pos = self.strtok_first();
            if self.cur_pos.as_deref().is_some_and(|s| s.starts_with('#')) {
                self.cur_pos = None;
            }
        }
        let savestring = self.cur_pos.take();
        self.cur_pos = self.strtok_next();
        savestring
    }

    /// Port of `readList`: reads a list of strings from a line of a file.
    ///
    /// A token consisting of a single backslash continues the list on the
    /// next non-empty line. Returns `None` if the file ends after a
    /// continuation.
    fn read_list(&mut self, fp: &mut dyn BufRead) -> Option<Vec<String>> {
        let mut list = Vec::new();
        while self.cur_pos.is_some() {
            if self.cur_pos.as_deref() == Some("\\") {
                self.cur_pos = None;
                while self.cur_pos.is_none() {
                    if !self.fgets(fp) {
                        return None;
                    }
                    self.cur_pos = self.strtok_first();
                }
            }
            if let Some(tok) = self.cur_pos.take() {
                list.push(tok);
            }
            self.cur_pos = self.strtok_next();
        }
        Some(list)
    }
}

fn read_string(fp: &mut dyn BufRead) -> Option<String> {
    LEXER.with(|l| l.borrow_mut().read_string(fp))
}

fn read_list(fp: &mut dyn BufRead) -> Option<Vec<String>> {
    LEXER.with(|l| l.borrow_mut().read_list(fp))
}

/// `s[i]` of a C string: the NUL terminator (and, where C would read past
/// it, 0) beyond the end.
fn byte_at(s: &Option<String>, i: usize) -> u8 {
    s.as_deref()
        .and_then(|s| s.as_bytes().get(i).copied())
        .unwrap_or(0)
}

/*---------------------------------------------------------------------------*/
/* Definition of exported functions                                          */
/*---------------------------------------------------------------------------*/

/// Port of `Bnet_ReadNetwork`: reads a boolean network from a blif file.
///
/// A very restricted subset of blif is supported. The only directives
/// recognized are .model, .inputs, .outputs, .latch, .names, .exdc,
/// .wire_load_slope and .end. Latches must have an initial value and no
/// other parameters. Returns the network if successful; `None` otherwise
/// (after printing "Error in reading network from file.").
#[doc(alias = "Bnet_ReadNetwork")]
pub fn bnet_read_network(fp: &mut dyn BufRead, pr: i32) -> Option<BnetNetwork> {
    let net = read_network_body(fp, pr);
    if net.is_none() {
        // failure: Here we should clean up the mess.
        printf!("Error in reading network from file.\n");
    }
    net
}

/// Body of `Bnet_ReadNetwork` up to the `failure` label; `None` is
/// `goto failure`.
fn read_network_body(fp: &mut dyn BufRead, pr: i32) -> Option<BnetNetwork> {
    let mut net = BnetNetwork {
        name: None,
        npis: 0,
        ninputs: 0,
        inputs: Vec::new(),
        npos: 0,
        noutputs: 0,
        outputs: Vec::new(),
        nlatches: 0,
        latches: Vec::new(),
        nodes: Vec::new(),
        hash: StTable::new_str(),
        slope: None,
    };
    let mut have_latches = false;
    let mut exdc = 0;

    // `None` plays the role of a freed `savestring` (the C code then reads
    // the next string at the bottom of the loop).
    let mut savestring: Option<String> = Some(read_string(fp)?);
    net.nlatches = 0;
    loop {
        let s = match savestring.as_deref() {
            Some(s) => s,
            None => break,
        };
        if !matches!(
            s,
            ".model" | ".inputs" | ".outputs" | ".latch" | ".wire_load_slope" | ".exdc" | ".names"
                | ".end"
        ) {
            break;
        }
        if s == ".model" {
            // Read .model directive.
            // Read network name.
            let name = read_string(fp)?;
            if name.starts_with('.') {
                net.name = Some(String::new());
                savestring = Some(name);
            } else {
                net.name = Some(name.clone());
                savestring = Some(name);
            }
        } else if s == ".inputs" {
            // Read .inputs directive.
            savestring = None;
            // Read input names.
            let list = read_list(fp)?;
            let n = list.len();
            if pr > 2 {
                print_list(&list, n);
            }
            // Expect at least one input.
            if n < 1 {
                printf!("Empty input list.\n");
                return None;
            }
            if exdc != 0 {
                savestring = Some(read_string(fp)?);
                continue;
            }
            net.inputs.extend(list.iter().cloned());
            // Create a node for each primary input.
            for name in list {
                let mut newnode = BnetNode::zeroed();
                newnode.name = name;
                newnode.type_ = BNET_INPUT_NODE;
                net.nodes.push(newnode);
            }
            net.npis += n as i32;
            net.ninputs += n as i32;
        } else if s == ".outputs" {
            // Read .outputs directive. We do not create nodes for the primary
            // outputs, because the nodes will be created when the same names
            // appear as outputs of some gates.
            savestring = None;
            let list = read_list(fp)?;
            let n = list.len();
            if pr > 2 {
                print_list(&list, n);
            }
            if n < 1 {
                printf!("Empty .outputs list.\n");
                return None;
            }
            if exdc != 0 {
                savestring = Some(read_string(fp)?);
                continue;
            }
            net.outputs.extend(list);
            net.npos += n as i32;
            net.noutputs += n as i32;
        } else if s == ".wire_load_slope" {
            savestring = read_string(fp);
            net.slope = savestring.clone();
        } else if s == ".latch" {
            let mut newnode = BnetNode::zeroed();
            newnode.type_ = BNET_PRESENT_STATE_NODE;
            let list = read_list(fp)?;
            let n = list.len();
            if pr > 2 {
                print_list(&list, n);
            }
            // Expect three names.
            if n != 3 {
                printf!(".latch not followed by three tokens.\n");
                return None;
            }
            newnode.name = list[1].clone();
            net.nodes.push(newnode);
            // Add next state variable to list.
            have_latches = true;
            net.latches.push([list[0].clone(), list[1].clone(), list[2].clone()]);
            net.nlatches += 1;
            savestring = Some(read_string(fp)?);
        } else if s == ".names" {
            let mut newnode = BnetNode::zeroed();
            let list = read_list(fp)?;
            let n = list.len();
            if pr > 2 {
                print_list(&list, n);
            }
            // Expect at least one name (the node output).
            if n < 1 {
                printf!("Missing output name.\n");
                return None;
            }
            newnode.name = list[n - 1].clone();
            newnode.ninp = n - 1;
            newnode.inputs = list;
            newnode.active = FALSE;
            newnode.nfo = 0;
            newnode.polarity = 0;
            if newnode.ninp > 0 {
                newnode.type_ = BNET_INTERNAL_NODE;
                if net.outputs[..net.noutputs as usize].contains(&newnode.name) {
                    newnode.type_ = BNET_OUTPUT_NODE;
                }
            } else {
                newnode.type_ = BNET_CONSTANT_NODE;
            }
            let newidx = net.nodes.len();
            let newname = newnode.name.clone();
            let newtype = newnode.type_;
            net.nodes.push(newnode);
            // Read node function.
            if exdc != 0 {
                net.nodes[newidx].exdc_flag = 1;
                if let Some(k) = net
                    .nodes
                    .iter()
                    .position(|nd| nd.type_ == BNET_OUTPUT_NODE && nd.name == newname)
                {
                    net.nodes[k].exdc = Some(newidx);
                }
            }
            let mut cur = read_string(fp)?;
            while !cur.starts_with('.') {
                // Reading a table line.
                let values;
                if newtype == BNET_INTERNAL_NODE || newtype == BNET_OUTPUT_NODE {
                    values = Some(cur);
                    // Read output 1 or 0.
                    cur = read_string(fp)?;
                } else {
                    values = None;
                }
                net.nodes[newidx].f.push(BnetTabline { values });
                if cur.starts_with('0') {
                    net.nodes[newidx].polarity = 1;
                }
                cur = read_string(fp)?;
            }
            savestring = Some(cur);
        } else if s == ".exdc" {
            savestring = None;
            exdc = 1;
        } else {
            // .end
            break;
        }
        if savestring.as_deref().is_none_or(|s| !s.starts_with('.')) {
            savestring = Some(read_string(fp)?);
        }
    }

    // Put nodes in symbol table.
    for k in 0..net.nodes.len() {
        let name = net.nodes[k].name.clone();
        let retval = net.hash.insert(name, k);
        if retval == 1 {
            printf!("Error: Multiple drivers for node {}\n", net.nodes[k].name);
            return None;
        } else if pr > 2 {
            printf!("Inserted {}\n", net.nodes[k].name);
        }
    }

    if have_latches {
        let mut count = 0;
        let noutputs = net.noutputs as usize;
        for i in 0..net.nlatches as usize {
            let ns = net.latches[i][0].clone();
            if net.outputs[..noutputs].contains(&ns) {
                continue;
            }
            net.outputs.push(ns.clone());
            count += 1;
            if let Some(k) = net.lookup(&ns) {
                if net.nodes[k].type_ == BNET_INTERNAL_NODE {
                    net.nodes[k].type_ = BNET_OUTPUT_NODE;
                }
            }
        }
        net.noutputs += count;

        for i in 0..net.nlatches as usize {
            let ps = net.latches[i][1].clone();
            net.inputs.push(ps);
        }
        net.ninputs += net.nlatches;
    }

    // Compute fanout counts. For each node in the list, fetch all its
    // fanins using the symbol table, and increment the fanout of each fanin.
    for k in 0..net.nodes.len() {
        for i in 0..net.nodes[k].ninp {
            let input = &net.nodes[k].inputs[i];
            match net.lookup(input) {
                Some(aux) => net.nodes[aux].nfo += 1,
                None => {
                    printf!("{} not driven\n", input);
                    return None;
                }
            }
        }
    }

    if bnet_set_level(&mut net) == 0 {
        return None;
    }

    Some(net)
}

/// Port of `Bnet_PrintNetwork`: prints to stdout a boolean network created
/// by [`bnet_read_network`], in blif format.
#[doc(alias = "Bnet_PrintNetwork")]
pub fn bnet_print_network(net: Option<&BnetNetwork>) {
    let net = match net {
        Some(net) => net,
        None => return,
    };
    printf!(".model {}\n", net.name_str());
    printf!(".inputs");
    print_list(&net.inputs, net.npis as usize);
    printf!(".outputs");
    print_list(&net.outputs, net.npos as usize);
    for latch in &net.latches {
        printf!(".latch");
        print_list(latch, 3);
    }
    for nd in &net.nodes {
        if nd.type_ != BNET_INPUT_NODE && nd.type_ != BNET_PRESENT_STATE_NODE {
            printf!(".names");
            for input in &nd.inputs[..nd.ninp] {
                printf!(" {}", input);
            }
            printf!(" {}\n", nd.name);
            for tl in &nd.f {
                match &tl.values {
                    Some(values) => printf!("{} {}\n", values, 1 - nd.polarity),
                    None => printf!("{}\n", 1 - nd.polarity),
                };
            }
        }
    }
    printf!(".end\n");
}

/// Port of `Bnet_FreeNetwork`: frees a boolean network created by
/// [`bnet_read_network`]. (Dropping the network has the same effect.)
#[doc(alias = "Bnet_FreeNetwork")]
pub fn bnet_free_network(net: BnetNetwork) {
    drop(net);
}

/// How a fanin of a node enters the node's function (the `params ==
/// BNET_LOCAL_DD` / `BNET_GLOBAL_DD` branches shared by
/// `Bnet_BuildNodeBDD`, `buildExorBDD` and `buildMuxBDD`).
///
/// Returns the fanin's function (a referenced projection function for local
/// DDs, the unreferenced global DD otherwise), or `None` on failure.
fn fanin_function(
    dd: &mut DdManager,
    net: &mut BnetNetwork,
    name: &str,
    params: i32,
    nodrop: i32,
) -> Option<DdNode> {
    let auxnd = net.lookup(name)?;
    if params == BNET_LOCAL_DD {
        if net.nodes[auxnd].active == FALSE && bnet_build_node_bdd(dd, net, auxnd, params, nodrop) == 0
        {
            return None;
        }
        let var = dd.read_vars(net.nodes[auxnd].var)?;
        dd.ref_(var);
        Some(var)
    } else {
        // params == BNET_GLOBAL_DD
        if net.nodes[auxnd].dd.is_none() && bnet_build_node_bdd(dd, net, auxnd, params, nodrop) == 0
        {
            return None;
        }
        net.nodes[auxnd].dd
    }
}

/// Associates a new variable with node `nd` if local BDDs are being built
/// and the node has none. This is done at the end, so that the primary
/// inputs tend to get lower indices. Returns false on failure.
fn associate_local_var(dd: &mut DdManager, net: &mut BnetNetwork, nd: usize, params: i32) -> bool {
    if params == BNET_LOCAL_DD && net.nodes[nd].active == FALSE {
        let auxfunc = match dd.bdd_new_var() {
            Some(f) => f,
            None => return false,
        };
        dd.ref_(auxfunc);
        net.nodes[nd].var = dd.node_read_index(auxfunc) as i32;
        net.nodes[nd].active = TRUE;
        dd.iter_deref_bdd(auxfunc);
    }
    true
}

/// Port of `Bnet_BuildNodeBDD`: builds the BDD for the function of a node.
///
/// Builds the BDD for the function of node `nd` and stores it in the `dd`
/// field of the node itself; the reference count of the BDD is incremented.
/// If `params` is `BNET_LOCAL_DD`, the BDD is built in terms of the local
/// inputs to the node; if `BNET_GLOBAL_DD`, in terms of the network primary
/// inputs. Missing fanin BDDs (or variables) are built recursively. C passes
/// the network's symbol table; here the network itself is passed (it owns
/// both the table and the node arena). Returns 1 in case of success; 0
/// otherwise.
#[doc(alias = "Bnet_BuildNodeBDD")]
pub fn bnet_build_node_bdd(
    dd: &mut DdManager,
    net: &mut BnetNetwork,
    nd: usize,
    params: i32,
    nodrop: i32,
) -> i32 {
    if net.nodes[nd].dd.is_some() {
        return 1;
    }

    let func: DdNode;
    let ty = net.nodes[nd].type_;
    if ty == BNET_CONSTANT_NODE {
        if net.nodes[nd].f.is_empty() {
            // constant 0
            func = dd.read_logic_zero();
        } else {
            // either constant depending on the polarity
            func = dd.read_one();
        }
        dd.ref_(func);
    } else if ty == BNET_INPUT_NODE || ty == BNET_PRESENT_STATE_NODE {
        if net.nodes[nd].active == TRUE {
            // a variable is already associated: use it
            func = match dd.read_vars(net.nodes[nd].var) {
                Some(f) => f,
                None => return 0,
            };
        } else {
            // no variable associated: get a new one
            func = match dd.bdd_new_var() {
                Some(f) => f,
                None => return 0,
            };
            net.nodes[nd].var = dd.node_read_index(func) as i32;
            net.nodes[nd].active = TRUE;
        }
        dd.ref_(func);
    } else if build_exor_bdd(dd, net, nd, params, nodrop) != 0 {
        func = net.nodes[nd].dd.expect("buildExorBDD sets nd->dd");
    } else if build_mux_bdd(dd, net, nd, params, nodrop) != 0 {
        func = net.nodes[nd].dd.expect("buildMuxBDD sets nd->dd");
    } else {
        // type == BNET_INTERNAL_NODE or BNET_OUTPUT_NODE
        // Initialize the sum to logical 0.
        let mut sum = dd.read_logic_zero();
        dd.ref_(sum);

        // Build a term for each line of the table and add it to the
        // accumulator (sum).
        let lines: Vec<Option<String>> = net.nodes[nd].f.iter().map(|l| l.values.clone()).collect();
        let inputs = net.nodes[nd].inputs.clone();
        let ninp = net.nodes[nd].ninp;
        for values in &lines {
            // Initialize the product to logical 1.
            let mut prod = dd.read_one();
            dd.ref_(prod);
            // Scan the table line.
            for (i, input) in inputs.iter().enumerate().take(ninp) {
                let c = byte_at(values, i);
                if c == b'-' {
                    continue;
                }
                let mut var = match fanin_function(dd, net, input, params, nodrop) {
                    Some(v) => v,
                    None => return 0,
                };
                if params == BNET_LOCAL_DD {
                    if c == b'0' {
                        var = var.not();
                    }
                } else if c != b'1' {
                    // line->values[i] == '0'
                    var = var.not();
                }
                let tmp = match dd.bdd_and(prod, var) {
                    Some(t) => t,
                    None => return 0,
                };
                dd.ref_(tmp);
                dd.iter_deref_bdd(prod);
                if params == BNET_LOCAL_DD {
                    dd.iter_deref_bdd(var);
                }
                prod = tmp;
            }
            let tmp = match dd.bdd_or(sum, prod) {
                Some(t) => t,
                None => return 0,
            };
            dd.ref_(tmp);
            dd.iter_deref_bdd(sum);
            dd.iter_deref_bdd(prod);
            sum = tmp;
        }
        if !associate_local_var(dd, net, nd, params) {
            return 0;
        }
        func = sum;
    }
    net.nodes[nd].dd = Some(if net.nodes[nd].polarity == 1 { func.not() } else { func });

    if params == BNET_GLOBAL_DD && nodrop == FALSE {
        // Decrease counters for all fanins.
        // When count reaches 0, the DD is freed.
        let inputs = net.nodes[nd].inputs.clone();
        for input in inputs.iter().take(net.nodes[nd].ninp) {
            let auxnd = match net.lookup(input) {
                Some(a) => a,
                None => return 0,
            };
            net.nodes[auxnd].count -= 1;
            if net.nodes[auxnd].count == 0 {
                if let Some(f) = net.nodes[auxnd].dd {
                    dd.iter_deref_bdd(f);
                }
                let t = net.nodes[auxnd].type_;
                if t == BNET_INTERNAL_NODE || t == BNET_CONSTANT_NODE {
                    net.nodes[auxnd].dd = None;
                }
            }
        }
    }
    1
}

/// Port of `Bnet_DfsVariableOrder`: orders the BDD variables by DFS.
///
/// Returns 1 in case of success; 0 otherwise. Uses the visited flags of the
/// nodes.
#[doc(alias = "Bnet_DfsVariableOrder")]
pub fn bnet_dfs_variable_order(dd: &mut DdManager, net: &mut BnetNetwork) -> i32 {
    let roots = match bnet_order_roots(net) {
        Some(r) => r,
        None => return 0,
    };
    for &root in &roots {
        if bnet_dfs_order(dd, net, root) == 0 {
            return 0;
        }
    }
    // Clear visited flags.
    for node in &mut net.nodes {
        node.visited = 0;
    }
    1
}

/// Opens the dump file: `"-"` is standard output.
fn open_dump_file(dfile: &str) -> Option<Box<dyn Write>> {
    if dfile == "-" {
        Some(Box::new(std::io::stdout()))
    } else {
        File::create(dfile)
            .ok()
            .map(|f| Box::new(std::io::BufWriter::new(f)) as Box<dyn Write>)
    }
}

/// Closes a dump file (`fclose`); returns false on error.
fn close_dump_file(mut dfp: Box<dyn Write>) -> bool {
    dfp.flush().is_ok()
}

/// Dispatches on the dump format (the common tail of `Bnet_bddDump` and
/// `Bnet_bddArrayDump`). A `None` input name is C's NULL entry: the dot
/// and DDcal dumps test for it (and print the variable index), the other
/// formats pass it to `%s`, which glibc prints as `(null)`.
fn dump_by_format(
    dd: &mut DdManager,
    outputs: &[DdNode],
    nullable_inames: &[Option<&str>],
    onames: &[&str],
    mname: &str,
    dfp: &mut dyn Write,
    dump_fmt: i32,
) -> i32 {
    let plain: Vec<&str> = nullable_inames.iter().map(|s| s.unwrap_or("(null)")).collect();
    let inames: &[&str] = &plain;
    match dump_fmt {
        1 => dd.dump_blif(outputs.len() as i32, outputs, Some(inames), Some(onames), Some(mname), dfp, 0),
        2 => dd.dump_da_vinci(outputs.len() as i32, outputs, Some(inames), Some(onames), dfp),
        3 => dd.dump_ddcal_nullable(outputs.len() as i32, outputs, Some(nullable_inames), Some(onames), dfp),
        4 => dd.dump_factored_form(outputs.len() as i32, outputs, Some(inames), Some(onames), dfp),
        5 => dd.dump_blif(outputs.len() as i32, outputs, Some(inames), Some(onames), Some(mname), dfp, 1),
        _ => dd.dump_dot_nullable(outputs.len() as i32, outputs, Some(nullable_inames), Some(onames), dfp),
    }
}

/// Port of `Bnet_bddDump`: writes the network BDDs to a file in dot, blif,
/// daVinci, DDcal, factored-form or blif-MV format. If "-" is passed as file
/// name, the BDDs are dumped to the standard output. Returns 1 in case of
/// success; 0 otherwise.
///
/// C leaves the names of variables that are neither inputs nor present
/// states uninitialized; they are `"(null)"` here.
#[doc(alias = "Bnet_bddDump")]
pub fn bnet_bdd_dump(
    dd: &mut DdManager,
    network: &BnetNetwork,
    dfile: &str,
    dump_fmt: i32,
    reencoded: i32,
) -> i32 {
    // Open dump file.
    let mut dfp = match open_dump_file(dfile) {
        Some(f) => f,
        None => return 0,
    };
    let mut retval = bnet_bdd_dump_body(dd, network, &mut *dfp, dump_fmt, reencoded);
    if !close_dump_file(dfp) {
        retval = 0;
    }
    retval
}

fn bnet_bdd_dump_body(
    dd: &mut DdManager,
    network: &BnetNetwork,
    dfp: &mut dyn Write,
    dump_fmt: i32,
    reencoded: i32,
) -> i32 {
    // Initialize data structures.
    let noutputs = network.noutputs as usize;
    let mut outputs: Vec<DdNode> = Vec::with_capacity(noutputs);
    let mut onames: Vec<&str> = Vec::with_capacity(noutputs);
    let mut inames: Vec<&str> = vec!["(null)"; dd.read_size() as usize];

    // Find outputs and their names.
    for latch in &network.latches {
        onames.push(&latch[0]);
        let node = match network.lookup(&latch[0]) {
            Some(n) => n,
            None => return 0,
        };
        match network.nodes[node].dd {
            Some(f) => outputs.push(f),
            None => return 0, // C would pass NULL to the dump function
        }
    }
    for i in 0..network.npos as usize {
        onames.push(&network.outputs[i]);
        let node = match network.lookup(&network.outputs[i]) {
            Some(n) => n,
            None => return 0,
        };
        match network.nodes[node].dd {
            Some(f) => outputs.push(f),
            None => return 0, // C would pass NULL to the dump function
        }
    }
    // C allocates noutputs slots and writes nlatches + npos entries (more
    // than noutputs, past the end of the array, when a next state function
    // is also a primary output); only the first noutputs are dumped.
    outputs.truncate(noutputs);
    onames.truncate(noutputs);

    // Find the input names.
    for i in 0..network.ninputs as usize {
        let node = match network.lookup(&network.inputs[i]) {
            Some(n) => n,
            None => return 0,
        };
        inames[network.nodes[node].var as usize] = &network.inputs[i];
    }
    for latch in &network.latches {
        let node = match network.lookup(&latch[1]) {
            Some(n) => n,
            None => return 0,
        };
        inames[network.nodes[node].var as usize] = &latch[1];
    }

    if reencoded == 1 && dump_fmt == 1 {
        let altnames = match bnet_generate_new_names(Some(&network.hash), network.ninputs) {
            Some(a) => a,
            None => return 0,
        };
        let retval = bnet_dump_reencoding_logic(
            dd,
            network.name_str(),
            &outputs,
            &inames,
            &altnames,
            &onames,
            dfp,
        );
        if retval == 0 {
            return 0;
        }
    }

    // Dump the BDDs.
    let inames: Vec<Option<&str>> = inames.into_iter().map(Some).collect();
    dump_by_format(dd, &outputs, &inames, &onames, network.name_str(), dfp, dump_fmt)
}

/// Port of `Bnet_bddArrayDump`: writes an array of BDDs to a file in dot,
/// blif, DDcal, factored-form, daVinci, or blif-MV format.
///
/// The BDDs and their names are passed as arguments. The inputs and their
/// names are taken from the network. If "-" is passed as file name, the BDDs
/// are dumped to the standard output. The encoding of the format is: 0: dot,
/// 1: blif, 2: da Vinci, 3: ddcal, 4: factored form, 5: blif-MV. Returns 1
/// in case of success; 0 otherwise.
#[doc(alias = "Bnet_bddArrayDump")]
pub fn bnet_bdd_array_dump(
    dd: &mut DdManager,
    network: &BnetNetwork,
    dfile: &str,
    outputs: &[DdNode],
    onames: &[&str],
    dump_fmt: i32,
) -> i32 {
    // Open dump file.
    let mut dfp = match open_dump_file(dfile) {
        Some(f) => f,
        None => return 0,
    };
    let mut retval = 0;
    'endgame: {
        // Initialize data structures.
        let mut inames: Vec<Option<&str>> = vec![None; dd.read_size() as usize];
        // Find the input names.
        for i in 0..network.ninputs as usize {
            let node = match network.lookup(&network.inputs[i]) {
                Some(n) => n,
                None => break 'endgame,
            };
            inames[network.nodes[node].var as usize] = Some(&network.inputs[i]);
        }
        for latch in &network.latches {
            let node = match network.lookup(&latch[1]) {
                Some(n) => n,
                None => break 'endgame,
            };
            inames[network.nodes[node].var as usize] = Some(&latch[1]);
        }
        // Dump the BDDs.
        retval = dump_by_format(dd, outputs, &inames, onames, network.name_str(), &mut *dfp, dump_fmt);
    }
    if !close_dump_file(dfp) {
        retval = 0;
    }
    retval
}

/// Port of `Bnet_ReadOrder`: reads the variable order from a file.
///
/// Returns 1 if successful; 0 otherwise. The BDDs for the primary inputs and
/// present state variables are built.
#[doc(alias = "Bnet_ReadOrder")]
pub fn bnet_read_order(
    dd: &mut DdManager,
    ord_file: Option<&str>,
    net: &mut BnetNetwork,
    loc_glob: i32,
    nodrop: i32,
) -> i32 {
    let ord_file = match ord_file {
        Some(f) => f,
        None => return 0,
    };
    let mut dict: StTable<String, ()> = StTable::new_str();

    let file = match File::open(ord_file) {
        Ok(f) => f,
        Err(_) => {
            eprintf!("Unable to open {}\n", ord_file);
            return 0;
        }
    };
    let mut fp = std::io::BufReader::new(file);

    loop {
        let name = match fscanf_word(&mut fp) {
            ScanResult::Eof => break,
            ScanResult::Word(w) => w,
        };
        if name.len() > MAXLENGTH {
            return 0;
        }
        // There should be a node named "name" in the network.
        let node = match net.lookup(&name) {
            Some(n) => n,
            None => {
                eprintf!("Unknown name in order file ({})\n", name);
                return 0;
            }
        };
        // A name should not appear more than once in the order.
        if dict.is_member(&name) {
            eprintf!("Duplicate name in order file ({})\n", name);
            return 0;
        }
        // The name should correspond to a primary input or present state.
        let t = net.nodes[node].type_;
        if t != BNET_INPUT_NODE && t != BNET_PRESENT_STATE_NODE {
            eprintf!("{} has the wrong type ({})\n", name, t);
            return 0;
        }
        // Insert in table.
        dict.insert(net.nodes[node].name.clone(), ());
        let result = bnet_build_node_bdd(dd, net, node, loc_glob, nodrop);
        if result == 0 {
            eprintf!("Construction of BDD failed\n");
            return 0;
        }
    }

    // The number of names in the order file should match exactly the
    // number of primary inputs and present states.
    if dict.count() != net.ninputs {
        eprintf!("Order incomplete: {} names instead of {}\n", dict.count(), net.ninputs);
        return 0;
    }
    1
}

/// Port of `Bnet_PrintOrder`: prints the order of the DD variables of a
/// network. Only primary inputs and present states are printed. Returns 1 if
/// successful; 0 otherwise.
#[doc(alias = "Bnet_PrintOrder")]
pub fn bnet_print_order(net: &BnetNetwork, dd: &DdManager) -> i32 {
    let nvars = dd.read_size() as usize;
    let mut names: Vec<Option<&str>> = vec![None; nvars];
    let pis = net.inputs.iter().take(net.npis as usize);
    let pss = net.latches.iter().map(|l| &l[1]);
    for name in pis.chain(pss) {
        let node = match net.lookup(name) {
            Some(n) => n,
            None => return 0,
        };
        if net.nodes[node].dd.is_none() {
            return 0;
        }
        let level = dd.read_perm(net.nodes[node].var);
        names[level as usize] = Some(&net.nodes[node].name);
    }
    let mut j = 0;
    for name in names.iter().flatten() {
        if j % 8 == 0 && j != 0 && !printf!("\n") {
            return 0;
        }
        if !printf!("{} ", name) {
            return 0;
        }
        j += 1;
    }
    if !printf!("\n") {
        return 0;
    }
    1
}

/*---------------------------------------------------------------------------*/
/* Definition of static functions                                            */
/*---------------------------------------------------------------------------*/

/// Port of `printList`: prints the first `n` strings of a list to the
/// standard output, each preceded by a space, then a newline.
fn print_list<S: AsRef<str>>(list: &[S], n: usize) {
    for s in list.iter().take(n) {
        printf!(" {}", s.as_ref());
    }
    printf!("\n");
}

/// Port of `bnetGenerateNewNames`: generates `n` names not currently in a
/// symbol table (if one is given). The names are unique across calls.
fn bnet_generate_new_names(hash: Option<&StTable<String, usize>>, n: i32) -> Option<Vec<String>> {
    if n < 1 {
        return None;
    }
    let mut list = Vec::with_capacity(n as usize);
    for _ in 0..n {
        let name = loop {
            let k = NEW_NAME_NUMBER.with(|c| {
                let v = c.get();
                c.set(v.wrapping_add(1));
                v
            });
            let name = format!("var{}", k);
            if !hash.is_some_and(|h| h.is_member(&name)) {
                break name;
            }
        };
        list.push(name);
    }
    Some(list)
}

/// Writes `s` to `fp`; false where C's `fprintf` returns `EOF`.
fn put(fp: &mut dyn Write, s: &str) -> bool {
    fp.write_all(s.as_bytes()).is_ok()
}

/// Port of `bnetDumpReencodingLogic`: writes blif for the reencoding logic.
fn bnet_dump_reencoding_logic(
    dd: &mut DdManager,
    mname: &str,
    outputs: &[DdNode],
    inames: &[&str],
    altnames: &[String],
    onames: &[&str],
    fp: &mut dyn Write,
) -> i32 {
    let nvars = dd.read_size() as usize;
    let noutputs = outputs.len();

    let support = match bnet_find_vector_support(dd, outputs) {
        Some(s) => s,
        None => return 0,
    };
    let alt = |i: usize| altnames.get(i).map(String::as_str).unwrap_or("(null)");

    let ok = (|| {
        // Write the header (.model .inputs .outputs).
        if !put(fp, &format!(".model {}.global\n.inputs", mname)) {
            return false;
        }
        for (i, iname) in inames.iter().enumerate().take(nvars) {
            if i % 8 == 0 && i != 0 && !put(fp, " \\\n") {
                return false;
            }
            if !put(fp, &format!(" {}", iname)) {
                return false;
            }
        }

        // Write the .output line.
        if !put(fp, "\n.outputs") {
            return false;
        }
        for (i, oname) in onames.iter().enumerate().take(noutputs) {
            if i % 8 == 0 && i != 0 && !put(fp, " \\\n") {
                return false;
            }
            if !put(fp, &format!(" {}", oname)) {
                return false;
            }
        }
        if !put(fp, "\n") {
            return false;
        }

        // Instantiate main subcircuit.
        if !put(fp, &format!("\n.subckt {}", mname)) {
            return false;
        }
        for i in 0..nvars {
            if i % 8 == 0 && i != 0 && !put(fp, " \\\n") {
                return false;
            }
            if support[i] == 1 && !put(fp, &format!(" {}={}", inames[i], alt(i))) {
                return false;
            }
        }
        for (i, oname) in onames.iter().enumerate().take(noutputs) {
            if i % 8 == 0 && i != 0 && !put(fp, " \\\n") {
                return false;
            }
            if !put(fp, &format!(" {}={}", oname, oname)) {
                return false;
            }
        }
        if !put(fp, "\n") {
            return false;
        }

        // Instantiate reencoding subcircuit.
        if !put(fp, &format!("\n.subckt {}.reencode", mname)) {
            return false;
        }
        for (i, iname) in inames.iter().enumerate().take(nvars) {
            if i % 8 == 0 && i != 0 && !put(fp, " \\\n") {
                return false;
            }
            if !put(fp, &format!(" {}={}", iname, iname)) {
                return false;
            }
        }
        if !put(fp, " \\\n") {
            return false;
        }
        for i in 0..nvars {
            if i % 8 == 0 && i != 0 && !put(fp, " \\\n") {
                return false;
            }
            if support[i] == 1 && !put(fp, &format!(" {}={}", alt(i), alt(i))) {
                return false;
            }
        }
        if !put(fp, "\n") {
            return false;
        }

        // Write trailer.
        if !put(fp, ".end\n\n") {
            return false;
        }
        true
    })();
    if !ok {
        return 0;
    }

    // Write reencoding subcircuit. (C compares the result with EOF, so a
    // failure here is not reported.)
    let _ = bnet_blif_write_reencode(dd, mname, inames, altnames, &support, fp);
    1
}

/// Port of `bnetBlifWriteReencode`: writes blif for the reencoding logic.
/// Exclusive NORs with more than two inputs are decomposed into cascaded
/// two-input gates. Returns 1 if successful; 0 otherwise.
fn bnet_blif_write_reencode(
    dd: &mut DdManager,
    mname: &str,
    inames: &[&str],
    altnames: &[String],
    support: &[i32],
    fp: &mut dyn Write,
) -> i32 {
    let nvars = dd.read_size() as usize;
    let alt = |i: usize| altnames.get(i).map(String::as_str).unwrap_or("(null)");

    // Write the header (.model .inputs .outputs).
    if !put(fp, &format!(".model {}.reencode\n.inputs", mname)) {
        return 0;
    }
    for (i, iname) in inames.iter().enumerate().take(nvars) {
        if i % 8 == 0 && i != 0 && !put(fp, " \\\n") {
            return 0;
        }
        if !put(fp, &format!(" {}", iname)) {
            return 0;
        }
    }

    // Write the .output line.
    if !put(fp, "\n.outputs") {
        return 0;
    }
    for i in 0..nvars {
        if i % 8 == 0 && i != 0 && !put(fp, " \\\n") {
            return 0;
        }
        if support[i] == 1 && !put(fp, &format!(" {}", alt(i))) {
            return 0;
        }
    }
    if !put(fp, "\n") {
        return 0;
    }

    // Instantiate exclusive nors.
    for i in 0..nvars {
        let mut in1: String = String::new();
        let mut in2: String = String::new();
        if support[i] == 0 {
            continue;
        }
        let mut ninp = 0;
        for (j, iname) in inames.iter().enumerate().take(nvars) {
            if dd.read_linear(i as i32, j as i32) != 0 {
                match ninp {
                    0 => {
                        in1 = iname.to_string();
                        ninp += 1;
                    }
                    1 => {
                        in2 = iname.to_string();
                        ninp += 1;
                    }
                    2 => {
                        let oname = match bnet_generate_new_names(None, 1) {
                            Some(o) => o,
                            None => return 0,
                        };
                        if !put(fp, &format!(".names {} {} {}\n11 1\n00 1\n", in1, in2, oname[0])) {
                            return 0;
                        }
                        in1 = oname[0].clone();
                        in2 = iname.to_string();
                    }
                    _ => return 0,
                }
            }
        }
        match ninp {
            1 => {
                if !put(fp, &format!(".names {} {}\n1 1\n", in1, alt(i))) {
                    return 0;
                }
            }
            2 => {
                if !put(fp, &format!(".names {} {} {}\n11 1\n00 1\n", in1, in2, alt(i))) {
                    return 0;
                }
            }
            _ => return 0,
        }
    }

    // Write trailer.
    if !put(fp, "\n.end\n\n") {
        return 0;
    }
    1
}

/// Port of `bnetFindVectorSupport`: finds the support of a list of DDs, as
/// an array indexed by variable index (1 if in the support).
fn bnet_find_vector_support(dd: &mut DdManager, list: &[DdNode]) -> Option<Vec<i32>> {
    let nvars = dd.read_size() as usize;
    // Build an array with the support of the functions in list.
    let mut array = vec![0; nvars];

    // Take the union of the supports of each output function.
    for &f in list {
        let support = dd.support(f)?;
        dd.ref_(support);
        let mut scan = support;
        while dd.is_constant(scan) == 0 {
            array[dd.node_read_index(scan) as usize] = 1;
            scan = dd.t(scan);
        }
        dd.iter_deref_bdd(support);
    }
    Some(array)
}

/// Port of `buildExorBDD`: checks whether a function is a XOR with 2 or 3
/// inputs. If so, it builds the BDD. Returns 1 if the BDD has been built; 0
/// otherwise.
fn build_exor_bdd(dd: &mut DdManager, net: &mut BnetNetwork, nd: usize, params: i32, nodrop: i32) -> i32 {
    let ninp = net.nodes[nd].ninp;
    if !(2..=3).contains(&ninp) {
        return 0;
    }

    let mut nlines: i32 = 1 << (ninp - 1);
    // C never sets an element of check, so the duplicate test never fires.
    let check = [0i32; 8];
    for line in &net.nodes[nd].f {
        let mut num: usize = 0;
        let mut count = 0;
        nlines -= 1;
        for i in 0..ninp {
            num <<= 1;
            let c = byte_at(&line.values, i);
            if c == b'-' {
                return 0;
            } else if c == b'1' {
                count += 1;
                num += 1;
            }
        }
        if count & 1 == 0 {
            return 0;
        }
        if check[num] != 0 {
            return 0;
        }
    }
    if nlines != 0 {
        return 0;
    }

    // Initialize the exclusive sum to logical 0.
    let mut func = dd.read_logic_zero();
    dd.ref_(func);

    // Scan the inputs.
    let inputs = net.nodes[nd].inputs.clone();
    for input in inputs.iter().take(ninp) {
        let var = match fanin_function(dd, net, input, params, nodrop) {
            Some(v) => v,
            None => return 0,
        };
        let tmp = match dd.bdd_xor(func, var) {
            Some(t) => t,
            None => return 0,
        };
        dd.ref_(tmp);
        dd.iter_deref_bdd(func);
        if params == BNET_LOCAL_DD {
            dd.iter_deref_bdd(var);
        }
        func = tmp;
    }
    net.nodes[nd].dd = Some(func);

    if !associate_local_var(dd, net, nd, params) {
        return 0;
    }
    1
}

/// Port of `buildMuxBDD`: checks whether a function is a 2-to-1
/// multiplexer. If so, it builds the BDD. Returns 1 if the BDD has been
/// built; 0 otherwise.
fn build_mux_bdd(dd: &mut DdManager, net: &mut BnetNetwork, nd: usize, params: i32, nodrop: i32) -> i32 {
    let node = &net.nodes[nd];
    if node.ninp != 3 || node.f.is_empty() {
        return 0;
    }
    let mut values: [Option<String>; 2] = [None, None];
    let mut mux = [0usize; 2];
    let mut phase = [false; 2];
    let mut nlines = 0;
    let mut control_c: i32 = -1;
    let mut control_r: i32 = -1;

    for line in &node.f {
        let mut dc = false;
        if nlines > 1 {
            return 0;
        }
        values[nlines] = line.values.clone();
        for j in 0..3 {
            if byte_at(&values[nlines], j) == b'-' {
                if dc {
                    return 0;
                }
                dc = true;
            }
        }
        if !dc {
            return 0;
        }
        nlines += 1;
    }
    if nlines != 2 {
        return 0;
    }
    // At this point we know we have: 3 inputs, 2 lines, 1 dash in each
    // line. If the two dashes are not in the same column, then there is
    // exactly one column without dashes: the control column.
    for j in 0..3 {
        let a = byte_at(&values[0], j);
        let b = byte_at(&values[1], j);
        if a == b'-' && b == b'-' {
            return 0;
        }
        if a != b'-' && b != b'-' {
            if a == b {
                return 0;
            }
            control_c = j as i32;
            control_r = i32::from(a == b'0');
        }
    }
    assert!(control_c != -1 && control_r != -1);
    // At this point we know that there is indeed no column with two dashes.
    // The control column has been identified, and we know that its two
    // elements are different.
    let cr = control_r as usize;
    for j in 0..3 {
        if j as i32 == control_c {
            continue;
        }
        let v = byte_at(&values[cr], j);
        let w = byte_at(&values[1 - cr], j);
        if v == b'1' {
            mux[0] = j;
            phase[0] = false;
        } else if v == b'0' {
            mux[0] = j;
            phase[0] = true;
        } else if w == b'1' {
            mux[1] = j;
            phase[1] = false;
        } else if w == b'0' {
            mux[1] = j;
            phase[1] = true;
        }
    }

    // Get the inputs.
    let inputs = net.nodes[nd].inputs.clone();
    let f = match fanin_function(dd, net, &inputs[control_c as usize], params, nodrop) {
        Some(f) => f,
        None => return 0,
    };
    let g = match fanin_function(dd, net, &inputs[mux[0]], params, nodrop) {
        Some(g) => g,
        None => return 0,
    };
    let g = g.not_cond(phase[0]);
    let h = match fanin_function(dd, net, &inputs[mux[1]], params, nodrop) {
        Some(h) => h,
        None => return 0,
    };
    let h = h.not_cond(phase[1]);
    let func = match dd.bdd_ite(f, g, h) {
        Some(func) => func,
        None => return 0,
    };
    dd.ref_(func);
    if params == BNET_LOCAL_DD {
        dd.iter_deref_bdd(f);
        dd.iter_deref_bdd(g);
        dd.iter_deref_bdd(h);
    }
    net.nodes[nd].dd = Some(func);

    if !associate_local_var(dd, net, nd, params) {
        return 0;
    }
    1
}

/// Port of `bnetSetLevel`: sets the level of each node. Returns 1 if
/// successful; 0 otherwise. Changes the level and visited fields of the
/// nodes it visits.
fn bnet_set_level(net: &mut BnetNetwork) -> i32 {
    // Recursively visit nodes. This is pretty inefficient, because we visit
    // all nodes in this loop, and most of them in the recursive calls to
    // bnetLevelDFS. However, this approach guarantees that all nodes will be
    // reached even if there are dangling outputs.
    for k in 0..net.nodes.len() {
        if bnet_level_dfs(net, k) == 0 {
            return 0;
        }
    }
    // Clear visited flags.
    for node in &mut net.nodes {
        node.visited = 0;
    }
    1
}

/// Port of `bnetLevelDFS`: does a DFS from a node setting the level field.
/// Returns 1 if successful; 0 otherwise.
fn bnet_level_dfs(net: &mut BnetNetwork, node: usize) -> i32 {
    if net.nodes[node].visited == 1 {
        return 1;
    }
    net.nodes[node].visited = 1;

    // Graphical sources have level 0. This is the final value if the node
    // has no fan-ins. Otherwise the successive loop will increase the level.
    net.nodes[node].level = 0;
    for i in 0..net.nodes[node].ninp {
        let auxnd = match net.lookup(&net.nodes[node].inputs[i]) {
            Some(a) => a,
            None => return 0,
        };
        if bnet_level_dfs(net, auxnd) == 0 {
            return 0;
        }
        if net.nodes[auxnd].level >= net.nodes[node].level {
            net.nodes[node].level = 1 + net.nodes[auxnd].level;
        }
    }
    1
}

/// Port of `bnetOrderRoots`: orders network roots for variable ordering.
/// Returns the ordered outputs and next state variables if successful;
/// `None` otherwise.
fn bnet_order_roots(net: &BnetNetwork) -> Option<Vec<usize>> {
    let noutputs = net.noutputs as usize;
    let mut nodes = Vec::with_capacity(noutputs);
    // Find output names and levels.
    for name in net.outputs.iter().take(noutputs) {
        nodes.push(net.lookup(name)?);
    }
    util_qsort(&mut nodes, |&x, &y| bnet_level_compare(net, x, y));
    Some(nodes)
}

/// Port of `bnetLevelCompare`: comparison function used by qsort to order
/// nodes by decreasing level.
fn bnet_level_compare(net: &BnetNetwork, x: usize, y: usize) -> i32 {
    net.nodes[y].level - net.nodes[x].level
}

/// Port of `bnetDfsOrder`: does a DFS from a node ordering the inputs.
/// Returns 1 if successful; 0 otherwise. Changes visited fields of the nodes
/// it visits.
fn bnet_dfs_order(dd: &mut DdManager, net: &mut BnetNetwork, node: usize) -> i32 {
    if net.nodes[node].visited == 1 {
        return 1;
    }
    net.nodes[node].visited = 1;
    let t = net.nodes[node].type_;
    if t == BNET_INPUT_NODE || t == BNET_PRESENT_STATE_NODE {
        let f = match dd.bdd_new_var() {
            Some(f) => f,
            None => return 0,
        };
        net.nodes[node].dd = Some(f);
        dd.ref_(f);
        net.nodes[node].active = TRUE;
        net.nodes[node].var = dd.node_read_index(f) as i32;
        return 1;
    }

    let mut fanins = Vec::with_capacity(net.nodes[node].ninp);
    for i in 0..net.nodes[node].ninp {
        match net.lookup(&net.nodes[node].inputs[i]) {
            Some(a) => fanins.push(a),
            None => return 0,
        }
    }
    {
        let netr: &BnetNetwork = net;
        util_qsort(&mut fanins, |&x, &y| bnet_level_compare(netr, x, y));
    }
    for &fanin in &fanins {
        if bnet_dfs_order(dd, net, fanin) == 0 {
            return 0;
        }
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexer_tokens_and_comments() {
        let mut input: &[u8] = b"# comment\n.model  a\t b\n.inputs x \\\n  y\n";
        assert_eq!(read_string(&mut input).as_deref(), Some(".model"));
        assert_eq!(read_string(&mut input).as_deref(), Some("a"));
        assert_eq!(read_string(&mut input).as_deref(), Some("b"));
        assert_eq!(read_string(&mut input).as_deref(), Some(".inputs"));
        assert_eq!(read_list(&mut input), Some(vec!["x".to_string(), "y".to_string()]));
        assert_eq!(read_string(&mut input), None);
    }

    #[test]
    fn last_line_without_newline_loses_last_char() {
        // C chops the last character of every line returned by fgets.
        let mut input: &[u8] = b".end";
        assert_eq!(read_string(&mut input).as_deref(), Some(".en"));
    }
}
