# cudd-bench: Rust port vs C CUDD

# Quiet-machine measurement (2026-12-23)

**These are the current numbers.** They replace the ones taken on 2026-12-14 under heavy load (next section).

1. **Speed: Rust/C geomean 0.95 over 52 workloads.** The port is about 5% faster overall, but not everywhere: it is
   faster on 34 workloads, equal or slower on 18, and more than 5% slower on 7 (the worst are `reord-anneal:8` at 1.11
   and `reord-exact:6` at 1.10). The best are `adder-bad:18` (0.74) and `dddmp-bin:13` (0.79). The earlier figure of 0.92
   was a little too good.
2. **Memory: peak RSS is 11% to 45% lower than C, 38% on average** (geomean). The saving is largest when nodes dominate
   (40% or more on `queens:11`, `adder-bad:18` and `dddmp-*`) and smallest in the small `:gc` and `autodyn` runs. The
   earlier text said "40-45% lower on every workload". That was wrong: its own table had `image:40:gc` at 20%.
3. **Results match C on every workload.** The hard counters match too, except on `image:40:gc`, where C itself varies
   between runs.
4. **Drop-in library:** nanotrav and testextra give output identical to C in all 22 cases, and match the golden files
   where there is one. The capi/C geomean is 0.98 with reordering (12 short cases) and 0.95 without (8 cases). The short
   cases that take 0.1 s or more are between 0.89 and 1.15; for the long one, `rcn25`, see below.
5. **The object layer costs nothing measurable:** obj/C-style geomean 0.99.

**Set-up.** Two Intel Xeon Gold 6230 (2.1 GHz, 20 cores each), 251 GiB RAM, load average 3.5 to 4.1 on 80 hardware
threads, including the benchmark itself. rustc 1.97.1, profile `perf`; the C library is built by gcc 13.3 with `-O2 -g`. The
CPU governor is the machine's default, `powersave`. Each run is a fresh process pinned to one core, and C and Rust
alternate. Two lanes ran at the same time, one per socket, so they share no cache or memory controller. Every workload
ran 5 times per side on each socket.

**How precise is it?** The two sockets give geomeans of 0.951 and 0.949. Single workloads differ by up to 0.12 between
sockets (`queens:11`: 0.82 and 0.70), so read a single ratio as about ±5%, and the largest workloads as about ±10%. Below
10 ms the ratio is mostly rounding.

## Suite

"Rust/C" uses the minimum of all 10 runs per side. "median/min" (C / Rust; one pair per socket) shows the spread. RSS is
in MiB.

