# cudd-bench: Rust port vs C CUDD

**Summary.** The safe-Rust port of CUDD (`#![forbid(unsafe_code)]`) is now
**about 7% faster than C CUDD** in wall time: the geometric mean of the
Rust/C time ratio over all 52 workloads is **0.93** (after pass 2, below).
Over the 28 pass-1 workloads it was **0.91** after pass 1, and 1.04 before
it. It uses **about 40% less peak memory**, because its nodes are
20 bytes and its computed-table entries 16 bytes (C uses 32 for both).

Rust still executes **about 1.3x as many instructions as C** (geomean
1.31, before 1.59). These workloads are memory-bound, though, so the smaller
data structures outweigh the extra instructions.

Results agree with C on every workload. The hard counters agree too, except
on image:40:gc, where C itself varies between runs (marked `**`). All the
optimisations keep the Rust side's behaviour identical (see "Method").

## How to run

```
cd cudd-rs
CARGO_BUILD_JOBS=4 cargo build -p cudd-bench --profile perf   # release + fat LTO + codegen-units=1
target/perf/cudd-bench list                  # workload names
target/perf/cudd-bench run c queens:10       # one run, one process, one line
target/perf/cudd-bench run rust queens:10
target/perf/cudd-bench suite 5 [filter]      # table below (min of 5, C/Rust alternated)
```

C CUDD is linked from `libcudd.a` the same way `difftest` does it
(`CUDD_C_PREFIX`). Each run is a separate process, so peak RSS (`VmHWM`) is
the RSS of one workload.

### Workloads

Workloads are named `kind:param[:gc]`.

| name | what it does |
|---|---|
| `queens:n` | n-queens BDD (And/Or chains), n = 8..11 |
| `adder-good:n` / `adder-bad:n` | carry chain and sum bits of an n-bit adder, in interleaved order / with all a's before the b's |
| `mult-good:n` / `mult-bad:n` | middle output bit of an n x n multiplier (mod 2^n), in good / bad order |
| `random:n` | seeded stream of 3000 ITE/And/Xor/Exist/AndAbstract operations on n variables (pool 64, size cap 5000) |
| `image:n` | reachability of an asynchronous rule-110 ring of n cells: AndAbstract image plus SwapVariables, to a fixed point |
| `addmm:k` | ADDs: addApply Plus/Times and addMatrixMultiply on 2^k x 2^k matrices with 400 entries |
| `sift:n` | builds `mult-bad:n`, then `Cudd_ReduceHeap(SIFT)`; reports the sizes before and after, and the final order |
| `*:gc` | the same workload in a starved manager (cache 4096 slots, maxMemory 4 MiB), so that GC and cache resizing happen often |

### What is compared

- **Results:** a checksum of the result functions (DagSize, CountMinterm,
  workload-specific numbers such as reached states, iterations, sizes before
  and after sifting, and the final permutation).
- **"Hard" counters:** keys, dead, slots, minDead, GCs, nodeCount and
  peakNodes.
- **Also reported:** allocated and reclaimed nodes, cache look-ups and hits,
  and cache slots.

The `match` column means:

- `yes`: results and hard counters are equal.
- `results (counters differ)`: results are equal but the hard counters are
  not.
- `NO`: the results differ.

## Wall time and memory, before and after

The suite takes the minimum of 5 runs per side, with C and Rust alternated.
"Before" is the Rust port as it was on `trans-v2` (unoptimised core, G2
reordering included). "After" is this branch. The two suites ran at
different times on a shared 20-core machine with a load of 10 to 23, so
absolute times differ between them. The Rust/C ratio is the meaningful
number, because both sides ran under the same load.

