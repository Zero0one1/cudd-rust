#!/usr/bin/env python3
"""Generate cudd-rs/api/api_map.csv (and the generated part of README.md) from the
CUDD 3.0 C sources in ../../src_c, using libclang (python3-clang, LLVM 18).

Run from anywhere with `python3 -I`:

    python3 -I cudd-rs/api/gen_api_map.py [--cbuild DIR] [--verify]

--cbuild must contain the configure-generated config.h (default:
/utils/trans_proj/.temp/cbuild).  --verify cross-checks the function set against
Universal Ctags (which also sees code in disabled #if branches).

This is a dev tool for scheduling the port, not part of the Rust library.
"""
import argparse
import collections
import csv
import os
import re
import subprocess
import sys

from clang import cindex
from clang.cindex import CursorKind as CK, TypeKind as TK, StorageClass, TokenKind

DEBUG_CASTS = False
HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.normpath(os.path.join(HERE, "..", ".."))
SRC = os.path.join(REPO, "src_c")

# ---------------------------------------------------------------- inputs
LIB_GLOBS = [
    ("cudd", lambda f: f.startswith("cudd") and f.endswith(".c")),
    ("dddmp", lambda f: f.startswith("dddmp") and f.endswith(".c")),
    ("epd", lambda f: f == "epd.c"),
    ("mtr", lambda f: f.startswith("mtr") and f.endswith(".c")),
    ("st", lambda f: f == "st.c"),
    ("util", lambda f: f.endswith(".c")),
    ("cplusplus", lambda f: f == "cuddObj.cc"),
]
APP_FILES = {  # program id -> files
    "testcudd": ["cudd/testcudd.c"],
    "testextra": ["cudd/testextra.c"],
    "testdddmp": ["dddmp/testdddmp.c"],
    "testmtr": ["mtr/testmtr.c"],
    "testst": ["st/testst.c"],
    "nanotrav": None,  # all of nanotrav/*.c
}
INC_DIRS = ["cudd", "util", "st", "mtr", "epd", "dddmp", "cplusplus", "nanotrav"]

PUBLIC_HEADERS = {"cudd.h", "dddmp.h", "mtr.h", "st.h", "epd.h", "util.h",
                  "cstringstream.h", "cuddObj.hh"}
INTERNAL_HEADERS = {"cuddInt.h", "dddmpInt.h", "mtrInt.h", "epdInt.h"}
APP_HEADERS = {"ntr.h", "bnet.h"}

# ---------------------------------------------------------------- WP mapping
FILE_WP = {}
for f in ("cuddInit cuddTable cuddRef cuddCache cuddCheck cuddAPI cuddBddIte").split():
    FILE_WP[f] = "P0-core"
for f in ("cuddBddAbs cuddAndAbs cuddCof cuddCompose cuddGenCof cuddSat cuddLiteral "
          "cuddEssent cuddClip cuddPriority cuddSign cuddSolve cuddBddCorr cuddUtil").split():
    FILE_WP[f] = "G1-bdd"          # cuddUtil: P0-core subset computed below
for f in ("cuddReorder cuddWindow cuddSymmetry cuddGroup cuddLinear cuddAnneal "
          "cuddGenetic cuddExact cuddLevelQ cuddInteract").split():
    FILE_WP[f] = "G2-reorder"
for f in ("cuddAddAbs cuddAddApply cuddAddFind cuddAddInv cuddAddIte cuddAddNeg "
          "cuddAddWalsh cuddMatMult cuddHarwell cuddBridge").split():
    FILE_WP[f] = "G3-add"
for f in ("cuddZddCount cuddZddFuncs cuddZddGroup cuddZddIsop cuddZddLin cuddZddMisc "
          "cuddZddPort cuddZddReord cuddZddSetop cuddZddSymm cuddZddUtil").split():
    FILE_WP[f] = "G4-zdd"
for f in ("cuddApprox cuddSubsetHB cuddSubsetSP cuddDecomp cuddSplit cuddLCache "
          "cuddExport cuddRead").split():
    FILE_WP[f] = "G5-approx"
FILE_WP["cuddApa"] = "P0-support"
CPP_WP = "X-cpp"   # cuddObj.cc/.hh: no work package in PROGRESS.md yet

# cuddAPI.c functions that clearly belong elsewhere (unless P0-core needs them, see closure)
API_OVERRIDE = {
    "G2-reorder": """Cudd_StdPreReordHook Cudd_StdPostReordHook Cudd_EnableReorderingReporting
        Cudd_DisableReorderingReporting Cudd_ReorderingReporting Cudd_PrintGroupedOrder
        Cudd_EnableOrderingMonitoring Cudd_DisableOrderingMonitoring
        Cudd_OrderingMonitoring""".split(),
    "G3-add": "Cudd_addConst Cudd_addIthVar Cudd_addNewVar Cudd_addNewVarAtLevel".split(),
}
ZDD_NAME = re.compile(r"(zdd|Zdd)")


def file_wp(path, name):
    rel = os.path.relpath(path, SRC)
    top, base = rel.split(os.sep)[0], os.path.basename(rel)
    stem = base.rsplit(".", 1)[0]
    if top in ("st", "mtr", "epd", "util"):
        return "P0-support"
    if top == "dddmp":
        return "G6-dddmp"
    if top == "cplusplus":
        return CPP_WP
    if base in ("cudd.h", "cuddInt.h"):
        return "P0-core"
    if stem == "cuddAPI":
        for wp, names in API_OVERRIDE.items():
            if name in names:
                return wp
        if ZDD_NAME.search(name) or name == "addMultiplicityGroups":
            return "G4-zdd"
        return "P0-core"
    return FILE_WP[stem]


