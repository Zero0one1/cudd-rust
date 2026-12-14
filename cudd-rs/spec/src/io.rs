//! Printing and dumping: `Cudd_PrintMinterm`, `Cudd_bddPrintCover`, `Cudd_PrintDebug`,
//! `Cudd_PrintSummary`, `Cudd_EpdPrintMinterm`, `Cudd_zddPrintMinterm`,
//! `Cudd_zddPrintDebug`, `Cudd_PrintTwoLiteralClauses`, `Cudd_DumpDot`, `Cudd_zddDumpDot`,
//! `Cudd_DumpBlif`, `Cudd_DumpBlifBody`, `Cudd_DumpDDcal`, `Cudd_DumpFactoredForm`,
//! `Cudd_FactoredFormString` (`I-n` entries of `AMBIGUITIES.md`).
//!
//! The documentation describes *what* is printed (a disjoint cover, prime implicants,
//! counts, a network of multiplexers, a dot graph with a given arc convention) but rarely
//! the exact syntax. The items therefore parse the output leniently (the token layout
//! the C code uses, `I-1`) and check the documented claim *semantically*: a dump read
//! back denotes the dumped function, a printed cover covers the function, printed counts
//! equal the counting functions. Addresses and node names are never compared.

use std::collections::{BTreeMap, HashMap};

use crate::addfn::AddFn;
use crate::bdd::Clause;
use crate::family::Family;
use crate::tt::Tt;

// ---------------------------------------------------------------------------
// Cube listings (PrintMinterm, bddPrintCover, zddPrintMinterm, PrintDebug pr >= 2)
// ---------------------------------------------------------------------------

/// One printed product: the pattern (`'0'`, `'1'`, `'-'` per variable *index*, `I-2`) and
/// the value printed after it.
pub type Product = (Vec<u8>, f64);

/// Parses the lines of a cube listing: `pattern value`, where `pattern` has `width`
/// characters from `01-` (just `value` when `width` is 0). Blank lines are skipped; any
/// other line makes the parse fail.
pub fn parse_products(text: &str, width: usize) -> Option<Vec<Product>> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut it = line.split_whitespace();
        // with no variables the pattern is empty and only the value is printed
        let pat = if width == 0 { "" } else { it.next()? };
        let val: f64 = it.next()?.parse().ok()?;
        if it.next().is_some() || pat.len() != width || !pat.bytes().all(|c| c == b'0' || c == b'1' || c == b'-') {
            return None;
        }
        out.push((pat.as_bytes().to_vec(), val));
    }
    Some(out)
}

/// The minterms of a pattern over `n` variables (position `i` = variable index `i`).
pub fn pattern_tt(p: &[u8], n: usize) -> Tt {
    Tt::from_fn(n, |m| (0..n).all(|i| match p[i] {
        b'1' => m >> i & 1 == 1,
        b'0' => m >> i & 1 == 0,
        _ => true,
    }))
}

/// Union of the products' patterns and whether they are pairwise disjoint.
pub fn products_union(ps: &[Product], n: usize) -> (Tt, bool) {
    let mut acc = Tt::zero(n);
    let mut disjoint = true;
    for (p, _) in ps {
        let t = pattern_tt(p, n);
        if acc.intersects(&t) {
            disjoint = false;
        }
        acc = acc.or(&t);
    }
    (acc, disjoint)
}

/// `Cudd_PrintMinterm` on a BDD.
///
/// > "Prints a disjoint sum of product cover for the function rooted at node. Each product
/// > corresponds to a path from node to a leaf node different from the logical zero, and
/// > different from the background value." (src_c/cudd/cuddUtil.c:128-131)
///
/// Relation: the products are pairwise disjoint, their union is `f`, and each is printed
/// with the value 1.
pub fn print_minterm_ok(f: &Tt, ps: &[Product]) -> bool {
    let (u, d) = products_union(ps, f.n());
    d && &u == f && ps.iter().all(|(_, v)| *v == 1.0)
}

/// `Cudd_PrintMinterm` on an ADD: the products are disjoint, they cover exactly the
/// minterms where `f` differs from the background, and each product's value is the value
/// of `f` on all of its minterms.
pub fn print_minterm_add_ok(f: &AddFn, background: f64, ps: &[Product]) -> bool {
    let n = f.n();
    let (u, d) = products_union(ps, n);
    let fg = f.to_tt_by(|v| v != background);
    d && u == fg && ps.iter().all(|(p, v)| pattern_tt(p, n).minterms().all(|m| crate::addfn::same_value(f.get(m), *v)))
}

