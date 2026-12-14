//! Bounded refinement of `cudd::st::StTable` (the library code itself, not a
//! copy) against a ghost map.
//!
//! A table with integer keys (`st_numcmp`/`st_numhash`) starts with one bin
//! and density 1, so inserts grow it 1 -> 3 -> 7 bins (`rehash`, grow factor
//! 2.0 made odd). Each step runs a nondeterministic operation with a
//! nondeterministic key in `0..NK` and checks its result against an array map
//! `[Option<u8>; NK]`. After every step `count` equals the map size, and
//! after the last step every key looks up to its map value and the generator
//! yields each map entry exactly once. Both `reorder_flag` values are covered
//! (move-to-front lookups, and the port's fix of C's stale-pointer delete).
//!
//! Status: the exhaustive tests are the evidence. With 4 keys, 5 steps
//! reach every table shape with up to 4 entries and bins 1, 3, 7. The Kani
//! harnesses do not finish within the 6 GB / 30 min limits:
//! `st_resize_then_delete` was still in symbolic execution at 30 min, and
//! `st_refines_map_small` (2 keys, 3 steps) ran out of memory in CBMC's SAT
//! encoding after about 4 min. The likely cost is Rc<dyn Fn>, the Vec slab and
//! the f64 grow factor.

#[cfg(any(kani, test))]
use cudd::st::{st_numcmp, st_numhash, StTable};

pub const NK: usize = 4;

/// One step: 0 insert, 1 lookup, 2 delete, 3 find_or_add, 4 find (and
/// overwrite through the returned reference).
#[cfg(any(kani, test))]
pub fn step<const N: usize>(t: &mut StTable<u8, u8>, m: &mut [Option<u8>; N], op: u8, k: u8, v: u8) {
    let ki = k as usize;
    match op {
        0 => {
            let r = t.insert(k, v);
            assert_eq!(r, m[ki].is_some() as i32);
            m[ki] = Some(v);
        }
        1 => {
            assert_eq!(t.lookup(&k).copied(), m[ki]);
        }
        2 => {
            let r = t.delete(&k);
            assert_eq!(r, m[ki].map(|x| (k, x)));
            m[ki] = None;
        }
        3 => {
            let (r, slot) = t.find_or_add(k);
            assert_eq!(r, m[ki].is_some() as i32);
            assert_eq!(*slot, m[ki].unwrap_or(0));
            *slot = v;
            m[ki] = Some(v);
        }
        _ => {
            let r = t.find(&k);
            assert_eq!(r.is_some(), m[ki].is_some());
            if let Some(slot) = r {
                assert_eq!(*slot, m[ki].unwrap());
                *slot = v;
                m[ki] = Some(v);
            }
        }
    }
    assert_eq!(t.count() as usize, m.iter().filter(|x| x.is_some()).count());
}

#[cfg(any(kani, test))]
pub fn check_final<const N: usize>(t: &StTable<u8, u8>, m: &[Option<u8>; N]) {
    for k in 0..N as u8 {
        assert_eq!(t.lookup(&k).copied(), m[k as usize]);
    }
    let mut seen = [false; N];
    let mut n = 0;
    for (&k, &v) in t.iter() {
        let ki = k as usize;
        assert!(ki < N && !seen[ki]);
        seen[ki] = true;
        assert_eq!(Some(v), m[ki]);
        n += 1;
    }
    assert_eq!(n, t.count());
}

#[cfg(any(kani, test))]
pub fn new_table(reorder: bool) -> StTable<u8, u8> {
    StTable::init_table_with_params(
        |a: &u8, b: &u8| st_numcmp(a, b),
        |k: &u8, m| st_numhash(k, m),
        1,
        1,
        2.0,
        reorder as i32,
    )
}

#[cfg(kani)]
mod harness {
    use super::*;

    fn run<const S: usize>() {
        let reorder: bool = kani::any();
        let mut t = new_table(reorder);
        let mut m = [None; NK];
        for _ in 0..S {
            let op: u8 = kani::any();
            let k: u8 = kani::any();
            let v: u8 = kani::any();
            kani::assume(op < 5 && (k as usize) < NK);
            step(&mut t, &mut m, op, k, v);
        }
        check_final(&t, &m);
    }

