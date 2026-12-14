//! Port of `cuddExport.c`: export functions (blif, dot, daVinci, DDcal,
//! factored forms).
//!
//! Node names: C prints `(ptruint) f / sizeof(DdNode)` (possibly masked to
//! the hex digits in which the addresses of the dumped nodes differ). Here
//! the address is the handle's pseudo-address `DdNode::ptr`
//! (`index << 4 | complement`) and the node size is 16, so a masked name is
//! the arena index of the node, masked like C's (the same IDs as
//! `Cudd_PrintDebug` for small managers). The unmasked names of the BLIF
//! dumps are offset by a large base so that they cannot collide with input
//! names. The text is therefore identical to C's after renaming the node
//! names.
//!
//! Iteration order: `Cudd_DumpDot` lists the nodes of each level in
//! unique-table bucket order, and bucket positions are hashes of
//! addresses, so the order of the node lines within a rank block and of
//! the internal edge lines within a level differs from C. All other dumps
//! are depth-first traversals and print in the same order as C.
//! The choice of the mask iterates a symbol table, but its result (an OR
//! over all nodes) does not depend on the order.
//!
//! Names: C takes `char const * const *` arrays; here `Option<&[&str]>`.
//! `Cudd_DumpDot` and `Cudd_DumpDDcal` also accept a NULL entry in
//! `inames` (printed as the variable index); that case is reachable
//! through [`DdManager::dump_dot_nullable`] and
//! [`DdManager::dump_ddcal_nullable`], which take `Option<&str>` entries.
//! Elsewhere a NULL name reaches glibc's `%s`, which prints `(null)`.
//! A missing name (`names` too short) panics where C reads out of bounds.

use std::io::Write;

use super::cudd_int::*;
use crate::st::{StTable, ST_OUT_OF_MEM};
use crate::util::cfmt::fmt_g6;
use crate::util::CStringStream;

/// Pseudo `sizeof(DdNode)`: [`DdNode::ptr`] / 16 is the arena index.
const NODE_SIZE: u64 = 16;

/// The C `%#lx` conversion (no `0x` prefix for zero).
fn hash_x(v: u64) -> String {
    if v == 0 {
        "0".to_string()
    } else {
        format!("{:#x}", v)
    }
}

/// Offset of the unmasked node IDs (`plain_id`). C prints `(ptruint) f /
/// sizeof(DdNode)`, a large heap-derived number; the arena index alone is a
/// small number, and in BLIF a small number written in hex can be the name
/// of an input (inputs are named by their decimal index when `inames` is
/// NULL: the constant node with arena index 1 was named `1`, like input 1).
/// With this offset every ID has the hex digit `a` in its high part, so it
/// never reads as a decimal index or as another small name, and it looks
/// like a C ID.
const PLAIN_ID_BASE: u64 = 0x2aaa_aaaa_0000;

/// `(ptruint) f / sizeof(DdNode)` printed with `%lx`: [`PLAIN_ID_BASE`] plus
/// the arena index.
fn plain_id(f: DdNode) -> u64 {
    PLAIN_ID_BASE + f.ptr() / NODE_SIZE
}

/// `(mask & (ptruint) f) / sizeof(DdNode)`.
fn masked_id(f: DdNode, mask: u64) -> u64 {
    (mask & f.ptr()) / NODE_SIZE
}

/// Writes formatted text; returns 0 from the enclosing function on a
/// write error (C's `retval == EOF` checks).
macro_rules! out {
    ($fp:expr, $($arg:tt)*) => {
        if write!($fp, $($arg)*).is_err() {
            return 0;
        }
    };
}