/// `Cudd_bddPrintCover(l, u)`.
///
/// > "Prints a sum of product cover for an incompletely specified function given by a lower
/// > bound and an upper bound. Each product is a prime implicant obtained by expanding the
/// > product corresponding to a path from node to the constant one." (src_c/cudd/cuddUtil.c:
/// > 163-166)
///
/// Relation (`l <= u`): `l <= union <= u`, every product is an implicant of `u` that no
/// literal can be removed from (a prime implicant of `u`), printed with value 1 (`I-3`).
pub fn print_cover_ok(l: &Tt, u: &Tt, ps: &[Product]) -> bool {
    let n = l.n();
    let mut acc = Tt::zero(n);
    for (p, v) in ps {
        let t = pattern_tt(p, n);
        if *v != 1.0 || !t.leq(u) {
            return false;
        }
        for i in 0..n {
            if p[i] != b'-' {
                let mut q = p.clone();
                q[i] = b'-';
                if pattern_tt(&q, n).leq(u) {
                    return false;
                }
            }
        }
        acc = acc.or(&t);
    }
    l.leq(&acc) && acc.leq(u)
}

/// `Cudd_zddPrintMinterm`: "Prints a disjoint sum of product form for a ZDD."
/// (src_c/cudd/cuddZddUtil.c:94). Pattern position `i` is ZDD variable `i`; a product
/// denotes the sets whose characteristic vectors match it (`I-4`). Relation: the products
/// are disjoint and their union is the family.
pub fn zdd_print_minterm_ok(fam: &Family, ps: &[Product]) -> bool {
    let (u, d) = products_union(ps, fam.nz());
    d && u == fam.to_tt()
}

// ---------------------------------------------------------------------------
// Statistics lines (PrintDebug, PrintSummary, zddPrintDebug, EpdPrintMinterm)
// ---------------------------------------------------------------------------

/// Parses the statistics in a line containing `<k> nodes`, `<k> leaves` and/or
/// `<k> minterms`: `(nodes, leaves, minterms)`, each `None` if absent.
pub fn parse_counts(line: &str) -> (Option<f64>, Option<f64>, Option<f64>) {
    let toks: Vec<&str> = line.split_whitespace().collect();
    let find = |w: &str| {
        toks.windows(2).find(|p| p[1] == w).and_then(|p| p[0].parse::<f64>().ok())
    };
    (find("nodes"), find("leaves"), find("minterms"))
}

/// `Cudd_PrintDebug(f, n, pr)` on a BDD or ADD: what must be printed.
///
/// > "The statistics include the number of nodes, the number of leaves, and the number of
/// > minterms. ... The statistics are printed if pr > 0. Specifically: pr = 0 : prints
/// > nothing; pr = 1 : prints counts of nodes and minterms; pr = 2 : prints counts +
/// > disjoint sum of product; pr = 3 : prints counts + list of nodes; pr > 3 : prints
/// > counts + disjoint sum of product + list of nodes. For the purpose of counting the
/// > number of minterms, the function is supposed to depend on n variables."
/// > (src_c/cudd/cuddUtil.c:282-295); "@see Cudd_DagSize Cudd_CountLeaves
/// > Cudd_CountMinterm"
///
/// Returns `(counts line expected, products expected, node list expected)`. The counts
/// must equal `Cudd_DagSize`, `Cudd_CountLeaves` and `Cudd_CountMinterm(f, n)`; the node
/// list is [`debug_node_lines`] long.
pub fn print_debug_parts(pr: i32) -> (bool, bool, bool) {
    (pr > 0, pr == 2 || pr > 3, pr >= 3)
}

/// Length of the `Cudd_PrintDebug` node list (`I-5`: "list of nodes" is read as the
/// internal nodes, or the constant itself for a constant DD).
pub fn debug_node_lines(dag_size: usize, leaves: usize) -> usize {
    if dag_size == leaves {
        dag_size
    } else {
        dag_size - leaves
    }
}