| workload | Rust/C before | Rust/C after | C RSS (MiB) | Rust RSS before | Rust RSS after | match |
|---|---:|---:|---:|---:|---:|:---:|
| queens:8 | 1.11 | 1.02 | 20.6 | 16.1 | 12.0 | yes |
| queens:9 | 1.06 | 0.85 | 25.3 | 18.8 | 14.7 | yes |
| queens:10 | 1.03 | 0.84 | 42.5 | 28.9 | 25.2 | yes |
| queens:11 | 0.92 | 0.77 | 166.8 | 115.7 | 99.2 | yes |
| adder-good:128 | 0.97 | 0.79 | 21.6 | 16.4 | 12.5 | yes |
| adder-bad:16 | 1.19 | 0.87 | 48.5 | 37.2 | 28.4 | yes |
| adder-bad:18 | 1.13 | 0.94 | 161.3 | 130.2 | 92.7 | yes |
| mult-good:10 | 1.11 | 1.01 | 20.6 | 15.8 | 11.9 | yes |
| mult-good:11 | 1.09 | 0.89 | 23.4 | 17.7 | 13.6 | yes |
| mult-good:12 | 1.12 | 0.92 | 30.3 | 21.8 | 18.1 | yes |
| mult-good:13 | 1.08 | 0.91 | 83.1 | 69.8 | 45.9 | yes |
| mult-bad:10 | 1.12 | 0.95 | 20.8 | 15.9 | 11.6 | yes |
| mult-bad:11 | 1.03 | 0.83 | 23.6 | 17.7 | 13.6 | yes |
| mult-bad:12 | 1.08 | 0.88 | 30.0 | 21.9 | 17.8 | yes |
| random:20 | 1.11 | 1.00 | 83.6 | 70.2 | 46.2 | yes |
| random:32 | 1.03 | 0.95 | 27.7 | 20.3 | 15.9 | yes |
| image:40 | 1.11 | 1.30 * | 21.2 | 16.4 | 12.2 | yes |
| image:60 | 1.07 | 0.92 | 23.9 | 17.7 | 13.4 | yes |
| addmm:7 | 0.95 | 0.88 | 23.8 | 17.8 | 13.8 | yes |
| addmm:9 | 1.02 | 1.03 | 32.2 | 22.8 | 19.1 | yes |
| sift:11 | 1.12 | 0.96 | 23.1 | 17.7 | 13.3 | yes |
| sift:13 | 1.01 | 0.91 | 85.5 | 70.6 | 47.0 | yes |
| queens:10:gc | 0.77 | 0.78 | 13.7 | 9.8 | 9.2 | yes |
| adder-bad:16:gc | 0.89 | 0.80 | 20.2 | 14.2 | 13.8 | yes |
| mult-good:12:gc | 1.01 | 0.89 | 7.9 | 6.4 | 5.7 | yes |
| random:32:gc | 1.08 | 0.95 | 5.9 | 5.2 | 4.8 | yes |
| image:40:gc | 1.08 | 0.97 | 5.8 | 5.2 | 4.5 | results (counters differ) ** |
| addmm:9:gc | 0.97 | 0.83 | 10.8 | 7.6 | 7.2 | yes |
| **geomean** | **1.04** | **0.91** | | | | all results match |

\* `image:40` runs for 0.03 s, so a single scheduler hiccup changes its
ratio. In the direct before/after comparison below it is 21% faster than
before.

\*\* C CUDD itself is not deterministic on `image:40:gc`. The computed table
hashes real addresses, and with ASLR different C runs end with between
32529 and 32540 keys. The Rust port always ends with 32543, and the results
agree. The workload is cache-dependent by construction: tiny cache, frequent
GC, and a cache flush on every GC. The same mismatch was already there
before this work package.

The full tables, with nodes/s and cache hit rates, are printed by
`cudd-bench suite` (not reproduced here). Rust's nodes/s is 1.00x to 1.35x C's on every workload
except image:40 and addmm:9 (0.97x).

### Rust before vs Rust after, measured directly

Both Rust binaries were run alternately, 7 times each, and the minimum is
taken. The machine load was 23 at the time, so the absolute times are
about 1.5 to 2x the suite's. "Before" is `trans-v2` with the same bench
crate. "After" is this branch before the last commit (b56a150, which
is sifting only).