impl DdManager {
    /// Port of `Cudd_DumpBlif`: writes a blif file representing the
    /// argument BDDs. Each BDD is written as a network of multiplexers.
    /// Returns 1 in case of success; 0 otherwise (e.g., file system full,
    /// or an ADD with constants different from 0 and 1).
    #[doc(alias = "Cudd_DumpBlif")]
    #[allow(clippy::too_many_arguments)]
    pub fn dump_blif(
        &mut self,
        n: i32,
        f: &[DdNode],
        inames: Option<&[&str]>,
        onames: Option<&[&str]>,
        mname: Option<&str>,
        fp: &mut dyn Write,
        mv: i32,
    ) -> i32 {
        let nvars = self.size;

        /* Build a bit array with the support of f. */
        let mut sorted = vec![0i32; nvars as usize];

        /* Take the union of the supports of each output function. */
        let support = match self.vector_support(&f[..n as usize]) {
            Some(s) => s,
            None => return 0,
        };
        self.cudd_ref(support);
        let mut scan = support;
        while !self.is_constant_int(scan) {
            sorted[self.index_of(scan) as usize] = 1;
            scan = self.cudd_t(scan);
        }
        self.recursive_deref(support);

        /* Write the header (.model .inputs .outputs). */
        match mname {
            None => out!(fp, ".model DD\n.inputs"),
            Some(m) => out!(fp, ".model {}\n.inputs", m),
        }

        /* Write the input list by scanning the support array. */
        for i in 0..nvars as usize {
            if sorted[i] != 0 {
                match inames {
                    None => out!(fp, " {}", i),
                    Some(names) => out!(fp, " {}", names[i]),
                }
            }
        }
        drop(sorted);

        /* Write the .output line. */
        out!(fp, "\n.outputs");
        for i in 0..n as usize {
            match onames {
                None => out!(fp, " f{}", i),
                Some(names) => out!(fp, " {}", names[i]),
            }
        }
        out!(fp, "\n");

        let retval = self.dump_blif_body(n, f, inames, onames, fp, mv);
        if retval == 0 {
            return 0;
        }

        /* Write trailer and return. */
        out!(fp, ".end\n");

        1
    }

    /// Port of `Cudd_DumpBlifBody`: writes a blif body representing the
    /// argument BDDs (only the `.names` part, no header and footer).
    /// Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "Cudd_DumpBlifBody")]
    pub fn dump_blif_body(
        &mut self,
        n: i32,
        f: &[DdNode],
        inames: Option<&[&str]>,
        onames: Option<&[&str]>,
        fp: &mut dyn Write,
        mv: i32,
    ) -> i32 {
        /* Initialize symbol table for visited nodes. */
        let mut visited: StTable<DdNode, ()> = StTable::new_ptr();

        /* Call the function that really gets the job done. */
        for i in 0..n as usize {
            let retval = self.dd_do_dump_blif(f[i].regular(), fp, &mut visited, inames, mv);
            if retval == 0 {
                return 0;
            }
        }

        /* To account for the possible complement on the root,
        ** we put either a buffer or an inverter at the output of
        ** the multiplexer representing the top node.
        */
        for i in 0..n as usize {
            match onames {
                None => out!(fp, ".names {:x} f{}\n", plain_id(f[i]), i),
                Some(names) => out!(fp, ".names {:x} {}\n", plain_id(f[i]), names[i]),
            }
            let def = if mv != 0 { ".def 0\n" } else { "" };
            if f[i].is_complement() {
                out!(fp, "{}0 1\n", def);
            } else {
                out!(fp, "{}1 1\n", def);
            }
        }

        1
    }

    /// Computes the mask of `Cudd_DumpDot`, `Cudd_DumpDaVinci` and
    /// `Cudd_DumpDDcal`: the smallest mask of whole hex digits that covers
    /// the bits in which the addresses of the visited nodes differ from the
    /// first root's. (Inline code in C, repeated in the three functions.)
    fn dump_mask(f0: DdNode, visited: &StTable<DdNode, ()>) -> u64 {
        /* Find the bits that are different. */
        let ref_addr = f0.regular().ptr();
        let mut diff: u64 = 0;
        let mut gen = visited.init_gen();
        while let Some((scan, _)) = gen.gen() {
            diff |= ref_addr ^ scan.ptr();
        }

        /* Choose the mask. */
        let mut mask: u64 = 0;
        let mut i = 0;
        while i < 64 {
            mask = (1u64 << i) - 1;
            if diff <= mask {
                break;
            }
            i += 4;
        }
        mask
    }

    /// Port of `Cudd_DumpDot`: writes a dot file representing the argument
    /// DDs. Solid lines are THEN arcs, dotted lines complement arcs, and
    /// dashed lines regular ELSE arcs. Returns 1 in case of success; 0
    /// otherwise.
    ///
    /// The nodes of a level are listed in unique-table order, which differs
    /// from C's (see the module documentation).
    #[doc(alias = "Cudd_DumpDot")]
    pub fn dump_dot(
        &mut self,
        n: i32,
        f: &[DdNode],
        inames: Option<&[&str]>,
        onames: Option<&[&str]>,
        fp: &mut dyn Write,
    ) -> i32 {
        let inames: Option<Vec<Option<&str>>> = inames.map(|nm| nm.iter().map(|s| Some(*s)).collect());
        self.dump_dot_nullable(n, f, inames.as_deref(), onames, fp)
    }

