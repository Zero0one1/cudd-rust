//! The remaining documented functions (priority 5): the matrix readers `Cudd_addRead`,
//! `Cudd_bddRead` and `Cudd_addHarwell`, `Cudd_DumpDaVinci`, `Cudd_zddPrintCover`, the reordering reports
//! (`Cudd_PrintGroupedOrder`, `Cudd_StdPreReordHook`, `Cudd_StdPostReordHook`, `Cudd_EnableReorderingReporting`,
//! `Cudd_DisableReorderingReporting`, `Cudd_ReorderingReporting`), and the remaining dddmp
//! formats (`Dddmp_cuddBddStorePrefix`, `Dddmp_cuddBddStoreBlif`, `Dddmp_cuddBddStoreSmv`
//! and their array versions, `Dddmp_Text2Bin`, `Dddmp_Bin2Text`,
//! `Dddmp_cuddBddArrayLoadCnf`, `Dddmp_cuddHeaderLoadCnf`) (`X-n` entries of
//! `AMBIGUITIES.md`).
//!
//! As in [`crate::io`], outputs are read back and compared semantically; addresses and
//! node names are never compared.

use std::collections::HashMap;

use crate::addfn::AddFn;
use crate::family::Family;
use crate::io::{eval_expr, ExprSyntax, Product};
use crate::tt::Tt;

// ---------------------------------------------------------------------------
// Matrix readers
// ---------------------------------------------------------------------------

/// The number of index bits the readers use for `m` rows (or columns): the smallest `k`
/// with `2^k >= m` (0 for `m <= 1`).
///
/// > "On output, they [nx and ny] hold the numbers of row and column variables actually
/// > used by the matrix." (src_c/cudd/cuddRead.c:103-104); "row and column numbers start
/// > from 0" (comment in the code, cuddRead.c:172, `X-1`)
pub fn index_bits(m: usize) -> usize {
    let mut k = 0;
    while (1usize << k) < m {
        k += 1;
    }
    k
}

/// The (row, column) a minterm encodes: `x[0]` and `y[0]` are the most significant bits,
/// `x[i]` is variable `xs[i]`, `y[i]` is variable `ys[i]`.
fn row_col(mt: u32, xs: &[usize], ys: &[usize]) -> (usize, usize) {
    let enc = |vs: &[usize]| vs.iter().fold(0usize, |a, &v| a << 1 | (mt >> v & 1) as usize);
    (enc(xs), enc(ys))
}

/// `Cudd_addRead`.
///
/// > "Reads in a sparse matrix specified in a simple format. The first line of the input
/// > contains the numbers of rows and columns. The remaining lines contain the elements of
/// > the matrix, one per line. Given a background value (specified by the background field
/// > of the manager), only the values different from it are explicitly listed. Each
/// > foreground element is described by two integers, i.e., the row and column number, and
/// > a real number, i.e., the value. Cudd_addRead produces an ADD that depends on two sets
/// > of variables: x and y. The x variables (x\[0\] ... x\[nx-1\]) encode the row index and
/// > the y variables (y\[0\] ... y\[ny-1\]) encode the column index. x\[0\] and y\[0\] are
/// > the most significant bits in the indices. ... The index of x\[i\] is bx+i*sx, and the
/// > index of y\[i\] is by+i*sy." (src_c/cudd/cuddRead.c:91-107)
///
/// The ADD over `n` variables: the listed value at each listed (row, column), the
/// background everywhere else (including the codes of rows and columns beyond the matrix).
pub fn add_read(n: usize, entries: &[(usize, usize, f64)], xs: &[usize], ys: &[usize], background: f64) -> AddFn {
    AddFn::from_fn(n, |mt| {
        let rc = row_col(mt, xs, ys);
        entries.iter().find(|e| (e.0, e.1) == rc).map_or(background, |e| e.2)
    })
}

/// `Cudd_bddRead`.
///
/// > "Reads in a graph (without labels) given as an adjacency matrix. The first line of
/// > the input contains the numbers of rows and columns of the adjacency matrix. The
/// > remaining lines contain the arcs of the graph, one per line. Each arc is described by
/// > two integers, i.e., the row and column number, or the indices of the two endpoints.
/// > Cudd_bddRead produces a BDD that depends on two sets of variables: x and y. ..."
/// > (src_c/cudd/cuddRead.c:337-345)
///
/// The characteristic function of the arcs.
pub fn bdd_read(n: usize, arcs: &[(usize, usize)], xs: &[usize], ys: &[usize]) -> Tt {
    Tt::from_fn(n, |mt| arcs.contains(&row_col(mt, xs, ys)))
}