| workload | before (s) | after (s) | after/before |
|---|---:|---:|---:|
| queens:8 | 0.0310 | 0.0261 | 0.84 |
| queens:9 | 0.1798 | 0.1562 | 0.87 |
| queens:10 | 0.8721 | 0.7651 | 0.88 |
| queens:11 | 5.5237 | 5.2159 | 0.94 |
| adder-good:128 | 0.0101 | 0.0090 | 0.89 |
| adder-bad:16 | 0.2647 | 0.2266 | 0.86 |
| adder-bad:18 | 1.6022 | 1.2425 | 0.78 |
| mult-good:10 | 0.0141 | 0.0115 | 0.82 |
| mult-good:11 | 0.0410 | 0.0337 | 0.82 |
| mult-good:12 | 0.1206 | 0.0907 | 0.75 |
| mult-good:13 | 0.4079 | 0.3149 | 0.77 |
| mult-bad:10 | 0.0203 | 0.0163 | 0.80 |
| mult-bad:11 | 0.0575 | 0.0497 | 0.86 |
| mult-bad:12 | 0.1761 | 0.1162 | 0.66 |
| random:20 | 1.8209 | 1.6058 | 0.88 |
| random:32 | 0.2442 | 0.2307 | 0.94 |
| image:40 | 0.0578 | 0.0457 | 0.79 |
| image:60 | 0.2097 | 0.1821 | 0.87 |
| addmm:7 | 0.0775 | 0.0543 | 0.70 |
| addmm:9 | 0.2540 | 0.1877 | 0.74 |
| sift:11 | 0.1037 | 0.0925 | 0.89 |
| sift:13 | 0.8215 | 0.7783 | 0.95 |
| queens:10:gc | 0.5626 | 0.4755 | 0.84 |
| adder-bad:16:gc | 0.1396 | 0.1146 | 0.82 |
| mult-good:12:gc | 0.0681 | 0.0591 | 0.87 |
| random:32:gc | 0.0861 | 0.0763 | 0.89 |
| image:40:gc | 0.0269 | 0.0240 | 0.89 |
| addmm:9:gc | 0.1481 | 0.1354 | 0.91 |
| **geomean** | | | **0.84** |

The Rust port is **16% faster** than before (geomean). The ADD and
multiplier workloads gain the most (up to 34%), and queens:11, random:32
and sift:13 the least (5-6%).

## Instructions (callgrind), C vs Rust

Instruction counts are in millions, for the whole process. The wall-time
ratio is lower than the instruction ratio because the Rust data structures
are smaller and so cause fewer cache misses.

| workload | C | Rust before | Rust after | before/C | after/C | Rust change |
|---|---:|---:|---:|---:|---:|---:|
| queens:9 | 265.3 | 393.6 | 324.8 | 1.48 | 1.22 | -17.5% |
| adder-bad:16 | 327.8 | 526.4 | 410.7 | 1.61 | 1.25 | -22.0% |
| mult-good:12 | 193.9 | 302.3 | 233.4 | 1.56 | 1.20 | -22.8% |
| random:32 | 287.6 | 455.9 | 369.4 | 1.59 | 1.28 | -19.0% |
| random:32:gc | 287.0 | 457.9 | 374.4 | 1.60 | 1.30 | -18.2% |
| image:60 | 399.1 | 637.5 | 553.8 | 1.60 | 1.39 | -13.1% |
| addmm:9 | 334.5 | 510.3 | 437.4 | 1.53 | 1.31 | -14.3% |
| sift:11 | 171.2 | 308.3 | 268.8 | 1.80 | 1.57 | -12.8% |
| **geomean** | | | | **1.59** | **1.31** | **-17.5%** |

## Commits and their measured effect

Every optimisation commit was gated by the same checks (see "Method").