    #[kani::proof]
    #[kani::unwind(10)]
    fn st_refines_map_4_steps() {
        run::<4>();
    }

    #[kani::proof]
    #[kani::unwind(10)]
    fn st_refines_map_6_steps() {
        run::<6>();
    }

    /// Small scope: 2 keys, 3 symbolic steps (every op, key, value and both
    /// reorder flags); two inserts of distinct keys trigger rehash 1 -> 3.
    #[kani::proof]
    #[kani::unwind(6)]
    fn st_refines_map_small() {
        let reorder: bool = kani::any();
        let mut t = new_table(reorder);
        let mut m = [None; 2];
        for _ in 0..3 {
            let op: u8 = kani::any();
            let k: u8 = kani::any();
            let v: u8 = kani::any();
            kani::assume(op < 5 && k < 2);
            step(&mut t, &mut m, op, k, v);
        }
        check_final(&t, &m);
    }

    /// Four inserts of distinct keys, then two lookups/deletes: forces both resizes
    /// (1 -> 3 -> 7 bins) with symbolic keys, values and reorder flag.
    #[kani::proof]
    #[kani::unwind(10)]
    fn st_resize_then_delete() {
        let reorder: bool = kani::any();
        let mut t = new_table(reorder);
        let mut m = [None; NK];
        for _ in 0..NK {
            let k: u8 = kani::any();
            let v: u8 = kani::any();
            kani::assume((k as usize) < NK && m[k as usize].is_none());
            step(&mut t, &mut m, 0, k, v);
        }
        assert_eq!(t.num_bins(), 7);
        for _ in 0..2 {
            let op: u8 = kani::any();
            let k: u8 = kani::any();
            kani::assume((op == 1 || op == 2) && (k as usize) < NK);
            step(&mut t, &mut m, op, k, 0);
        }
        check_final(&t, &m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exhaustive(l: u32) {
        for reorder in [false, true] {
            for code in 0..40u64.pow(l) {
                let mut t = new_table(reorder);
                let mut m = [None; NK];
                let mut c = code;
                for _ in 0..l {
                    let s = c % 40;
                    c /= 40;
                    step(&mut t, &mut m, (s / 8) as u8, ((s / 2) % 4) as u8, (s % 2) as u8);
                }
                check_final(&t, &m);
            }
        }
    }

    /// Exhaustive over all sequences of 4 steps (5 ops x 4 keys x 2 values
    /// per step, both reorder flags): 2 * 40^4 = 5,120,000 replays. Values
    /// are opaque to the table, so two values suffice to see a wrong record.
    #[test]
    fn st_refines_map_exhaustive_len4() {
        exhaustive(4);
    }

    /// Same with 5 steps: 2 * 40^5 = 204,800,000 replays; every reachable
    /// shape with up to 4 entries (bins 1, 3, 7) and every op on it.
    #[test]
    #[ignore = "exhaustive; run with --release -- --ignored (about 2 min)"]
    fn st_refines_map_exhaustive_len5() {
        exhaustive(5);
    }

    /// Random sequences of 400 steps over 64 keys, so the table grows
    /// 1 -> 3 -> 7 -> 15 -> 31 -> 63 -> 127 bins; insert-heavy mix.
    #[test]
    fn st_refines_map_random_long() {
        let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
        for _ in 0..2_000 {
            for reorder in [false, true] {
                let mut t = new_table(reorder);
                let mut m = [None; 64];
                for _ in 0..400 {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    let r = (seed >> 33) as u32;
                    let op = [0u8, 0, 0, 1, 2, 3, 4][(r % 7) as usize];
                    step(&mut t, &mut m, op, ((r / 7) % 64) as u8, ((r / 448) % 256) as u8);
                }
                check_final(&t, &m);
            }
        }
        let mut t = new_table(false);
        let mut m = [None; 64];
        for k in 0..64u8 {
            step(&mut t, &mut m, 0, k, k);
        }
        assert_eq!(t.num_bins(), 127);
        check_final(&t, &m);
    }
}
