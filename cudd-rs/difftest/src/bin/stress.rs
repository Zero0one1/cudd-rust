//! V-stress driver (triage and large problems).
//!
//! ```text
//! stress terminate-trace <workload> <k> [from] [spacers]
//!     both sides of one Terminate(k) limit run (as in tests/stress_limits.rs):
//!     operation traces (with cache look-ups/hits) from `from` on, then C again
//!     after [spacers] other live managers (C-vs-C)
//! stress lockstep <seed> <steps> <max_live> [verbose]
//!     core runner under a node limit, DebugCheck every step
//! stress runner <core|g1a|g1b|g5|g3|g1a-add> <method> <seed> <steps> <next> <storm|0> [verbose] [check_every]
//!     one lockstep runner with automatic reordering (as in tests/stress_autodyn.rs);
//!     env STRESS_SKIP=op,op (skip operations), STRESS_VETO=<gc every>:<reordering every>
//! stress large <c|rust> <workload> <method|none> [next]
//!     one side of a large problem in this process: time, peak RSS, results, counters
//! stress large-cmp <workload> <method|none> [next]
//!     both sides in child processes; one Markdown table row (C vs Rust)
//! ```

use difftest::stress::cfg::{with_cfg, Report, StressCfg};
use difftest::stress::work::method;

fn print_report(rep: &Report) {
    println!("managers C {} Rust {}", rep.managers_c, rep.managers_r);
    println!("hook log entries C {} Rust {} equal {}", rep.log_c.len(), rep.log_r.len(), rep.log_c == rep.log_r);
    if let Some(i) = rep.log_c.iter().zip(&rep.log_r).position(|(a, b)| a != b) {
        for k in i.saturating_sub(3)..(i + 2).min(rep.log_c.len()) {
            println!("  log {}: C {:?}\n          R {:?}", k, rep.log_c.get(k), rep.log_r.get(k));
        }
    } else if rep.log_c.len() != rep.log_r.len() {
        let n = rep.log_c.len().min(rep.log_r.len());
        for k in n.saturating_sub(2)..n + 3 {
            println!("  log {}: C {:?}\n          R {:?}", k, rep.log_c.get(k), rep.log_r.get(k));
        }
    }
    println!("finals C {:?}\nfinals R {:?}", rep.finals_c, rep.finals_r);
}

/// Peak resident set size of this process (`VmHWM`), in MB.
fn hwm_mb() -> f64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status
        .lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<f64>().ok())
        .map_or(0.0, |kb| kb / 1024.0)
}