/// Splits `Cudd_PrintDebug` output into (counts lines, product lines, node lines): node
/// lines start with `ID =` (internal nodes show `index =`, constants `value =`), counts
/// lines contain `nodes`, the rest are products.
pub fn split_debug_output(text: &str) -> (Vec<String>, String, Vec<String>) {
    let (mut counts, mut prods, mut nodes) = (Vec::new(), String::new(), Vec::new());
    for l in text.lines() {
        if l.trim().is_empty() {
            continue;
        }
        if l.trim_start().starts_with("ID =") {
            nodes.push(l.to_string());
        } else if l.contains("nodes") {
            counts.push(l.to_string());
        } else {
            prods.push_str(l);
            prods.push('\n');
        }
    }
    (counts, prods, nodes)
}

// ---------------------------------------------------------------------------
// Two-literal clauses
// ---------------------------------------------------------------------------

/// Parses `Cudd_PrintTwoLiteralClauses` output with `names == NULL`: one clause per line,
/// `[~]i` or `[~]i | [~]j` (`~` = complemented literal, `i` = variable index, `I-6`).
///
/// > "Prints the one- and two-literal clauses of a DD. The argument "names" can be NULL, in
/// > which case the variable indices are printed." (src_c/cudd/cuddEssent.c:349-352)
pub fn parse_two_literal_clauses(text: &str) -> Option<Vec<Clause>> {
    let lit = |s: &str| -> Option<(usize, bool)> {
        let s = s.trim();
        match s.strip_prefix('~') {
            Some(r) => Some((r.trim().parse().ok()?, false)),
            None => Some((s.parse().ok()?, true)),
        }
    };
    let mut out = Vec::new();
    for l in text.lines() {
        if l.trim().is_empty() {
            continue;
        }
        let mut parts = l.split('|');
        let a = lit(parts.next()?)?;
        let b = match parts.next() {
            Some(p) => Some(lit(p)?),
            None => None,
        };
        if parts.next().is_some() {
            return None;
        }
        out.push(Clause { a, b });
    }
    Some(out)
}

// ---------------------------------------------------------------------------
// Dot
// ---------------------------------------------------------------------------

/// A graph read back from `Cudd_DumpDot` / `Cudd_zddDumpDot` output.
#[derive(Clone, Debug, Default)]
pub struct DotGraph {
    /// Level labels from the top (the names in the invisible level chain).
    pub levels: Vec<String>,
    /// Node id -> level label (for internal nodes).
    pub level_of: HashMap<String, String>,
    /// Constant node id -> label.
    pub consts: HashMap<String, String>,
    /// Outputs: (name, root id, complemented).
    pub outputs: Vec<(String, String, bool)>,
    /// Node id -> (then id, complemented then).
    pub then_arc: HashMap<String, (String, bool)>,
    /// Node id -> (else id, complemented else).
    pub else_arc: HashMap<String, (String, bool)>,
}

fn quoted(s: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut it = s.split('"');
    it.next();
    while let Some(q) = it.next() {
        v.push(q.to_string());
        it.next();
    }
    v
}

/// Parses dot output of the shape produced by CUDD (`I-7`): a level chain
/// `" a " -> " b " -> ... -> "CONST NODES";`, `{ rank = same; " a "; "id"; ... }` groups,
/// output edges from the output names, arcs `"p" -> "c" [style = ...];` and constant labels
/// `"id" [label = "v"];`.
///
/// Arc convention (`Cudd_DumpDot`): "solid line: THEN arcs; dotted line: complement arcs;
/// dashed line: regular ELSE arcs." (src_c/cudd/cuddExport.c:289-293); `Cudd_zddDumpDot`:
/// "solid line: THEN arcs; dashed line: ELSE arcs." (src_c/cudd/cuddZddUtil.c:566-569). An
/// arc without a style attribute is solid (the dot default).
pub fn parse_dot(text: &str) -> Option<DotGraph> {
    let mut g = DotGraph::default();
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    let mut outputs: Vec<String> = Vec::new();
    while i < lines.len() {
        let l = lines[i].trim();
        if l.contains("\"CONST NODES\";") && l.contains("->") && !l.starts_with('{') {
            // level chain
            let q = quoted(l);
            g.levels = q.iter().filter(|s| s.as_str() != "CONST NODES").map(|s| s.trim().to_string()).collect();
        } else if l.starts_with("{ rank = same; node [shape = box]; edge [style = invis];") {
            // output names, possibly on the next line
            let mut s = String::new();
            let mut j = i + 1;
            while j < lines.len() {
                s.push_str(lines[j]);
                if lines[j].contains('}') {
                    break;
                }
                j += 1;
            }
            outputs = quoted(&s);
            i = j;
        } else if l.starts_with("{ rank = same;") {
            let q = quoted(l);
            let label = q.first()?.clone();
            let is_const = label == "CONST NODES";
            let mut j = i + 1;
            let mut depth = 1;
            while j < lines.len() && depth > 0 {
                let lj = lines[j].trim();
                for id in quoted(lj) {
                    if is_const {
                        g.consts.insert(id, String::new());
                    } else {
                        g.level_of.insert(id, label.trim().to_string());
                    }
                }
                depth += lj.matches('{').count();
                depth -= lj.matches('}').count();
                j += 1;
            }
            i = j - 1;
        } else if l.contains("->") {
            let q = quoted(l);
            if q.len() >= 2 {
                let (p, c) = (q[0].clone(), q[1].clone());
                let style = if l.contains("style = dotted") {
                    "dotted"
                } else if l.contains("style = dashed") {
                    "dashed"
                } else {
                    "solid"
                };
                if outputs.contains(&p) {
                    g.outputs.push((p.trim().to_string(), c, style == "dotted"));
                } else if style == "solid" {
                    g.then_arc.insert(p, (c, false));
                } else {
                    g.else_arc.insert(p, (c, style == "dotted"));
                }
            }
        } else if l.contains("[label =") {
            let q = quoted(l);
            if q.len() >= 2 {
                g.consts.insert(q[0].clone(), q[1].clone());
            }
        }
        i += 1;
    }
    Some(g)
}