| workload | C (s) | Rust (s) | Rust/C (min of all) | per socket | median/min C, Rust | C RSS | Rust RSS | match |
|---|---:|---:|---:|---|---|---:|---:|:---:|
| queens:8 | 0.011 | 0.011 | 1.00 | 1.00 / 0.99 | 1.05 / 1.05; 1.04 / 1.01 | 20.6 | 12.1 | yes |
| queens:9 | 0.066 | 0.063 | 0.95 | 0.95 / 0.94 | 1.03 / 1.01; 1.01 / 1.02 | 25.1 | 15.8 | yes |
| queens:10 | 0.393 | 0.326 | 0.83 | 0.82 / 0.87 | 1.05 / 1.07; 1.01 / 1.00 | 42.0 | 26.6 | yes |
| queens:11 | 3.405 | 2.775 | 0.81 | 0.82 / 0.70 | 1.03 / 1.01; 1.01 / 1.04 | 166.7 | 99.8 | yes |
| adder-good:128 | 0.005 | 0.005 | 1.00 | 1.00 / 1.00 | 1.07 / 1.04; 1.04 / 1.02 | 21.0 | 12.2 | yes |
| adder-bad:16 | 0.098 | 0.085 | 0.87 | 0.87 / 0.86 | 1.01 / 1.01; 1.01 / 1.01 | 48.3 | 28.6 | yes |
| adder-bad:18 | 0.742 | 0.552 | 0.74 | 0.74 / 0.76 | 1.02 / 1.03; 1.04 / 1.03 | 160.7 | 94.4 | yes |
| mult-good:10 | 0.005 | 0.005 | 1.00 | 1.03 / 0.98 | 1.05 / 1.02; 1.05 / 1.06 | 20.5 | 11.9 | yes |
| mult-good:11 | 0.017 | 0.017 | 1.00 | 0.97 / 0.92 | 1.01 / 1.01; 1.02 / 1.03 | 23.7 | 13.2 | yes |
| mult-good:12 | 0.053 | 0.050 | 0.94 | 0.94 / 0.93 | 1.08 / 1.02; 1.01 / 1.01 | 30.6 | 18.4 | yes |
| mult-good:13 | 0.205 | 0.171 | 0.83 | 0.83 / 0.81 | 1.07 / 1.03; 1.01 / 1.00 | 83.5 | 46.8 | yes |
| mult-bad:10 | 0.007 | 0.007 | 1.00 | 0.98 / 0.95 | 1.01 / 1.02; 1.03 / 1.04 | 20.6 | 11.4 | yes |
| mult-bad:11 | 0.022 | 0.021 | 0.95 | 0.95 / 0.92 | 1.03 / 1.04; 1.02 / 1.01 | 23.1 | 13.2 | yes |
| mult-bad:12 | 0.065 | 0.060 | 0.92 | 0.90 / 0.93 | 1.08 / 1.01; 1.01 / 1.00 | 30.0 | 18.3 | yes |
| random:20 | 0.613 | 0.584 | 0.95 | 0.96 / 0.88 | 1.14 / 1.07; 1.05 / 1.02 | 84.0 | 47.8 | yes |
| random:32 | 0.078 | 0.079 | 1.01 | 1.02 / 1.01 | 1.05 / 1.03; 1.01 / 1.01 | 27.4 | 15.8 | yes |
| image:40 | 0.022 | 0.024 | 1.09 | 1.06 / 1.02 | 1.02 / 1.01; 1.01 / 1.01 | 21.4 | 12.0 | yes |
| image:60 | 0.085 | 0.088 | 1.04 | 1.03 / 1.00 | 1.02 / 1.02; 1.00 / 1.00 | 23.9 | 13.4 | yes |
| addmm:7 | 0.027 | 0.026 | 0.96 | 0.95 / 0.94 | 1.08 / 1.08; 1.03 / 1.02 | 23.1 | 13.1 | yes |
| addmm:9 | 0.094 | 0.090 | 0.96 | 0.95 / 0.94 | 1.14 / 1.06; 1.00 / 1.01 | 31.9 | 20.8 | yes |
| sift:11 | 0.052 | 0.055 | 1.06 | 1.05 / 1.01 | 1.16 / 1.13; 1.00 / 1.02 | 23.2 | 13.1 | yes |
| sift:13 | 0.570 | 0.487 | 0.85 | 0.85 / 0.93 | 1.03 / 1.10; 1.00 / 1.01 | 85.7 | 47.5 | yes |
| queens:10:gc | 0.369 | 0.339 | 0.92 | 0.92 / 0.93 | 1.00 / 1.06; 1.01 / 1.00 | 13.3 | 11.8 | yes |
| adder-bad:16:gc | 0.114 | 0.106 | 0.93 | 0.91 / 0.96 | 1.07 / 1.04; 1.02 / 1.01 | 20.1 | 13.3 | yes |
| mult-good:12:gc | 0.061 | 0.059 | 0.97 | 0.96 / 0.97 | 1.00 / 1.01; 1.02 / 1.01 | 7.6 | 5.7 | yes |
| random:32:gc | 0.073 | 0.073 | 1.00 | 1.00 / 1.00 | 1.01 / 1.00; 1.01 / 1.00 | 5.8 | 4.5 | yes |
| image:40:gc | 0.023 | 0.024 | 1.04 | 1.02 / 1.02 | 1.03 / 1.03; 1.01 / 1.02 | 5.7 | 5.1 | results (counters differ) |
| addmm:9:gc | 0.125 | 0.118 | 0.94 | 0.95 / 0.95 | 1.02 / 1.02; 1.01 / 1.00 | 10.1 | 8.5 | yes |
| reord-sift-conv:12 | 0.254 | 0.233 | 0.92 | 0.91 / 1.02 | 1.04 / 1.05; 1.02 / 1.01 | 29.3 | 17.7 | yes |
| reord-symm:12 | 0.159 | 0.154 | 0.97 | 0.97 / 0.99 | 1.02 / 1.05; 1.01 / 1.02 | 29.3 | 19.1 | yes |
| reordadd-symm:16 | 0.276 | 0.251 | 0.91 | 0.91 / 0.93 | 1.06 / 1.06; 1.04 / 1.02 | 48.8 | 29.9 | yes |
| reord-group:12 | 0.170 | 0.165 | 0.97 | 0.97 / 1.00 | 1.04 / 1.03; 1.02 / 1.01 | 30.0 | 17.7 | yes |
| reordadd-group:16 | 0.208 | 0.189 | 0.91 | 0.91 / 0.93 | 1.09 / 1.04; 1.00 / 1.01 | 48.2 | 29.2 | yes |
| reord-win3:12 | 0.089 | 0.085 | 0.96 | 0.96 / 0.97 | 1.04 / 1.05; 1.02 / 1.03 | 29.3 | 17.1 | yes |
| reord-win4-conv:11 | 0.105 | 0.114 | 1.09 | 1.09 / 1.06 | 1.04 / 1.02; 1.04 / 1.02 | 23.7 | 13.8 | yes |
| reord-linear:12 | 0.286 | 0.265 | 0.93 | 0.93 / 1.01 | 1.04 / 1.07; 1.01 / 1.02 | 29.4 | 19.6 | yes |
| reord-exact:6 | 0.120 | 0.132 | 1.10 | 1.10 / 1.09 | 1.03 / 1.03; 1.02 / 1.01 | 18.7 | 10.6 | yes |
| reord-anneal:8 | 0.456 | 0.506 | 1.11 | 1.11 / 1.12 | 1.04 / 1.03; 1.01 / 1.00 | 18.7 | 10.7 | yes |
| reord-genetic:8 | 0.325 | 0.355 | 1.09 | 1.09 / 1.08 | 1.06 / 1.05; 1.01 / 1.01 | 18.7 | 11.3 | yes |
| autodyn-sift:12 | 0.483 | 0.482 | 1.00 | 1.00 / 0.99 | 1.04 / 1.01; 1.01 / 1.01 | 18.7 | 13.2 | yes |
| autodyn-symm:12 | 0.483 | 0.480 | 0.99 | 0.99 / 1.00 | 1.03 / 1.02; 1.00 / 1.01 | 18.7 | 12.6 | yes |
| autodyn-group:12 | 0.713 | 0.723 | 1.01 | 1.01 / 1.02 | 1.05 / 1.07; 1.01 / 1.01 | 18.7 | 13.2 | yes |
| autodyn-linear:12 | 1.378 | 1.440 | 1.04 | 1.05 / 1.02 | 1.01 / 1.02; 1.02 / 1.01 | 18.7 | 13.2 | yes |
| autodyn-win3:12 | 0.162 | 0.157 | 0.97 | 0.97 / 0.98 | 1.03 / 1.08; 1.06 / 1.01 | 18.7 | 16.4 | yes |
| zisop:9 | 0.243 | 0.211 | 0.87 | 0.87 / 0.89 | 1.03 / 1.11; 1.01 / 1.01 | 46.6 | 27.5 | yes |
| zcover:5 | 1.764 | 1.900 | 1.08 | 1.08 / 1.02 | 1.05 / 1.04; 1.00 / 1.01 | 23.1 | 13.2 | yes |
| zsetops:30 | 0.245 | 0.197 | 0.80 | 0.80 / 0.80 | 1.03 / 1.03; 1.01 / 1.00 | 20.6 | 12.1 | yes |
| zreord-sift:9 | 0.484 | 0.468 | 0.97 | 0.97 / 0.95 | 1.01 / 1.03; 1.00 / 1.00 | 46.6 | 26.9 | yes |
| zreord-symm:9 | 0.485 | 0.453 | 0.93 | 0.93 / 0.95 | 1.06 / 1.04; 1.01 / 1.00 | 46.6 | 26.1 | yes |
| zreord-linear:9 | 0.487 | 0.469 | 0.96 | 0.96 / 0.94 | 1.09 / 1.03; 1.01 / 1.00 | 46.6 | 28.0 | yes |
| dddmp-text:13 | 0.312 | 0.264 | 0.85 | 0.85 / 0.86 | 1.08 / 1.08; 1.01 / 1.01 | 99.6 | 55.4 | yes |
| dddmp-bin:13 | 0.250 | 0.198 | 0.79 | 0.79 / 0.79 | 1.06 / 1.12; 1.01 / 1.02 | 99.1 | 54.9 | yes |