# ---------------------------------------------------------------- naming
RUST_KW = set("""as async await break const continue crate dyn else enum extern false fn for
if impl in let loop match mod move mut pub ref return self static struct super trait true type
unsafe use where while abstract become box do final macro override priv try typeof unsized
virtual yield""".split())
NAME_OVERRIDE = {"Cudd_DumpDDcal": "dump_ddcal"}
CPP_OPS = {"operator=": "assign", "operator==": "eq", "operator!=": "ne", "operator<=": "le",
           "operator>=": "ge", "operator<": "lt", "operator>": "gt", "operator!": "not",
           "operator~": "not", "operator*": "mul", "operator*=": "mul_assign",
           "operator&": "bitand", "operator&=": "bitand_assign", "operator+": "add",
           "operator+=": "add_assign", "operator|": "bitor", "operator|=": "bitor_assign",
           "operator^": "bitxor", "operator^=": "bitxor_assign", "operator-": "sub",
           "operator-=": "sub_assign", "operator<<": "fmt_display", "operator bool": "as_bool"}


def snake(s):
    s = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1_\2", s)
    s = re.sub(r"([a-z])([A-Z])", r"\1_\2", s)
    s = re.sub(r"([0-9])([A-Z])", r"\1_\2", s)
    return s.lower()


def kw(s):
    return s + "_" if s in RUST_KW else s


def rust_name(name, path, prog, cls=None):
    if name in NAME_OVERRIDE:
        return NAME_OVERRIDE[name]
    if prog != "lib":
        return f"{prog}::{kw(snake(name))}"
    top = os.path.relpath(path, SRC).split(os.sep)[0]
    if cls is not None:
        if name.startswith("operator"):
            m = CPP_OPS.get(name, "op_" + re.sub(r"\W", "_", name[8:]))
        elif name.startswith("~"):
            m = "drop"
        elif name == cls:
            m = "new"
        else:
            m = kw(snake(name))
        return f"cpp::{cls}::{m}"
    if name.startswith("Cudd_"):
        return kw(snake(name[5:]))
    if top == "mtr":
        return "mtr::" + kw(snake(name[4:] if name.startswith("Mtr_") else name))
    if top == "st":
        return "st::" + kw(snake(name[3:] if name.startswith("st_") else name))
    if top == "epd":
        return "epd::" + kw(snake(name[3:] if re.match(r"Epd[A-Z]", name) else name))
    if top == "dddmp":
        # Dddmp_cuddBddStore -> dddmp::cudd_bdd_store; internal DddmpCuddBddArrayStore keeps its
        # prefix (dddmp::dddmp_cudd_bdd_array_store) because it would collide with the public one
        n = name[6:] if name.startswith("Dddmp_") else name
        return "dddmp::" + kw(snake(n))
    if top == "util":
        return "util::" + kw(snake(name[5:] if name.startswith("util_") else name))
    return kw(snake(name))


# ---------------------------------------------------------------- hazard vocab
COMPLEMENT_MACROS = {"Cudd_Not", "Cudd_NotCond", "Cudd_Regular", "Cudd_Complement",
                     "Cudd_IsComplement", "cuddClean"}
HASH_MACROS = {"ddHash", "ddCHash", "ddCHash2", "ddLCHash", "ddLCHash1", "ddLCHash2",
               "ddLCHash3"}
RANDOM_FUNCS = {"Cudd_Random", "Cudd_Srandom", "rand", "random", "srand", "srandom",
                "drand48", "lrand48"}
TIME_FUNCS = {"util_cpu_time", "util_cpu_ctime", "Cudd_ReadElapsedTime", "time",
              "gettimeofday", "clock", "getrusage", "times", "clock_gettime"}
CACHE_RE = re.compile(r"^cudd(Cache(Lookup|Insert)|ConstantLookup)")
PRINTF_RE = re.compile(r"^(f|s|sn|v|vf)?printf$|^Cudd_Print|^fputs$")
SORT_FUNCS = {"qsort", "util_qsort"}
ST_ITER = {"st_foreach", "st_init_gen", "st_gen", "st_gen_int"}
ST_PTR = {"st_ptrhash", "st_ptrcmp"}
NEED_TYPES = {"epd": {"EpDouble", "EpType", "EpdAlloc"},
              "apa": {"DdApaNumber", "DdConstApaNumber", "DdApaDigit", "DdApaDoubleDigit"},
              "mtr": {"MtrNode"},
              "st": {"st_table", "st_generator"}}
INT_KINDS = {TK.INT, TK.UINT, TK.LONG, TK.ULONG, TK.LONGLONG, TK.ULONGLONG, TK.SHORT,
             TK.USHORT, TK.CHAR_S, TK.CHAR_U, TK.UCHAR, TK.SCHAR, TK.INT128, TK.UINT128}
FUNC_KINDS = {CK.FUNCTION_DECL, CK.CXX_METHOD, CK.CONSTRUCTOR, CK.DESTRUCTOR,
              CK.CONVERSION_FUNCTION, CK.FUNCTION_TEMPLATE}


def in_tree(path):
    return path is not None and os.path.abspath(path).startswith(SRC + os.sep)


def support_module(path):
    """Which support library a defining file belongs to (for needs_epd_apa_mtr_st)."""
    rel = os.path.relpath(path, SRC)
    top, base = rel.split(os.sep)[0], os.path.basename(rel)
    if top in ("epd", "mtr", "st"):
        return top
    if base == "cuddApa.c":
        return "apa"
    return None