impl DotGraph {
    fn var_index(&self, id: &str, names: &dyn Fn(&str) -> Option<usize>) -> Option<usize> {
        names(self.level_of.get(id)?)
    }

    /// The Boolean functions of the outputs (BDD dump): `names` maps a level label to a
    /// variable index.
    pub fn bdd_functions(&self, n: usize, names: &dyn Fn(&str) -> Option<usize>) -> Option<Vec<(String, Tt)>> {
        let mut memo: HashMap<String, Tt> = HashMap::new();
        fn rec(g: &DotGraph, id: &str, n: usize, names: &dyn Fn(&str) -> Option<usize>, memo: &mut HashMap<String, Tt>, depth: usize) -> Option<Tt> {
            if depth > 64 {
                return None;
            }
            if let Some(t) = memo.get(id) {
                return Some(t.clone());
            }
            let t = if let Some(lbl) = g.consts.get(id) {
                match lbl.as_str() {
                    "1" => Tt::one(n),
                    "0" => Tt::zero(n),
                    _ => return None,
                }
            } else {
                let v = g.var_index(id, names)?;
                let (th, tc) = g.then_arc.get(id)?;
                let (el, ec) = g.else_arc.get(id)?;
                let a = rec(g, th, n, names, memo, depth + 1)?;
                let b = rec(g, el, n, names, memo, depth + 1)?;
                let a = if *tc { a.not() } else { a };
                let b = if *ec { b.not() } else { b };
                Tt::var(n, v).ite(&a, &b)
            };
            memo.insert(id.to_string(), t.clone());
            Some(t)
        }
        self.outputs
            .iter()
            .map(|(name, root, c)| {
                let t = rec(self, root, n, names, &mut memo, 0)?;
                Some((name.clone(), if *c { t.not() } else { t }))
            })
            .collect()
    }

    /// The real-valued functions of the outputs (ADD dump).
    pub fn add_functions(&self, n: usize, names: &dyn Fn(&str) -> Option<usize>) -> Option<Vec<(String, AddFn)>> {
        fn rec(g: &DotGraph, id: &str, n: usize, names: &dyn Fn(&str) -> Option<usize>, depth: usize) -> Option<AddFn> {
            if depth > 64 {
                return None;
            }
            if let Some(lbl) = g.consts.get(id) {
                return Some(AddFn::constant(n, lbl.parse().ok()?));
            }
            let v = g.var_index(id, names)?;
            let (th, tc) = g.then_arc.get(id)?;
            let (el, ec) = g.else_arc.get(id)?;
            if *tc || *ec {
                return None;
            }
            let a = rec(g, th, n, names, depth + 1)?;
            let b = rec(g, el, n, names, depth + 1)?;
            Some(AddFn::from_fn(n, |m| if m >> v & 1 == 1 { a.get(m) } else { b.get(m) }))
        }
        self.outputs
            .iter()
            .map(|(name, root, c)| if *c { None } else { Some((name.clone(), rec(self, root, n, names, 0)?)) })
            .collect()
    }

