//! `cudd-bench`: runs identical workloads on the C CUDD library and on the
//! Rust port and compares time, peak RSS and results.
//!
//! ```text
//! cudd-bench run <c|rust> <workload>      one run in this process; prints one line
//! cudd-bench suite [reps] [filter...]     every workload on both sides, each run
//!                                         in a fresh child process; prints a table
//!                                         (filter words: substrings, `pass1`, `pass2`)
//! cudd-bench list [filter...]             workload names
//! cudd-bench run obj <workload>           one run of the `cudd::obj` (RAII) version
//! cudd-bench objsuite [reps]              C vs Rust (C-style) vs Rust (obj) on the
//!                                         workloads that have an obj version
//! ```
//!
//! Workloads are named `kind:param[:gc]`, e.g. `queens:9`, `mult-good:11`,
//! `random:24:gc`. Build with `cargo build -p cudd-bench --profile perf`
//! (release + fat LTO + codegen-units=1).

mod ffi;
mod mgr;
mod objw;
mod workloads;

use mgr::{CMgr, Mgr, RMgr};
use std::process::Command;

/// The default suite.
const SUITE: &[&str] = &[
    "queens:8",
    "queens:9",
    "queens:10",
    "queens:11",
    "adder-good:128",
    "adder-bad:16",
    "adder-bad:18",
    "mult-good:10",
    "mult-good:11",
    "mult-good:12",
    "mult-good:13",
    "mult-bad:10",
    "mult-bad:11",
    "mult-bad:12",
    "random:20",
    "random:32",
    "image:40",
    "image:60",
    "addmm:7",
    "addmm:9",
    "sift:11",
    "sift:13",
    "queens:10:gc",
    "adder-bad:16:gc",
    "mult-good:12:gc",
    "random:32:gc",
    "image:40:gc",
    "addmm:9:gc",
];

/// Pass-2 workloads: reordering (`reord-<method>:n` on a multiplier,
/// `reordadd-<method>:n` on an adder, both in the bad order), dynamic
/// reordering during construction (`autodyn-<method>:n`), ZDDs (ISOP covers,
/// cover algebra, set operations, ZDD reordering) and dddmp store/load.
const PASS2: &[&str] = &[
    "reord-sift-conv:12",
    "reord-symm:12",
    "reordadd-symm:16",
    "reord-group:12",
    "reordadd-group:16",
    "reord-win3:12",
    "reord-win4-conv:11",
    "reord-linear:12",
    "reord-exact:6",
    "reord-anneal:8",
    "reord-genetic:8",
    "autodyn-sift:12",
    "autodyn-symm:12",
    "autodyn-group:12",
    "autodyn-linear:12",
    "autodyn-win3:12",
    "zisop:9",
    "zcover:5",
    "zsetops:30",
    "zreord-sift:9",
    "zreord-symm:9",
    "zreord-linear:9",
    "dddmp-text:13",
    "dddmp-bin:13",
];

/// Every workload: `suite` and `list` run [`SUITE`] then [`PASS2`]. The
/// filter words `pass1` and `pass2` select one of the two lists.
fn all_workloads(filter: &[String]) -> Vec<&'static str> {
    let p1 = filter.iter().any(|f| f == "pass1");
    let p2 = filter.iter().any(|f| f == "pass2");
    let rest: Vec<&String> = filter.iter().filter(|f| *f != "pass1" && *f != "pass2").collect();
    let mut v = Vec::new();
    if p1 || !p2 {
        v.extend_from_slice(SUITE);
    }
    if p2 || !p1 {
        v.extend_from_slice(PASS2);
    }
    v.retain(|name| rest.is_empty() || rest.iter().any(|f| name.contains(f.as_str())));
    v
}

/// Peak resident set size of this process in KiB (`VmHWM`).
fn peak_rss_kib() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest.trim().trim_end_matches("kB").trim().parse().unwrap_or(0);
        }
    }
    0
}

fn run_one<M: Mgr>(name: &str) {
    let (sum, st, secs) = workloads::dispatch::<M>(name);
    print_run(M::NAME, name, &sum, &st, secs);
}