Geomean: 0.954 over 52 (pass-1 workloads 0.946, pass-2 workloads 0.963).

## Drop-in: C programs linked against `libcudd_capi.a` and `libcudd.a`

`capi/C` uses the minimum of 15 runs per side, process start-up included. ".on" is the upstream test configuration, ".off"
the same without its reordering options. Cases below 10 ms measure mostly start-up.

| case | C (s) | Rust capi (s) | capi/C | median/min C / capi | C peak RSS (MiB) | capi peak RSS (MiB) | output |
|---|---:|---:|---:|---:|---:|---:|:---:|
| C17.on | 0.0039 | 0.0033 | 0.84 | 1.21 / 1.17 | 5.7 | 5.1 | identical, golden ok |
| C880.on | 0.1033 | 0.1155 | 1.12 | 1.01 / 1.01 | 5.9 | 6.3 | identical, golden ok |
| s27.on | 0.0040 | 0.0037 | 0.93 | 1.31 / 1.22 | 5.7 | 5.1 | identical, golden ok |
| s27b.on | 0.0029 | 0.0025 | 0.86 | 1.51 / 1.42 | 5.7 | 5.1 | identical, golden ok |
| s27c.on | 0.0036 | 0.0033 | 0.93 | 1.30 / 1.22 | 5.1 | 5.1 | identical, golden ok |
| mult32a.on | 0.1055 | 0.1122 | 1.06 | 1.02 / 1.02 | 5.9 | 7.0 | identical, golden ok |
| s382.on | 0.2365 | 0.2730 | 1.15 | 1.05 / 1.01 | 13.1 | 10.7 | identical, golden ok |
| s641.on | 0.0968 | 0.1041 | 1.08 | 1.02 / 1.03 | 6.6 | 7.1 | identical, golden ok |
| closest.on | 0.0046 | 0.0042 | 0.91 | 1.18 / 1.21 | 5.7 | 5.1 | identical, golden ok |
| adj49.on | 0.0151 | 0.0157 | 1.04 | 1.04 / 1.03 | 6.3 | 5.8 | identical, golden ok |
| ham01.on | 0.0020 | 0.0021 | 1.09 | 2.07 / 1.71 | 5.8 | 5.1 | identical, golden ok |
| miniFirst.on | 0.0040 | 0.0031 | 0.79 | 1.16 / 1.21 | 5.8 | 5.1 | identical, golden ok |
| C880.off | 0.0064 | 0.0058 | 0.91 | 1.14 / 1.03 | 8.2 | 6.3 | identical |
| s27.off | 0.0020 | 0.0016 | 0.82 | 2.15 / 2.15 | 5.8 | 4.6 | identical |
| s27b.off | 0.0037 | 0.0031 | 0.83 | 1.21 / 1.22 | 5.8 | 4.6 | identical |
| s382.off | 0.2601 | 0.2836 | 1.09 | 1.02 / 1.02 | 23.0 | 14.5 | identical |
| s641.off | 0.0541 | 0.0531 | 0.98 | 1.05 / 1.06 | 15.6 | 10.8 | identical |
| closest.off | 0.0045 | 0.0044 | 0.98 | 1.22 / 1.07 | 5.8 | 5.1 | identical |
| adj49.off | 0.0078 | 0.0078 | 1.01 | 1.13 / 1.14 | 7.1 | 6.3 | identical |
| ham01.off | 0.0019 | 0.0020 | 1.04 | 2.12 / 1.62 | 5.7 | 4.5 | identical |
| testextra | 0.1775 | 0.1589 | 0.89 | 1.04 / 1.05 | 46.0 | 26.6 | identical, golden ok |

`rcn25`, the longest case, ran twice per side on each socket:

| case | socket | C (s) | Rust capi (s) | capi/C | C peak RSS (MiB) | capi peak RSS (MiB) | output |
|---|---|---:|---:|---:|---:|---:|:---:|
| rcn25.on | 0 | 15.62 | 15.41 | 0.99 | 243.0 | 149.4 | identical, golden ok |
| rcn25.on | 1 | 20.84 | 17.97 | 0.86 | 242.3 | 148.1 | identical, golden ok |

The sockets disagree here, so all that can be said is that the drop-in library is not slower on this case. Memory is 61%
of C's.

nanotrav includes `cuddInt.h` and uses node and manager fields, so it can't be linked against the drop-in library as it
is. `bench/dropin/patch_nt.py` rewrites those 55 lines to `cudd.h` calls; both binaries are built from the patched
sources.

## Object layer: `cudd::obj` vs the C-style API vs C

Minimum of 10 runs per side.

| workload | C (s) | Rust C-style (s) | Rust obj (s) | C-style/C | obj/C | obj/C-style | obj spread | C RSS | C-style RSS | obj RSS (MiB) | results match |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|:---:|
| queens:9 | 0.0652 | 0.0621 | 0.0618 | 0.95 | 0.95 | 0.99 | +15% | 25.7 | 16.4 | 16.4 | yes |
| queens:10 | 0.3706 | 0.3246 | 0.3256 | 0.88 | 0.88 | 1.00 | +20% | 42.1 | 25.8 | 26.6 | yes |
| adder-bad:16 | 0.0974 | 0.0838 | 0.0835 | 0.86 | 0.86 | 1.00 | +38% | 48.2 | 28.7 | 29.2 | yes |
| image:60 | 0.0830 | 0.0860 | 0.0824 | 1.04 | 0.99 | 0.96 | +17% | 23.9 | 13.9 | 13.3 | yes |
| zsetops:30 | 0.2429 | 0.1965 | 0.1972 | 0.81 | 0.81 | 1.00 | +8% | 20.6 | 11.9 | 11.9 | yes |
| queens:10:gc | 0.3686 | 0.3382 | 0.3412 | 0.92 | 0.93 | 1.01 | +13% | 13.2 | 9.4 | 9.6 | yes |
| image:40:gc | 0.0236 | 0.0237 | 0.0234 | 1.01 | 0.99 | 0.99 | +11% | 6.4 | 5.1 | 4.5 | yes |

Geomean: C-style/C 0.92, obj/C 0.91, obj/C-style 0.99.

## Reproducing

```sh
cd cudd-rs     # with CUDD_C_PREFIX and CUDD_C_BUILD set, see README.md
cargo build -p cudd-bench -p cudd-capi --profile perf
taskset -c 10 target/perf/cudd-bench suite 5 pass1      # and pass2; repeat on a core of the other socket
taskset -c 10 target/perf/cudd-bench objsuite 10
OUT=<scratch> sh bench/dropin/build.sh
python3 -I bench/dropin/run_nt.py --bin <scratch> --src ../src_c --cpu 10
```

---

# Re-measurement (2026-12-14, PERF3): superseded, taken under heavy load

**Read this first: the machine was saturated.** All numbers in this section
come from the shared 20-core machine while about ten other agents ran
fuzzers, difftests and builds. The load average was 38 to 67 the whole
time, and `/proc/stat` showed 0% idle on every core. Every run was pinned to
one core with `taskset`, the C and Rust sides were alternated, and each
number is the minimum over all repetitions. Even so, the same workload
moved by up to 2x between two passes of the suite (see the "per-run"
column). Treat single-workload ratios as ±15% and the geomeans as about
±5%. Absolute times are 1.5 to 3x those of a quiet machine.

**Answer.**

1. **No regression since perf2.** Of the 46 commits on `trans-v2` since
   the perf2 merge (7f44416), only two touch the library source. One is
   `export.rs`, which offsets the DumpBlif node ids. The other is
   `fault.rs`, which is compiled only for tests and the `fault-injection`
   feature. To check this, the bench was built at 7f44416 and run against
   trans-v2. The fingerprint of all 52 workloads is **bit-identical**
   between the two (every counter, including cache look-ups, hits and
   reclaimed nodes, plus the result checksum). The suite still flags
   some "regressions" above 5% against the perf2 table, for example
   queens:11 at 1.08 against 0.77. They are machine noise: a direct
   Rust-vs-Rust run of the flagged workloads gives now/before between
   0.77 and 1.36, in *both* directions, on identical code.
   Nothing to bisect.
2. **Rust/C geomean 0.92 over 52 workloads** (two suite passes: 0.81 and
   0.92; min of both: 0.92; pass-1 subset 0.92, pass-2 subset 0.92). The
   perf2 tables give 0.94 on the same set. **Peak RSS is 40-45% lower**
   than C on every workload. Every result matches C. The hard counters
   match C everywhere except `image:40:gc`, the known C non-determinism
   (ASLR-dependent cache hashing, see the pass-1 note).
3. **Drop-in (`libcudd_capi.a`).** Real C programs relinked against the
   Rust port run at **about C speed or faster** and give byte-identical
   output (after the upstream filters). Every golden file matches on
   both sides. The largest example, `rcn25` (57 s in C), takes 0.90x C's
   time with 61% of C's peak RSS (148 vs 243 MiB). Most other nanotrav
   examples finish in under 0.3 s, so process start-up and noise dominate
   them.
4. **`cudd::obj` (RAII) costs nothing measurable.** Over 7 workloads,
   obj/C-style = 1.00 (geomean; per workload 0.87 to 1.15, inside the
   noise). The results are identical to C. Peak RSS is the same as the
   C-style API.

## Re-measured suite (min of 2 passes x 5 runs per side)

