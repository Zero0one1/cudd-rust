//! V-stress driver (triage and large problems).
//!
//! ```text
//! stress lockstep <seed> <steps> <max_live> [verbose]
//!     core runner under a node limit, DebugCheck every step
//! stress runner <core|g1a|g1b|g5|g3|g1a-add> <method> <seed> <steps> <next> <storm|0> [verbose] [check_every]
//!     one lockstep runner with automatic reordering (as in tests/stress_autodyn.rs)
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

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |i: usize| args.get(i).cloned().unwrap_or_default();
    match arg(1).as_str() {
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
        _ => eprintln!("usage: see the module docs"),
    }
}

