//! Matrices as ADDs: matrix multiplication and all-pairs shortest paths.
//!
//! A `4 x 4` matrix `M` is an ADD over two row bits and two column bits:
//! `M(r, c)` is the value of the ADD at the assignment that encodes `r` and
//! `c`. With row variables `x`, column variables `y` and a third set `z`:
//!
//! * `A(x, z).matrix_multiply(B(z, y), z)` is the ordinary product (sum of
//!   products over `z`, `Cudd_addMatrixMultiply`);
//! * `D(x, z).triangle(D(z, y), z)` is the min-plus product (minimum of sums
//!   over `z`, `Cudd_addTriangle`). Repeating it until nothing changes gives
//!   the shortest distance between all pairs of nodes of a graph.
//!
//! Both results are checked entry by entry against plain Rust code.
//!
//! ```text
//! cargo run --example add_matrix
//! ```

use cudd::obj::{Add, Cudd};

const N: usize = 4; // matrix dimension
const BITS: usize = 2; // log2(N)

/// Builds the ADD of `m` with rows on `rows` and columns on `cols`; the
/// entries equal to `skip` are left at `background`.
fn matrix(mgr: &Cudd, rows: &[Add], cols: &[Add], m: &[[f64; N]; N], skip: f64, background: Add) -> Result<Add, cudd::obj::CuddError> {
    let vars: Vec<Add> = rows.iter().chain(cols).cloned().collect();
    let mut acc = background;
    for (r, row) in m.iter().enumerate() {
        for (c, &v) in row.iter().enumerate() {
            if v == skip {
                continue;
            }
            // The 0/1 ADD that is 1 exactly at (r, c).
            let phase: Vec<i32> = (0..BITS).map(|i| ((r >> i) & 1) as i32).chain((0..BITS).map(|i| ((c >> i) & 1) as i32)).collect();
            let point = mgr.add_compute_cube(&vars, Some(&phase))?;
            acc = point.ite(&mgr.constant(v)?, &acc)?;
        }
    }
    Ok(acc)
}

/// Reads entry (r, c) of a matrix ADD with rows on `rows` and columns on `cols`.
fn entry(mgr: &Cudd, f: &Add, rows: &[Add], cols: &[Add], r: usize, c: usize) -> f64 {
    let mut inputs = vec![0; mgr.read_size() as usize];
    for i in 0..BITS {
        inputs[rows[i].node_read_index() as usize] = ((r >> i) & 1) as i32;
        inputs[cols[i].node_read_index() as usize] = ((c >> i) & 1) as i32;
    }
    f.eval(&inputs).expect("one input per variable").value().expect("eval gives a constant")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mgr = Cudd::new();
    // Interleave the bits: x0 y0 z0 x1 y1 z1.
    let (mut x, mut y, mut z) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..BITS {
        x.push(mgr.add_new_var()?);
        y.push(mgr.add_new_var()?);
        z.push(mgr.add_new_var()?);
    }

    // ---- Matrix multiplication -------------------------------------------
    let a = [[1.0, 2.0, 0.0, -1.0], [0.0, 3.0, 1.0, 0.0], [4.0, 0.0, 0.0, 2.0], [1.0, 1.0, 1.0, 1.0]];
    let b = [[2.0, 0.0, 1.0, 0.0], [1.0, 1.0, 0.0, 0.0], [0.0, 5.0, 0.0, 1.0], [3.0, 0.0, 2.0, 1.0]];
    let a_xz = matrix(&mgr, &x, &z, &a, 0.0, mgr.add_zero())?;
    let b_zy = matrix(&mgr, &z, &y, &b, 0.0, mgr.add_zero())?;
    let c_xy = a_xz.matrix_multiply(&b_zy, &z)?;
    println!("C = A * B ({} nodes):", c_xy.node_count());
    for r in 0..N {
        let row: Vec<f64> = (0..N).map(|c| entry(&mgr, &c_xy, &x, &y, r, c)).collect();
        println!("  {:?}", row);
        for (c, &v) in row.iter().enumerate() {
            let expected: f64 = (0..N).map(|k| a[r][k] * b[k][c]).sum();
            assert_eq!(v, expected, "C[{}][{}]", r, c);
        }
    }

    // ---- All-pairs shortest paths ------------------------------------------
    // Edge weights of a directed graph; INF = no edge. Distance to self is 0.
    const INF: f64 = f64::INFINITY;
    let w = [[0.0, 4.0, INF, 9.0], [INF, 0.0, 2.0, INF], [1.0, INF, 0.0, 3.0], [INF, INF, 1.0, 0.0]];
    let mut d_xy = matrix(&mgr, &x, &y, &w, INF, mgr.plus_infinity())?;
    let mut rounds = 0;
    loop {
        // D(x, z) and D(z, y) are D(x, y) with variables renamed.
        let d_xz = d_xy.swap_variables(&y, &z)?;
        let d_zy = d_xy.swap_variables(&x, &z)?;
        let next = d_xz.triangle(&d_zy, &z)?;
        rounds += 1;
        if next == d_xy {
            break;
        }
        d_xy = next;
    }
    println!("shortest distances ({} min-plus products, {} nodes):", rounds, d_xy.node_count());

    // Floyd-Warshall for comparison.
    let mut fw = w;
    for k in 0..N {
        for i in 0..N {
            for j in 0..N {
                fw[i][j] = fw[i][j].min(fw[i][k] + fw[k][j]);
            }
        }
    }
    for r in 0..N {
        let row: Vec<f64> = (0..N).map(|c| entry(&mgr, &d_xy, &x, &y, r, c)).collect();
        println!("  {:?}", row);
        assert_eq!(row, fw[r].to_vec(), "row {}", r);
    }
    Ok(())
}