/// Runs a large workload on one side (default table sizes, 4 GB budget or
/// `STRESS_LARGE_MAXMEM_MB`,
/// optional automatic reordering from `next` live nodes on) and describes
/// it in one line of `key=value` fields: wall time of the workload (manager
/// creation to the last result), peak RSS of the process, results
/// (`DagSize:minterms` per output, hashed), counters (keys, dead, GCs,
/// reorderings, peak live nodes, order; hashed) and the main values.
fn large_line<D: difftest::stress::dd::Dd>(w: &str, m: Option<cudd::CuddReorderingType>, next: u32) -> String {
    use std::hash::{Hash, Hasher};
    let hash = |v: &dyn std::fmt::Debug| {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        format!("{:?}", v).hash(&mut h);
        format!("{:016x}", h.finish())
    };
    let t0 = std::time::Instant::now();
    // STRESS_LARGE_MAXMEM_MB: a smaller memory budget makes the unique
    // table stop growing earlier (looseUpTo), so garbage collections run.
    let maxmem = std::env::var("STRESS_LARGE_MAXMEM_MB").ok().and_then(|v| v.parse::<usize>().ok()).map_or(4 << 30, |mb| mb << 20);
    let dd = D::init(0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, maxmem);
    let mut vm = difftest::stress::work::Vm::new(dd);
    if let Some(m) = m {
        vm.dd.autodyn(m, next);
    }
    let (ids, n) = match difftest::stress::work::run_named(&mut vm, w) {
        Ok(x) => x,
        Err(e) => return format!("side={} failed={:?}", D::NAME, e),
    };
    let summary = vm.summary(&ids, n);
    let ms = t0.elapsed().as_millis();
    let c = vm.dd.counters();
    let snap = vm.dd.snap();
    let nodes = vm.dd.node_count();
    let line = format!(
        "side={} vars={} ms={} hwm_mb={:.0} results={} counters={} outputs={} first={} live={} peak={} gcs={} reorderings={}",
        D::NAME,
        n,
        ms,
        hwm_mb(),
        hash(&summary),
        hash(&(c.keys, c.dead, c.garbage_collections, c.peak_node_count, &c.perm, snap.reorderings)),
        summary.len(),
        summary.iter().max_by_key(|s| s.split(':').next().and_then(|d| d.parse::<i64>().ok()).unwrap_or(0)).cloned().unwrap_or_default(),
        nodes,
        c.peak_node_count,
        c.garbage_collections,
        snap.reorderings
    );
    vm.release_all();
    line
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |i: usize| args.get(i).cloned().unwrap_or_default();
    match arg(1).as_str() {
        "terminate-trace" => {
            // Both sides of one termination-callback limit run; prints the
            // operation traces with the cache statistics from `from` on.
            use difftest::stress::dd::{CDd, RDd};
            use difftest::stress::regimes::{limit_run, Limit, LimitSpec};
            let k: u64 = arg(3).parse().unwrap();
            let from: usize = arg(4).parse().unwrap_or(0);
            let spec = LimitSpec::new(&arg(2), Limit::Terminate(k));
            let c = limit_run::<CDd>(&spec);
            let r = limit_run::<RDd>(&spec);
            for i in from..c.trace.len().max(r.trace.len()) {
                println!("C {:?} {:?}\nR {:?} {:?}", c.trace.get(i), c.cache.get(i), r.trace.get(i), r.cache.get(i));
            }
            println!("computed tables diverged: {:?}", difftest::stress::regimes::cache_divergence(&c, &r));
            println!("fail C {:?} R {:?}", c.fail, r.fail);
            // C again with a live manager in between (other node addresses).
            let spacers: Vec<CDd> = (0..arg(5).parse::<usize>().unwrap_or(1))
                .map(|i| <CDd as difftest::stress::dd::Dd>::init(3 + i as u32, 256, 1 << 12, 1 << 26))
                .collect();
            let c2 = limit_run::<CDd>(&spec);
            drop(spacers);
            let first = c.trace.iter().zip(&c2.trace).position(|(a, b)| a != b);
            println!("C vs C: fail {:?} / {:?}, first trace difference at {:?}", c.fail, c2.fail, first);
            if let Some(i) = first {
                println!("  C1 {}\n  C2 {}", c.trace[i], c2.trace[i]);
            }
        }
        "lockstep" => {
            let seed: u64 = arg(2).parse().unwrap();
            let steps: usize = arg(3).parse().unwrap();
            let lim: u32 = arg(4).parse().unwrap();
            let mut cfg = difftest::RunConfig::new(seed, steps);
            cfg.max_vars = 14;
            cfg.check_every = 1;
            cfg.verbose = arg(5) == "verbose";
            let sc = StressCfg { max_live: Some(lim), final_checks: true, ..Default::default() };
            let (res, rep) = with_cfg(sc, || difftest::run(&cfg));
            println!("{:?}", res.map(|s| s.steps));
            print_report(&rep);
        }
        "runner" => {
            let which = arg(2);
            let m = method(&arg(3));
            let seed: u64 = arg(4).parse().unwrap();
            let steps: usize = arg(5).parse().unwrap();
            let next: u32 = arg(6).parse().unwrap();
            let storm: u32 = arg(7).parse().unwrap();
            let verbose = arg(8) == "verbose";
            let check_every: usize = arg(9).parse().unwrap_or(100);
            let skip: Vec<String> =
                std::env::var("STRESS_SKIP").unwrap_or_default().split(',').filter(|x| !x.is_empty()).map(String::from).collect();
            let sc = StressCfg {
                autodyn: Some((m, next)),
                storm: (storm > 0).then_some(storm),
                hooks: true,
                skip_tree_ops: true,
                final_checks: true,
                skip_ops: skip,
                ..Default::default()
            };
            // STRESS_VETO=<gc every>:<reordering every>.
            let mut sc = sc;
            if let Ok(v) = std::env::var("STRESS_VETO") {
                let mut it = v.split(':').map(|x| x.parse::<u32>().unwrap_or(0));
                sc.veto_gc_every = it.next().unwrap_or(0);
                sc.veto_reorder_every = it.next().unwrap_or(0);
            }
            let mut cfg = difftest::RunConfig::new(seed, steps);
            cfg.max_vars = 12;
            cfg.verbose = verbose;
            cfg.check_every = check_every;
            let (res, rep) = with_cfg(sc, || -> Result<(), String> {
                match which.as_str() {
                    "core" => difftest::run(&cfg).map(|_| ()).map_err(|e| e.to_string()),
                    "g1a" => difftest::ops_g1a::run_g1a_stats(&cfg, 40).map(|_| ()).map_err(|e| e.to_string()),
                    "g1b" => difftest::ops_g1b::run_g1b(&cfg, 40).map(|_| ()).map_err(|e| e.to_string()),
                    "g5" => difftest::ops_g5::run_g5(&cfg, 40).map(|_| ()).map_err(|e| e.to_string()),
                    "g3" => {
                        let g3 = difftest::ops_g3::G3Config {
                            seed,
                            steps,
                            nvars: 6 + (seed % 3) as usize,
                            check_every,
                            verbose,
                            exact: true,
                        };
                        difftest::ops_g3::run_g3(&g3).map(|_| ()).map_err(|e| e.to_string())
                    }
                    "g1a-add" => {
                        let mut add = difftest::ops_g1a::AddConfig::new(seed, steps);
                        add.exact = true;
                        add.verbose = verbose;
                        add.check_every = check_every;
                        difftest::ops_g1a::run_g1a_add(&add).map(|_| ()).map_err(|e| e.to_string())
                    }
                    _ => panic!("unknown runner"),
                }
            });
            println!("{:?}", res);
            print_report(&rep);
        }
        "zeroref-after" => {
            // stress zeroref-after <workload> <method>: CheckZeroRef after
            // releasing everything, before and after Cudd_ReduceHeap.
            fn go<D: difftest::stress::dd::Dd>(w: &str, m: cudd::CuddReorderingType) {
                let dd = D::init(0, 256, 1 << 16, 1 << 30);
                let mut vm = difftest::stress::work::Vm::new(dd);
                let (ids, _) = difftest::stress::work::run_named(&mut vm, w).unwrap();
                let before_release = vm.dd.check_zero_ref();
                let r = vm.dd.reduce_heap(m);
                let held = vm.dd.check_zero_ref();
                let _ = ids;
                vm.release_all();
                let after = vm.dd.check_zero_ref();
                println!("{}: held {} -> after reorder {} ; released {} (reduce_heap {})", D::NAME, before_release, held, after, r);
            }
            go::<difftest::stress::dd::CDd>(&arg(2), method(&arg(3)));
            go::<difftest::stress::dd::RDd>(&arg(2), method(&arg(3)));
        }
        "autodyn-zeroref" => {
            // stress autodyn-zeroref <workload> <method> <next> <storm>
            fn go<D: difftest::stress::dd::Dd>(w: &str, m: cudd::CuddReorderingType, next: u32, storm: u32) {
                let dd = D::init(0, 256, 1 << 18, 1 << 30);
                let mut vm = difftest::stress::work::Vm::new(dd);
                vm.dd.autodyn(m, next);
                vm.storm = (storm > 0).then_some(storm);
                for round in 0..3 {
                    let (ids, n) = difftest::stress::work::run_named(&mut vm, w).unwrap();
                    let s = vm.summary(&ids, n);
                    vm.release_all();
                    let z = vm.dd.check_zero_ref();
                    let (dc, text) = vm.dd.debug_check_text();
                    println!("{} round {}: zero_ref {} debug {} {:?} reorderings {} {:?}", D::NAME, round, z, dc, text, vm.dd.snap().reorderings, &s[..s.len().min(3)]);
                }
            }
            let (next, storm) = (arg(4).parse().unwrap(), arg(5).parse().unwrap());
            go::<difftest::stress::dd::CDd>(&arg(2), method(&arg(3)), next, storm);
            go::<difftest::stress::dd::RDd>(&arg(2), method(&arg(3)), next, storm);
        }
        "nonsim-rust" => {
            // stress nonsim-rust <seed> <calls> <next>: Rust only,
            // Cudd_addNonSimCompose with automatic reordering, results
            // checked pointwise.
            let seed: u64 = arg(2).parse().unwrap();
            let calls: usize = arg(3).parse().unwrap();
            let next: u32 = arg(4).parse().unwrap();
            let o = difftest::stress::regimes::nonsim_compose_rust(seed, calls, next);
            println!("{:?}", o);
        }
        "large" => {
            // stress large <c|rust> <workload> <method|none> [next]: one
            // side in this process; prints one line (see `large_line`).
            let m = (arg(4) != "none" && !arg(4).is_empty()).then(|| method(&arg(4)));
            let next: u32 = arg(5).parse().unwrap_or(4000);
            let line = match arg(2).as_str() {
                "c" => large_line::<difftest::stress::dd::CDd>(&arg(3), m, next),
                _ => large_line::<difftest::stress::dd::RDd>(&arg(3), m, next),
            };
            println!("{}", line);
        }
        "large-cmp" => {
            // stress large-cmp <workload> <method|none> [next]: runs `large`
            // for C and for Rust in two child processes (inheriting the
            // ulimit), compares results and counters, prints a table row.
            let exe = std::env::current_exe().unwrap();
            let run = |side: &str| {
                let out = std::process::Command::new(&exe).args(["large", side, &arg(2), &arg(3), &arg(4)]).output().unwrap();
                let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !out.status.success() || text.is_empty() {
                    format!("FAILED {:?} {}", out.status, String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or(""))
                } else {
                    text
                }
            };
            let (c, r) = (run("c"), run("rust"));
            let field = |l: &str, k: &str| l.split(' ').find_map(|t| t.strip_prefix(k)).unwrap_or("?").to_string();
            let results = field(&c, "results=") == field(&r, "results=") && field(&c, "results=") != "?";
            let counters = field(&c, "counters=") == field(&r, "counters=");
            println!(
                "| {} | {} | {} | {} | {} | {} ms | {} ms | {} MB | {} MB | {} | {} |",
                arg(2),
                if arg(3).is_empty() { "none".to_string() } else { arg(3) },
                field(&r, "vars="),
                field(&r, "peak="),
                field(&r, "reorderings="),
                field(&c, "ms="),
                field(&r, "ms="),
                field(&c, "hwm_mb="),
                field(&r, "hwm_mb="),
                if results { "equal" } else { "DIFFER" },
                if counters { "equal" } else { "differ" },
            );
            if !results || !counters || std::env::var_os("STRESS_LARGE_VERBOSE").is_some() {
                eprintln!("C:    {}\nRust: {}", c, r);
            }
        }
        _ => eprintln!("usage: see the module docs"),
    }
}

