//! V-panic: seeded fuzzer of the BLIF reader (`Bnet_ReadNetwork`) and the
//! BDD construction (`Bnet_BuildNodeBDD`) on mutated networks.
//!
//! Mutations of two small networks of the C distribution (C17, s27):
//! names replaced by other or undefined names, lines deleted, duplicated or
//! swapped, keywords inserted, the file truncated. The contract: reading
//! never panics (C reports the error and returns `NULL`); building the BDDs
//! of a network that was read never panics either. Mutants that create a
//! combinational cycle are skipped before building: C recurses without end
//! on them (stack overflow), as does the port.
//!
//! `CUDD_FUZZ_SEEDS` mutants per sample (default 300), `CUDD_DIFFTEST_SALT`
//! for fresh mutants.

use std::panic::{catch_unwind, AssertUnwindSafe};

use cudd::DdManager;

use crate::bnet::*;

const C17: &str = ".model C17.iscas
.inputs 1GAT(0) 2GAT(1) 3GAT(2) 6GAT(3) 7GAT(4)
.outputs 22GAT(10) 23GAT(9)
.names 3GAT(2) 6GAT(3) 11GAT(5)
11 0
.names 1GAT(0) 3GAT(2) 10GAT(6)
11 0
.names 11GAT(5) 7GAT(4) 19GAT(7)
11 0
.names 2GAT(1) 11GAT(5) 16GAT(8)
11 0
.names 16GAT(8) 19GAT(7) 23GAT(9)
11 0
.names 10GAT(6) 16GAT(8) 22GAT(10)
11 0
.end
";

const S27: &str = ".model s27.bench
.inputs G0 G1 G2 G3
.outputs G17
.latch     G10 G5  0
.latch     G11 G6  0
.latch     G13 G7  0
.names G11 G17
0 1
.names G14 G11 G10
00 1
.names G5 G9 G11
00 1
.names G2 G12 G13
00 1
.names G0 G14
0 1
.names G14 G6 G8
11 1
.names G1 G7 G12
00 1
.names G12 G8 G15
1- 1
-1 1
.names G3 G8 G16
1- 1
-1 1
.names G16 G15 G9
0- 1
-0 1
.end
";

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x % n as u64) as usize
    }
}

const TOKENS: &[&str] = &[
    ".inputs X", ".outputs Y", ".names", ".names A", ".latch", ".latch A", ".end", ".model m", "11 1", "1", "-", "0 0 0",
    ".exdc", ".wire_load_slope 0", ".names G0 G0", "\\",
];

fn mutate(rng: &mut Rng, src: &str) -> String {
    let mut lines: Vec<String> = src.lines().map(String::from).collect();
    let names: Vec<String> = src.split_whitespace().filter(|w| !w.starts_with('.')).map(String::from).collect();
    for _ in 0..1 + rng.below(3) {
        if lines.is_empty() {
            break;
        }
        let i = rng.below(lines.len());
        match rng.below(7) {
            0 | 1 => {
                // A word becomes another name of the file or a fresh one.
                let mut w: Vec<String> = lines[i].split_whitespace().map(String::from).collect();
                if w.is_empty() {
                    continue;
                }
                let k = rng.below(w.len());
                w[k] = if rng.below(3) == 0 { String::from("ZZ") } else { names[rng.below(names.len())].clone() };
                lines[i] = w.join(" ");
            }
            2 => {
                lines.remove(i);
            }
            3 => {
                let l = lines[i].clone();
                let j = rng.below(lines.len() + 1);
                lines.insert(j, l);
            }
            4 => {
                let j = rng.below(lines.len());
                lines.swap(i, j);
            }
            5 => {
                lines.insert(i, TOKENS[rng.below(TOKENS.len())].to_string());
            }
            _ => {
                lines.truncate(i);
            }
        }
    }
    lines.join("\n") + "\n"
}

/// Whether the fanins of the network form a cycle (DFS over the fanin
/// names; latch outputs and primary inputs end the search).
fn has_cycle(net: &BnetNetwork) -> bool {
    let n = net.nodes.len();
    let index: std::collections::HashMap<&str, usize> = net.nodes.iter().enumerate().map(|(i, nd)| (nd.name.as_str(), i)).collect();
    // 0 = new, 1 = on the stack, 2 = done
    let mut state = vec![0u8; n];
    fn visit(i: usize, net: &BnetNetwork, index: &std::collections::HashMap<&str, usize>, state: &mut [u8]) -> bool {
        if state[i] == 1 {
            return true;
        }
        if state[i] == 2 {
            return false;
        }
        state[i] = 1;
        let nd = &net.nodes[i];
        if nd.type_ != BNET_INPUT_NODE && nd.type_ != BNET_PRESENT_STATE_NODE {
            for f in &nd.inputs {
                if let Some(&j) = index.get(f.as_str()) {
                    if visit(j, net, index, state) {
                        return true;
                    }
                }
            }
        }
        state[i] = 2;
        false
    }
    (0..n).any(|i| visit(i, net, &index, &mut state))
}

#[test]
fn fuzz_blif_reader() {
    let seeds: usize = std::env::var("CUDD_FUZZ_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(300);
    let salt: u64 = std::env::var("CUDD_DIFFTEST_SALT").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut failures = Vec::new();
    let (mut read, mut built, mut cyclic) = (0, 0, 0);
    for (si, src) in [C17, S27].iter().enumerate() {
        for k in 0..seeds {
            let seed = ((si as u64) << 32 | k as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ salt.wrapping_mul(0x2545_f491_4f6c_dd1d) | 1;
            let mut rng = Rng(seed);
            let text = mutate(&mut rng, src);
            let r = catch_unwind(AssertUnwindSafe(|| {
                let mut rd = text.as_bytes();
                let net = bnet_read_network(&mut rd, 0);
                let Some(mut net) = net else { return (false, false, false) };
                if has_cycle(&net) {
                    return (true, false, true);
                }
                let mut dd = DdManager::init(0, 0, 256, 1024, 0).unwrap();
                for i in 0..net.nodes.len() {
                    let _ = bnet_build_node_bdd(&mut dd, &mut net, i, BNET_GLOBAL_DD, 1);
                }
                (true, true, false)
            }));
            match r {
                Ok((r, b, c)) => {
                    read += r as usize;
                    built += b as usize;
                    cyclic += c as usize;
                }
                Err(e) => {
                    let msg = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                    failures.push(format!("sample {si} mutant {k}: {msg}\n{text}"));
                }
            }
        }
    }
    assert!(read > 0 && built > 0, "no mutant was read ({read}) or built ({built}); {cyclic} cyclic");
    assert!(failures.is_empty(), "{} mutants panicked:\n{}", failures.len(), failures.join("\n---\n"));
}