`cudd-bench suite 5` ran twice (`taskset -c 19`, then `-c 17`). C time
and Rust time are each the min over the 10 runs. "per-run Rust/C" is the
ratio inside each pass. "perf2 Rust/C" is the "after" column of the
tables below (pass 1: perf1 after; pass 2: perf2 after). "change" is the
ratio change, which is mostly the load: see point 1. The suite now also
prints a median/min column per side. It was 1.02 to 5.2 in these runs.

| workload | C (s) | Rust (s) | Rust/C (min of all) | per-run Rust/C | perf2 Rust/C | change | C RSS | Rust RSS | match |
|---|---:|---:|---:|---|---:|---:|---:|---:|:---:|
| queens:8 | 0.017 | 0.015 | 0.88 | 0.92 / 0.88 | 1.02 | -13% | 20.9 | 12.3 | yes |
| queens:9 | 0.095 | 0.085 | 0.89 | 0.42 / 0.89 | 0.85 | +5% | 25.6 | 14.8 | yes |
| queens:10 | 0.619 | 0.492 | 0.79 | 0.90 / 0.79 | 0.84 | -5% | 42.8 | 25.3 | yes |
| queens:11 | 5.300 | 5.739 | 1.08 | 0.94 / 1.08 | 0.77 | +41% | 166.8 | 99.5 | yes |
| adder-good:128 | 0.009 | 0.008 | 0.89 | 0.68 / 0.89 | 0.79 | +13% | 21.7 | 12.5 | yes |
| adder-bad:16 | 0.212 | 0.188 | 0.89 | 0.82 / 0.89 | 0.87 | +2% | 48.6 | 28.6 | yes |
| adder-bad:18 | 1.318 | 1.339 | 1.02 | 0.98 / 1.02 | 0.94 | +8% | 161.3 | 93.1 | yes |
| mult-good:10 | 0.013 | 0.012 | 0.92 | 0.88 / 0.92 | 1.01 | -9% | 20.8 | 11.9 | yes |
| mult-good:11 | 0.042 | 0.036 | 0.86 | 0.73 / 0.86 | 0.89 | -4% | 23.8 | 13.8 | yes |
| mult-good:12 | 0.120 | 0.104 | 0.87 | 0.82 / 0.87 | 0.92 | -6% | 30.8 | 18.4 | yes |
| mult-good:13 | 0.506 | 0.430 | 0.85 | 0.80 / 0.85 | 0.91 | -7% | 83.4 | 45.8 | yes |
| mult-bad:10 | 0.016 | 0.014 | 0.88 | 0.90 / 0.88 | 0.95 | -8% | 20.6 | 12.0 | yes |
| mult-bad:11 | 0.055 | 0.042 | 0.76 | 0.84 / 0.76 | 0.83 | -8% | 23.4 | 13.9 | yes |
| mult-bad:12 | 0.156 | 0.132 | 0.85 | 0.74 / 0.85 | 0.88 | -4% | 30.2 | 17.8 | yes |
| random:20 | 1.393 | 1.310 | 0.94 | 0.79 / 0.94 | 1.00 | -6% | 83.9 | 46.2 | yes |
| random:32 | 0.197 | 0.180 | 0.91 | 0.75 / 0.91 | 0.95 | -4% | 27.7 | 16.1 | yes |
| image:40 | 0.042 | 0.041 | 0.98 | 0.97 / 0.98 | 1.30 | -25% | 21.6 | 12.2 | yes |
| image:60 | 0.147 | 0.140 | 0.95 | 0.90 / 0.95 | 0.92 | +4% | 23.8 | 13.9 | yes |
| addmm:7 | 0.052 | 0.048 | 0.92 | 0.81 / 0.92 | 0.88 | +5% | 23.6 | 13.9 | yes |
| addmm:9 | 0.187 | 0.173 | 0.93 | 0.79 / 0.93 | 1.03 | -10% | 32.3 | 19.4 | yes |
| sift:11 | 0.107 | 0.099 | 0.93 | 0.87 / 0.93 | 0.96 | -4% | 23.3 | 13.6 | yes |
| sift:13 | 0.893 | 0.859 | 0.96 | 0.54 / 0.96 | 0.91 | +6% | 85.6 | 47.3 | yes |
| queens:10:gc | 0.459 | 0.423 | 0.92 | 0.50 / 0.92 | 0.78 | +18% | 13.9 | 9.4 | yes |
| adder-bad:16:gc | 0.149 | 0.137 | 0.92 | 0.78 / 0.92 | 0.80 | +15% | 20.3 | 13.9 | yes |
| mult-good:12:gc | 0.085 | 0.082 | 0.96 | 0.73 / 0.96 | 0.89 | +8% | 7.8 | 6.0 | yes |
| random:32:gc | 0.108 | 0.110 | 1.02 | 0.80 / 1.02 | 0.95 | +7% | 6.2 | 5.0 | yes |
| image:40:gc | 0.035 | 0.036 | 1.03 | 0.87 / 1.03 | 0.97 | +6% | 5.9 | 4.7 | results (counters differ) |
| addmm:9:gc | 0.210 | 0.210 | 1.00 | 0.77 / 1.00 | 0.83 | +20% | 10.9 | 7.7 | yes |
| reord-sift-conv:12 | 0.472 | 0.450 | 0.95 | 0.81 / 0.95 | 0.98 | -3% | 30.0 | 18.1 | yes |
| reord-symm:12 | 0.314 | 0.305 | 0.97 | 1.06 / 0.97 | 0.94 | +3% | 30.2 | 18.0 | yes |
| reordadd-symm:16 | 0.560 | 0.491 | 0.88 | 0.87 / 0.88 | 0.94 | -7% | 48.8 | 28.7 | yes |
| reord-group:12 | 0.340 | 0.298 | 0.88 | 0.88 / 0.89 | 0.98 | -11% | 29.9 | 18.2 | yes |
| reordadd-group:16 | 0.534 | 0.599 | 1.12 | 0.90 / 1.12 | 1.14 | -2% | 48.6 | 28.6 | yes |
| reord-win3:12 | 0.210 | 0.188 | 0.90 | 0.80 / 0.90 | 0.95 | -6% | 29.7 | 17.8 | yes |
| reord-win4-conv:11 | 0.204 | 0.209 | 1.02 | 0.89 / 1.09 | 1.04 | -1% | 23.6 | 14.1 | yes |
| reord-linear:12 | 0.565 | 0.508 | 0.90 | 0.82 / 0.90 | 0.99 | -9% | 29.9 | 18.0 | yes |
| reord-exact:6 | 0.166 | 0.166 | 1.00 | 1.02 / 1.00 | 1.09 | -8% | 18.9 | 11.1 | yes |
| reord-anneal:8 | 0.645 | 0.693 | 1.07 | 1.03 / 1.08 | 1.08 | -1% | 19.1 | 11.2 | yes |
| reord-genetic:8 | 0.495 | 0.497 | 1.00 | 1.06 / 1.00 | 1.06 | -5% | 19.5 | 11.2 | yes |
| autodyn-sift:12 | 0.918 | 0.828 | 0.90 | 0.63 / 0.90 | 0.98 | -8% | 18.8 | 13.0 | yes |
| autodyn-symm:12 | 0.877 | 0.780 | 0.89 | 0.70 / 0.89 | 0.99 | -10% | 18.6 | 13.1 | yes |
| autodyn-group:12 | 1.285 | 1.104 | 0.86 | 0.72 / 0.86 | 1.00 | -14% | 18.8 | 13.4 | yes |
| autodyn-linear:12 | 2.379 | 2.111 | 0.89 | 0.74 / 0.89 | 1.01 | -12% | 18.9 | 13.9 | yes |
| autodyn-win3:12 | 0.267 | 0.258 | 0.97 | 0.81 / 0.97 | 0.96 | +1% | 18.8 | 15.6 | yes |
| zisop:9 | 0.415 | 0.391 | 0.94 | 0.87 / 0.94 | 0.83 | +14% | 46.6 | 26.2 | yes |
| zcover:5 | 3.386 | 3.431 | 1.01 | 0.90 / 1.01 | 0.95 | +7% | 23.4 | 13.8 | yes |
| zsetops:30 | 0.436 | 0.345 | 0.79 | 0.87 / 0.79 | 0.91 | -13% | 20.6 | 11.9 | yes |
| zreord-sift:9 | 1.376 | 1.154 | 0.84 | 0.84 / 0.87 | 0.96 | -13% | 46.6 | 26.0 | yes |
| zreord-symm:9 | 1.576 | 1.463 | 0.93 | 0.94 / 0.87 | 0.94 | -1% | 46.6 | 26.0 | yes |
| zreord-linear:9 | 1.420 | 1.160 | 0.82 | 0.92 / 0.82 | 0.95 | -14% | 46.6 | 26.0 | yes |
| dddmp-text:13 | 0.856 | 0.667 | 0.78 | 0.78 / 0.80 | 0.87 | -10% | 99.3 | 53.9 | yes |
| dddmp-bin:13 | 0.683 | 0.535 | 0.78 | 0.78 / 0.84 | 0.82 | -4% | 99.4 | 54.0 | yes |