/// `Cudd_addHarwell` on a real unsymmetric assembled (`RUA`) matrix without right-hand
/// sides.
///
/// > "Reads in a matrix in the format of the Harwell-Boeing benchmark suite. The variables
/// > are ordered as follows: x\[0\] y\[0\] x\[1\] y\[1\] ... 0 is the most significant
/// > bit. On input, nx and ny hold the numbers of row and column variables already in
/// > existence. ... On output, nx and ny hold the numbers of row and column variables
/// > actually used by the matrix. m and n are set to the numbers of rows and columns of the
/// > matrix. ... The ADD for the sparse matrix is returned in E" (src_c/cudd/cuddHarwell.c:87-103)
///
/// The ADD over `n` variables: the value of each entry (0-based row and column; the file
/// is 1-based, `X-10`) and 0 elsewhere. The variable indices are `bx + i*sx` and
/// `by + i*sy` as in [`add_read`] (the documented interleaving is `bx = 0, sx = 2, by = 1,
/// sy = 2`).
pub fn add_harwell(n: usize, entries: &[(usize, usize, f64)], xs: &[usize], ys: &[usize]) -> AddFn {
    add_read(n, entries, xs, ys, 0.0)
}

/// The variable indices of the readers: "the index of x\[i\] is bx+i*sx, and the index of
/// y\[i\] is by+i*sy" (src_c/cudd/cuddRead.c:106-107).
pub fn read_var_indices(k: usize, b: usize, s: usize) -> Vec<usize> {
    (0..k).map(|i| b + i * s).collect()
}

// ---------------------------------------------------------------------------
// daVinci
// ---------------------------------------------------------------------------

/// A daVinci term: a string, a list, or an application `f(args)`.
#[derive(Clone, Debug, PartialEq)]
pub enum Term {
    /// `"text"`.
    Str(String),
    /// `[t, ...]`.
    List(Vec<Term>),
    /// `name(t, ...)`.
    App(String, Vec<Term>),
}

/// Parses one daVinci term (the term syntax of the daVinci graph format, `X-2`).
pub fn parse_term(text: &str) -> Option<Term> {
    let t: Vec<char> = text.chars().collect();
    let mut p = 0;
    let r = term(&t, &mut p)?;
    while p < t.len() && t[p].is_whitespace() {
        p += 1;
    }
    (p == t.len()).then_some(r)
}

fn term(t: &[char], p: &mut usize) -> Option<Term> {
    while *p < t.len() && t[*p].is_whitespace() {
        *p += 1;
    }
    match *t.get(*p)? {
        '"' => {
            let st = *p + 1;
            let len = t[st..].iter().position(|&c| c == '"')?;
            *p = st + len + 1;
            Some(Term::Str(t[st..st + len].iter().collect()))
        }
        '[' => {
            *p += 1;
            Some(Term::List(term_seq(t, p, ']')?))
        }
        c if c.is_ascii_alphabetic() => {
            let st = *p;
            while *p < t.len() && (t[*p].is_ascii_alphanumeric() || t[*p] == '_') {
                *p += 1;
            }
            let name: String = t[st..*p].iter().collect();
            if t.get(*p) != Some(&'(') {
                return None;
            }
            *p += 1;
            Some(Term::App(name, term_seq(t, p, ')')?))
        }
        _ => None,
    }
}

fn term_seq(t: &[char], p: &mut usize, close: char) -> Option<Vec<Term>> {
    let mut v = Vec::new();
    loop {
        while *p < t.len() && t[*p].is_whitespace() {
            *p += 1;
        }
        if t.get(*p) == Some(&close) {
            *p += 1;
            return Some(v);
        }
        if !v.is_empty() {
            if t.get(*p) != Some(&',') {
                return None;
            }
            *p += 1;
        }
        v.push(term(t, p)?);
    }
}

fn attr<'a>(attrs: &'a Term, key: &str) -> Option<&'a str> {
    let Term::List(v) = attrs else { return None };
    v.iter().find_map(|a| match a {
        Term::App(f, args) if f == "a" && args.len() == 2 && args[0] == Term::Str(key.to_string()) => match &args[1] {
            Term::Str(s) => Some(s.as_str()),
            _ => None,
        },
        _ => None,
    })
}