    /// [`dump_dot`](Self::dump_dot) with C's per-entry NULL input names:
    /// a `None` entry is printed as the variable index, as in
    /// `Cudd_DumpDot` when `inames[i] == NULL`.
    #[doc(alias = "Cudd_DumpDot")]
    pub fn dump_dot_nullable(
        &mut self,
        n: i32,
        f: &[DdNode],
        inames: Option<&[Option<&str>]>,
        onames: Option<&[&str]>,
        fp: &mut dyn Write,
    ) -> i32 {
        let nvars = self.size;

        /* Build a bit array with the support of f. */
        let mut sorted = vec![0i32; nvars as usize];

        /* Take the union of the supports of each output function. */
        let support = match self.vector_support(&f[..n as usize]) {
            Some(s) => s,
            None => return 0,
        };
        self.cudd_ref(support);
        let mut scan = support;
        while !self.is_constant_int(scan) {
            sorted[self.index_of(scan) as usize] = 1;
            scan = self.cudd_t(scan);
        }
        self.recursive_deref(support);

        /* Initialize symbol table for visited nodes. */
        let mut visited: StTable<DdNode, ()> = StTable::new_ptr();

        /* Collect all the nodes of this DD in the symbol table. */
        for i in 0..n as usize {
            let retval = self.cudd_collect_nodes(f[i].regular(), &mut visited);
            if retval == 0 {
                return 0;
            }
        }

        /* Find how many most significant hex digits are identical
        ** in the addresses of all the nodes. Build a mask based
        ** on this knowledge, so that digits that carry no information
        ** will not be printed.
        */
        let mask = Self::dump_mask(f[0], &visited);
        let id = |p: DdNode| hash_x(masked_id(p, mask));

        /* Write the header and the global attributes. */
        out!(fp, "digraph \"DD\" {{\n");
        out!(fp, "size = \"7.5,10\"\ncenter = true;\nedge [dir = none];\n");

        /* Write the input name subgraph by scanning the support array. */
        out!(fp, "{{ node [shape = plaintext];\n");
        out!(fp, "  edge [style = invis];\n");
        /* We use a name ("CONST NODES") with an embedded blank, because
        ** it is unlikely to appear as an input name.
        */
        out!(fp, "  \"CONST NODES\" [style = invis];\n");
        for i in 0..nvars as usize {
            let v = self.invperm[i] as usize;
            if sorted[v] != 0 {
                match inames.and_then(|names| names[v]) {
                    None => out!(fp, "\" {} \" -> ", v),
                    Some(name) => out!(fp, "\" {} \" -> ", name),
                }
            }
        }
        out!(fp, "\"CONST NODES\"; \n}}\n");

        /* Write the output node subgraph. */
        out!(fp, "{{ rank = same; node [shape = box]; edge [style = invis];\n");
        for i in 0..n as usize {
            match onames {
                None => out!(fp, "\"F{}\"", i),
                Some(names) => out!(fp, "\"  {}  \"", names[i]),
            }
            if i == n as usize - 1 {
                out!(fp, "; }}\n");
            } else {
                out!(fp, " -> ");
            }
        }

        /* Write rank info: All nodes with the same index have the same rank. */
        for i in 0..nvars as usize {
            let v = self.invperm[i] as usize;
            if sorted[v] != 0 {
                out!(fp, "{{ rank = same; ");
                match inames.and_then(|names| names[v]) {
                    None => out!(fp, "\" {} \";\n", v),
                    Some(name) => out!(fp, "\" {} \";\n", name),
                }
                let slots = self.subtables[i].slots as usize;
                for j in 0..slots {
                    let mut scan = self.subtables[i].nodelist[j];
                    while !scan.is_null() {
                        if visited.is_member(&scan) {
                            out!(fp, "\"{}\";\n", id(scan));
                        }
                        scan = self.node(scan).next;
                    }
                }
                out!(fp, "}}\n");
            }
        }

        /* All constants have the same rank. */
        out!(fp, "{{ rank = same; \"CONST NODES\";\n{{ node [shape = box]; ");
        let slots = self.constants.slots as usize;
        for j in 0..slots {
            let mut scan = self.constants.nodelist[j];
            while !scan.is_null() {
                if visited.is_member(&scan) {
                    out!(fp, "\"{}\";\n", id(scan));
                }
                scan = self.node(scan).next;
            }
        }
        out!(fp, "}}\n}}\n");

        /* Write edge info. */
        /* Edges from the output nodes. */
        for i in 0..n as usize {
            match onames {
                None => out!(fp, "\"F{}\"", i),
                Some(names) => out!(fp, "\"  {}  \"", names[i]),
            }
            /* Account for the possible complement on the root. */
            if f[i].is_complement() {
                out!(fp, " -> \"{}\" [style = dotted];\n", id(f[i]));
            } else {
                out!(fp, " -> \"{}\" [style = solid];\n", id(f[i]));
            }
        }

        /* Edges from internal nodes. */
        for i in 0..nvars as usize {
            let v = self.invperm[i] as usize;
            if sorted[v] != 0 {
                let slots = self.subtables[i].slots as usize;
                for j in 0..slots {
                    let mut scan = self.subtables[i].nodelist[j];
                    while !scan.is_null() {
                        if visited.is_member(&scan) {
                            let t = self.cudd_t(scan);
                            let e = self.cudd_e(scan);
                            out!(fp, "\"{}\" -> \"{}\";\n", id(scan), id(t));
                            if e.is_complement() {
                                out!(fp, "\"{}\" -> \"{}\" [style = dotted];\n", id(scan), id(e));
                            } else {
                                out!(fp, "\"{}\" -> \"{}\" [style = dashed];\n", id(scan), id(e));
                            }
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
                if visited.is_member(&scan) {
                    out!(fp, "\"{}\" [label = \"{}\"];\n", id(scan), fmt_g6(self.cudd_v(scan)));
                }
                scan = self.node(scan).next;
            }
        }

        /* Write trailer and return. */
        out!(fp, "}}\n");

        1
    }

    /// Port of `Cudd_DumpDaVinci`: writes a daVinci file representing the
    /// argument BDDs. Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "Cudd_DumpDaVinci")]
    pub fn dump_da_vinci(
        &mut self,
        n: i32,
        f: &[DdNode],
        inames: Option<&[&str]>,
        onames: Option<&[&str]>,
        fp: &mut dyn Write,
    ) -> i32 {
        /* Initialize symbol table for visited nodes. */
        let mut visited: StTable<DdNode, ()> = StTable::new_ptr();

        /* Collect all the nodes of this DD in the symbol table. */
        for i in 0..n as usize {
            let retval = self.cudd_collect_nodes(f[i].regular(), &mut visited);
            if retval == 0 {
                return 0;
            }
        }

        /* Find how many most significant hex digits are identical
        ** in the addresses of all the nodes.
        */
        let mask = Self::dump_mask(f[0], &visited);
        drop(visited);

        /* Initialize symbol table for visited nodes. */
        let mut visited: StTable<DdNode, ()> = StTable::new_ptr();

        out!(fp, "[");
        /* Call the function that really gets the job done. */
        for i in 0..n as usize {
            match onames {
                None => out!(fp, "l(\"f{}\",n(\"root\",[a(\"OBJECT\",\"f{}\")],", i, i),
                Some(names) => out!(fp, "l(\"{}\",n(\"root\",[a(\"OBJECT\",\"{}\")],", names[i], names[i]),
            }
            out!(
                fp,
                "[e(\"edge\",[a(\"EDGECOLOR\",\"{}\"),a(\"_DIR\",\"none\")],",
                if f[i].is_complement() { "red" } else { "blue" }
            );
            let retval = self.dd_do_dump_da_vinci(f[i].regular(), fp, &mut visited, inames, mask);
            if retval == 0 {
                return 0;
            }
            out!(fp, ")])){}", if i == n as usize - 1 { "" } else { "," });
        }

        /* Write trailer and return. */
        out!(fp, "]\n");

        1
    }

    /// Port of `Cudd_DumpDDcal`: writes a DDcal file representing the
    /// argument BDDs. Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "Cudd_DumpDDcal")]
    pub fn dump_ddcal(
        &mut self,
        n: i32,
        f: &[DdNode],
        inames: Option<&[&str]>,
        onames: Option<&[&str]>,
        fp: &mut dyn Write,
    ) -> i32 {
        let inames: Option<Vec<Option<&str>>> = inames.map(|nm| nm.iter().map(|s| Some(*s)).collect());
        self.dump_ddcal_nullable(n, f, inames.as_deref(), onames, fp)
    }

    /// [`dump_ddcal`](Self::dump_ddcal) with C's per-entry NULL input
    /// names: a `None` entry is printed as `v<index>` in the header, as in
    /// `Cudd_DumpDDcal` when `inames[i] == NULL`, and as `(null)` (glibc's
    /// `%s` of NULL) in the node lines.
    #[doc(alias = "Cudd_DumpDDcal")]
    pub fn dump_ddcal_nullable(
        &mut self,
        n: i32,
        f: &[DdNode],
        inames: Option<&[Option<&str>]>,
        onames: Option<&[&str]>,
        fp: &mut dyn Write,
    ) -> i32 {
        let nvars = self.size;

        /* Initialize symbol table for visited nodes. */
        let mut visited: StTable<DdNode, ()> = StTable::new_ptr();

        /* Collect all the nodes of this DD in the symbol table. */
        for i in 0..n as usize {
            let retval = self.cudd_collect_nodes(f[i].regular(), &mut visited);
            if retval == 0 {
                return 0;
            }
        }

        /* Find how many most significant hex digits are identical
        ** in the addresses of all the nodes.
        */
        let mask = Self::dump_mask(f[0], &visited);
        drop(visited);

        /* Build a bit array with the support of f. */
        let mut sorted = vec![0i32; nvars as usize];

        /* Take the union of the supports of each output function. */
        let support = match self.vector_support(&f[..n as usize]) {
            Some(s) => s,
            None => return 0,
        };
        self.cudd_ref(support);
        let mut scan = support;
        while !self.is_constant_int(scan) {
            sorted[self.index_of(scan) as usize] = 1;
            scan = self.cudd_t(scan);
        }
        self.recursive_deref(support);
        for i in 0..nvars as usize {
            let v = self.invperm[i] as usize;
            if sorted[v] != 0 {
                match inames.and_then(|names| names[v]) {
                    None => out!(fp, "v{}", v),
                    Some(name) => out!(fp, "{}", name),
                }
            }
            out!(fp, "{}", if i == nvars as usize - 1 { "\n" } else { " * " });
        }
        drop(sorted);

        /* Initialize symbol table for visited nodes. */
        let mut visited: StTable<DdNode, ()> = StTable::new_ptr();

        /* Call the function that really gets the job done. */
        for i in 0..n as usize {
            let retval = self.dd_do_dump_ddcal(f[i].regular(), fp, &mut visited, inames, mask);
            if retval == 0 {
                return 0;
            }
            match onames {
                None => out!(fp, "f{} = ", i),
                Some(names) => out!(fp, "{} = ", names[i]),
            }
            out!(
                fp,
                "n{}{}\n",
                hash_x(masked_id(f[i], mask)),
                if f[i].is_complement() { "'" } else { "" }
            );
        }

        /* Write trailer and return. */
        out!(fp, "[");
        for i in 0..n as usize {
            match onames {
                None => out!(fp, "f{}", i),
                Some(names) => out!(fp, "{}", names[i]),
            }
            out!(fp, "{}", if i == n as usize - 1 { "" } else { " " });
        }
        out!(fp, "]\n");

        1
    }

    /// Port of `Cudd_DumpFactoredForm`: writes factored forms representing
    /// the argument BDDs, in the genlib format of sis. If `n` is 0, it is
    /// interpreted as 1, but no output name followed by an equal sign is
    /// printed. Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "Cudd_DumpFactoredForm")]
    pub fn dump_factored_form(
        &mut self,
        n: i32,
        f: &[DdNode],
        inames: Option<&[&str]>,
        onames: Option<&[&str]>,
        fp: &mut dyn Write,
    ) -> i32 {
        let print_name = n != 0;
        let n = if print_name { n } else { 1 };
        let one = self.dd_one();
        let zero = self.dd_zero();

        /* Call the function that really gets the job done. */
        for i in 0..n as usize {
            if print_name {
                match onames {
                    None => out!(fp, "f{} = ", i),
                    Some(names) => out!(fp, "{} = ", names[i]),
                }
            }
            if f[i] == one {
                out!(fp, "CONST1");
            } else if f[i] == one.not() || f[i] == zero {
                out!(fp, "CONST0");
            } else {
                let is_var = self.bdd_is_var(f[i].regular()) != 0;
                out!(fp, "{}", if f[i].is_complement() { if is_var { "!" } else { "!(" } } else { "" });
                let retval = self.dd_do_dump_factored_form(f[i].regular(), fp, inames);
                if retval == 0 {
                    return 0;
                }
                out!(fp, "{}", if f[i].is_complement() && !is_var { ")" } else { "" });
            }
            out!(fp, "{}", if i == n as usize - 1 { "" } else { "\n" });
        }

        1
    }

    /// Port of `Cudd_FactoredFormString`: returns a string with the factored
    /// form of the argument BDD (`&` for conjunction, `|` for disjunction,
    /// `!` for negation), or `None` on failure.
    #[doc(alias = "Cudd_FactoredFormString")]
    pub fn factored_form_string(&mut self, f: DdNode, inames: Option<&[&str]>) -> Option<String> {
        let mut stream = CStringStream::new();
        let one = self.dd_one();

        /* Call the function that really gets the job done. */
        if f == one {
            if stream.append_string("true") != 0 {
                return None;
            }
        } else if f == one.not() || f == self.dd_zero() {
            if stream.append_string("false") != 0 {
                return None;
            }
        } else {
            let is_var = self.bdd_is_var(f.regular()) != 0;
            let err = stream.append_string(if f.is_complement() { if is_var { "!" } else { "!(" } } else { "" });
            if err != 0 {
                return None;
            }
            let retval = self.dd_do_factored_form_string(f.regular(), &mut stream, inames);
            if retval == 0 {
                return None;
            }
            let err = stream.append_string(if f.is_complement() && !is_var { ")" } else { "" });
            if err != 0 {
                return None;
            }
        }
        Some(stream.string())
    }

    /*-----------------------------------------------------------------------*/
    /* Static functions                                                      */
    /*-----------------------------------------------------------------------*/

    /// Port of `ddDoDumpBlif`: performs the recursive step of
    /// `Cudd_DumpBlif`. `f` is regular.
    #[doc(alias = "ddDoDumpBlif")]
    fn dd_do_dump_blif(
        &mut self,
        f: DdNode,
        fp: &mut dyn Write,
        visited: &mut StTable<DdNode, ()>,
        names: Option<&[&str]>,
        mv: i32,
    ) -> i32 {
        /* If already visited, nothing to do. */
        if visited.is_member(&f) {
            return 1;
        }

        /* Check for abnormal condition that should never happen. */
        if f.is_null() {
            return 0;
        }

        /* Mark node as visited. */
        if visited.insert(f, ()) == ST_OUT_OF_MEM {
            return 0;
        }

        /* Check for special case: If constant node, generate constant 1. */
        if f == self.dd_one() {
            out!(fp, ".names {:x}\n1\n", plain_id(f));
            return 1;
        }

        /* Check whether this is an ADD. We deal with 0-1 ADDs, but not
        ** with the general case.
        */
        if f == self.dd_zero() {
            out!(fp, ".names {:x}\n{}", plain_id(f), if mv != 0 { "0\n" } else { "" });
            return 1;
        }
        if self.is_constant_int(f) {
            return 0;
        }

        /* Recursive calls. */
        let t = self.cudd_t(f);
        let retval = self.dd_do_dump_blif(t, fp, visited, names, mv);
        if retval != 1 {
            return retval;
        }
        let fe = self.cudd_e(f);
        let e = fe.regular();
        let retval = self.dd_do_dump_blif(e, fp, visited, names, mv);
        if retval != 1 {
            return retval;
        }

        /* Write multiplexer taking complement arc into account. */
        let index = self.index_of(f);
        match names {
            Some(nm) => out!(fp, ".names {}", nm[index as usize]),
            None => out!(fp, ".names {}", index),
        }

        let (pt, pe, pf) = (plain_id(t), plain_id(e), plain_id(f));
        if mv != 0 {
            if fe.is_complement() {
                out!(fp, " {:x} {:x} {:x}\n.def 0\n1 1 - 1\n0 - 0 1\n", pt, pe, pf);
            } else {
                out!(fp, " {:x} {:x} {:x}\n.def 0\n1 1 - 1\n0 - 1 1\n", pt, pe, pf);
            }
        } else if fe.is_complement() {
            out!(fp, " {:x} {:x} {:x}\n11- 1\n0-0 1\n", pt, pe, pf);
        } else {
            out!(fp, " {:x} {:x} {:x}\n11- 1\n0-1 1\n", pt, pe, pf);
        }
        1
    }

    /// Port of `ddDoDumpDaVinci`: performs the recursive step of
    /// `Cudd_DumpDaVinci`. `f` is regular.
    #[doc(alias = "ddDoDumpDaVinci")]
    fn dd_do_dump_da_vinci(
        &mut self,
        f: DdNode,
        fp: &mut dyn Write,
        visited: &mut StTable<DdNode, ()>,
        names: Option<&[&str]>,
        mask: u64,
    ) -> i32 {
        let id = masked_id(f, mask);

        /* If already visited, insert a reference. */
        if visited.is_member(&f) {
            out!(fp, "r(\"{}\")", hash_x(id));
            return 1;
        }

        /* Check for abnormal condition that should never happen. */
        if f.is_null() {
            return 0;
        }

        /* Mark node as visited. */
        if visited.insert(f, ()) == ST_OUT_OF_MEM {
            return 0;
        }

        /* Check for special case: If constant node, generate constant 1. */
        if self.is_constant_int(f) {
            out!(
                fp,
                "l(\"{}\",n(\"constant\",[a(\"OBJECT\",\"{}\")],[]))",
                hash_x(id),
                fmt_g6(self.cudd_v(f))
            );
            return 1;
        }

        /* Recursive calls. */
        let index = self.index_of(f);
        match names {
            Some(nm) => out!(
                fp,
                "l(\"{}\",n(\"internal\",[a(\"OBJECT\",\"{}\"),",
                hash_x(id),
                nm[index as usize]
            ),
            None => out!(fp, "l(\"{}\",n(\"internal\",[a(\"OBJECT\",\"{}\"),", hash_x(id), index),
        }
        out!(
            fp,
            "a(\"_GO\",\"ellipse\")],[e(\"then\",[a(\"EDGECOLOR\",\"blue\"),a(\"_DIR\",\"none\")],"
        );
        let t = self.cudd_t(f);
        let retval = self.dd_do_dump_da_vinci(t, fp, visited, names, mask);
        if retval != 1 {
            return retval;
        }
        let fe = self.cudd_e(f);
        out!(
            fp,
            "),e(\"else\",[a(\"EDGECOLOR\",\"{}\"),a(\"_DIR\",\"none\")],",
            if fe.is_complement() { "red" } else { "green" }
        );
        let e = fe.regular();
        let retval = self.dd_do_dump_da_vinci(e, fp, visited, names, mask);
        if retval != 1 {
            return retval;
        }

        out!(fp, ")]))");
        1
    }

    /// Port of `ddDoDumpDDcal`: performs the recursive step of
    /// `Cudd_DumpDDcal`. `f` is regular.
    #[doc(alias = "ddDoDumpDDcal")]
    fn dd_do_dump_ddcal(
        &mut self,
        f: DdNode,
        fp: &mut dyn Write,
        visited: &mut StTable<DdNode, ()>,
        names: Option<&[Option<&str>]>,
        mask: u64,
    ) -> i32 {
        let id = masked_id(f, mask);

        /* If already visited, do nothing. */
        if visited.is_member(&f) {
            return 1;
        }

        /* Check for abnormal condition that should never happen. */
        if f.is_null() {
            return 0;
        }

        /* Mark node as visited. */
        if visited.insert(f, ()) == ST_OUT_OF_MEM {
            return 0;
        }

        /* Check for special case: If constant node, assign constant. */
        if self.is_constant_int(f) {
            if f != self.dd_one() && f != self.dd_zero() {
                return 0;
            }
            out!(fp, "n{} = {}\n", hash_x(id), fmt_g6(self.cudd_v(f)));
            return 1;
        }

        /* Recursive calls. */
        let t = self.cudd_t(f);
        let retval = self.dd_do_dump_ddcal(t, fp, visited, names, mask);
        if retval != 1 {
            return retval;
        }
        let fe = self.cudd_e(f);
        let e = fe.regular();
        let retval = self.dd_do_dump_ddcal(e, fp, visited, names, mask);
        if retval != 1 {
            return retval;
        }
        let id_t = masked_id(t, mask);
        let id_e = masked_id(e, mask);
        let index = self.index_of(f);
        let compl = if fe.is_complement() { "'" } else { "" };
        match names {
            Some(nm) => {
                let name = nm[index as usize].unwrap_or("(null)");
                out!(
                    fp,
                    "n{} = {} * n{} + {}' * n{}{}\n",
                    hash_x(id),
                    name,
                    hash_x(id_t),
                    name,
                    hash_x(id_e),
                    compl
                );
            }
            None => out!(
                fp,
                "n{} = v{} * n{} + v{}' * n{}{}\n",
                hash_x(id),
                index,
                hash_x(id_t),
                index,
                hash_x(id_e),
                compl
            ),
        }
        1
    }

    /// Port of `ddDoDumpFactoredForm`: performs the recursive step of
    /// `Cudd_DumpFactoredForm`. `f` is regular and not constant.
    ///
    /// As in C, a non-variable else factor is closed with `"("` instead of
    /// `")"` (a bug of CUDD 3.0 kept for identical output).
    #[doc(alias = "ddDoDumpFactoredForm")]
    fn dd_do_dump_factored_form(&mut self, f: DdNode, fp: &mut dyn Write, names: Option<&[&str]>) -> i32 {
        /* Check for abnormal condition that should never happen. */
        if f.is_null() {
            return 0;
        }
        let one = self.dd_one();
        let zero = self.dd_zero();
        let index = self.index_of(f);

        /* Recursive calls. */
        let t = self.cudd_t(f);
        let fe = self.cudd_e(f);
        let mut e = fe;
        if t != zero {
            if e != one {
                match names {
                    Some(nm) => out!(fp, "{}", nm[index as usize]),
                    None => out!(fp, "x{}", index),
                }
            }
            if t != one {
                let t_var = self.bdd_is_var(t) != 0;
                out!(fp, "{}{}", if e != one { " * " } else { "" }, if t_var { "" } else { "(" });
                let retval = self.dd_do_dump_factored_form(t, fp, names);
                if retval != 1 {
                    return retval;
                }
                out!(fp, "{}", if t_var { "" } else { ")" });
            }
            if e == one.not() || e == zero {
                return 1;
            }
            out!(fp, " + ");
        }
        e = e.regular();
        if t != one {
            match names {
                Some(nm) => out!(fp, "!{}", nm[index as usize]),
                None => out!(fp, "!x{}", index),
            }
        }
        if e != one {
            let e_var = self.bdd_is_var(e) != 0;
            out!(
                fp,
                "{}{}{}",
                if t != one { " * " } else { "" },
                if e != fe { "!" } else { "" },
                if e_var { "" } else { "(" }
            );
            let retval = self.dd_do_dump_factored_form(e, fp, names);
            if retval != 1 {
                return retval;
            }
            /* Sic: "(" (C bug, kept). */
            out!(fp, "{}", if e_var { "" } else { "(" });
        }
        1
    }

    /// Port of `ddDoFactoredFormString`: performs the recursive step of
    /// `Cudd_FactoredFormString`. `f` is regular and not constant.
    #[doc(alias = "ddDoFactoredFormString")]
    fn dd_do_factored_form_string(
        &mut self,
        f: DdNode,
        stream: &mut CStringStream,
        names: Option<&[&str]>,
    ) -> i32 {
        /* Check for abnormal condition that should never happen. */
        if f.is_null() {
            return 0;
        }
        let one = self.dd_one();
        let zero = self.dd_zero();
        let index = self.index_of(f);

        /* Recursive calls. */
        let t = self.cudd_t(f);
        let fe = self.cudd_e(f);
        let mut e = fe;
        if t != zero {
            if e != one {
                let err = match names {
                    Some(nm) => stream.append_string(nm[index as usize]),
                    None => {
                        if stream.append_char(b'x') != 0 {
                            return 0;
                        }
                        stream.append_unsigned(index)
                    }
                };
                if err != 0 {
                    return 0;
                }
            }
            if t != one {
                if stream.append_string(if e != one { " & " } else { "" }) != 0 {
                    return 0;
                }
                let t_var = self.bdd_is_var(t) != 0;
                if stream.append_string(if t_var { "" } else { "(" }) != 0 {
                    return 0;
                }
                let retval = self.dd_do_factored_form_string(t, stream, names);
                if retval != 1 {
                    return retval;
                }
                if stream.append_string(if t_var { "" } else { ")" }) != 0 {
                    return 0;
                }
            }
            if e == one.not() || e == zero {
                return 1;
            }
            if stream.append_string(" | ") != 0 {
                return 0;
            }
        }
        e = e.regular();
        if t != one {
            if stream.append_char(b'!') != 0 {
                return 0;
            }
            let err = match names {
                Some(nm) => stream.append_string(nm[index as usize]),
                None => {
                    if stream.append_char(b'x') != 0 {
                        return 0;
                    }
                    stream.append_unsigned(index)
                }
            };
            if err != 0 {
                return 0;
            }
        }
        if e != one {
            if stream.append_string(if t != one { " & " } else { "" }) != 0 {
                return 0;
            }
            if stream.append_string(if e != fe { "!" } else { "" }) != 0 {
                return 0;
            }
            let e_var = self.bdd_is_var(e) != 0;
            if stream.append_string(if e_var { "" } else { "(" }) != 0 {
                return 0;
            }
            let retval = self.dd_do_factored_form_string(e, stream, names);
            if retval != 1 {
                return retval;
            }
            if stream.append_string(if e_var { "" } else { ")" }) != 0 {
                return 0;
            }
        }
        1
    }
}