geomean Rust/C (min of all runs): 0.92 over 52; per run: 0.81, 0.92
pass1 subset: 0.92; pass2 subset: 0.92
perf2 ratios on the same workloads: 0.94 (now 0.92), n=52

### Rust before (7f44416) vs Rust now (trans-v2), direct

The bench built at the perf2 merge (7f44416, via `git archive`) and the
current one, alternated, min of 5, pinned. The workloads are the ones
whose suite ratio moved by more than 5% against the perf2 table. The
fingerprint covers every counter, including the soft ones, plus the
checksum. It was compared on all 52 workloads: 52/52 identical.

| workload | before (s) | now (s) | now/before | fingerprint |
|---|---:|---:|---:|:---:|
| queens:11 | 14.0831 | 12.6902 | 0.90 | identical |
| queens:10:gc | 1.4813 | 1.4050 | 0.95 | identical |
| addmm:9:gc | 0.3087 | 0.3687 | 1.19 | identical |
| adder-bad:16:gc | 0.2383 | 0.3231 | 1.36 | identical |
| zisop:9 | 1.0900 | 0.8365 | 0.77 | identical |
| adder-good:128 | 0.0179 | 0.0171 | 0.96 | identical |
| adder-bad:18 | 1.8843 | 2.2696 | 1.20 | identical |
| mult-good:12:gc | 0.1522 | 0.1318 | 0.87 | identical |
| random:32:gc | 0.1442 | 0.1529 | 1.06 | identical |
| zcover:5 | 7.5607 | 8.3450 | 1.10 | identical |
| sift:13 | 1.3749 | 1.0895 | 0.79 | identical |

The two binaries execute the same algorithm on the same data with the
same counters. The library code differs only in `Cudd_DumpBlif`, which
no workload calls. A spread of 0.77 to 1.36 on identical work is the
machine. On this load, a >5% regression gate cannot be checked by wall
time, only by fingerprint plus source diff, and both are clean.