    /// The families of the outputs (ZDD dump): a node of variable `v` denotes
    /// `else ∪ { s ∪ {v} : s ∈ then }`; constants 1 and 0 denote `{∅}` and `∅`.
    pub fn zdd_families(&self, nz: usize, names: &dyn Fn(&str) -> Option<usize>) -> Option<Vec<(String, Family)>> {
        fn rec(g: &DotGraph, id: &str, nz: usize, names: &dyn Fn(&str) -> Option<usize>, depth: usize) -> Option<Family> {
            if depth > 64 {
                return None;
            }
            if let Some(lbl) = g.consts.get(id) {
                return match lbl.as_str() {
                    "1" => Some(Family::base(nz)),
                    "0" => Some(Family::empty(nz)),
                    _ => None,
                };
            }
            let v = g.var_index(id, names)?;
            let (th, tc) = g.then_arc.get(id)?;
            let (el, ec) = g.else_arc.get(id)?;
            if *tc || *ec {
                return None;
            }
            let t = rec(g, th, nz, names, depth + 1)?;
            let e = rec(g, el, nz, names, depth + 1)?;
            Some(e.union(&t.map(|s| s | 1 << v)))
        }
        self.outputs
            .iter()
            .map(|(name, root, c)| if *c { None } else { Some((name.clone(), rec(self, root, nz, names, 0)?)) })
            .collect()
    }
}

// ---------------------------------------------------------------------------
// BLIF
// ---------------------------------------------------------------------------

/// A BLIF network: `.inputs`, `.outputs`, and `.names` tables (inputs, output, on-set rows).
#[derive(Clone, Debug, Default)]
pub struct Blif {
    /// `.inputs` names.
    pub inputs: Vec<String>,
    /// `.outputs` names.
    pub outputs: Vec<String>,
    /// Signal -> (fan-in signals, on-set rows).
    pub tables: BTreeMap<String, (Vec<String>, Vec<Vec<u8>>)>,
}

/// Parses BLIF text (`.model`, `.inputs`, `.outputs`, `.names`, `.end`; a body without
/// header is accepted, as written by `Cudd_DumpBlifBody`). Rows must have output `1`.
pub fn parse_blif(text: &str) -> Option<Blif> {
    let mut b = Blif::default();
    let mut cur: Option<String> = None;
    for raw in text.lines() {
        let l = raw.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let toks: Vec<&str> = l.split_whitespace().collect();
        match toks[0] {
            ".model" | ".end" => cur = None,
            ".inputs" => b.inputs.extend(toks[1..].iter().map(|s| s.to_string())),
            ".outputs" => b.outputs.extend(toks[1..].iter().map(|s| s.to_string())),
            ".names" => {
                let sig: Vec<String> = toks[1..].iter().map(|s| s.to_string()).collect();
                let (out, ins) = sig.split_last()?;
                b.tables.insert(out.clone(), (ins.to_vec(), Vec::new()));
                cur = Some(out.clone());
            }
            t if t.starts_with('.') => return None,
            _ => {
                let c = cur.as_ref()?;
                let ent = b.tables.get_mut(c)?;
                let (pat, out) = if ent.0.is_empty() { ("", toks[0]) } else { (toks[0], *toks.get(1)?) };
                if out != "1" || pat.len() != ent.0.len() {
                    return None;
                }
                ent.1.push(pat.as_bytes().to_vec());
            }
        }
    }
    Some(b)
}

impl Blif {
    /// The function of `signal`, with the primary inputs given by `input` (name ->
    /// variable index).
    pub fn function(&self, signal: &str, n: usize, input: &dyn Fn(&str) -> Option<usize>) -> Option<Tt> {
        let mut memo: HashMap<String, Tt> = HashMap::new();
        self.eval(signal, n, input, &mut memo, 0)
    }

