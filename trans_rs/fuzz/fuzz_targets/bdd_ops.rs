#![no_main]

use libfuzzer_sys::fuzz_target;
use cudd::cudd::manager::DdManager;

fuzz_target!(|data: &[u8]| {
    // Need at least 4 bytes to do anything meaningful
    if data.len() < 4 {
        return;
    }

    let mut mgr = DdManager::new();

    // Create a few variables based on input
    let num_vars = (data[0] % 8) + 1; // 1-8 variables
    let mut vars = Vec::new();
    for _ in 0..num_vars {
        if let Ok(v) = mgr.bdd_new_var() {
            vars.push(v);
        } else {
            return;
        }
    }

    // Perform random operations based on input bytes
    for chunk in data[1..].chunks(3) {
        if chunk.len() < 3 {
            break;
        }

        let op = chunk[0] % 16; // Operation selector
        let idx1 = (chunk[1] as usize) % vars.len();
        let idx2 = (chunk[2] as usize) % vars.len();

        let a = vars[idx1];
        let b = vars[idx2];

        // Try different BDD operations
        let result = match op {
            0 => mgr.bdd_and(a, b).ok(),
            1 => mgr.bdd_or(a, b).ok(),
            2 => mgr.bdd_xor(a, b).ok(),
            3 => mgr.bdd_nand(a, b).ok(),
            4 => mgr.bdd_nor(a, b).ok(),
            5 => mgr.bdd_xnor(a, b).ok(),
            6 => mgr.bdd_implies(a, b).ok(),
            7 => Some(mgr.bdd_not(a)),
            8 => mgr.bdd_ite(a, b, mgr.zero()).ok(),
            9 => mgr.bdd_ite(a, mgr.one(), b).ok(),
            10 => mgr.bdd_cofactor(a, b).ok(),
            11 => mgr.bdd_restrict(a, b).ok(),
            12 => mgr.bdd_constrain(a, b).ok(),
            13 => {
                // Test quantification
                let cube = mgr.bdd_and(a, b).ok()?;
                mgr.bdd_exist(cube, b).ok()
            }
            14 => {
                // Test path counting
                let _ = mgr.bdd_path_count(a);
                Some(a)
            }
            15 => {
                // Test DAG size
                let _ = mgr.bdd_dag_size(a);
                Some(a)
            }
            _ => None,
        };

        // Add result to vars if successful and not already there
        if let Some(r) = result {
            if !vars.contains(&r) && vars.len() < 20 {
                vars.push(r);
            }
        }
    }
});