/// The function of an edge `e(kind, attrs, node)`: red edges are complemented (`X-2`).
fn davinci_edge(e: &Term, n: usize, var: &dyn Fn(&str) -> Option<usize>, defs: &mut HashMap<String, Tt>) -> Option<(String, Tt)> {
    let Term::App(f, args) = e else { return None };
    if f != "e" || args.len() != 3 {
        return None;
    }
    let Term::Str(kind) = &args[0] else { return None };
    let g = davinci_node(&args[2], n, var, defs)?;
    let g = if attr(&args[1], "EDGECOLOR")? == "red" { g.not() } else { g };
    Some((kind.clone(), g))
}

fn davinci_node(t: &Term, n: usize, var: &dyn Fn(&str) -> Option<usize>, defs: &mut HashMap<String, Tt>) -> Option<Tt> {
    let Term::App(f, args) = t else { return None };
    match (f.as_str(), args.as_slice()) {
        ("r", [Term::Str(id)]) => defs.get(id).cloned(),
        ("l", [Term::Str(id), Term::App(nf, nargs)]) if nf == "n" && nargs.len() == 3 => {
            let Term::Str(kind) = &nargs[0] else { return None };
            let obj = attr(&nargs[1], "OBJECT")?;
            let g = match kind.as_str() {
                "constant" => match obj.parse::<f64>().ok()? {
                    v if v == 1.0 => Tt::one(n),
                    v if v == 0.0 => Tt::zero(n),
                    _ => return None,
                },
                "internal" => {
                    let Term::List(es) = &nargs[2] else { return None };
                    let mut th = None;
                    let mut el = None;
                    for e in es {
                        match davinci_edge(e, n, var, defs)? {
                            (k, g) if k == "then" => th = Some(g),
                            (k, g) if k == "else" => el = Some(g),
                            _ => return None,
                        }
                    }
                    Tt::var(n, var(obj)?).ite(&th?, &el?)
                }
                _ => return None,
            };
            defs.insert(id.clone(), g.clone());
            Some(g)
        }
        _ => None,
    }
}

/// Reads back `Cudd_DumpDaVinci` output: `[l(name, n("root", attrs, [edge])), ...]`, where
/// an internal node is `l(id, n("internal", [a("OBJECT", var), ...], [then-edge,
/// else-edge]))`, a constant `l(id, n("constant", [a("OBJECT", value)], []))`, a repeated
/// node `r(id)`, and a red edge is complemented (`X-2`). Returns the outputs in order.
///
/// > "Writes a daVinci file representing the argument BDDs. ... Cudd_DumpDaVinci uses a
/// > minimal unique subset of the hexadecimal address of a node as name for it. If the
/// > argument inames is non-null, it is assumed to hold the pointers to the names of the
/// > inputs. Similarly for onames. @return 1 in case of success; 0 otherwise"
/// > (src_c/cudd/cuddExport.c:571-579)
pub fn davinci_functions(text: &str, n: usize, var: &dyn Fn(&str) -> Option<usize>) -> Option<Vec<(String, Tt)>> {
    let Term::List(roots) = parse_term(text)? else { return None };
    let mut defs = HashMap::new();
    roots
        .iter()
        .map(|r| {
            let Term::App(l, args) = r else { return None };
            let [Term::Str(name), Term::App(nf, nargs)] = args.as_slice() else { return None };
            if l != "l" || nf != "n" || nargs.len() != 3 || nargs[0] != Term::Str("root".into()) {
                return None;
            }
            let Term::List(es) = &nargs[2] else { return None };
            let [e] = es.as_slice() else { return None };
            Some((name.clone(), davinci_edge(e, n, var, &mut defs)?.1))
        })
        .collect()
}

// ---------------------------------------------------------------------------
// zddPrintCover
// ---------------------------------------------------------------------------