    fn eval(&self, s: &str, n: usize, input: &dyn Fn(&str) -> Option<usize>, memo: &mut HashMap<String, Tt>, depth: usize) -> Option<Tt> {
        if depth > 200 {
            return None;
        }
        if let Some(t) = memo.get(s) {
            return Some(t.clone());
        }
        let t = match self.tables.get(s) {
            Some((ins, rows)) => {
                let vals: Vec<Tt> = ins.iter().map(|i| self.eval(i, n, input, memo, depth + 1)).collect::<Option<_>>()?;
                let mut acc = Tt::zero(n);
                for r in rows {
                    let mut c = Tt::one(n);
                    for (k, &ch) in r.iter().enumerate() {
                        match ch {
                            b'1' => c = c.and(&vals[k]),
                            b'0' => c = c.and(&vals[k].not()),
                            b'-' => {}
                            _ => return None,
                        }
                    }
                    acc = acc.or(&c);
                }
                acc
            }
            None => {
                if !self.inputs.is_empty() && !self.inputs.iter().any(|i| i == s) {
                    return None;
                }
                Tt::var(n, input(s)?)
            }
        };
        memo.insert(s.to_string(), t.clone());
        Some(t)
    }
}

/// `Cudd_DumpBlif` / `Cudd_DumpBlifBody`.
///
/// > "Writes a blif file representing the argument BDDs. Each BDD is written as a network
/// > of multiplexers. ... If the argument inames is non-null, it is assumed to hold the
/// > pointers to the names of the inputs. Similarly for onames. @return 1 in case of
/// > success; 0 otherwise (e.g., out-of-memory, file system full, or an ADD with constants
/// > different from 0 and 1)." (src_c/cudd/cuddExport.c:91-99); "One multiplexer is written
/// > for each BDD node." (cuddExport.c:206-207)
///
/// Relation: the network read back computes each `f[i]` at output `onames[i]`.
pub fn blif_ok(b: &Blif, fs: &[Tt], onames: &[String], input: &dyn Fn(&str) -> Option<usize>) -> bool {
    let n = fs.first().map_or(0, |f| f.n());
    fs.iter().zip(onames).all(|(f, o)| b.function(o, n, input).as_ref() == Some(f))
}

// ---------------------------------------------------------------------------
// Expressions (factored forms, DDcal)
// ---------------------------------------------------------------------------

/// Operator spelling of an expression syntax.
#[derive(Clone, Copy, Debug)]
pub struct ExprSyntax {
    /// Conjunction.
    pub and: char,
    /// Disjunction.
    pub or: char,
    /// Prefix negation (`!`) if true, postfix (`'`) if false.
    pub prefix_not: bool,
}

/// `Cudd_DumpFactoredForm`: genlib syntax `*`, `+`, `!` (src_c/cudd/cuddExport.c:848-849).
pub const GENLIB: ExprSyntax = ExprSyntax { and: '*', or: '+', prefix_not: true };
/// `Cudd_FactoredFormString`: "The factored form uses & for conjunction, | for disjunction
/// and ! for negation." (src_c/cudd/cuddExport.c:916-917)
pub const CSTYLE: ExprSyntax = ExprSyntax { and: '&', or: '|', prefix_not: true };
/// DDcal syntax: `*`, `+`, postfix `'` (`I-8`).
pub const DDCAL: ExprSyntax = ExprSyntax { and: '*', or: '+', prefix_not: false };

/// Evaluates an expression; `atom` maps names (and constants) to functions.
pub fn eval_expr(s: &str, syn: ExprSyntax, n: usize, atom: &dyn Fn(&str) -> Option<Tt>) -> Option<Tt> {
    let toks: Vec<char> = s.chars().collect();
    let mut p = 0;
    let r = expr_or(&toks, &mut p, syn, n, atom)?;
    while p < toks.len() && toks[p].is_whitespace() {
        p += 1;
    }
    if p == toks.len() {
        Some(r)
    } else {
        None
    }
}

fn skip(t: &[char], p: &mut usize) {
    while *p < t.len() && t[*p].is_whitespace() {
        *p += 1;
    }
}

fn expr_or(t: &[char], p: &mut usize, syn: ExprSyntax, n: usize, atom: &dyn Fn(&str) -> Option<Tt>) -> Option<Tt> {
    let mut a = expr_and(t, p, syn, n, atom)?;
    loop {
        skip(t, p);
        if *p < t.len() && t[*p] == syn.or {
            *p += 1;
            a = a.or(&expr_and(t, p, syn, n, atom)?);
        } else {
            return Some(a);
        }
    }
}

fn expr_and(t: &[char], p: &mut usize, syn: ExprSyntax, n: usize, atom: &dyn Fn(&str) -> Option<Tt>) -> Option<Tt> {
    let mut a = expr_not(t, p, syn, n, atom)?;
    loop {
        skip(t, p);
        if *p < t.len() && t[*p] == syn.and {
            *p += 1;
            a = a.and(&expr_not(t, p, syn, n, atom)?);
        } else {
            return Some(a);
        }
    }
}

