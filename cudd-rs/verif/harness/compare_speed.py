"""compare_speed.py BASE NEW REPS [filter..]: BASE and NEW are two builds of `cudd-bench` (cargo build --release -p cudd-bench).
 Rust-vs-Rust. Alternates the two binaries on one pinned core per lane, compares fingerprints,
prints the ratio of minimum times. Lanes (4) use cores of both sockets."""
import re, subprocess, sys, math
from concurrent.futures import ThreadPoolExecutor
base, new, reps, filt = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4:]
W = [l.split()[0] for l in subprocess.run([base, "list", *filt], capture_output=True, text=True).stdout.splitlines() if l.strip()]
def one(exe, w, core):
    o = subprocess.run(["taskset", "-c", str(core), exe, "run", "rust", w], capture_output=True, text=True).stdout
    t = float(re.search(r"time=([\d.]+)", o)[1])
    return t, re.sub(r"(time|rss)=\S+ ?", "", o).strip()
def lane(a):
    core, ws = a; r = []
    for w in ws:
        ts, fp = ([], []), set()
        for k in range(reps):
            for i in ((0, 1) if k % 2 == 0 else (1, 0)):
                t, f = one((base, new)[i], w, core); ts[i].append(t); fp.add(f)
        r.append((w, min(ts[0]), min(ts[1]), len(fp) == 1))
    return r
cores = [4, 5, 6, 7, 24, 25, 26, 27]
with ThreadPoolExecutor(len(cores)) as ex: res = [x for r in ex.map(lane, [(c, W[i::len(cores)]) for i, c in enumerate(cores)]) for x in r]
g = [n / b for w, b, n, _ in res if b >= 0.01]
for w, b, n, same in sorted(res, key=lambda r: -r[2] / r[1]): print(f"{w:22} {b:8.4f} {n:8.4f} {n/b:6.3f} {'same' if same else 'DIFFERENT RESULTS'}")
print(f"geomean {math.exp(sum(map(math.log, g))/len(g)):.4f} over {len(g)} workloads of 10 ms or more; all fingerprints equal: {all(r[3] for r in res)}")
