//! V-stress driver.
//!
//! ```text
//! stress lockstep <seed> <steps> <max_live> [verbose]   core runner under a node limit, DebugCheck every step
//! ```

use difftest::stress::cfg::{with_cfg, StressCfg};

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
            println!("C {:?}\nR {:?}", rep.finals_c, rep.finals_r);
        }
        _ => eprintln!("usage: see the module docs"),
    }
}
