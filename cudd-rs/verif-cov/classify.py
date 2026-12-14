#!/usr/bin/env python3
"""Classify uncovered line blocks of cudd/src (heuristic + manual overrides).

Usage: python3 -I classify.py REPORT [--show b|a|c] [--files REGEX]

Classes:
  a  error / out-of-memory / limit path: reachable with fault injection
     (fault.rs on trans-v2-gaps), a time limit, a termination callback, a
     failing hook, or invalid arguments;
  b  reachable with ordinary inputs but not executed by any test;
  c  dead or unreachable (also in C), or reachable only with a corrupted
     manager (consistency-check failure reports), or debug-only helpers.
Writes REPORT/classified.tsv (class, lines, file, range, function, reason)
and prints totals per class and per file group.
"""
import os
import re
import sys

S = os.environ.get("S", "/utils/trans_proj/.temp/scratch-cov")
WS = os.environ.get("WS", "/utils/trans_proj/.temp/wt/cov/cudd-rs")
SRC = os.path.join(WS, "cudd", "src") + "/"
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import report  # noqa: E402

A_PAT = re.compile(
    r"None\s*=>|is_none\(\)|return None|\bOption<.*> *= *None|MemoryOut|out_of_mem|OutOfMem|"
    r"TooManyNodes|Termination|TimeoutExpired|time_limit|termination_requested|give_up|"
    r"MaxMemExceeded|\bErr\(|is_err\(\)|InternalError|InvalidArg|mm_out_of_memory|"
    r"reordering_time_exceeded|== 0 \{\s*$|== 0 \{\s*return|res == 0|result == 0|retval == 0|"
    r"\.is_null\(\) \{\s*$|DDDMP_FAILURE|dddmp_check_and_g|dddmp_warning|CheckAndReturn|"
    r"return 0;|return -1;|return false;|\bfail\b|error_code")

# Whole functions (by name substring in the enclosing signature) known to be
# dead in C too, debug-only, or consistency-failure reporting.
C_FUNCS = [
    ("cudd_shrink_subtable", "cuddShrinkSubtable has no caller in C either"),
    ("cudd_find_parent", "cuddFindParent: only for nodes with saturated ref count (DD_MAXREF)"),
    ("dd_report_ref_mess", "ddReportRefMess: only on a corrupted dead count (C aborts)"),
    ("debug_find_parent", "debugFindParent: only after a DebugCheck failure"),
    ("cudd_print_node_err", "debug output on a DebugCheck failure"),
    ("cudd_hash_table_insert(", "cuddHashTableInsert (generic key): no caller in C"),
    ("cudd_hash_table_lookup(", "cuddHashTableLookup (generic key): no caller in C"),
    ("cudd_hash_table_insert3", "cuddHashTableInsert3: no caller in C"),
    ("cudd_hash_table_lookup3", "cuddHashTableLookup3: no caller in C"),
    ("fn key(", "generic-key helper of the unused cuddHashTableInsert/Lookup"),
    ("dd_lc_hash3", "ddLCHash3: only used by cuddHashTableInsert3/Lookup3"),
    ("dd_chash(", "ddCHash: unused macro in C too"),
    ("cudd_is_in_death_row", "cuddIsInDeathRow: DD_DEBUG only in C"),
    ("cudd_times_in_death_row", "cuddTimesInDeathRow: DD_DEBUG only in C"),
    ("cudd_st_countfree", "cuddStCountfree: no caller in C"),
    ("_out_of_mem(", "C out-of-memory exit; unreachable in safe Rust (allocation aborts)"),
    ("out_of_mem_silent", "Cudd_OutOfMemSilent: handler installed by user, called only on malloc failure"),
    ("fn cudd_out_of_mem", "Cudd_OutOfMem: called only on malloc failure"),
    ("fn mm_out_of_memory", "MMoutOfMemory: called only on malloc failure"),
    ("fallback_millis", "fallback when clock_gettime fails"),
    ("impl std::fmt::Debug", "Debug impl (no C counterpart)"),
    ("cudd_local_cache_", "local caches: cuddLocalCacheInit has no caller in CUDD 3.0"),
    ("fn clear(&mut self)", "local caches: cuddLocalCacheInit has no caller in CUDD 3.0"),
    ("dddmp_print_bdd_and_next", "DddmpPrintBddAndNext: only under DDDMP_DEBUG_CNF in C"),
    ("dddmp_str_array_dup", "DddmpStrArrayDup: no caller in C"),
    ("dddmp_int_array_dup", "DddmpIntArrayDup: no caller in C"),
    ("dddmp_str_array_write", "DddmpStrArrayWrite: no caller in C"),
    ("dddmp_int_array_write", "DddmpIntArrayWrite: no caller in C"),
    ("dddmp_str_array_free", "DddmpStrArrayFree: no-op in Rust (drop)"),
    ("cudd_heap_profile", "cuddHeapProfile: no caller in C (debug statistics)"),
    ("cudd_print_node(", "cuddPrintNode: only called on a DebugCheck failure"),
    ("cudd_print_var_groups(", "cuddPrintVarGroups: only under DD_DEBUG in C"),
    ("testcudd_clear_cache_data", "testcudd-only helper (#[doc(hidden)])"),
    ("fn fmt(", "Debug/Display impl (no C counterpart)"),
]
# Lines whose text marks a consistency-failure branch (DebugCheck/CheckKeys
# reporting a corrupted manager).
C_LINE = re.compile(r"dd_report_ref_mess|debug_find_parent|cudd_print_node_err|unreachable!|"
                    r"Error: node has illegal|Error: wrong|found in table|Error: inconsistent|"
                    r"wrong number of|should be|Wrong|does not match|is not in|is in the wrong|"
                    r"ref count|has illegal|SHOULD NOT HAPPEN|corrupted")