/// The cubes of a ZDD cover over `2n` ZDD variables: ZDD variable `2i` is the positive and
/// `2i + 1` the negative literal of BDD variable `i` (the encoding of `Cudd_zddIsop` and
/// `Cudd_MakeBddFromZddCover`, `X-3`). `None` if a set holds both literals of a variable
/// (not a cube).
pub fn cover_cubes(fam: &Family) -> Option<Vec<Vec<u8>>> {
    let n = fam.nz() / 2;
    fam.sets()
        .iter()
        .map(|&s| {
            (0..n)
                .map(|i| match (s >> (2 * i) & 1, s >> (2 * i + 1) & 1) {
                    (0, 0) => Some(b'-'),
                    (1, 0) => Some(b'1'),
                    (0, 1) => Some(b'0'),
                    _ => None,
                })
                .collect()
        })
        .collect()
}

/// `Cudd_zddPrintCover`.
///
/// > "Prints a sum of products from a ZDD representing a cover. @return 1 if successful; 0
/// > otherwise." (src_c/cudd/cuddZddUtil.c:120-122)
///
/// Relation: one product per cube of the cover, with value 1; the pattern of a cube has
/// one character per BDD variable (`X-3`).
pub fn zdd_print_cover_ok(fam: &Family, ps: &[Product]) -> bool {
    let Some(mut cubes) = cover_cubes(fam) else { return false };
    let mut got: Vec<Vec<u8>> = ps.iter().map(|p| p.0.clone()).collect();
    cubes.sort();
    got.sort();
    ps.iter().all(|p| p.1 == 1.0) && got == cubes
}

// ---------------------------------------------------------------------------
// Reordering reports
// ---------------------------------------------------------------------------

/// The method names of the reordering report, by `Cudd_ReorderingType` (`X-4`; resolved
/// from cuddAPI.c:3620-3680). `None` for `CUDD_REORDER_SAME` and `CUDD_REORDER_NONE`.
pub fn report_method_name(method: usize) -> Option<&'static str> {
    Some(match method {
        2 | 3 => "random",
        4 => "sifting",
        5 => "converging sifting",
        6 => "symmetric sifting",
        7 => "converging symmetric sifting",
        8..=10 => "window",
        11..=13 => "converging window",
        14 => "group sifting",
        15 => "converging group sifting",
        16 => "annealing",
        17 => "genetic",
        18 => "linear sifting",
        19 => "converging linear sifting",
        20 => "lazy sifting",
        21 => "exact",
        _ => return None,
    })
}

/// A parsed reordering report: `(kind, method, initial size, final size, seconds)`.
pub type Report = (String, String, i64, i64, f64);

/// Parses the text printed by `Cudd_StdPreReordHook` and `Cudd_StdPostReordHook`:
/// `<kind> reordering with <method>: from <initial> to ... <final> nodes in <t> sec`
/// (`X-4`).
pub fn parse_report(text: &str) -> Option<Report> {
    let l = text.strip_suffix('\n')?;
    if l.contains('\n') {
        return None;
    }
    let (kind, rest) = l.split_once(" reordering with ")?;
    let (method, rest) = rest.split_once(": from ")?;
    let (from, rest) = rest.split_once(" to ... ")?;
    let (to, rest) = rest.split_once(" nodes in ")?;
    let secs = rest.strip_suffix(" sec")?;
    Some((kind.to_string(), method.to_string(), from.parse().ok()?, to.parse().ok()?, secs.parse().ok()?))
}

/// `Cudd_EnableReorderingReporting` with `Cudd_ReduceHeap` / `Cudd_zddReduceHeap`.
///
/// > "Enables reporting of reordering stats. ... Installs functions in the pre-reordering
/// > and post-reordering hooks." (src_c/cudd/cuddAPI.c:3726-3731); `Cudd_StdPreReordHook`:
/// > "Prints on the manager's stdout reordering method and initial size."
/// > (cuddAPI.c:3602); `Cudd_StdPostReordHook`: "Prints on the manager's stdout final size
/// > and reordering time." (cuddAPI.c:3694)
///
/// Relation: one report naming the kind (`BDD` or `ZDD`) and the method, with the node
/// counts (`Cudd_ReadNodeCount` / `Cudd_zddReadNodeCount`) before and after the
/// reordering, and a non-negative time.
pub fn report_ok(r: &Report, kind: &str, method: usize, before: i64, after: i64) -> bool {
    r.0 == kind && Some(r.1.as_str()) == report_method_name(method) && r.2 == before && r.3 == after && r.4 >= 0.0
}

