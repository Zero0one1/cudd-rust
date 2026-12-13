# cudd-bench: Rust port vs C CUDD

**Summary.** The safe-Rust port of CUDD (`#![forbid(unsafe_code)]`) is now
**about 9% faster than C CUDD** in wall time. The geometric mean of the
Rust/C time ratio over 28 workloads is **0.91**; before this work package it
was 1.04. It uses **about 40% less peak memory**, because its nodes are
20 bytes and its computed-table entries 16 bytes (C uses 32 for both).

Rust still executes **about 1.3x as many instructions as C** (geomean
1.31, before 1.59). These workloads are memory-bound, though, so the smaller
data structures outweigh the extra instructions.

Results agree with C on every workload. All the optimisations keep
behaviour identical (see "Method").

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
`cudd-bench suite`. Rust's nodes/s is 1.00x to 1.35x C's on every workload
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
multiplier workloads gain the most (up to 34%), and queens:11 and sift:13
the least (5%).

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
    cache and GC policy are all provably unchanged on these workloads.
- **Timing.** The minimum over repetitions, with sides alternated, because
  the machine is shared (load 10 to 23 on 20 cores).
- **Profiling.** callgrind instruction counts, because `perf` is not
  available (`perf_event_paranoid` = 4).
- **Build.** The `perf` profile: release with `lto = "fat"` and
  `codegen-units = 1`.