# ---------------------------------------------------------------- extraction
class Func:
    """One function definition (attributes are filled in by the extractor)."""


def tokens_of(cursor):
    try:
        return list(cursor.get_tokens())
    except Exception:
        return []


def strip_expr(c):
    while c.kind in (CK.UNEXPOSED_EXPR, CK.PAREN_EXPR):
        ch = list(c.get_children())
        if not ch:
            break
        c = ch[0]
    return c


class Extractor:
    def __init__(self, cbuild):
        self.index = cindex.Index.create()
        self.cbuild = cbuild
        self.funcs = {}            # (prog, usr) -> Func
        self.decl_header = {}      # usr -> header basename (first prototype seen in a header)
        self.macros = {}           # name -> dict (function-like macros of the CUDD headers)
        self.local_macros = {}     # function-like macros defined in .c files (classification only)
        self.globals = {}          # (prog, usr) -> dict(name, path, line, static)
        self.undefined_called = collections.Counter()
        self.diags = []

    def args(self, cpp):
        a = ["-DHAVE_CONFIG_H", "-I" + self.cbuild] + ["-I" + os.path.join(SRC, d) for d in INC_DIRS]
        return a + (["-x", "c++", "-std=c++11"] if cpp else ["-x", "c", "-std=gnu99"])

    def parse(self, path, prog):
        cpp = path.endswith(".cc")
        tu = self.index.parse(path, args=self.args(cpp),
                              options=cindex.TranslationUnit.PARSE_DETAILED_PROCESSING_RECORD)
        for d in tu.diagnostics:
            if d.severity >= cindex.Diagnostic.Error:
                self.diags.append(f"{os.path.relpath(path, SRC)}: {d}")
        # macro instantiations in this file, for attribution to functions
        insts = []
        for c in tu.cursor.get_children():
            loc = c.location
            if loc.file is None or not in_tree(loc.file.name):
                continue
            if c.kind == CK.MACRO_DEFINITION and prog == "lib":
                self.add_macro(c)
            elif c.kind == CK.MACRO_DEFINITION and loc.file.name == path:
                self.add_macro(c, local=True)
            elif c.kind == CK.MACRO_INSTANTIATION and loc.file.name == path:
                insts.append((c.extent.start.offset, c.extent.end.offset, c.spelling))
        insts.sort()
        self.insts = insts
        self.prog = prog
        self.walk_decls(tu.cursor, None)

    def add_macro(self, c, local=False):
        hdr = os.path.basename(c.location.file.name)
        if hdr in APP_HEADERS:
            return
        if not hdr.endswith((".h", ".hh")):
            local = True
        toks = tokens_of(c)
        if len(toks) < 2 or toks[1].spelling != "(" or \
                toks[1].extent.start.offset != toks[0].extent.end.offset:
            return  # object-like macro
        name = c.spelling
        if name in self.macros or name.startswith("_") or name.endswith("_H_"):
            return
        (self.local_macros if local else self.macros)[name] = dict(name=name, path=c.location.file.name, line=c.location.line,
                                 loc=c.extent.end.line - c.extent.start.line + 1,
                                 idents={t.spelling for t in toks[2:]
                                         if t.kind == TokenKind.IDENTIFIER},
                                 puncts={t.spelling for t in toks[2:]
                                         if t.kind == TokenKind.PUNCTUATION},
                                 text=" ".join(t.spelling for t in toks))

    def walk_decls(self, parent, cls):
        for c in parent.get_children():
            loc = c.location
            if loc.file is None or not in_tree(loc.file.name):
                continue
            if c.kind in (CK.LINKAGE_SPEC, CK.NAMESPACE):
                self.walk_decls(c, cls)
            elif c.kind in (CK.CLASS_DECL, CK.STRUCT_DECL) and c.is_definition() and \
                    loc.file.name.endswith(".hh"):
                self.walk_decls(c, c.spelling)
            elif c.kind in FUNC_KINDS:
                hdr = os.path.basename(loc.file.name)
                usr = c.get_usr()
                if hdr.endswith((".h", ".hh")) and usr not in self.decl_header:
                    self.decl_header[usr] = hdr
                if c.is_definition():
                    self.add_func(c, cls if cls else (
                        c.semantic_parent.spelling
                        if c.semantic_parent.kind in (CK.CLASS_DECL, CK.STRUCT_DECL) else None))
            elif c.kind == CK.VAR_DECL and c.semantic_parent.kind == CK.TRANSLATION_UNIT:
                if c.storage_class != StorageClass.EXTERN and \
                        not loc.file.name.endswith((".h", ".hh")):
                    key = self.gkey(c)
                    self.globals.setdefault(key, dict(
                        name=c.spelling, path=loc.file.name, line=loc.line,
                        static=c.storage_class == StorageClass.STATIC,
                        const="const" in c.type.spelling.split(), users=set()))

    def gkey(self, c):
        return (self.prog, c.get_usr())

    def add_func(self, c, cls):
        usr = c.get_usr()
        key = (self.prog, usr)
        if key in self.funcs:
            return
        f = Func()
        f.usr, f.name, f.cls, f.prog = usr, c.spelling, cls, self.prog
        f.displayname = c.displayname
        f.qual = f"{cls}::{c.spelling}" if cls else c.spelling
        f.path, f.line = c.location.file.name, c.location.line
        f.storage = c.storage_class
        f.access = c.access_specifier
        body = [ch for ch in c.get_children() if ch.kind == CK.COMPOUND_STMT]
        b = body[-1] if body else c
        f.loc = b.extent.end.line - b.extent.start.line + 1
        args = ", ".join(f"{a.type.spelling} {a.spelling}".strip() for a in c.get_arguments())
        if c.kind in (CK.CONSTRUCTOR, CK.DESTRUCTOR):
            f.sig = f"{f.qual}({args})"
        else:
            f.sig = f"{c.result_type.spelling} {f.qual}({args})"
        if c.kind in (CK.CXX_METHOD, CK.CONVERSION_FUNCTION) and c.is_const_method():
            f.sig += " const"
        f.calls, f.refs, f.globals, f.macros, f.types = [], [], [], set(), set()
        f.tags = []
        f.hazards = collections.Counter()
        f.indirect = 0
        self.funcs[key] = f
        self.cur = f
        self.callee_refs = set()
        self.tag_refs = set()
        start, end = c.extent.start.offset, c.extent.end.offset
        fpath = c.location.file.name
        self.fstart, self.fend = start, end
        for (s, e, n) in self.insts:
            if s >= start and e <= end:
                f.macros.add(n)
                if n in ("PRIxPTR", "PRIuPTR", "PRIdPTR"):
                    f.hazards["ptr_print"] += 1
        for t in tokens_of(c):
            if t.kind == TokenKind.IDENTIFIER:
                for mod, names in NEED_TYPES.items():
                    if t.spelling in names:
                        f.types.add(mod)
            elif t.kind == TokenKind.LITERAL and t.spelling.startswith('"') and "%p" in t.spelling:
                f.hazards["ptr_print"] += 1
        self.walk_body(c, fpath, ())

    def macro_class(self, name, seen=None):
        """'hash' if the macro (transitively) expands to a pointer-hash macro, 'complement'
        if its only pointer casts come from the complement-bit macros, else None."""
        if name in HASH_MACROS:
            return "hash"
        if name in COMPLEMENT_MACROS:
            return "complement"
        if re.search(r"hash", name, re.I):
            return "hash"
        m = self.macros.get(name) or self.local_macros.get(name)
        if m is None:
            return None
        seen = (seen or set()) | {name}
        subs = [self.macro_class(i, seen) for i in m["idents"] if i in self.macros and i not in seen]
        if "hash" in subs:
            return "hash"
        own_cast = any(t in m["idents"] for t in ("ptruint", "ptrint", "uintptr_t", "intptr_t"))
        if "complement" in subs and not own_cast:
            return "complement"
        if own_cast and ({"&", "|", "^"} & m["puncts"]):
            return "tag"
        return None

    def macro_at(self, cur):
        off = cur.extent.start.offset
        endo = cur.extent.end.offset
        best = None
        for (s, e, n) in self.insts:
            if s > off:
                break
            if s <= off and endo <= e:
                best = n
        return best

    def walk_body(self, node, fpath, ctx):
        """ctx: tuple of ('call', name) / ('op', spelling) for the enclosing expressions."""
        f = self.cur
        for c in node.get_children():
            k = c.kind
            sub = ctx
            if k == CK.CALL_EXPR:
                ref = c.referenced
                ch = list(c.get_children())
                if ch:
                    callee = strip_expr(ch[0])
                    if callee.kind in (CK.DECL_REF_EXPR, CK.MEMBER_REF_EXPR):
                        self.callee_refs.add((callee.extent.start.offset, callee.spelling))
                if ref is not None and CACHE_RE.match(ref.spelling):
                    # function addresses passed to the computed table are only operator tags
                    for a in ch[1:]:
                        a = strip_expr(a)
                        if a.kind == CK.DECL_REF_EXPR:
                            self.tag_refs.add((a.extent.start.offset, a.spelling))
                if ref is not None and ref.kind in FUNC_KINDS:
                    f.calls.append(ref)
                    nm = ref.spelling
                    sub = ctx + (("call", nm),)
                    if nm in RANDOM_FUNCS:
                        f.hazards["random"] += 1
                    if nm in TIME_FUNCS:
                        f.hazards["time"] += 1
                    if nm in SORT_FUNCS:
                        f.hazards["qsort"] += 1
                    if nm in ST_ITER:
                        f.hazards["st_iter"] += 1
                elif ref is None or ref.kind not in FUNC_KINDS:
                    # call through a function pointer (hook, callback, apply operator)
                    f.indirect += 1
            elif k == CK.DECL_REF_EXPR:
                ref = c.referenced
                if ref is not None and ref.kind in FUNC_KINDS:
                    pos = (c.extent.start.offset, c.spelling)
                    if pos in self.tag_refs:
                        f.tags.append(ref)
                    elif pos not in self.callee_refs:
                        f.refs.append(ref)
                        if ref.spelling in ST_PTR and support_module(fpath) != "st":
                            f.hazards["st_ptr_table"] += 1
                elif ref is not None and ref.kind == CK.VAR_DECL and ref.location.file is not None \
                        and in_tree(ref.location.file.name):
                    if ref.semantic_parent.kind == CK.TRANSLATION_UNIT or \
                            ref.storage_class == StorageClass.STATIC:
                        f.globals.append(ref)
            elif k == CK.VAR_DECL and c.storage_class == StorageClass.STATIC:
                g = self.globals.setdefault((self.prog, c.get_usr()), dict(
                    name=f"{f.name}::{c.spelling}", path=fpath, line=c.location.line,
                    static=True, const="const" in c.type.spelling.split(), users=set(),
                    local=True))
            elif k in (CK.BINARY_OPERATOR, CK.COMPOUND_ASSIGNMENT_OPERATOR):
                ch = list(c.get_children())
                if len(ch) == 2:
                    op = None
                    lend = ch[0].extent.end.offset
                    for t in tokens_of(c):
                        if t.extent.start.offset >= lend and t.kind == TokenKind.PUNCTUATION:
                            op = t.spelling
                            break
                    sub = ctx + (("op", op),)
                    lt, rt = ch[0].type.get_canonical(), ch[1].type.get_canonical()
                    if lt.kind == TK.POINTER and rt.kind == TK.POINTER:
                        pointee = lt.get_pointee().spelling.replace("struct ", "")
                        if op in ("<", ">", "<=", ">="):
                            tag = "ptr_cmp" if pointee in ("DdNode", "const DdNode") \
                                else f"ptr_cmp_other[{pointee}]"
                            f.hazards[tag] += 1
                        elif op == "-":
                            f.hazards[f"ptr_diff[{pointee}]"] += 1
            elif k == CK.CSTYLE_CAST_EXPR:
                ct = c.type.get_canonical()
                ch = [x for x in c.get_children() if x.kind != CK.TYPE_REF]
                if ch and ct.kind in INT_KINDS:
                    st = ch[-1].type.get_canonical()
                    if st.kind == TK.POINTER:
                        m = self.macro_at(c)
                        cls = self.macro_class(m) if m else None
                        pointee = st.get_pointee().get_canonical()
                        near = next((x for x in reversed(ctx)), (None, None))
                        ctoks = " ".join(t.spelling for t in tokens_of(c))
                        if c.extent.start.offset == c.extent.end.offset and \
                                ctoks == "( uintptr_t ) ( node )":
                            cls = "complement"   # Cudd_Regular & co. as argument of another macro
                        if pointee.kind in (TK.FUNCTIONPROTO, TK.FUNCTIONNOPROTO):
                            f.hazards["fnptr_tag"] += 1
                            a = strip_expr(ch[-1])
                            if a.kind == CK.DECL_REF_EXPR:
                                self.tag_refs.add((a.extent.start.offset, a.spelling))
                        elif cls == "complement" or m == "assert":
                            pass
                        elif cls == "hash" or (cls is None and re.search(r"hash", f.name, re.I)):
                            f.hazards["ptr_hash"] += 1
                        elif any(x[0] == "call" and PRINTF_RE.match(x[1] or "") for x in ctx):
                            f.hazards["ptr_print"] += 1
                        elif cls == "tag" or (near[0] == "op" and near[1] in ("&", "|", "&=", "|=")):
                            f.hazards["ptr_tag_bits"] += 1
                        elif near[0] == "op" and near[1] in ("*", "%", "+", "^", ">>", "<<",
                                                             "*=", "+=", "^="):
                            f.hazards["ptr_hash"] += 1
                        elif near[0] == "op" and near[1] in ("-", "-="):
                            f.hazards["ptr_arith"] += 1
                        else:
                            f.hazards["ptr_pun"] += 1
                            if DEBUG_CASTS:
                                print(f"cast {relp(fpath)}:{c.location.line} {f.name} macro={m} "
                                      f"ctx={ctx[-2:]} " + " ".join(t.spelling for t in tokens_of(c))[:80])
            self.walk_body(c, fpath, sub)