def blocks_for(rep):
    da = {}
    cur = None
    for line in open(os.path.join(S, "reports", rep, "export.lcov")):
        if line.startswith("SF:"):
            fn = line[3:].strip()
            cur = fn[len(SRC):] if fn.startswith(SRC) else None
            if cur:
                da.setdefault(cur, {})
        elif cur and line.startswith("DA:"):
            ln, c = line[3:].strip().split(",")[:2]
            ln = int(ln)
            if not report.is_excl(cur, ln):
                da[cur][ln] = max(da[cur].get(ln, 0), int(c))
    for rel, d in sorted(da.items()):
        bad = sorted(x for x, c in d.items() if c == 0)
        start = prev = None
        for x in bad + [None]:
            if x is not None and prev is not None and x == prev + 1:
                prev = x
                continue
            if start is not None:
                yield rel, start, prev, d
            start = prev = x


def enclosing(src, ln):
    for k in range(ln - 1, -1, -1):
        t = src[k]
        if re.match(r"^\s*(pub(\([a-z]+\))?\s+)?(const\s+)?fn\s", t) or re.match(r"^\s*impl\b", t):
            return k + 1, t.strip()
    return 0, "?"


# Manual verdicts for specific blocks (file, first line, last line).
MANUAL = [
    ("cudd/bdd_ite.rs", 1055, 1066, "c",
     "bddVarToCanonical G == !H branch: its only caller, Cudd_bddIteConstant, returns DD_NON_CONSTANT first"),
    ("cudd/bdd_ite.rs", 903, 909, "c",
     "cuddBddXorRecur g == zero / g == one after `if f > g swap`: unreachable by handle order (constants "
     "have the smallest handles); address-dependent in C"),
    ("cudd/table.rs", 440, 448, "a", "stash released on memory pressure (Cudd_Init stash): out-of-memory policy"),
]
DEFAULT_ARM = re.compile(r"^\s*_ => (return [^;]*|None|0)[,;]?\s*$")


def classify(rel, a, b, d):
    for f, lo, hi, cls, why in MANUAL:
        if rel == f and lo <= a and b <= hi:
            return cls, "", why
    src = report.src_lines(rel)
    if a == b and DEFAULT_ARM.match(src[a - 1]):
        return "c", "", "default match arm for values the callers never pass"

    fl, sig = enclosing(src, a)
    fn_zero = fl and d.get(fl, 1) == 0 and fl >= a
    for pat, why in C_FUNCS:
        if pat in sig:
            return "c", sig, why
    text = "\n".join(src[max(a - 4, 0):b])
    body = "\n".join(src[a - 1:b])
    if C_LINE.search(body) or (rel == "cudd/check.rs" and re.search(r"writeln!|write!|flag|count", body)
                               and "fn " not in body):
        return "c", sig, "consistency-failure report (corrupted manager)"
    if A_PAT.search(text) and not fn_zero:
        return "a", sig, "error / limit propagation"
    return "b", sig, "ordinary path" + (" (function never called)" if fn_zero else "")


def main():
    rep = sys.argv[1]
    show = None
    freg = None
    if "--show" in sys.argv:
        show = sys.argv[sys.argv.index("--show") + 1]
    if "--files" in sys.argv:
        freg = re.compile(sys.argv[sys.argv.index("--files") + 1])
    tot = {"a": 0, "b": 0, "c": 0}
    grp = {}
    out = open(os.path.join(S, "reports", rep, "classified.tsv"), "w")
    for rel, a, b, d in blocks_for(rep):
        cls, sig, why = classify(rel, a, b, d)
        n = b - a + 1
        tot[cls] += n
        g = rel.split("/")[0]
        grp.setdefault(g, {"a": 0, "b": 0, "c": 0})[cls] += n
        out.write("%s\t%d\t%s\t%d-%d\t%s\t%s\n" % (cls, n, rel, a, b, sig[:80], why))
        if show == cls and (freg is None or freg.search(rel)):
            src = report.src_lines(rel)
            print("=== [%s] %s:%d-%d in %s -- %s" % (cls, rel, a, b, sig[:70], why))
            for k in range(max(a - 2, 1), b + 1):
                print("%5d%s %s" % (k, "!" if a <= k <= b else " ", src[k - 1][:110]))
    out.close()
    print("uncovered lines by class:", tot)
    for g, t in sorted(grp.items()):
        print("  %-6s %s" % (g, t))


if __name__ == "__main__":
    main()