fn print_run(side: &str, name: &str, sum: &str, st: &mgr::Stats, secs: f64) {
    println!(
        "side={} workload={} time={:.6} rss={} allocated={} reclaimed={} lookups={} hits={} cacheslots={} | {} | {}",
        side,
        name,
        secs,
        peak_rss_kib(),
        st.allocated,
        st.reclaimed,
        st.lookups,
        st.hits,
        st.cache_slots,
        st.hard(),
        sum
    );
}

/// One parsed `run` line.
#[derive(Clone, Debug, Default)]
struct RunResult {
    time: f64,
    rss: u64,
    allocated: f64,
    lookups: f64,
    hits: f64,
    /// Hard counters (keys, dead, slots, minDead, GCs, node counts).
    counters: String,
    /// Result checksum (DAG sizes, minterm counts).
    result: String,
}

fn parse_run(line: &str) -> RunResult {
    let mut parts = line.splitn(3, " | ");
    let head = parts.next().unwrap_or("");
    let counters = parts.next().unwrap_or("").to_string();
    let result = parts.next().unwrap_or("").to_string();
    let mut r = RunResult { counters, result, ..Default::default() };
    for kv in head.split_whitespace() {
        if let Some((k, v)) = kv.split_once('=') {
            match k {
                "time" => r.time = v.parse().unwrap_or(0.0),
                "rss" => r.rss = v.parse().unwrap_or(0),
                "allocated" => r.allocated = v.parse().unwrap_or(0.0),
                "lookups" => r.lookups = v.parse().unwrap_or(0.0),
                "hits" => r.hits = v.parse().unwrap_or(0.0),
                _ => {}
            }
        }
    }
    r
}

fn spawn_run(side: &str, name: &str) -> RunResult {
    let exe = std::env::current_exe().expect("current_exe");
    let out = Command::new(exe).args(["run", side, name]).output().expect("spawn");
    if !out.status.success() {
        panic!("{} {} failed: {}", side, name, String::from_utf8_lossy(&out.stderr));
    }
    let s = String::from_utf8_lossy(&out.stdout);
    parse_run(s.lines().last().unwrap_or(""))
}

/// Minimum over the repetitions: the machine is shared, so the fastest run
/// is the least disturbed one.
fn best(v: &[f64]) -> f64 {
    v.iter().copied().fold(f64::INFINITY, f64::min)
}

/// Median of the repetitions (the spread column: median / min).
fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s[s.len() / 2]
}

fn suite(reps: usize, filter: &[String]) {
    println!(
        "| workload | C time (s) | Rust time (s) | Rust/C | C RSS (MiB) | Rust RSS (MiB) | nodes alloc | C Mnodes/s | Rust Mnodes/s | cache hit C / Rust | match | median/min C / Rust |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|:---:|---:|");
    let mut ratios = Vec::new();
    let mut all_ok = true;
    let mut all_counters = true;
    for name in all_workloads(filter) {
        let mut ct = Vec::new();
        let mut rt = Vec::new();
        let mut c = RunResult::default();
        let mut r = RunResult::default();
        /* Alternate the sides so that machine noise hits both. */
        for _ in 0..reps {
            c = spawn_run("c", name);
            ct.push(c.time);
            r = spawn_run("rust", name);
            rt.push(r.time);
        }
        let (tc, tr) = (best(&ct), best(&rt));
        let res_ok = c.result == r.result;
        let cnt_ok = c.counters == r.counters;
        all_ok &= res_ok;
        all_counters &= cnt_ok;
        if !res_ok || !cnt_ok {
            eprintln!(
                "MISMATCH {}\n  C    {} | {}\n  Rust {} | {}",
                name, c.counters, c.result, r.counters, r.result
            );
        }
        let ratio = tr / tc;
        ratios.push(ratio);
        println!(
            "| {} | {:.3} | {:.3} | {:.2} | {:.1} | {:.1} | {:.0} | {:.2} | {:.2} | {:.1}% / {:.1}% | {} | {:.2} / {:.2} |",
            name,
            tc,
            tr,
            ratio,
            c.rss as f64 / 1024.0,
            r.rss as f64 / 1024.0,
            c.allocated,
            c.allocated / tc / 1e6,
            r.allocated / tr / 1e6,
            100.0 * c.hits / c.lookups.max(1.0),
            100.0 * r.hits / r.lookups.max(1.0),
            match (res_ok, cnt_ok) {
                (true, true) => "yes",
                (true, false) => "results (counters differ)",
                _ => "NO",
            },
            median(&ct) / tc,
            median(&rt) / tr
        );
    }
    if !ratios.is_empty() {
        let geo = (ratios.iter().map(|x| x.ln()).sum::<f64>() / ratios.len() as f64).exp();
        println!("\ngeometric mean Rust/C time ratio: {:.2} over {} workloads", geo, ratios.len());
    }
    println!("all results match: {}", if all_ok { "yes" } else { "NO" });
    println!("all hard counters match: {}", if all_counters { "yes" } else { "no" });
}