## Drop-in: C programs linked against `libcudd_capi.a` vs `libcudd.a`

- **Libraries.** `cargo build -p cudd-capi --profile perf` gives
  `libcudd_capi.a` (release, fat LTO). The C side is the reference
  `/utils/trans_proj/.temp/cinstall/lib/libcudd.a`. Both programs are
  linked as in `capi/ctests/run_diff.sh` and `run_upstream.sh`:
  `cc prog.o libcudd_capi.a -lm -lpthread -ldl -lgcc_s -lc` against
  `cc prog.o libcudd.a -lm`. The object files are the same, built with
  `-O2 -g` as in the C build.
- **nanotrav needed a source patch on both sides.** It includes
  `cuddInt.h`. It reads `DdNode` fields (`f->index`, `cuddT`, `cuddE`,
  `DD_ONE`, `DD_ZERO`) and writes `DdManager` fields (`dd->siftMaxVar`,
  `nextDyn`, `countDead`, `maxGrowth`, `recomb`, `arcviolation`,
  `symmviolation`, `populationSize`, `numberXovers`). The capi
  `DdManager *` is a Rust box, so those writes corrupted it: an
  unmodified link crashed in `Cudd_Quit` with `free(0x8)`.
  `.temp/scratch-perf3/patch_nt.py` rewrites these accesses (49 lines) to the
  public `cudd.h` calls (`Cudd_NodeReadIndex`, `Cudd_T`, `Cudd_E`,
  `Cudd_ReadOne`, `Cudd_SetSiftMaxVar`, `Cudd_SetNextReordering`,
  `Cudd_TurnOffCountDead`, ...). The C binary is built from the same
  patched sources.
- **Non-CUDD libraries.** `st`, `util` and `mtr` come from the C build
  for both sides. capi exports only `Cudd_*`. `Dddmp_cuddBddStore` and
  `Dddmp_cuddBddLoad` are stubs, because the standard examples do not use
  `-store` or `-load`.
- **Cases.** The 13 examples of `nanotrav/test_ntrv.test` with their
  standard options (`.on`). Eight of them reorder; their `.off` variant
  drops `-autodyn`, `-automethod m` and `-reordering m`. `mult32a.off`
  is left out, because a 32-bit multiplier without reordering does not
  finish. `testextra 2` is linked as in `run_upstream.sh`. `testcudd` was
  not practical: it reads manager and node internals in 23 places.
- **Measurement.** `.temp/scratch-perf3/run_nt.py`: C and Rust
  alternated, `taskset`, 2 passes x 7 runs, min wall time (including
  process start-up, which is about 5 ms). Peak RSS is `/usr/bin/time %M`.
  `rcn25` was run 2 x (1 pass), because it takes about 1 minute.
- **Output check.** "identical" means C and Rust print the same output
  after the upstream `sed` filter (times, line 2, the parameter block)
  plus removal of `0x...` addresses. "golden ok" means both also match
  `nanotrav/<name>.out`.

| case | C (s) | Rust capi (s) | capi/C | per-run capi/C | C peak RSS (MiB) | capi peak RSS (MiB) | output |
|---|---:|---:|---:|---|---:|---:|:---:|
| C17.on | 0.0141 | 0.0181 | 1.28 | 0.94 / 18.14 | 5.6 | 5.3 | identical, golden ok |
| C880.on | 0.2302 | 0.2307 | 1.00 | 1.00 / 1.39 | 5.9 | 6.6 | identical, golden ok |
| s27.on | 0.0248 | 0.0227 | 0.92 | 0.91 / 1.46 | 5.8 | 5.3 | identical, golden ok |
| s27b.on | 0.0196 | 0.0191 | 0.97 | 0.98 / 1.62 | 5.8 | 5.3 | identical, golden ok |
| s27c.on | 0.0098 | 0.0160 | 1.63 | 1.64 / 1.11 | 5.6 | 5.3 | identical, golden ok |
| mult32a.on | 0.2611 | 0.2087 | 0.80 | 0.80 / 1.33 | 5.9 | 6.4 | identical, golden ok |
| s382.on | 0.8148 | 0.6354 | 0.78 | 0.92 / 0.78 | 13.5 | 10.6 | identical, golden ok |
| s641.on | 0.2747 | 0.3579 | 1.30 | 0.72 / 1.30 | 6.7 | 7.0 | identical, golden ok |
| closest.on | 0.1619 | 0.1550 | 0.96 | 1.49 / 0.81 | 5.6 | 5.5 | identical, golden ok |
| adj49.on | 0.1760 | 0.1620 | 0.92 | 0.68 / 1.19 | 6.4 | 5.9 | identical, golden ok |
| ham01.on | 0.1380 | 0.1361 | 0.99 | 1.01 / 0.99 | 5.6 | 5.2 | identical, golden ok |
| miniFirst.on | 0.1630 | 0.1108 | 0.68 | 0.68 / 0.80 | 5.6 | 5.3 | identical, golden ok |
| C880.off | 0.0698 | 0.0406 | 0.58 | 0.40 / 0.80 | 8.1 | 6.4 | identical |
| s27.off | 0.0185 | 0.0221 | 1.19 | 1.19 / 0.77 | 5.8 | 5.2 | identical |
| s27b.off | 0.0164 | 0.0173 | 1.05 | 1.06 / 1.29 | 5.8 | 5.2 | identical |
| s382.off | 0.9230 | 0.7868 | 0.85 | 0.84 / 1.14 | 23.4 | 14.7 | identical |
| s641.off | 0.3237 | 0.2958 | 0.91 | 0.77 / 1.00 | 15.6 | 11.1 | identical |
| closest.off | 0.1682 | 0.2100 | 1.25 | 0.73 / 1.50 | 5.6 | 5.2 | identical |
| adj49.off | 0.1118 | 0.0459 | 0.41 | 0.41 / 0.43 | 6.9 | 5.9 | identical |
| ham01.off | 0.0157 | 0.0070 | 0.45 | 0.93 / 0.45 | 5.5 | 5.0 | identical |
| testextra | 0.2343 | 0.2086 | 0.89 | 0.99 / 0.76 | 29.5 | 19.8 | identical |
| rcn25.on | 56.8146 | 51.0050 | 0.90 | 0.90 | 242.7 | 147.7 | identical, golden ok |
geomean on: 0.98 (13 cases)
geomean off: 0.78 (8 cases)
geomean other: 0.89 (1 cases)