fn expr_not(t: &[char], p: &mut usize, syn: ExprSyntax, n: usize, atom: &dyn Fn(&str) -> Option<Tt>) -> Option<Tt> {
    skip(t, p);
    if syn.prefix_not && *p < t.len() && t[*p] == '!' {
        *p += 1;
        return Some(expr_not(t, p, syn, n, atom)?.not());
    }
    let mut a = if *p < t.len() && t[*p] == '(' {
        *p += 1;
        let a = expr_or(t, p, syn, n, atom)?;
        skip(t, p);
        if *p >= t.len() || t[*p] != ')' {
            return None;
        }
        *p += 1;
        a
    } else {
        let st = *p;
        while *p < t.len() && (t[*p].is_alphanumeric() || t[*p] == '_' || t[*p] == '.' || t[*p] == '[' || t[*p] == ']') {
            *p += 1;
        }
        if st == *p {
            return None;
        }
        let name: String = t[st..*p].iter().collect();
        atom(&name)?
    };
    if !syn.prefix_not {
        while *p < t.len() && t[*p] == '\'' {
            *p += 1;
            a = a.not();
        }
    }
    Some(a)
}

/// Constant atoms of the factored forms: `CONST1`/`CONST0` (`Cudd_DumpFactoredForm`) and
/// `true`/`false` (`Cudd_FactoredFormString`) (`I-9`).
pub fn const_atom(s: &str, n: usize) -> Option<Tt> {
    match s {
        "CONST1" | "true" => Some(Tt::one(n)),
        "CONST0" | "false" => Some(Tt::zero(n)),
        _ => None,
    }
}

/// `Cudd_DumpFactoredForm` / `Cudd_FactoredFormString`.
///
/// > "Writes factored forms representing the argument BDDs. The format of the factored form
/// > is the one used in the genlib files for technology mapping in sis. ... If the argument
/// > inames is non-null, it is assumed to hold the pointers to the names of the inputs.
/// > Similarly for onames. If the number of output nodes is 0, it is interpreted as 1, but
/// > no output name followed by equal sign is printed before the factored form."
/// > (src_c/cudd/cuddExport.c:845-856)
///
/// Relation: each `name = expression` line (or the bare expression for `n = 0` and for the
/// string version) denotes the dumped function.
pub fn factored_form_ok(text: &str, syn: ExprSyntax, f: &Tt, var: &dyn Fn(&str) -> Option<usize>) -> bool {
    let n = f.n();
    let atom = |s: &str| const_atom(s, n).or_else(|| Some(Tt::var(n, var(s)?)));
    eval_expr(text.trim(), syn, n, &atom).as_ref() == Some(f)
}

/// Reads back `Cudd_DumpDDcal` output (`I-8`): a line listing the inputs (absent when
/// there are no variables; it has no `=`), then `name = expression` definitions, then
/// `[outputs]`. Returns the functions of the outputs, in order.
///
/// > "Writes a DDcal file representing the argument BDDs. ... If the argument inames is
/// > non-null, it is assumed to hold the pointers to the names of the inputs. Similarly for
/// > onames." (src_c/cudd/cuddExport.c:690-695)
pub fn ddcal_functions(text: &str, n: usize, var: &dyn Fn(&str) -> Option<usize>) -> Option<Vec<(String, Tt)>> {
    let mut defs: HashMap<String, Tt> = HashMap::new();
    let mut outs: Vec<String> = Vec::new();
    for (k, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if l.is_empty() || (k == 0 && !l.contains('=')) {
            continue;
        }
        if l.starts_with('[') {
            outs = l.trim_matches(|c| c == '[' || c == ']').split_whitespace().map(|s| s.to_string()).collect();
            continue;
        }
        let (lhs, rhs) = l.split_once('=')?;
        let atom = |s: &str| -> Option<Tt> {
            if s == "1" {
                return Some(Tt::one(n));
            }
            if s == "0" {
                return Some(Tt::zero(n));
            }
            defs.get(s).cloned().or_else(|| Some(Tt::var(n, var(s)?)))
        };
        let t = eval_expr(rhs, DDCAL, n, &atom)?;
        defs.insert(lhs.trim().to_string(), t);
    }
    outs.into_iter().map(|o| Some((o.clone(), defs.get(&o)?.clone()))).collect()
}