# ---------------------------------------------------------------- post-processing
def collect_sources():
    lib, apps = [], []
    for d, pred in LIB_GLOBS:
        for fn in sorted(os.listdir(os.path.join(SRC, d))):
            if pred(fn) and not fn.startswith("test"):
                lib.append(os.path.join(SRC, d, fn))
    for prog, files in APP_FILES.items():
        if files is None:
            files = ["nanotrav/" + fn for fn in sorted(os.listdir(os.path.join(SRC, "nanotrav")))
                     if fn.endswith(".c")]
        for fn in files:
            apps.append((prog, os.path.join(SRC, fn)))
    return lib, apps


def tarjan(nodes, edges):
    index, low, onstack, stack, sccs, counter = {}, {}, set(), [], [], [0]
    for root in nodes:
        if root in index:
            continue
        work = [(root, iter(edges.get(root, ())))]
        index[root] = low[root] = counter[0]; counter[0] += 1
        stack.append(root); onstack.add(root)
        while work:
            v, it = work[-1]
            advanced = False
            for w in it:
                if w not in index:
                    index[w] = low[w] = counter[0]; counter[0] += 1
                    stack.append(w); onstack.add(w)
                    work.append((w, iter(edges.get(w, ()))))
                    advanced = True
                    break
                elif w in onstack:
                    low[v] = min(low[v], index[w])
            if advanced:
                continue
            work.pop()
            if work:
                low[work[-1][0]] = min(low[work[-1][0]], low[v])
            if low[v] == index[v]:
                comp = []
                while True:
                    w = stack.pop(); onstack.discard(w); comp.append(w)
                    if w == v:
                        break
                sccs.append(comp)
    return sccs   # reverse topological (callees first)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--cbuild", default="/utils/trans_proj/.temp/cbuild")
    ap.add_argument("--out", default=HERE)
    ap.add_argument("--verify", action="store_true")
    ap.add_argument("--debug-casts", action="store_true",
                    help="print pointer-to-integer casts that could not be classified")
    opt = ap.parse_args()
    global DEBUG_CASTS
    DEBUG_CASTS = opt.debug_casts
    if not os.path.exists(os.path.join(opt.cbuild, "config.h")):
        sys.exit(f"no config.h in {opt.cbuild}; run src_c/configure there first")

    ex = Extractor(opt.cbuild)
    lib, apps = collect_sources()
    for p in lib:
        ex.parse(p, "lib")
    for prog, p in apps:
        ex.parse(p, prog)
    if ex.diags:
        print("clang errors:\n  " + "\n  ".join(ex.diags[:20]), file=sys.stderr)

    funcs = ex.funcs
    # --- names: disambiguate C++ overloads
    byqual = collections.Counter((f.prog, f.qual) for f in funcs.values())
    for f in funcs.values():
        f.name_out = f.qual
        if f.cls and byqual[(f.prog, f.qual)] > 1:
            f.name_out = f"{f.cls}::{f.displayname}"

    # --- kind/header
    for f in funcs.values():
        hdr = ex.decl_header.get(f.usr, "")
        defhdr = os.path.basename(f.path) if f.path.endswith((".h", ".hh")) else ""
        f.header = hdr or defhdr
        if f.prog != "lib":
            f.kind = "app"
        elif f.storage == StorageClass.STATIC:
            f.kind, f.header = "static", ""
        elif f.cls:
            f.kind = "internal" if f.access in (cindex.AccessSpecifier.PRIVATE,
                                                 cindex.AccessSpecifier.PROTECTED) else "public"
        elif f.header in PUBLIC_HEADERS:
            f.kind = "public"
        else:
            f.kind = "internal"   # cuddInt.h & co, or extern without any prototype

    def resolve(prog, ref):
        usr = ref.get_usr()
        return funcs.get((prog, usr)) or funcs.get(("lib", usr))

    # --- edges
    for f in funcs.values():
        rc, rr = [], []
        rt = []
        for lst, out in ((f.calls, rc), (f.refs, rr), (f.tags, rt)):
            for r in lst:
                g = resolve(f.prog, r)
                if g is None:
                    if r.location.file is not None and in_tree(r.location.file.name) and \
                            r.kind == CK.FUNCTION_DECL and not r.spelling.startswith("__"):
                        ex.undefined_called[r.spelling] += 1
                    continue
                if g is not f and g not in out:
                    out.append(g)
        f.calls_r, f.refs_r = rc, [g for g in rr if g not in rc]
        f.tags_r = rt
        gl = []
        for v in f.globals:
            key = (f.prog, v.get_usr())
            gi = ex.globals.get(key) or ex.globals.get(("lib", v.get_usr()))
            if gi is None:
                continue
            gi["users"].add(f)
            if gi["name"] not in gl:
                gl.append(gi["name"])
        f.globals_r = gl

    # --- WP
    for f in funcs.values():
        f.wp = "G7-apps" if f.prog != "lib" else file_wp(f.path, f.name)
    # "cuddUtil (core subset)": ADD-specific cuddUtil functions go to G3-add; cuddUtil
    # functions that P0-core needs, or that any library WP other than G1-bdd/X-cpp uses, are
    # shared utilities and go to P0-core.  cuddAPI.c functions that P0-core needs stay in P0-core.
    for f in funcs.values():
        if f.prog == "lib" and os.path.basename(f.path) == "cuddUtil.c" and \
                f.name.startswith("Cudd_add"):
            f.wp = "G3-add"
    changed = True
    while changed:
        changed = False
        for f in list(funcs.values()):
            if f.prog != "lib" or f.wp in ("G1-bdd", CPP_WP):
                continue
            for g in f.calls_r + f.refs_r:
                base = os.path.basename(g.path)
                pull = (base == "cuddUtil.c" and g.wp == "G1-bdd") or \
                       (base == "cuddAPI.c" and f.wp == "P0-core")
                if pull and g.wp != "P0-core":
                    g.wp = "P0-core"
                    changed = True

    rows = sorted(funcs.values(), key=lambda f: (f.prog != "lib", f.cls is not None or f.path.endswith((".cc", ".hh")),
                                                 os.path.relpath(f.path, SRC), f.line))

    # macros
    allnames = {f.name for f in funcs.values() if f.prog == "lib"}
    mrows = []
    for m in sorted(ex.macros.values(), key=lambda m: (m["path"], m["line"])):
        hdr = os.path.basename(m["path"])
        if hdr in ("config.h",):
            continue
        wp = file_wp(m["path"], m["name"]) if hdr not in ("cudd.h", "cuddInt.h") else "P0-core"
        mrows.append(m | dict(wp=wp, hdr=hdr,
                              calls=sorted(i for i in m["idents"]
                                           if (i in allnames or i in ex.macros) and i != m["name"])))

    # --- topo layers per WP (calls + fn refs, intra-WP)
    layer = {}
    sccinfo = {}
    by_wp = collections.defaultdict(list)
    for f in rows:
        by_wp[f.wp].append(f)
    for wp, fs in by_wp.items():
        ids = {id(f): f for f in fs}
        edges = {id(f): [id(g) for g in f.calls_r + f.refs_r if id(g) in ids] for f in fs}
        sccs = tarjan(list(ids), edges)
        comp_of = {}
        for i, comp in enumerate(sccs):
            for v in comp:
                comp_of[v] = i
        clayer = {}
        for i, comp in enumerate(sccs):   # callees come first
            lv = 0
            for v in comp:
                for w in edges[v]:
                    if comp_of[w] != i:
                        lv = max(lv, clayer[comp_of[w]] + 1)
            clayer[i] = lv
            for v in comp:
                layer[v] = lv
                if len(comp) > 1:
                    sccinfo[v] = sorted(ids[x].name_out for x in comp)
    for f in rows:
        f.layer = layer[id(f)]
        f.scc = sccinfo.get(id(f))

    # --- needs flags
    for f in rows:
        need = set()
        for g in f.calls_r + f.refs_r:
            mod = support_module(g.path)
            if mod:
                need.add(mod)
            if g.name.startswith("Cudd_Apa") or g.name.startswith("cuddApa"):
                need.add("apa")
        need |= f.types
        own = support_module(f.path)
        need.discard(own)
        f.needs = ";".join(sorted(need))

    write_csv(opt.out, rows, mrows)
    write_generated(opt.out, rows, mrows, ex)
    print(f"{len(rows)} functions, {len(mrows)} macros")
    if opt.verify:
        verify(rows)