- **With reordering (`.on`), capi/C geomean is 0.98.** With reordering
  off (`.off`) it is 0.78, and testextra is 0.89. Most of these runs take
  10 to 300 ms, and with a start-up of about 5 ms and this load, single
  ratios are not meaningful: `C17.on` had one pass at 0.94 and another
  at 18x, from one disturbed run. The long cases are steadier: `rcn25`
  0.90, `s382` 0.78 and 0.85, `mult32a` 0.80, `testextra` 0.89 (0.99 and
  0.76 in the two passes).
- **Peak RSS.** The capi binaries use less memory as soon as BDDs matter:
  `rcn25` 148 vs 243 MiB, `s382.off` 14.7 vs 23.4, `testextra` 19.8 vs
  29.5. On tiny cases both are about 5-7 MiB. `C880.on`, `mult32a.on` and
  `s641.on` are 0.4 to 0.7 MiB higher with capi, from the larger static
  binary (14 MB with debug info, against 2.7 MB).
- **Output.** For all 22 cases the C and Rust output are identical, and
  both match the 13 golden files.

## Object layer: `cudd::obj` vs the C-style API vs C

`bench/src/objw.rs` has `cudd::obj` versions of queens, adder-bad,
image (the reachability fixpoint with `and_abstract` and
`swap_variables`) and zsetops (ZDD union, intersect, diff, change and
ite). They use `Bdd`/`Zdd` values, operators (`&=`, `|`, `!`, `^`) and
no manual reference counting. The CUDD operations and their operand
order are those of the generic workloads, so the results must equal C's,
and they do. `cudd-bench run obj <w>` runs one workload;
`cudd-bench objsuite 7` runs C, Rust C-style and Rust obj, alternated.
The table below is the min over 2 passes x 7 runs (`taskset -c 17`).

| workload | C (s) | Rust C-style (s) | Rust obj (s) | C-style/C | obj/C | obj/C-style | C RSS | C-style RSS | obj RSS (MiB) | results |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|:---:|
| queens:9 | 0.1487 | 0.1181 | 0.1231 | 0.79 | 0.83 | 1.04 | 25.5 | 15.0 | 14.8 | match C |
| queens:10 | 1.3203 | 0.9130 | 1.0486 | 0.69 | 0.79 | 1.15 | 42.5 | 25.3 | 25.3 | match C |
| adder-bad:16 | 0.3459 | 0.2920 | 0.2672 | 0.84 | 0.77 | 0.92 | 48.6 | 28.6 | 28.4 | match C |
| image:60 | 0.1978 | 0.1777 | 0.1554 | 0.90 | 0.79 | 0.87 | 23.6 | 13.9 | 14.1 | match C |
| zsetops:30 | 0.4424 | 0.3845 | 0.3890 | 0.87 | 0.88 | 1.01 | 20.9 | 12.0 | 12.0 | match C |
| queens:10:gc | 0.8315 | 0.5776 | 0.5959 | 0.69 | 0.72 | 1.03 | 14.1 | 9.4 | 9.4 | match C |
| image:40:gc | 0.0369 | 0.0363 | 0.0352 | 0.98 | 0.95 | 0.97 | 5.9 | 4.7 | 4.4 | match C |
geomean: C-style/C 0.82, obj/C 0.82, obj/C-style 1.00

- obj/C-style is 0.87 to 1.15 per workload, with a geomean of **1.00**.
  Within this noise, the RAII layer adds no measurable cost. It does
  extra work: one `RefCell` borrow per operation, `Rc` clones, and an
  extra `Cudd_Ref`/`Cudd_RecursiveDeref` pair for each `!f` temporary.
  That is small next to the recursive operations.
- Peak RSS is the same as the C-style API (±0.3 MiB).
- The hard counters (dead nodes, GC timing) can differ from C on the obj
  side, because temporaries are released at the end of a statement
  rather than at the C-style call sites. Results are compared, and they
  are identical.

## Method (PERF3)

- **Builds.** `cargo build -p cudd-bench -p cudd-capi --profile perf`
  (`CARGO_BUILD_JOBS=4`). Library code is unchanged. Bench code changes:
  the `obj` side, `objsuite`, the median/min column, and `rust_stats`
  factored out of `RMgr::stats`. 0 warnings.
- **Scripts.** All in `.temp/scratch-perf3/`: `combine.py` (min over
  suite passes, perf2 column), `direct.py` (Rust before vs now, with
  fingerprints), `patch_nt.py` and `run_nt.py` (the drop-in runs),
  `comb2.py` (min over passes for the nanotrav and obj tables).
- **Suggestion.** Re-run all three tables on a quiet machine (load below
  5) before quoting single-workload numbers. The commands are in the
  sections above.

---

*The sections below are the earlier results (perf1 and perf2, 2026-12-13),
unchanged.*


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