| commit | change | Rust instructions | Rust wall |
|---|---|---|---|
| 01b509c | `cudd-bench` crate, `[profile.perf]` | | |
| b84f303 | `cuddUniqueInter`/`cuddAllocNode`: slow paths (periodic check, resize, reordering, GC branch, empty free list) moved to `#[cold]` helpers; new chunks filled with one `extend` | -2.7 .. -6.6% | |
| fd91fd2 | `cuddRehash`: one bounds-checked access per moved node | rehash -17%; total -0.1 .. -1.2% | |
| fc1b9ea | 16-byte computed-table entries (u32 keys = the low 32 bits of the pseudo pointers, which is all the hash uses); node arena limited to 2^28 nodes, with C's failed-ALLOC path at the limit | -0.3 .. -1.3% | **geomean -8.9%** (adder-bad:18 -21%) |
| 2f10e6c | `Cudd_RecursiveDeref`, `Cudd_IterDerefBdd`, `cuddReclaim`: disjoint field borrows, one node access per step | deref -45% (addmm:9); total -0.2 .. -2.1% | |
| 943b05c | `DdNode` handle = pseudo address `index << 4 \| complement`, so `ptr()` is free (hash, cache, st tables) | -4.1 .. -7.0% | geomean -3.9% |
| be04dda | integer mirror of `cacheMisses` for the periodic give-up checks (saturating f64 to i64 conversion on every unique-table call) | -1.7 .. -3.9% | geomean -1.5% |
| 0ab27aa, 285b3db | `ddDagInt`/`ddClearFlag` as loops with an explicit stack (285b3db fixes 0ab27aa, which used the manager stack that `Cudd_SupportIndices` occupies) | DagSize -20%; total -0.9 .. -1.3% | |
| 075e17b | `#[inline(always)]` on the computed-table lookup/insert functions | -1.3 .. -6.2% | geomean -2.1% |
| 90a1b8b | `sift:n` workload (after the G2 merge) | | |
| 3e58992 | core-fix: `cuddDynamicAllocNode` honours the arena limit (C's failed-ALLOC path) | | |
| b56a150 | `cuddDynamicAllocNode` slices new chunks with the shared `extend` helper | dynamic alloc -33%; sift totals -1.1% | |

Tried and reverted:

- `#[repr(align(32))]` nodes: 15% slower, because the arena grows by 60%.
- Iterator-based loops in `addMMRecur`/`add_mm_scale`: more instructions.
- `#[inline(always)]` on `cuddUniqueInter`: mixed results and +3% code
  size.

## Hotspots (Rust after vs C, instructions)

Cache lookup and insert are now inlined into the recursive procedures, so
those numbers include them.

| function | C | Rust | ratio | why |
|---|---:|---:|---:|---|
| `cuddBddAndRecur` (queens:9) | 142.2 + cache | 195.6 incl. cache | ~1.15 | bounds checks on `nodes[]`, `cuddI` via `perm[]` |
| `cuddUniqueInter` (random:32) | 44.9 | 78.0 | 1.7 | bounds-checked chain walk; arena pointer and length reloaded through `&mut self` after each call |
| `cuddSwapInPlace` (sift:11) | 67.9 | 140.6 | 2.1 | `Link` enum for C's `DdNode **previousP`; every field access is a bounds-checked `self.nodes[f.idx()]` |
| `cuddBddPermuteRecur` + `cuddHashTableLookup1`/`Insert1` (image:60) | 48.4 + 20.6 + 9.2 | 78.7 + 37.9 + 24.5 | 1.8 | `DdHashTable` lookups/inserts are not inlined; `Vec` indexing |
| `Cudd_DagSize` (random:32) | 21.9 | 46.0 | 2.1 | two walks (mark, then clear), each with an explicit stack |
| `addMMRecur` + scaling loop (addmm:9) | 121.8 | 102.1 + 71.4 | 1.4 | the scaling loop is a separate function in Rust; it is inherent |

## What remains

- **Bounds checks.** Most of the remaining instruction overhead comes from
  `nodes[idx]` bounds checks and from reloading the arena through
  `&mut self`. They cannot be removed without `unsafe`. Restructuring with
  more disjoint borrows (as done for the deref loops) would help
  `cuddUniqueInter` and `cuddSwapInPlace`. Both are long functions in
  reorder.rs and table.rs that other work packages own or touch, so I left
  them as ported.
- **`cuddSwapInPlace`.** Replacing `Link` with a "last node or NULL"
  representation (as done in `cuddRehash`) and copying each node into a
  local would probably remove a third of its instructions. Sifting is
  already at 0.91 to 0.96x C in wall time.
- **`DdHashTable` (`cuddLCache.c`).** Permute and compose spend 1.8x C's
  instructions in it. Inlining its lookups and taking disjoint borrows would
  help the image workloads.
- **SipHash memo tables.** The `HashMap`-based memo tables in util.rs
  (count_path and others) could use a cheaper hasher. They are not among
  the measured hotspots.

## Method

- **Behaviour gate.** Every optimisation was committed only when all of the
  following held:
  - `cargo test -p cudd --release` passed, and in debug for the commits
    that touch handles or stacks;
  - `cargo test -p difftest --release` passed;
  - `difftest 1 2000 300` and `difftest 5001 2000 200 12 64 64 1024` (GC
    pressure) passed;
  - `difftest_g3 1 1000 200` passed;
  - a fingerprint of every bench workload on the Rust side was
    **bit-identical** to the baseline. The fingerprint is every counter,
    including the soft ones (cache look-ups, hits, reclaimed nodes, cache
    slots), plus the result checksum. This is stronger than the C vs Rust
    comparison: Rust is deterministic, so hash functions, table sizing,
    cache and GC policy are unchanged on these workloads (bit-identical
    fingerprints; a test over these runs, not a proof).
- **Timing.** The minimum over repetitions, with sides alternated, because
  the machine is shared (load 10 to 23 on 20 cores).
- **Profiling.** callgrind instruction counts, because `perf` is not
  available (`perf_event_paranoid` = 4).
- **Build.** The `perf` profile: release with `lto = "fat"` and
  `codegen-units = 1`.

# Pass 2

**Summary.** Pass 2 added 24 workloads that pass 1 did not cover:
reordering methods, dynamic reordering during construction, ZDDs and
dddmp. Rust was already faster than C on about half of them, with **18% to
46% less peak memory** (about 40% in the geometric mean). The weak spots were the small-table
reordering methods (exact, annealing, genetic: 1.20 to 1.23x C). There
the time goes almost entirely to `cuddSwapInPlace`.

Six optimisation commits followed, all in safe Rust:

- Rust instructions fell by up to 23% (reord-exact:6). On twelve profiled
  workloads the Rust/C instruction ratio went from 1.49 to 1.32 (geomean).
- In a direct before/after run of the Rust binaries, pass-2 wall time is
  **3.7% lower** (geomean). Exact, annealing and genetic are 9 to 10% faster.
- Pass-1 workloads are unchanged in wall time (geomean -0.6%, within noise).
- Over all 52 workloads, the Rust/C wall-time geomean is **0.93** (0.96
  before, same machine and session type).

The new workloads also exposed a **behaviour bug**: WINDOW3_CONV and
WINDOW4_CONV gave a different unique-table size than C. It is fixed in
5b9fde0 and has a regression test. Every other result and hard counter
matched C.

## New workloads

| name | what it does |
|---|---|
| `reord-<m>:n` | `mult-bad:n` outputs (the n low bits of an n x n multiplier, a's before b's), then `Cudd_ReduceHeap(m)`; reports sizes before and after, minterms, final order |
| `reordadd-<m>:n` | the same on the n+1 outputs of an n-bit adder in the bad order (symmetric pairs a_i/b_i) |
| `autodyn-<m>:n` | `Cudd_AutodynEnable(m)`, then builds `mult-bad:n`; reports the number of reorderings, sizes and order |
| `zisop:n` | ISOP covers (`Cudd_zddIsop(f, f)`, `Cudd_zddVarsFromBddVars(2)`) of the outputs of `mult-good:n` and an n-bit adder |
| `zcover:n` | the `zisop` covers, then 500 seeded random products, unate products, weak divisions, unions and differences (results over 5000 nodes dropped) |
| `zsetops:n` | 20000 seeded random ZDD unions, intersections, differences, `Cudd_zddChange` and `Cudd_zddIte` on families over n variables |
| `zreord-<m>:n` | the `zisop` covers, then `Cudd_zddReduceHeap(m)` |
| `dddmp-text:n` / `dddmp-bin:n` | middle bit of `mult-good:n` (80k nodes at n = 13), built in a second manager; 3 x `Dddmp_cuddBddStore` to memory, 3 x `Dddmp_cuddBddLoad` into the measured manager, one store back, which must be byte-identical (C uses `open_memstream`/`fmemopen`) |

Method names `m`: `sift`, `sift-conv`, `symm`, `symm-conv`, `win2..4`,
`win2..4-conv`, `group`, `group-conv`, `linear`, `linear-conv`, `lazy`,
`exact`, `anneal`, `genetic` and `random`. `cudd-bench list pass2` and
`cudd-bench suite 5 pass2` select the new list.

Two workloads are excluded on purpose:

- **Weak division by the empty family.** `Cudd_zddWeakDiv(f, 0)` makes C
  read `permZ[CUDD_MAXINDEX]` and crash. The port panics at the same
  point. `zcover` never divides by zero.
- **nanotrav circuits.** Not included: nanotrav was still on its own
  branch (`trans-v2-nanotrav`) when pass 2 ran. It is on `trans-v2` now.

## Wall time and memory (C vs Rust)

"Before" is `trans-v2` plus the bench and the window fix (`5b9fde0`).
"After" is this branch.

- The suite takes the min of 5 runs per side, with C and Rust alternated.
- The two suites ran about 1.5 h apart on the shared machine, with a load
  of 5 to 14.
- RSS is the after run.

| workload | Rust/C before | Rust/C after | Rust after/before (direct) | C RSS (MiB) | Rust RSS (MiB) | match |
|---|---:|---:|---:|---:|---:|:---:|
| reord-sift-conv:12 | 1.04 | 0.98 | 0.95 | 29.9 | 18.0 | yes |
| reord-symm:12 | 0.98 | 0.94 | 0.97 | 29.9 | 17.9 | yes |
| reordadd-symm:16 | 1.07 | 0.94 | 0.95 | 48.5 | 28.9 | yes |
| reord-group:12 | 0.98 | 0.98 | 0.96 | 29.9 | 18.1 | yes |
| reordadd-group:16 | 0.96 | 1.14 * | 0.98 | 48.9 | 28.5 | yes |
| reord-win3:12 | 0.93 | 0.95 | 0.97 | 29.8 | 17.3 | yes |
| reord-win4-conv:11 | 1.10 | 1.04 | 0.94 | 23.4 | 13.8 | yes |
| reord-linear:12 | 1.00 | 0.99 | 1.00 | 30.0 | 18.3 | yes |
| reord-exact:6 | 1.20 | 1.09 | 0.90 | 19.2 | 11.4 | yes |
| reord-anneal:8 | 1.20 | 1.08 | 0.90 | 19.2 | 11.2 | yes |
| reord-genetic:8 | 1.23 | 1.06 | 0.92 | 19.2 | 11.2 | yes |
| autodyn-sift:12 | 1.01 | 0.98 | 0.95 | 18.8 | 12.5 | yes |
| autodyn-symm:12 | 1.03 | 0.99 | 0.97 | 18.9 | 13.0 | yes |
| autodyn-group:12 | 0.93 | 1.00 * | 0.95 | 18.9 | 13.4 | yes |
| autodyn-linear:12 | 0.89 | 1.01 * | 0.98 | 18.4 | 13.6 | yes |
| autodyn-win3:12 | 0.97 | 0.96 | 0.96 | 18.8 | 15.5 | yes |
| zisop:9 | 0.90 | 0.83 | 1.01 ** | 46.6 | 26.3 | yes |
| zcover:5 | 0.90 | 0.95 * | 0.93 | 23.3 | 13.9 | yes |
| zsetops:30 | 0.86 | 0.91 * | 1.04 ** | 20.8 | 12.0 | yes |
| zreord-sift:9 | 0.97 | 0.96 | 0.97 | 46.2 | 26.1 | yes |
| zreord-symm:9 | 1.00 | 0.94 | 0.98 | 46.4 | 26.1 | yes |
| zreord-linear:9 | 1.00 | 0.95 | 0.96 | 46.6 | 25.7 | yes |
| dddmp-text:13 | 0.89 | 0.87 | 0.99 | 99.0 | 54.0 | yes |
| dddmp-bin:13 | 0.85 | 0.82 | 1.00 | 99.1 | 54.0 | yes |
| **geomean** | **0.99** | **0.97** | **0.963** | | | all results match |

Over all 52 workloads (pass 1 and pass 2), the Rust/C geomean is 0.96
before and **0.93** after. The pass-1 subset is 0.93 before and 0.90 after.

The direct before/after column needs no C. It runs the two Rust binaries
alternately, 7 times each, and takes the min. It is the more reliable
number for this pass.

\* These suite ratios moved against the direct measurement and against the
instruction counts. Every one of them executes fewer instructions after
(group sifting goes through `cuddSwapInPlace`). They are noise from the
machine load, which changed between the two suites.

\*\* `zisop:9` and `zsetops:30` execute 5.6% and 0.6% fewer instructions.
A second direct run gave +5% and +1% wall time, which is within the ±5%
run-to-run noise of this machine.

On the pass-1 workloads, the direct before/after geomean is 0.994. The
spread is 0.87 to 1.03, plus queens:11 at 1.12 in the first run and 1.01
in a recheck. None of the changes touches the code of the pass-1 hot
loops, except the inlined deref fast path.

## Instructions (callgrind), C vs Rust

Counts are in millions, for the whole process.

| workload | C | Rust before | Rust after | before/C | after/C | Rust change |
|---|---:|---:|---:|---:|---:|---:|
| queens:9 | 265.3 | 324.0 | 323.8 | 1.22 | 1.22 | -0.1% |
| random:32 | 287.6 | 365.5 | 365.3 | 1.27 | 1.27 | -0.1% |
| image:60 | 398.8 | 553.0 | 519.2 | 1.39 | 1.30 | -6.1% |
| reord-exact:6 | 561.9 | 955.8 | 734.7 | 1.70 | 1.31 | -23.1% |
| reord-genetic:7 | 363.4 | 655.9 | 515.6 | 1.80 | 1.42 | -21.4% |
| reord-anneal:7 | 659.6 | 1184.0 | 914.4 | 1.80 | 1.39 | -22.8% |
| reord-linear:11 | 266.3 | 460.1 | 405.7 | 1.73 | 1.52 | -11.8% |
| reord-symm:11 | 181.3 | 283.4 | 256.8 | 1.56 | 1.42 | -9.4% |
| autodyn-sift:11 | 201.7 | 361.9 | 311.4 | 1.79 | 1.54 | -14.0% |
| zreord-sift:8 | 344.0 | 464.8 | 412.6 | 1.35 | 1.20 | -11.2% |
| zcover:5 | 8151.8 | 11837.8 | 10525.8 | 1.45 | 1.29 | -11.1% |
| dddmp-text:12 | 669.9 | 700.4 | 698.2 | 1.05 | 1.04 | -0.3% |

## Commits and their measured effect

Each optimisation commit passed `verify.sh` first (see "Method" below).

| commit | change | Rust instructions | Rust wall (direct, min of 5..7) |
|---|---|---|---|
| 0c38921 | bench: the 24 pass-2 workloads | | |
| 5b9fde0 | **fix(G2)**: WINDOW3_CONV/WINDOW4_CONV no longer run C's `#ifdef DD_DEBUG` re-check (`ddWindow3`/`ddWindow4` after the convergent pass). The extra swaps grew the unique table: C 9472 slots, Rust 10240 on the 11-bit multiplier. New test `difftest/tests/window_conv_mult.rs` | one fewer window pass | reord-win4-conv:11 0.149 -> ~0.11 s |
| 5a90281 | inline the non-dying fast path of `Cudd_RecursiveDeref`, `Cudd_IterDerefBdd` and `Cudd_RecursiveDerefZdd`. The loop runs out of line only when the node dies | zcover:5 -9.6%, image:60 -5.2%, zreord -3.3% | zcover:5 -8.6% |
| 4b37f2a | `cuddSwapInPlace`: bucket walks with a "last node" instead of the `Link` enum; one copy of each node; `chain_find`/`chain_link` return C's `*previousP` target directly; one struct store per new node; free-list pop of `cuddDynamicAllocNode` inlined, new-chunk branch `#[cold]` | exact -23%, autodyn-sift -14%, symm -9%, linear -8% | exact -11%, anneal -11%, win4-conv -8%, autodyn-sift -8%, sift:13 -5% |
| 92f46e8 | `cuddLinearInPlace`: same loops; shared `gc_reorder_layer` | reord-linear:11 -4% | within noise |
| 2f26fdf | `cuddZddSwapInPlace`: same loops; cuddRef on the node already borrowed for the compare | zreord-* -6% | zreord-linear:9 -5%, symm -1% |
| e861e02 | 24-byte `DdHashItem` with the one-pointer key inline (was 32 bytes plus a key in another Vec); insert1/lookup1 `#[inline]` | image:60 -0.9% | within noise |
| 45ef10d | `cuddUniqueInterZdd`: slow paths (periodic check, resize, GC/rehash, autodyn) in `#[cold]` helpers | zcover:5 -1.6% | zcover:5 -8% (noisy) |

Tried and reverted:

- **Skipping empty buckets in `cuddSwapInPlace`.** C rewrites each empty
  bucket with itself. Skipping them made reord-exact:6 1.5% better but
  autodyn-sift +1.0% and symm +0.7% worse.
- **Sharing `gc_reorder_layer` with `cuddSwapInPlace`.** It cost +0.8%
  instructions on exact:6, so the swap keeps its own inline copy of the
  loop.

## Hotspots after pass 2 (Rust vs C, instructions)

| function | C | Rust | ratio | why |
|---|---:|---:|---:|---|
| `cuddSwapInPlace` + `cuddDynamicAllocNode` (genetic:7) | 344.1 | 495.8 | 1.44 | for small tables, most of the time is the walk over 256 mostly empty buckets per layer. Each step costs an `idx()` shift and a bounds check, plus iterator bookkeeping, against C's pointer walk. On bigger tables (exact:6) the ratio is 1.31 |
| `cuddLinearInPlace` (linear:11) | 78.1 | 150.2 | 1.92 | same structure; the x-layer gather loop and the double chain walk |
| `cuddZddSwapInPlace` (zreord-sift:8) | 82.1 | 133.7 | 1.63 | same |
| `cuddUniqueInterZdd` (zcover:5) | 1646 | 2296 | 1.39 | bounds checks on `perm_z`, `subtable_z`, `nodelist` and `nodes`; prologue and epilogue (26M calls) |
| `cuddBddPermuteRecur` + `cuddHashTableLookup1`/`Insert1` (image:60) | 78.1 | 133.1 | 1.70 | lookup1 is not inlined into the recursion; 80 instructions per call against C's 47. The chains are long because of C's rehash quirk for one-pointer keys, which must be kept |
| `Cudd_DagSize` (random:32) | 21.9 | 42.2 | 1.93 | unchanged: two explicit-stack walks with `Vec` push/pop |
| `Cudd_RecursiveDerefZdd` (zcover:5) | 866 | 1060 | 1.22 | was 2.68x. The non-dying case is now inline at the call site |

All of these come down to bounds-checked arena indexing behind a shifted
handle. That cannot be removed without `unsafe`. Restructuring the loops
only reduces how often it happens.

## Method (pass 2)

- **Gate.** `.temp/scratch-perf2/verify.sh` ran before every commit:
  - 0 warnings in `cudd` and `difftest` (all targets);
  - `cargo test -p cudd --release`;
  - `cargo test -p difftest --release`, with the default salt and with
    `CUDD_DIFFTEST_SALT=90417`;
  - `difftest 1 2000 300`, `difftest 5001 2000 200 12 64 64 1024` and
    `difftest_g3 1 1000 200`;
  - `difftest_g4a 1 2000 20` and `difftest_g4b 1 40 400`, each with both
    salts;
  - a bit-identical Rust fingerprint (every counter, including the soft
    ones, plus the result checksum) of all 52 workloads.
  The fingerprint baseline was taken at 5b9fde0, after the window fix,
  which changes the slots of the two `*-conv` window runs.
  For the reordering commits, `oracle_g2` and `oracle_g4b` also ran in
  debug (`debug_assert`s).
- **Final gates.**
  - `cargo build --workspace --all-targets`: 0 warnings, in release and
    in debug.
  - `cargo test --workspace --release`: 313 passed, 0 failed.
- **Timing and profiling.** As in pass 1: min over repetitions with the
  sides alternated, and callgrind instruction counts.