/// `Cudd_ReorderingReporting`: "Returns 1 if reporting of reordering stats is enabled; 0
/// otherwise." (src_c/cudd/cuddAPI.c:3778-3779). The state after a sequence of
/// `Cudd_EnableReorderingReporting` (`true`) and `Cudd_DisableReorderingReporting`
/// (`false`) calls on a new manager: the last call wins (`X-5`).
pub fn reordering_reporting(calls: &[bool]) -> bool {
    calls.last().copied().unwrap_or(false)
}

/// A parsed group of `Cudd_PrintGroupedOrder`: its members (variable indices or
/// subgroups) and the flag letters printed after `|`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// Members in order.
    pub items: Vec<GroupItem>,
    /// Flags (`F` fixed, `N` new node, `S` soft).
    pub flags: String,
}

/// A member of a [`Group`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupItem {
    /// A variable index.
    Var(usize),
    /// A subgroup.
    Sub(Group),
}

/// Parses the parenthesized list of `Cudd_PrintGroupedOrder` (`X-11`): `(` members
/// separated by `,` [`|` flags] `)`, a member being a variable index or a group; one line.
pub fn parse_grouped_order(text: &str) -> Option<Group> {
    let t: Vec<char> = text.strip_suffix('\n')?.chars().collect();
    let mut p = 0;
    let g = group(&t, &mut p)?;
    (p == t.len()).then_some(g)
}

fn group(t: &[char], p: &mut usize) -> Option<Group> {
    if t.get(*p) != Some(&'(') {
        return None;
    }
    *p += 1;
    let mut items = Vec::new();
    let mut flags = String::new();
    loop {
        let item = if t.get(*p) == Some(&'(') {
            GroupItem::Sub(group(t, p)?)
        } else {
            let st = *p;
            while *p < t.len() && t[*p].is_ascii_digit() {
                *p += 1;
            }
            GroupItem::Var(t[st..*p].iter().collect::<String>().parse().ok()?)
        };
        items.push(item);
        match t.get(*p)? {
            ',' => *p += 1,
            '|' => {
                *p += 1;
                while *p < t.len() && t[*p].is_ascii_uppercase() {
                    flags.push(t[*p]);
                    *p += 1;
                }
                if t.get(*p) != Some(&')') {
                    return None;
                }
                *p += 1;
                return Some(Group { items, flags });
            }
            ')' => {
                *p += 1;
                return Some(Group { items, flags });
            }
            _ => return None,
        }
    }
}

impl Group {
    /// The variable indices in printed order.
    pub fn leaves(&self) -> Vec<usize> {
        self.items
            .iter()
            .flat_map(|i| match i {
                GroupItem::Var(v) => vec![*v],
                GroupItem::Sub(g) => g.leaves(),
            })
            .collect()
    }
    /// Every subgroup (not the outermost list), as (sorted members, fixed).
    pub fn subgroups(&self) -> Vec<(Vec<usize>, bool)> {
        let mut out = Vec::new();
        for i in &self.items {
            if let GroupItem::Sub(g) = i {
                let mut l = g.leaves();
                l.sort_unstable();
                out.push((l, g.flags.contains('F')));
                out.extend(g.subgroups());
            }
        }
        out
    }
}

/// `Cudd_PrintGroupedOrder`.
///
/// > "Hook function to print the current variable order. It may be called before or after
/// > reordering. Prints on the manager's stdout a parenthesized list that describes the
/// > variable groups. @return 1 if successful; 0 otherwise." (src_c/cudd/cuddAPI.c:3797-3803);
/// > `Mtr_PrintGroupedOrder`: "After each group, the group's flag are printed, preceded by a
/// > `|'. For each flag (except MTR_TERMINAL) a character is printed. F: MTR_FIXED ..."
/// > (src_c/mtr/mtrGroup.c:612-620)
///
/// Relation: the list parses (`X-11`), its variables are the current order (`order[level]
/// = index`), and its subgroups are the groups made with `Cudd_MakeTreeNode` (as sets of
/// indices, with their fixed flag).
pub fn grouped_order_ok(g: &Group, order: &[usize], groups: &[(Vec<usize>, bool)]) -> bool {
    let mut got = g.subgroups();
    let mut want = groups.to_vec();
    got.sort();
    want.sort();
    g.leaves() == order && got == want && g.flags.is_empty()
}

// ---------------------------------------------------------------------------
// dddmp: prefix, BLIF and SMV stores
// ---------------------------------------------------------------------------