def relp(p):
    return os.path.relpath(p, SRC)


def hz(f):
    return ";".join(f"{k}x{v}" if v > 1 else k for k, v in sorted(f.hazards.items()))


COLUMNS = ["c_name", "header", "c_file", "c_line", "kind", "rust_name", "wp", "loc", "calls",
           "needs_epd_apa_mtr_st", "fn_refs", "cache_tags", "globals", "hazards", "topo_layer", "scc",
           "macros", "signature"]


def write_csv(out, rows, mrows):
    with open(os.path.join(out, "api_map.csv"), "w", newline="") as fh:
        w = csv.writer(fh, lineterminator="\n")
        w.writerow(COLUMNS)
        for f in rows:
            w.writerow([f.name_out, f.header, relp(f.path), f.line, f.kind,
                        rust_name(f.name, f.path, f.prog, f.cls), f.wp, f.loc,
                        ";".join(g.name_out for g in f.calls_r), f.needs,
                        ";".join(g.name_out for g in f.refs_r),
                        ";".join(g.name_out for g in f.tags_r), ";".join(f.globals_r), hz(f),
                        f.layer, ";".join(f.scc) if f.scc else "",
                        ";".join(sorted(f.macros)), f.sig])
        for m in mrows:
            w.writerow([m["name"], m["hdr"], relp(m["path"]), m["line"], "macro",
                        rust_name(m["name"], m["path"], "lib"), m["wp"], m["loc"],
                        ";".join(m["calls"]), "", "", "", "", "", "", "", "", m["text"]])


