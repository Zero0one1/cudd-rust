"""run_all_tests.py OUT_DIR [--jobs N] [--spec]: all tests of the workspace, side by side.

The same tests as `cargo test --workspace`, but the test programs run in parallel: about 2 minutes on 80 threads. The
environment is passed on (CUDD_C_PREFIX, CUDD_C_BUILD, CUDD_DIFFTEST_SALT, see README.md). The output of each program goes to OUT_DIR.

--spec also checks the core specification (CORE_SPEC.md) inside all tests, at the points described at
`DdManager::fault_spec_point`. Every violation must be in the list KNOWN below; an entry that didn't occur is only reported.
"""
import argparse, json, os, re, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor

# (test, rules): why the test breaks these rules on purpose. All others must keep them.
# Except for the first, each one shows a defect of C that the C-style layer keeps (C_DEFECTS.md).
KNOWN = {
    "cudd::kernel::core_spec::tests::each_clause_detects_its_violation": ("S1 S2 S3 S4 S5 S6 S7 S8 S9", "the test damages managers"),
    "c_bug_unique_const_key_drift": ("S6", "CD-003"),
    "audit7_subset_with_mask_vars_out_of_nodes_rust_only": ("S6", "CD-003"),
    "audit7_util_out_of_nodes_at_every_allocation": ("S6", "CD-003"),
    "lockstep_runner_with_max_live": ("S6", "CD-003"),
    "minus_negation_terminated_without_reordering_matches_c": ("S6", "CD-003"),
    "refused_destroy_subtables_matches_c": ("S9", "CD-005"),
    "add_store_cuts_constant_chains": ("S2", "CD-095"),
    "add_store_default_mode_and_names": ("S3", "CD-095"),
    "store_keeps_the_constant_table_intact": ("S6", "CD-095, in the C-style half of the test"),
    "add_load_of_a_projection_node_keeps_dead_counts": ("S6", "CD-096, in the C-style half of the test"),
    "add_round_trip": ("S5", "CD-096"),
    "test5_add_load_store": ("S6", "CD-096"),
    "fuzz_file_readers": ("S6", "CD-096"),
    "rust_vs_c_dddmp": ("S3 S5 S6", "CD-095, CD-096, CD-097"),
    "cnf_load_mode2_cube_refs": ("S5", "CD-098"),
    "dddmp_seeds": ("S5 S9", "CD-098"),
    "extra_crash_child": ("S5 S6 S9", "CD-098"),
}

ap = argparse.ArgumentParser()
ap.add_argument("out")
ap.add_argument("--jobs", type=int, default=24)
ap.add_argument("--spec", action="store_true")
args = ap.parse_args()
root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
out = os.path.realpath(args.out)
os.makedirs(out, exist_ok=True)
env = dict(os.environ)
spec = os.path.join(out, "core_spec.log")
if args.spec:
    open(spec, "w").close()
    env["CORE_SPEC_LOG"] = spec
start = time.time()

build = subprocess.run(["cargo", "test", "--workspace", "--no-run", "--message-format=json"], cwd=root, capture_output=True, text=True)
if build.returncode:
    sys.exit(build.stderr[-3000:])
programs = []
for line in build.stdout.splitlines():
    if line.startswith("{"):
        m = json.loads(line)
        if m.get("reason") == "compiler-artifact" and m.get("executable") and m["profile"]["test"]:
            programs.append((m["target"]["name"], m["executable"], os.path.dirname(m["manifest_path"])))
print(f"{len(programs)} programs, built in {time.time() - start:.0f} s", flush=True)


def run(name, cmd, cwd, extra):
    log, t = os.path.join(out, f"{os.path.basename(cwd)}__{name}.txt"), time.time()
    with open(log, "w") as f:
        try:
            code = subprocess.run(cmd, cwd=cwd, stdout=f, stderr=subprocess.STDOUT, env=dict(env, **extra), timeout=3000).returncode
        except subprocess.TimeoutExpired:
            code = "timeout"
    return name, code, time.time() - t, log


with ThreadPoolExecutor(args.jobs) as pool:
    jobs = [pool.submit(run, "doctests", ["cargo", "test", "--workspace", "--doc", "--no-fail-fast"], root, {})]
    jobs += [pool.submit(run, n, [exe], d, {"CARGO_MANIFEST_DIR": d, "RUST_TEST_THREADS": "8"}) for n, exe, d in programs]
    results = [j.result() for j in jobs]
total = [0, 0, 0]
for _, _, _, log in results:
    for m in re.finditer(r"test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored", open(log, errors="replace").read()):
        total = [a + int(b) for a, b in zip(total, m.groups())]
failed = [r for r in results if r[1] != 0]
for name, code, _, log in failed:
    print(f"FAILED {name} (exit {code}): {log}")
print("slowest:", ", ".join(f"{n} {t:.0f} s" for n, _, t, _ in sorted(results, key=lambda r: -r[2])[:5]))
print(f"passed {total[0]}, failed {total[1]}, ignored {total[2]}, {time.time() - start:.0f} s")

unknown = 0
if args.spec:
    counts, broken = {}, {}
    for line in open(spec):
        part = line.rstrip("\n").split("\t")
        if part[0] == "COUNT":
            old = counts.get(part[1], (0, 0))
            counts[part[1]] = (max(old[0], int(part[2])), max(old[1], int(part[3])))
        else:
            broken.setdefault((part[1], part[2][:2]), []).append(part[2:])
    print(f"specification: {sum(c[0] for c in counts.values()):,} checks, {sum(c[1] for c in counts.values()):,} calls not checked")
    for (test, rule), cases in sorted(broken.items()):
        rules, why = KNOWN.get(test, ("", ""))
        ok = rule in rules.split()
        unknown += not ok
        print(f"  {'known  ' if ok else 'UNKNOWN'} {rule} {test}: {len(cases)} managers, e.g. {'; '.join(cases[0])}" + (f" [{why}]" if ok else ""))
    for test, (rules, _) in KNOWN.items():
        for rule in rules.split():
            if (test, rule) not in broken:
                print(f"  did not occur: {rule} {test}")
    print(f"specification: {unknown} unknown violations")
sys.exit(bool(failed) or unknown > 0)