/// The default input name of variable `i` in the dddmp prefix, BLIF and SMV stores
/// (`X-6`, resolved from dddmpStoreMisc.c:549).
pub fn dddmp_input_name(i: usize) -> String {
    format!("inNode{i}")
}

/// The default name of output `i` (`X-6`, dddmpStoreMisc.c:571).
pub fn dddmp_output_name(i: usize) -> String {
    format!("outNode{i}")
}

/// An s-expression.
#[derive(Clone, Debug, PartialEq)]
enum Sx {
    Atom(String),
    List(Vec<Sx>),
}

fn sx_parse(t: &[char], p: &mut usize) -> Option<Sx> {
    while *p < t.len() && t[*p].is_whitespace() {
        *p += 1;
    }
    if *t.get(*p)? == '(' {
        *p += 1;
        let mut v = Vec::new();
        loop {
            while *p < t.len() && t[*p].is_whitespace() {
                *p += 1;
            }
            if *t.get(*p)? == ')' {
                *p += 1;
                return Some(Sx::List(v));
            }
            v.push(sx_parse(t, p)?);
        }
    }
    let st = *p;
    while *p < t.len() && !t[*p].is_whitespace() && t[*p] != '(' && t[*p] != ')' {
        *p += 1;
    }
    (st < *p).then(|| Sx::Atom(t[st..*p].iter().collect()))
}

fn sx_eval(e: &Sx, n: usize, defs: &HashMap<String, Tt>, var: &dyn Fn(&str) -> Option<usize>) -> Option<Tt> {
    match e {
        Sx::Atom(a) => match a.as_str() {
            "vss" => Some(Tt::zero(n)),
            "vdd" => Some(Tt::one(n)),
            _ => defs.get(a).cloned().or_else(|| Some(Tt::var(n, var(a)?))),
        },
        Sx::List(v) => {
            let Sx::Atom(op) = v.first()? else { return None };
            let args: Vec<Tt> = v[1..].iter().map(|x| sx_eval(x, n, defs, var)).collect::<Option<_>>()?;
            match (op.as_str(), args.as_slice()) {
                ("NOT", [a]) => Some(a.not()),
                ("AND", [_, ..]) => Some(args.iter().fold(Tt::one(n), |a, b| a.and(b))),
                ("OR", [_, ..]) => Some(args.iter().fold(Tt::zero(n), |a, b| a.or(b))),
                _ => None,
            }
        }
    }
}

/// Reads back the prefix store (`X-7`): `(COMMENT ...)` forms are skipped; `(OR f a b)`,
/// `(AND f a b)` and `(BUF f a)` define `f`; sub-expressions use `AND`, `OR`, `NOT`; `vss`
/// is 0 and `vdd` is 1. Returns every defined signal.
///
/// > "For each BDD node of function f, variable v, then child T, and else child E it
/// > stores: f = v * T + v' * E that is (OR f (AND v T) (AND (NOT v) E)) If E is a
/// > complemented child this results in the following (OR f (AND v T) (AND (NOT v) (NOT
/// > E))) Comments (COMMENT) are added at the beginning of the description to describe
/// > inputs and outputs of the design. A buffer (BUF) is add on the output to cope with
/// > complemented functions." (src_c/dddmp/dddmpStoreMisc.c:470-479)
pub fn prefix_functions(text: &str, n: usize, var: &dyn Fn(&str) -> Option<usize>) -> Option<HashMap<String, Tt>> {
    let t: Vec<char> = text.chars().collect();
    let mut p = 0;
    let mut defs: HashMap<String, Tt> = HashMap::new();
    loop {
        while p < t.len() && t[p].is_whitespace() {
            p += 1;
        }
        if p == t.len() {
            return Some(defs);
        }
        let Sx::List(v) = sx_parse(&t, &mut p)? else { return None };
        let Some(Sx::Atom(op)) = v.first() else { return None };
        if op == "COMMENT" {
            continue;
        }
        let Some(Sx::Atom(name)) = v.get(1) else { return None };
        let args: Vec<Tt> = v[2..].iter().map(|x| sx_eval(x, n, &defs, var)).collect::<Option<_>>()?;
        let g = match (op.as_str(), args.as_slice()) {
            ("BUF", [a]) => a.clone(),
            ("AND", [_, ..]) => args.iter().fold(Tt::one(n), |a, b| a.and(b)),
            ("OR", [_, ..]) => args.iter().fold(Tt::zero(n), |a, b| a.or(b)),
            _ => return None,
        };
        defs.insert(name.clone(), g);
    }
}