WP_ORDER = ["P0-core", "P0-support", "G1-bdd", "G2-reorder", "G3-add", "G4-zdd", "G5-approx",
            "G6-dddmp", "X-cpp", "G7-apps"]
FOUNDATION = {"P0-core", "P0-support"}


def write_generated(out, rows, mrows, ex):
    L = []
    lib = [f for f in rows if f.prog == "lib"]
    # totals per WP
    L.append("### Totals per work package\n")
    L.append("| WP | functions | public | internal | static | app | LoC (bodies) | macros |")
    L.append("|----|----:|----:|----:|----:|----:|----:|----:|")
    tot = collections.Counter()
    for wp in WP_ORDER:
        fs = [f for f in rows if f.wp == wp]
        k = collections.Counter(f.kind for f in fs)
        loc = sum(f.loc for f in fs)
        nm = sum(1 for m in mrows if m["wp"] == wp)
        L.append(f"| {wp} | {len(fs)} | {k['public']} | {k['internal']} | {k['static']} | "
                 f"{k['app']} | {loc} | {nm} |")
        tot.update(dict(n=len(fs), public=k["public"], internal=k["internal"],
                        static=k["static"], app=k["app"], loc=loc, m=nm))
    L.append(f"| **total** | {tot['n']} | {tot['public']} | {tot['internal']} | {tot['static']} | "
             f"{tot['app']} | {tot['loc']} | {tot['m']} |")
    # per file
    L.append("\n### Totals per C file\n")
    L.append("| C file | WP(s) | functions | public | internal | static | LoC (bodies) |")
    L.append("|---|---|----:|----:|----:|----:|----:|")
    byfile = collections.defaultdict(list)
    for f in rows:
        byfile[relp(f.path)].append(f)
    for p in sorted(byfile, key=lambda p: (byfile[p][0].prog != "lib", p)):
        fs = byfile[p]
        k = collections.Counter(f.kind for f in fs)
        wps = collections.Counter(f.wp for f in fs)
        wps_s = ", ".join(f"{w}" + (f" ({n})" if len(wps) > 1 else "") for w, n in wps.most_common())
        L.append(f"| {p} | {wps_s} | {len(fs)} | {k['public']} | {k['internal']} | {k['static']} | "
                 f"{sum(f.loc for f in fs)} |")
    # cross-WP
    L.append("\n### Cross-WP dependency matrix\n")
    L.append("Edges = distinct (caller, callee) pairs, direct calls plus function-pointer "
             "references. Row = caller's WP, column = callee's WP.\n")
    mat = collections.Counter()
    pairs = collections.defaultdict(list)
    for f in rows:
        for g in f.calls_r + f.refs_r:
            if g.wp != f.wp:
                mat[(f.wp, g.wp)] += 1
                pairs[(f.wp, g.wp)].append((f, g))
    L.append("| caller \\ callee | " + " | ".join(WP_ORDER) + " |")
    L.append("|---|" + "---:|" * len(WP_ORDER))
    for a in WP_ORDER:
        L.append(f"| {a} | " + " | ".join(str(mat[(a, b)]) if mat[(a, b)] else "·"
                                          for b in WP_ORDER) + " |")
    L.append("\n### Cross-WP edges that are not into P0 (potential blockers)\n")
    L.append("Edges into P0-core/P0-support are expected and omitted here, except the reverse "
             "direction (P0 calling a G package), which is listed first.\n")
    for (a, b) in sorted(pairs, key=lambda ab: (ab[0] not in FOUNDATION, WP_ORDER.index(ab[0]),
                                               WP_ORDER.index(ab[1]))):
        if b in FOUNDATION or a in ("G7-apps", CPP_WP):
            continue
        L.append(f"- **{a} → {b}** ({len(pairs[(a, b)])}):")
        callees = collections.defaultdict(list)
        for f, g in pairs[(a, b)]:
            callees[g.name_out].append(f.name_out)
        for g, fs in sorted(callees.items()):
            L.append(f"  - `{g}` ← " + ", ".join(f"`{x}`" for x in sorted(fs)))
    L.append("\n### What the applications (G7) need, per WP\n")
    for prog in sorted({f.prog for f in rows if f.prog != "lib"}):
        need = collections.defaultdict(set)
        for f in rows:
            if f.prog != prog:
                continue
            for g in f.calls_r + f.refs_r:
                if g.prog == "lib":
                    need[g.wp].add(g.name_out)
        L.append(f"- `{prog}`: " + "; ".join(f"{wp} {len(need[wp])}" for wp in WP_ORDER
                                             if need.get(wp)))
    # topo order
    L.append("\n### Port order within each WP\n")
    L.append("Layer *k* functions call (or take the address of) only functions in layers < *k* "
             "of the same WP, plus functions of other WPs. All functions of a layer can be "
             "ported in parallel. `{a,b}` marks a mutually recursive group (port together). "
             "Statics are included because their callers cannot be finished without them.\n")
    for wp in WP_ORDER:
        fs = [f for f in rows if f.wp == wp]
        if not fs:
            continue
        nl = max(f.layer for f in fs) + 1
        L.append(f"<details><summary><b>{wp}</b>: {len(fs)} functions, {nl} layers</summary>\n")
        for lv in range(nl):
            items, seen = [], set()
            for f in sorted((f for f in fs if f.layer == lv),
                            key=lambda f: (relp(f.path), f.line)):
                if f.scc:
                    key = tuple(f.scc)
                    if key in seen:
                        continue
                    seen.add(key)
                    items.append("{" + ",".join(f.scc) + "}")
                else:
                    items.append(f.name_out)
            L.append(f"- L{lv} ({len(items)}): " + ", ".join(f"`{x}`" for x in items))
        L.append("\n</details>\n")
    # hazards
    L.append("### Functions with order-, address- or state-dependent behaviour\n")
    cats = collections.defaultdict(list)
    for f in lib:
        for k in f.hazards:
            cats[re.sub(r"\[.*", "", k) if k.startswith("ptr_diff") else k].append(f)
    for k in sorted(cats):
        fs = cats[k]
        L.append(f"- **{k}** ({len(fs)}): " + ", ".join(
            f"`{f.name_out}`" + (f"[{','.join(h for h in f.hazards if h.startswith(k))}]"
                                if k.startswith(("ptr_cmp_other", "ptr_diff")) else "")
            for f in sorted(fs, key=lambda f: (relp(f.path), f.line))))
    # globals
    L.append("\n### Global and static variables (library only)\n")
    L.append("| variable | defined in | static | const | used by |")
    L.append("|---|---|---|---|---|")
    for key, g in sorted(ex.globals.items(), key=lambda kv: (relp(kv[1]["path"]), kv[1]["line"])):
        if key[0] != "lib":
            continue
        users = sorted(f.name_out for f in g["users"])
        L.append(f"| `{g['name']}` | {relp(g['path'])}:{g['line']} | {'yes' if g['static'] else 'no'}"
                 f" | {'yes' if g['const'] else 'no'} | " + ", ".join(f"`{u}`" for u in users) + " |")
    # misc gaps
    L.append("\n### Extraction notes\n")
    undecl = [f for f in lib if f.kind == "internal" and not f.header]
    L.append(f"- Non-static library functions with no prototype in any header "
             f"(kind=internal, header empty): {len(undecl)}: " +
             ", ".join(f"`{f.name_out}` ({relp(f.path)})" for f in undecl))
    if ex.undefined_called:
        L.append("- Called/referenced CUDD-tree functions with no definition in the parsed set: " +
                 ", ".join(f"`{n}`" for n in sorted(ex.undefined_called)))
    L.append(f"- clang errors during parsing: {len(ex.diags)}")
    path = os.path.join(out, "README.md")
    text = open(path).read() if os.path.exists(path) else "<!-- BEGIN GENERATED -->\n<!-- END GENERATED -->\n"
    gen = "\n".join(L)
    text = re.sub(r"<!-- BEGIN GENERATED -->.*<!-- END GENERATED -->",
                  lambda _: "<!-- BEGIN GENERATED -->\n" + gen + "\n<!-- END GENERATED -->",
                  text, flags=re.S)
    with open(path, "w") as fh:
        fh.write(text)


def verify(rows):
    """Compare the clang function set with Universal Ctags (which ignores #if)."""
    byfile = collections.defaultdict(set)
    for f in rows:
        if not f.cls:
            byfile[f.path].add(f.name)
    for path in sorted(byfile):
        if path.endswith((".h", ".hh", ".cc")):
            continue
        out = subprocess.run(["ctags", "-x", "--c-kinds=f", "--language-force=C", path],
                             capture_output=True, text=True).stdout
        tags = {l.split()[0] for l in out.splitlines() if l.strip()}
        missing, extra = tags - byfile[path], byfile[path] - tags
        if missing or extra:
            print(f"{relp(path)}: ctags-only={sorted(missing)} clang-only={sorted(extra)}")


if __name__ == "__main__":
    main()