/// C vs Rust (C-style API) vs Rust (`cudd::obj`), min of `reps` runs per
/// side, the three sides alternated. The obj side must give the same results
/// as C; its counters may differ (reference timing).
fn objsuite(reps: usize) {
    println!(
        "| workload | C (s) | Rust C-style (s) | Rust obj (s) | C-style/C | obj/C | obj/C-style | obj spread | C RSS | C-style RSS | obj RSS (MiB) | results match |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|:---:|");
    let mut g = [Vec::new(), Vec::new(), Vec::new()];
    for name in objw::OBJ_SUITE {
        let mut t = [Vec::new(), Vec::new(), Vec::new()];
        let mut last = [RunResult::default(), RunResult::default(), RunResult::default()];
        for _ in 0..reps {
            for (k, side) in ["c", "rust", "obj"].iter().enumerate() {
                last[k] = spawn_run(side, name);
                t[k].push(last[k].time);
            }
        }
        let b = [best(&t[0]), best(&t[1]), best(&t[2])];
        let ok = last[0].result == last[1].result && last[0].result == last[2].result;
        if !ok {
            eprintln!(
                "MISMATCH {}\n  C    {}\n  Rust {}\n  obj  {}",
                name, last[0].result, last[1].result, last[2].result
            );
        }
        let worst = t[2].iter().copied().fold(0.0, f64::max);
        g[0].push(b[1] / b[0]);
        g[1].push(b[2] / b[0]);
        g[2].push(b[2] / b[1]);
        println!(
            "| {} | {:.4} | {:.4} | {:.4} | {:.2} | {:.2} | {:.2} | +{:.0}% | {:.1} | {:.1} | {:.1} | {} |",
            name,
            b[0],
            b[1],
            b[2],
            b[1] / b[0],
            b[2] / b[0],
            b[2] / b[1],
            100.0 * (worst / b[2] - 1.0),
            last[0].rss as f64 / 1024.0,
            last[1].rss as f64 / 1024.0,
            last[2].rss as f64 / 1024.0,
            if ok { "yes" } else { "NO" }
        );
    }
    let geo = |v: &[f64]| (v.iter().map(|x| x.ln()).sum::<f64>() / v.len().max(1) as f64).exp();
    println!(
        "\ngeomean: C-style/C {:.2}, obj/C {:.2}, obj/C-style {:.2} over {} workloads",
        geo(&g[0]),
        geo(&g[1]),
        geo(&g[2]),
        g[0].len()
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("run") => {
            let side = args.get(2).expect("side");
            let name = args.get(3).expect("workload");
            match side.as_str() {
                "c" => run_one::<CMgr>(name),
                "rust" => run_one::<RMgr>(name),
                "obj" => {
                    let (sum, st, secs) = objw::dispatch(name);
                    print_run("obj", name, &sum, &st, secs);
                }
                _ => panic!("side must be c, rust or obj"),
            }
        }
        Some("suite") => {
            let reps = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(3);
            suite(reps, &args[3.min(args.len())..]);
        }
        Some("objsuite") => {
            let reps = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(5);
            objsuite(reps);
        }
        Some("list") => {
            for s in all_workloads(&args[2.min(args.len())..]) {
                println!("{}", s);
            }
        }
        _ => {
            eprintln!("usage: cudd-bench run <c|rust> <workload> | suite [reps] [filter..] | list [filter..]");
            std::process::exit(2);
        }
    }
}