/// `&`, `|`, prefix `!`: the expression syntax of the SMV store (`X-8`).
pub const SMV: ExprSyntax = ExprSyntax { and: '&', or: '|', prefix_not: true };

/// Reads back the SMV store (`X-8`): `MODULE`, `IVAR` with `name : boolean;`
/// declarations, then `DEFINE` with `name := expression` definitions (`1` and `0` are
/// constants). Returns every defined signal, and whether every definition ends with `;`
/// as the SMV language requires.
///
/// > "Writes a dump file representing the argument BDD in a SMV notation. ... One
/// > multiplexer is written for each BDD node." (src_c/dddmp/dddmpStoreMisc.c:1167-1171)
pub fn smv_functions(text: &str, n: usize, var: &dyn Fn(&str) -> Option<usize>) -> Option<(HashMap<String, Tt>, bool)> {
    let mut defs: HashMap<String, Tt> = HashMap::new();
    let mut terminated = true;
    let mut in_define = false;
    for raw in text.lines() {
        let l = raw.trim();
        if l.is_empty() || l.starts_with("MODULE") || l == "IVAR" {
            continue;
        }
        if l == "DEFINE" {
            in_define = true;
            continue;
        }
        if !in_define {
            if !l.ends_with(": boolean;") {
                return None;
            }
            continue;
        }
        let (lhs, rhs) = l.split_once(":=")?;
        let rhs = rhs.trim();
        let body = match rhs.strip_suffix(';') {
            Some(b) => b,
            None => {
                terminated = false;
                rhs
            }
        };
        let atom = |s: &str| -> Option<Tt> {
            match s {
                "1" => Some(Tt::one(n)),
                "0" => Some(Tt::zero(n)),
                _ => defs.get(s).cloned().or_else(|| Some(Tt::var(n, var(s)?))),
            }
        };
        let g = eval_expr(body, SMV, n, &atom)?;
        defs.insert(lhs.trim().to_string(), g);
    }
    Some((defs, terminated))
}

/// `Dddmp_cuddBddStorePrefix` / `StoreBlif` / `StoreSmv` and their array versions.
///
/// > "Dumps the argument BDD to file. Dumping is done through
/// > Dddmp_cuddBddArrayStorePrefix. A dummy array of 1 BDD root is used for this purpose."
/// > (src_c/dddmp/dddmpStoreMisc.c:78-80, and likewise for Blif and Smv); "It returns 1 in
/// > case of success; 0 otherwise ... If the argument inputNames is non-null, it is assumed
/// > to hold the pointers to the names of the inputs. Similarly for outputNames."
/// > (dddmpStoreMisc.c:464-469)
///
/// Relation: each output (`outputNames[i]`, or [`dddmp_output_name`]) denotes `fs[i]`.
pub fn dddmp_store_ok(defs: &HashMap<String, Tt>, fs: &[Tt], onames: &[String]) -> bool {
    fs.iter().zip(onames).all(|(f, o)| defs.get(o) == Some(f))
}

// ---------------------------------------------------------------------------
// dddmp: format conversion
// ---------------------------------------------------------------------------

/// `Dddmp_Text2Bin` / `Dddmp_Bin2Text`.
///
/// > "Converts from ASCII to binary format. A BDD array is loaded and and stored to the
/// > target file." (src_c/dddmp/dddmpConvert.c:66-69); "Converts from binary to ASCII
/// > format." (dddmpConvert.c:117-120)
///
/// Relation: loading the converted file (`DDDMP_VAR_MATCHIDS`, `DDDMP_MODE_DEFAULT`)
/// gives the stored roots, in order, and its header names the target mode (`X-9`).
pub fn convert_ok(stored: &[Tt], loaded: &[Tt], header_mode: Option<char>, target_binary: bool) -> bool {
    stored == loaded && header_mode == Some(if target_binary { 'B' } else { 'A' })
}

/// The mode letter of a dddmp text or binary header (`.mode A` or `.mode B`).
pub fn header_mode(data: &[u8]) -> Option<char> {
    let pos = data.windows(6).position(|w| w == b".mode ")?;
    data.get(pos + 6).map(|&b| b as char)
}
