//! Utility functions for ZDDs (port of `cuddZddUtil.c`).
//!
//! Printing, path enumeration, support, and dot dumps. Node IDs printed by
//! `cuddZddP` and `Cudd_zddDumpDot` are derived from arena indices instead
//! of addresses (as in the core's `cuddP`), so they differ from C's and
//! need a filter when outputs are compared.

use std::collections::HashSet;
use std::io::Write;

use super::cudd_h::*;
use super::cudd_int::*;
use super::port_util::fmt_g;
use super::util::DdGen;

/// C's `printf("%#" PRIxPTR, x)`: `0x` prefix except for zero.
fn fmt_hash_x(x: u64) -> String {
    if x == 0 {
        "0".to_string()
    } else {
        format!("0x{:x}", x)
    }
}

/// `sizeof(DdNode)` in pseudo-address units: [`DdNode::ptr`] is the arena
/// index shifted left by 4.
const PSEUDO_NODE_SIZE: u64 = 16;

impl DdManager {
    /*-----------------------------------------------------------------------*/
    /* Definition of exported functions                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `Cudd_zddPrintMinterm`: prints a disjoint sum of product form
    /// for a ZDD. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "Cudd_zddPrintMinterm")]
    pub fn zdd_print_minterm(&mut self, node: DdNode) -> i32 {
        let size = self.size_z as usize;
        let mut list = vec![3; size]; /* bogus value should disappear */
        self.zdd_print_minterm_aux(node, 0, &mut list);
        1
    }

    /// Port of `Cudd_zddPrintCover`: prints a sum of products from a ZDD
    /// representing a cover. Returns 1 if successful; 0 otherwise (also if
    /// the number of ZDD variables is odd).
    #[doc(alias = "Cudd_zddPrintCover")]
    pub fn zdd_print_cover(&mut self, node: DdNode) -> i32 {
        let size = self.size_z as usize;
        if size % 2 != 0 {
            return 0; /* number of variables should be even */
        }
        let mut list = vec![3; size]; /* bogus value should disappear */
        self.zdd_print_cover_aux(node, 0, &mut list);
        1
    }

    /// Port of `Cudd_zddPrintDebug`: prints to the standard output a ZDD and
    /// its statistics.
    ///
    /// The statistics include the number of nodes and the number of
    /// minterms. (The number of minterms is also the number of combinations
    /// in the set.) The statistics are printed if pr > 0. Specifically:
    /// pr = 0 prints nothing; pr = 1 prints counts of nodes and minterms;
    /// pr = 2 prints counts + disjoint sum of products; pr = 3 prints
    /// counts + list of nodes; pr > 3 prints counts + disjoint sum of
    /// products + list of nodes. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "Cudd_zddPrintDebug")]
    pub fn zdd_print_debug(&mut self, f: DdNode, n: i32, pr: i32) -> i32 {
        let empty = self.dd_zero();
        let mut retval = 1;

        if f == empty && pr > 0 {
            let _ = write!(self.out, ": is the empty ZDD\n");
            let _ = self.out.flush();
            return 1;
        }

        if pr > 0 {
            let nodes = self.zdd_dag_size(f);
            if nodes == CUDD_OUT_OF_MEM {
                retval = 0;
            }
            let minterms = self.zdd_count_minterm(f, n);
            if minterms == CUDD_OUT_OF_MEM as f64 {
                retval = 0;
            }
            let _ = write!(self.out, ": {} nodes {} minterms\n", nodes, fmt_g(minterms));
            if pr > 2 && self.cudd_zdd_p(f) == 0 {
                retval = 0;
            }
            if pr == 2 || pr > 3 {
                if self.zdd_print_minterm(f) == 0 {
                    retval = 0;
                }
                let _ = write!(self.out, "\n");
            }
            let _ = self.out.flush();
        }
        retval
    }

    /// Port of `Cudd_zddFirstPath`: finds the first path of a ZDD.
    ///
    /// Defines an iterator on the paths of a ZDD and finds its first path.
    /// A path is represented as an array of literals, which are integers in
    /// {0, 1, 2}; 0 represents an else arc out of a node, 1 represents a then
    /// arc out of a node, and 2 stands for the absence of a node. The size
    /// of the array equals the number of variables in the manager at the
    /// time `Cudd_zddFirstPath` is called. The path (`*path` in C) is
    /// [`DdGen::cube`]. The paths that end in the empty terminal are not
    /// enumerated. Returns `None` if `f` is NULL (C also returns NULL if
    /// allocation fails); check [`DdGen::is_gen_empty`] for the existence of
    /// a first path.
    #[doc(alias = "Cudd_zddFirstPath")]
    pub fn zdd_first_path(&self, f: DdNode) -> Option<DdGen> {
        /* Sanity Check. */
        if f.is_null() {
            return None;
        }

        /* Allocate generator an initialize it. */
        let nvars = self.size_z as usize;
        let mut gen = DdGen {
            type_: CUDD_GEN_ZDD_PATHS,
            status: CUDD_GEN_EMPTY,
            cube: vec![2; nvars],
            value: DD_ZERO_VAL,
            size: 0,
            sp: 0,
            /* The maximum stack depth is one plus the number of variables.
            ** because a path may have nodes at all levels, including the
            ** constant level.
            */
            stack: vec![DdNode::NULL; nvars + 1],
            node: DdNode::NULL,
        };

        /* Find the first path of the ZDD. */
        gen.stack[gen.sp] = f;
        gen.sp += 1;

        self.zdd_path_descend(&mut gen);
        Some(gen)
    }

    /// Port of `Cudd_zddNextPath`: generates the next path of a ZDD.
    ///
    /// Returns 0 if the enumeration is completed; 1 otherwise (the path is
    /// then [`DdGen::cube`]).
    #[doc(alias = "Cudd_zddNextPath")]
    pub fn zdd_next_path(&self, gen: &mut DdGen) -> i32 {
        /* Backtrack from previously reached terminal node. */
        loop {
            if gen.sp == 1 {
                /* The current node has no predecessor. */
                gen.status = CUDD_GEN_EMPTY;
                gen.sp -= 1;
                return 0;
            }
            let top = gen.stack[gen.sp - 1];
            let prev = gen.stack[gen.sp - 2].regular();
            let next = self.cudd_t(prev);
            if next != top {
                /* follow the then branch next */
                gen.cube[self.index_of(prev) as usize] = 1;
                gen.stack[gen.sp - 1] = next;
                break;
            }
            /* Pop the stack and try again. */
            gen.cube[self.index_of(prev) as usize] = 2;
            gen.sp -= 1;
        }

        self.zdd_path_descend(gen);
        if gen.status == CUDD_GEN_EMPTY {
            return 0;
        }
        1
    }

    /// The `while (1)` descent loop that `Cudd_zddFirstPath` and
    /// `Cudd_zddNextPath` both spell out (the code up to the `done:` label):
    /// walks down (else branch first, pushed complemented as in C) to the
    /// next non-empty terminal, backtracking as needed. Sets `gen.status`.
    fn zdd_path_descend(&self, gen: &mut DdGen) {
        let zero = self.dd_zero();
        loop {
            let mut top = gen.stack[gen.sp - 1];
            if !self.is_constant_int(top.regular()) {
                /* Take the else branch first. */
                gen.cube[self.index_of(top) as usize] = 0;
                let next = self.cudd_e(top.regular());
                gen.stack[gen.sp] = next.not();
                gen.sp += 1;
            } else if top.regular() == zero {
                /* Backtrack. */
                loop {
                    if gen.sp == 1 {
                        /* The current node has no predecessor. */
                        gen.status = CUDD_GEN_EMPTY;
                        gen.sp -= 1;
                        return;
                    }
                    let prev = gen.stack[gen.sp - 2].regular();
                    let next = self.cudd_t(prev);
                    if next != top {
                        /* follow the then branch next */
                        gen.cube[self.index_of(prev) as usize] = 1;
                        gen.stack[gen.sp - 1] = next;
                        break;
                    }
                    /* Pop the stack and try again. */
                    gen.cube[self.index_of(prev) as usize] = 2;
                    gen.sp -= 1;
                    top = gen.stack[gen.sp - 1];
                }
            } else {
                gen.status = CUDD_GEN_NONEMPTY;
                gen.value = self.cudd_v(top.regular());
                return;
            }
        }
    }

    /// Port of `Cudd_zddCoverPathToString`: converts a path of a ZDD
    /// representing a cover to a string.
    ///
    /// The string represents an implicant of the cover. The path is
    /// typically produced by `Cudd_zddForeachPath`. Returns `None` if the
    /// number of ZDD variables is odd (C also returns NULL if allocation
    /// fails). C writes into `str` if given; the port returns a new string.
    #[doc(alias = "Cudd_zddCoverPathToString")]
    pub fn zdd_cover_path_to_string(&self, path: &[i32]) -> Option<String> {
        let mut nvars = self.size_z;

        if nvars & 1 != 0 {
            return None;
        }
        nvars >>= 1;
        let mut res = String::with_capacity(nvars as usize);
        for i in 0..nvars as usize {
            let v = (path[2 * i] << 2) | path[2 * i + 1];
            let c = match v {
                0 | 2 | 8 | 10 => '-',
                1 | 9 => '0',
                4 | 6 => '1',
                _ => '?',
            };
            res.push(c);
        }
        Some(res)
    }

    /// Port of `Cudd_zddSupport`: finds the variables on which a ZDD depends.
    ///
    /// Returns a BDD consisting of the product of the variables if
    /// successful; `None` otherwise.
    #[doc(alias = "Cudd_zddSupport")]
    pub fn zdd_support(&mut self, f: DdNode) -> Option<DdNode> {
        /* Allocate and initialize support array for ddSupportStep. */
        let size = std::cmp::max(self.size, self.size_z) as usize;
        let mut support = vec![0i32; size];

        /* Compute support and clean up markers. */
        self.zdd_support_step(f.regular(), &mut support);
        self.zdd_clear_flag(f.regular());

        /* Transform support from array to cube. */
        let mut res;
        loop {
            self.reordered = 0;
            let mut r = Some(self.dd_one());
            self.cudd_ref(self.dd_one());
            let mut j = size as i32 - 1;
            while j >= 0 {
                /* for each level bottom-up */
                let i = if j >= self.size { j } else { self.invperm[j as usize] };
                if support[i as usize] == 1 {
                    let cur = r.unwrap();
                    /* The following call to cuddUniqueInter is guaranteed
                    ** not to trigger reordering because the node we look up
                    ** already exists. */
                    let one = self.one;
                    let var = self
                        .cudd_unique_inter(i, one, one.not())
                        .expect("cuddUniqueInter on an existing variable");
                    self.cudd_ref(var);
                    let tmp = match self.cudd_bdd_and_recur(cur, var) {
                        Some(t) => t,
                        None => {
                            self.recursive_deref(cur);
                            self.recursive_deref(var);
                            r = None;
                            break;
                        }
                    };
                    self.cudd_ref(tmp);
                    self.recursive_deref(cur);
                    self.recursive_deref(var);
                    r = Some(tmp);
                }
                j -= 1;
            }
            res = r;
            if self.reordered != 1 {
                break;
            }
        }

        if let Some(r) = res {
            self.cudd_deref(r);
        }
        self.timeout_handler_check();
        res
    }

    /// Port of `Cudd_zddDumpDot`: writes a dot file representing the
    /// argument ZDDs.
    ///
    /// Writes a file representing the argument ZDDs in a format suitable for
    /// the graph drawing program dot. Returns 1 in case of success; 0
    /// otherwise (e.g., out-of-memory, file system full). Node names are
    /// derived from arena indices (C: addresses), so they differ from C.
    #[doc(alias = "Cudd_zddDumpDot")]
    pub fn zdd_dump_dot(
        &mut self,
        n: i32,
        f: &[DdNode],
        inames: Option<&[&str]>,
        onames: Option<&[&str]>,
        fp: &mut dyn Write,
    ) -> i32 {
        match self.zdd_dump_dot_body(n, f, inames, onames, fp) {
            Ok(r) => r,
            Err(_) => 0,
        }
    }

    /// Body of `Cudd_zddDumpDot`; an I/O error is a `fprintf` returning EOF
    /// (C then returns 0).
    fn zdd_dump_dot_body(
        &mut self,
        n: i32,
        f: &[DdNode],
        inames: Option<&[&str]>,
        onames: Option<&[&str]>,
        fp: &mut dyn Write,
    ) -> std::io::Result<i32> {
        let nvars = self.size_z as usize;
        let n = n as usize;

        /* Build a bit array with the support of f. */
        let mut sorted = vec![0i32; nvars];

        /* Take the union of the supports of each output function. */
        for &fi in f.iter().take(n) {
            let support = match self.zdd_support(fi) {
                Some(s) => s,
                None => return Ok(0),
            };
            self.cudd_ref(support);
            let mut scan = support;
            while !self.is_constant_int(scan) {
                sorted[self.index_of(scan) as usize] = 1;
                scan = self.cudd_t(scan);
            }
            self.recursive_deref(support);
        }

        /* Initialize symbol table for visited nodes. */
        let mut visited: HashSet<DdNode> = HashSet::new();

        /* Collect all the nodes of this DD in the symbol table. */
        for &fi in f.iter().take(n) {
            if self.zdd_dot_collect_nodes(fi, &mut visited) == 0 {
                return Ok(0);
            }
        }

        /* Find how many most significant hex digits are identical
        ** in the addresses of all the nodes. Build a mask based
        ** on this knowledge, so that digits that carry no information
        ** will not be printed. This is done in two steps.
        **  1. We scan the symbol table to find the bits that differ
        **     in at least 2 addresses.
        **  2. We choose one of the possible masks. There are 8 possible
        **     masks for 32-bit integer, and 16 possible masks for 64-bit
        **     integers.
        */

        /* Find the bits that are different. */
        let ref_addr = f[0].ptr();
        let mut diff: u64 = 0;
        for scan in visited.iter() {
            diff |= ref_addr ^ scan.ptr();
        }

        /* Choose the mask. */
        let mut mask: u64 = 0;
        let mut i = 0;
        while i < 64 {
            mask = (1u64 << i).wrapping_sub(1);
            if diff <= mask {
                break;
            }
            i += 4;
        }
        let name = |p: DdNode| fmt_hash_x((mask & p.ptr()) / PSEUDO_NODE_SIZE);

        /* Write the header and the global attributes. */
        write!(fp, "digraph \"ZDD\" {{\n")?;
        write!(fp, "size = \"7.5,10\"\ncenter = true;\nedge [dir = none];\n")?;

        /* Write the input name subgraph by scanning the support array. */
        write!(fp, "{{ node [shape = plaintext];\n")?;
        write!(fp, "  edge [style = invis];\n")?;
        /* We use a name ("CONST NODES") with an embedded blank, because
        ** it is unlikely to appear as an input name.
        */
        write!(fp, "  \"CONST NODES\" [style = invis];\n")?;
        for i in 0..nvars {
            let ip = self.invperm_z[i] as usize;
            if sorted[ip] != 0 {
                match inames {
                    None => write!(fp, "\" {} \" -> ", ip)?,
                    Some(names) => write!(fp, "\" {} \" -> ", names[ip])?,
                }
            }
        }
        write!(fp, "\"CONST NODES\"; \n}}\n")?;

        /* Write the output node subgraph. */
        write!(fp, "{{ rank = same; node [shape = box]; edge [style = invis];\n")?;
        for i in 0..n {
            match onames {
                None => write!(fp, "\"F{}\"", i)?,
                Some(names) => write!(fp, "\"  {}  \"", names[i])?,
            }
            if i == n - 1 {
                write!(fp, "; }}\n")?;
            } else {
                write!(fp, " -> ")?;
            }
        }

        /* Write rank info: All nodes with the same index have the same rank. */
        for i in 0..nvars {
            let ip = self.invperm_z[i] as usize;
            if sorted[ip] != 0 {
                write!(fp, "{{ rank = same; ")?;
                match inames {
                    None => write!(fp, "\" {} \";\n", ip)?,
                    Some(names) => write!(fp, "\" {} \";\n", names[ip])?,
                }
                let slots = self.subtable_z[i].slots as usize;
                for j in 0..slots {
                    let mut scan = self.subtable_z[i].nodelist[j];
                    while !scan.is_null() {
                        if visited.contains(&scan) {
                            write!(fp, "\"{}\";\n", name(scan))?;
                        }
                        scan = self.node(scan).next;
                    }
                }
                write!(fp, "}}\n")?;
            }
        }

        /* All constants have the same rank. */
        write!(fp, "{{ rank = same; \"CONST NODES\";\n{{ node [shape = box]; ")?;
        let slots = self.constants.slots as usize;
        for j in 0..slots {
            let mut scan = self.constants.nodelist[j];
            while !scan.is_null() {
                if visited.contains(&scan) {
                    write!(fp, "\"{}\";\n", name(scan))?;
                }
                scan = self.node(scan).next;
            }
        }
        write!(fp, "}}\n}}\n")?;

        /* Write edge info. */
        /* Edges from the output nodes. */
        for i in 0..n {
            match onames {
                None => write!(fp, "\"F{}\"", i)?,
                Some(names) => write!(fp, "\"  {}  \"", names[i])?,
            }
            write!(fp, " -> \"{}\" [style = solid];\n", name(f[i]))?;
        }

        /* Edges from internal nodes. */
        for i in 0..nvars {
            let ip = self.invperm_z[i] as usize;
            if sorted[ip] != 0 {
                let slots = self.subtable_z[i].slots as usize;
                for j in 0..slots {
                    let mut scan = self.subtable_z[i].nodelist[j];
                    while !scan.is_null() {
                        if visited.contains(&scan) {
                            write!(fp, "\"{}\" -> \"{}\";\n", name(scan), name(self.cudd_t(scan)))?;
                            write!(fp, "\"{}\" -> \"{}\" [style = dashed];\n", name(scan), name(self.cudd_e(scan)))?;
                        }
                        scan = self.node(scan).next;
                    }
                }
            }
        }

        /* Write constant labels. */
        let slots = self.constants.slots as usize;
        for j in 0..slots {
            let mut scan = self.constants.nodelist[j];
            while !scan.is_null() {
                if visited.contains(&scan) {
                    write!(fp, "\"{}\" [label = \"{}\"];\n", name(scan), fmt_g(self.cudd_v(scan)))?;
                }
                scan = self.node(scan).next;
            }
        }

        /* Write trailer and return. */
        write!(fp, "}}\n")?;

        Ok(1)
    }

    /// The node collection of `Cudd_zddDumpDot`: the logic of
    /// `cuddCollectNodes` (cuddUtil.c, not ported by this package) with a
    /// `HashSet` for the `st_table`. Returns 1 on success, 0 for a NULL node.
    fn zdd_dot_collect_nodes(&self, f: DdNode, visited: &mut HashSet<DdNode>) -> i32 {
        /* If already visited, nothing to do. */
        if visited.contains(&f) {
            return 1;
        }
        /* Check for abnormal condition that should never happen. */
        if f.is_null() {
            return 0;
        }
        /* Mark node as visited. */
        visited.insert(f);
        /* Check terminal case. */
        if self.is_constant_int(f) {
            return 1;
        }
        /* Recursive calls. */
        let t = self.cudd_t(f);
        let retval = self.zdd_dot_collect_nodes(t, visited);
        if retval != 1 {
            return retval;
        }
        let e = self.cudd_e(f).regular();
        self.zdd_dot_collect_nodes(e, visited)
    }

    /*-----------------------------------------------------------------------*/
    /* Definition of internal functions                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `cuddZddP`: prints a ZDD to the standard output. One line per
    /// node is printed. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "cuddZddP")]
    pub(crate) fn cudd_zdd_p(&mut self, f: DdNode) -> i32 {
        let mut table: HashSet<DdNode> = HashSet::new();
        let retval = self.zp2(f, &mut table);
        let _ = write!(self.out, "\n");
        retval
    }

    /*-----------------------------------------------------------------------*/
    /* Definition of static functions                                        */
    /*-----------------------------------------------------------------------*/

    /// Port of `zp2`: performs the recursive step of `cuddZddP`.
    fn zp2(&mut self, f: DdNode, t: &mut HashSet<DdNode>) -> i32 {
        let base = self.dd_one();

        if f.is_null() {
            return 0;
        }

        if self.is_constant_int(f) {
            let _ = write!(self.out, "ID = {}\n", (f == base) as i32);
            return 1;
        }
        if t.contains(&f) {
            return 1;
        }

        t.insert(f);

        let nd = *self.node(f);
        let _ = write!(self.out, "ID = 0x{:x}\tindex = {}\tr = {}\t", f.idx(), nd.index, nd.ref_);
        let n = nd.t;
        let tt = if self.is_constant_int(n) {
            let _ = write!(self.out, "T = {}\t\t", (n == base) as i32);
            1
        } else {
            let _ = write!(self.out, "T = 0x{:x}\t", n.idx());
            0
        };

        let n = nd.e;
        let e = if self.is_constant_int(n) {
            let _ = write!(self.out, "E = {}\n", (n == base) as i32);
            1
        } else {
            let _ = write!(self.out, "E = 0x{:x}\n", n.idx());
            0
        };

        if e == 0 && self.zp2(nd.e, t) == 0 {
            return 0;
        }
        if tt == 0 && self.zp2(nd.t, t) == 0 {
            return 0;
        }
        1
    }

    /// Port of `zdd_print_minterm_aux`: performs the recursive step of
    /// `Cudd_zddPrintMinterm`.
    fn zdd_print_minterm_aux(&mut self, node: DdNode, level: i32, list: &mut [i32]) {
        let base = self.dd_one();

        if self.is_constant_int(node) {
            if node == base {
                /* Check for missing variable. */
                if level != self.size_z {
                    list[self.invperm_z[level as usize] as usize] = 0;
                    self.zdd_print_minterm_aux(node, level + 1, list);
                    return;
                }
                /* Terminal case: Print one cube based on the current recursion
                ** path.
                */
                let mut s = String::with_capacity(self.size_z as usize + 3);
                for &v in list.iter().take(self.size_z as usize) {
                    s.push(match v {
                        0 => '0',
                        1 => '1',
                        3 => '@', /* should never happen */
                        _ => '-',
                    });
                }
                let _ = write!(self.out, "{} 1\n", s);
            }
        } else {
            /* Check for missing variable. */
            if level != self.cudd_iz(self.index_of(node)) {
                list[self.invperm_z[level as usize] as usize] = 0;
                self.zdd_print_minterm_aux(node, level + 1, list);
                return;
            }

            let nnv = self.cudd_e(node);
            let nv = self.cudd_t(node);
            let idx = self.index_of(node) as usize;
            if nv == nnv {
                list[idx] = 2;
                self.zdd_print_minterm_aux(nnv, level + 1, list);
                return;
            }

            list[idx] = 1;
            self.zdd_print_minterm_aux(nv, level + 1, list);
            list[idx] = 0;
            self.zdd_print_minterm_aux(nnv, level + 1, list);
        }
    }

    /// Port of `zddPrintCoverAux`: performs the recursive step of
    /// `Cudd_zddPrintCover`.
    #[doc(alias = "zddPrintCoverAux")]
    fn zdd_print_cover_aux(&mut self, node: DdNode, level: i32, list: &mut [i32]) {
        let base = self.dd_one();

        if self.is_constant_int(node) {
            if node == base {
                /* Check for missing variable. */
                if level != self.size_z {
                    list[self.invperm_z[level as usize] as usize] = 0;
                    self.zdd_print_cover_aux(node, level + 1, list);
                    return;
                }
                /* Terminal case: Print one cube based on the current recursion
                ** path.
                */
                let mut s = String::with_capacity(self.size_z as usize / 2 + 3);
                let mut i = 0;
                while i < self.size_z as usize {
                    let v = list[i] * 4 + list[i + 1];
                    s.push(match v {
                        0 => '-',
                        4 => '1',
                        1 => '0',
                        _ => '@', /* should never happen */
                    });
                    i += 2;
                }
                let _ = write!(self.out, "{} 1\n", s);
            }
        } else {
            /* Check for missing variable. */
            if level != self.cudd_iz(self.index_of(node)) {
                list[self.invperm_z[level as usize] as usize] = 0;
                self.zdd_print_cover_aux(node, level + 1, list);
                return;
            }

            let nnv = self.cudd_e(node);
            let nv = self.cudd_t(node);
            let idx = self.index_of(node) as usize;
            if nv == nnv {
                list[idx] = 2;
                self.zdd_print_cover_aux(nnv, level + 1, list);
                return;
            }

            list[idx] = 1;
            self.zdd_print_cover_aux(nv, level + 1, list);
            list[idx] = 0;
            self.zdd_print_cover_aux(nnv, level + 1, list);
        }
    }

    /// Port of `zddSupportStep`: performs the recursive step of
    /// `Cudd_zddSupport`. Performs a DFS from f. The support is accumulated
    /// in support as a side effect. Uses the LSB of the then pointer
    /// (`next` complement bit) as visited flag.
    #[doc(alias = "zddSupportStep")]
    fn zdd_support_step(&mut self, f: DdNode, support: &mut [i32]) {
        let nd = &self.nodes[f.idx()];
        if nd.index == CUDD_CONST_INDEX || nd.next.is_complement() {
            return;
        }

        support[nd.index as usize] = 1;
        let (t, e) = (nd.t, nd.e);
        self.zdd_support_step(t, support);
        self.zdd_support_step(e.regular(), support);
        /* Mark as visited. */
        let nd = &mut self.nodes[f.idx()];
        nd.next = nd.next.not();
    }

    /// Port of `zddClearFlag`: performs a DFS from f, clearing the LSB of
    /// the next pointers.
    #[doc(alias = "zddClearFlag")]
    fn zdd_clear_flag(&mut self, f: DdNode) {
        let nd = &mut self.nodes[f.idx()];
        if !nd.next.is_complement() {
            return;
        }
        /* Clear visited flag. */
        nd.next = nd.next.regular();
        if nd.index == CUDD_CONST_INDEX {
            return;
        }
        let (t, e) = (nd.t, nd.e);
        self.zdd_clear_flag(t);
        self.zdd_clear_flag(e.regular());
    }
}
