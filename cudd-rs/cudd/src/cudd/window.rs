//! Window permutation reordering (port of `cuddWindow.c`).
//!
//! A window of 2, 3 or 4 adjacent variables slides from `low` to `high`; at
//! each position all the permutations of the window are tried and the best
//! one is kept. The convergent variants repeat until no improvement, driven
//! by events.

use super::cudd_h::*;
use super::cudd_int::*;

/* Permutation codes of ddPermuteWindow3. */
const ABC: i32 = 1;
const BAC: i32 = 2;
const BCA: i32 = 3;
const CBA: i32 = 4;
const CAB: i32 = 5;
const ACB: i32 = 6;

/* Permutation codes of ddPermuteWindow4. */
const ABCD: i32 = 1;
const BACD: i32 = 7;
const BADC: i32 = 13;
const ABDC: i32 = 8;
const ADBC: i32 = 14;
const ADCB: i32 = 9;
const DACB: i32 = 15;
const DABC: i32 = 20;
const DBAC: i32 = 23;
const BDAC: i32 = 19;
const BDCA: i32 = 21;
const DBCA: i32 = 24;
const DCBA: i32 = 22;
const DCAB: i32 = 18;
const CDAB: i32 = 12;
const CDBA: i32 = 17;
const CBDA: i32 = 11;
const BCDA: i32 = 16;
const BCAD: i32 = 10;
const CBAD: i32 = 5;
const CABD: i32 = 3;
const CADB: i32 = 6;
const ACDB: i32 = 4;
const ACBD: i32 = 2;

/// Adjacent pairs of a window `w < x < y < z` (`W` = (w,x), `X` = (x,y),
/// `Y` = (y,z)).
#[derive(Clone, Copy)]
enum Pair {
    W,
    X,
    Y,
}

/// The fall-through `switch` of `ddPermuteWindow3` that takes the shortest
/// route from ACB to the best permutation: each chain lists `(case label,
/// swap performed at that label)`; execution starts at the label of `best`
/// and runs to the end of its chain (the `break`).
const ROUTE3: &[&[(i32, Option<Pair>)]] = &[
    &[(BCA, Some(Pair::X)), (CBA, Some(Pair::W)), (ABC, Some(Pair::X)), (ACB, None)],
    &[(BAC, Some(Pair::X)), (CAB, Some(Pair::W))],
];

/// The fall-through `switch` of `ddPermuteWindow4` (initial permutation
/// ACBD); same encoding as [`ROUTE3`], with `W` = (w,x), `X` = (x,y),
/// `Y` = (y,z).
const ROUTE4: &[&[(i32, Option<Pair>)]] = &[
    &[
        (DBCA, Some(Pair::Y)),
        (BDCA, Some(Pair::X)),
        (CDBA, Some(Pair::W)),
        (ADBC, Some(Pair::Y)),
        (ABDC, Some(Pair::X)),
        (ACDB, Some(Pair::Y)),
        (ACBD, None),
    ],
    &[(DCBA, Some(Pair::Y)), (BCDA, Some(Pair::X)), (CBDA, Some(Pair::W)), (0, Some(Pair::X)), (0, Some(Pair::Y))],
    &[
        (DBAC, Some(Pair::X)),
        (DCAB, Some(Pair::W)),
        (DACB, Some(Pair::Y)),
        (BACD, Some(Pair::X)),
        (CABD, Some(Pair::W)),
    ],
    &[(DABC, Some(Pair::Y)), (BADC, Some(Pair::X)), (CADB, Some(Pair::W)), (0, Some(Pair::Y))],
    &[(BDAC, Some(Pair::X)), (CDAB, Some(Pair::W)), (ADCB, Some(Pair::Y)), (ABCD, Some(Pair::X))],
    &[(BCAD, Some(Pair::X)), (CBAD, Some(Pair::W)), (0, Some(Pair::X))],
];

impl DdManager {
    /// Port of `cuddWindowReorder`: reorders by applying the method of the
    /// sliding window. Tries all possible permutations to the variables in
    /// a window that slides from `low` to `high`. The size of the window is
    /// determined by `submethod`. Assumes that no dead nodes are present.
    /// Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "cuddWindowReorder")]
    pub(crate) fn cudd_window_reorder(&mut self, low: i32, high: i32, submethod: CuddReorderingType) -> i32 {
        let res;
        match submethod {
            CuddReorderingType::Window2 => res = self.dd_window2(low, high),
            CuddReorderingType::Window3 => res = self.dd_window3(low, high),
            CuddReorderingType::Window4 => res = self.dd_window4(low, high),
            CuddReorderingType::Window2Conv => res = self.dd_window_conv2(low, high),
            /* C re-runs ddWindow3/ddWindow4 after the convergent variants and
             * compares the sizes only under DD_DEBUG, which the reference
             * build does not define. */
            CuddReorderingType::Window3Conv => res = self.dd_window_conv3(low, high),
            CuddReorderingType::Window4Conv => res = self.dd_window_conv4(low, high),
            _ => return 0,
        }

        res
    }

    /// Port of `ddWindow2`: reorders by applying a sliding window of width
    /// 2. Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "ddWindow2")]
    fn dd_window2(&mut self, low: i32, high: i32) -> i32 {
        debug_assert!(low >= 0 && high < self.size);

        if high - low < 1 {
            return 0;
        }

        let mut res = self.keys.wrapping_sub(self.isolated) as i32;
        for x in low..high {
            let size = res;
            res = self.cudd_swap_in_place(x, x + 1);
            if res == 0 {
                return 0;
            }
            if res >= size {
                /* no improvement: undo permutation */
                res = self.cudd_swap_in_place(x, x + 1);
                if res == 0 {
                    return 0;
                }
            }
        }

        1
    }

    /// Port of `ddWindowConv2`: sliding window of width 2 to convergence,
    /// event driven. Returns 1 in case of success; 0 otherwise.
    ///
    /// For `high - low < 1` the C source calls itself with the same
    /// arguments (infinite recursion without side effects). The reference
    /// build (gcc -O2) deletes that call and runs the body with `nwin =
    /// high - low`: for `high == low` (a one-level range, e.g. a group that
    /// extends past the existing variables) no window is tried and it
    /// returns 1; the port does the same. (That body also writes `events[0]`
    /// into a `malloc(0)` block, cuddWindow.c:258, corrupting C's heap.) For
    /// `high < low` C's
    /// `ALLOC(int, nwin)` fails (the default out-of-memory handler exits);
    /// the port returns `ddWindow2`'s answer, 0. See PROGRESS.md, deviations.
    #[doc(alias = "ddWindowConv2")]
    fn dd_window_conv2(&mut self, low: i32, high: i32) -> i32 {
        debug_assert!(low >= 0 && high < self.size);

        if high - low < 1 {
            if high == low {
                return 1;
            }
            return self.dd_window2(low, high);
        }

        let nwin = (high - low) as usize;
        let mut events = vec![1i32; nwin];

        let mut res = self.keys.wrapping_sub(self.isolated) as i32;
        loop {
            let mut newevent = false;
            for x in 0..nwin {
                if events[x] != 0 {
                    let xl = x as i32 + low;
                    let size = res;
                    res = self.cudd_swap_in_place(xl, xl + 1);
                    if res == 0 {
                        return 0;
                    }
                    if res >= size {
                        /* no improvement: undo permutation */
                        res = self.cudd_swap_in_place(xl, xl + 1);
                        if res == 0 {
                            return 0;
                        }
                    }
                    if res < size {
                        if x < nwin - 1 {
                            events[x + 1] = 1;
                        }
                        if x > 0 {
                            events[x - 1] = 1;
                        }
                        newevent = true;
                    }
                    events[x] = 0;
                }
            }
            if !newevent {
                break;
            }
        }

        1
    }

    /// Runs the tail of a fall-through `switch` (see [`ROUTE3`]).
    fn window_route(&mut self, routes: &[&[(i32, Option<Pair>)]], best: i32, w: i32) -> Option<bool> {
        let (x, y, z) = (w + 1, w + 2, w + 3);
        for chain in routes {
            if let Some(start) = chain.iter().position(|&(code, _)| code == best && code != 0) {
                for &(_, swap) in &chain[start..] {
                    let ok = match swap {
                        Some(Pair::W) => self.cudd_swap_in_place(w, x),
                        Some(Pair::X) => self.cudd_swap_in_place(x, y),
                        Some(Pair::Y) => self.cudd_swap_in_place(y, z),
                        None => 1,
                    };
                    if ok == 0 {
                        return Some(false);
                    }
                }
                return Some(true);
            }
        }
        None
    }

    /// Port of `ddPermuteWindow3`: tries all the permutations of the three
    /// variables `x`, `x+1` and `x+2` and retains the best. Returns the best
    /// permutation code (1..6) if successful; 0 otherwise.
    #[doc(alias = "ddPermuteWindow3")]
    fn dd_permute_window3(&mut self, x: i32) -> i32 {
        debug_assert!(self.dead == 0);
        debug_assert!(x + 2 < self.size);

        let mut size = self.keys.wrapping_sub(self.isolated) as i32;
        let y = x + 1;
        let z = y + 1;

        /* The permutation pattern is:
        ** (x,y)(y,z)
        ** repeated three times to get all 3! = 6 permutations.
        */
        let mut best = ABC;
        for (code, (a, b)) in [(BAC, (x, y)), (BCA, (y, z)), (CBA, (x, y)), (CAB, (y, z)), (ACB, (x, y))] {
            let size_new = self.cudd_swap_in_place(a, b);
            if size_new < size {
                if size_new == 0 {
                    return 0;
                }
                best = code;
                size = size_new;
            }
        }

        /* Now take the shortest route to the best permutation.
        ** The initial permutation is ACB.
        ** The window routes use (x,y) = W and (y,z) = X with w = x.
        */
        match self.window_route(ROUTE3, best, x) {
            Some(true) => {}
            _ => return 0,
        }

        /* C has `assert(table->keys - table->isolated == (unsigned) size)`
        ** here under DD_DEBUG. It is not an invariant: after linear sifting
        ** (or any change of the isolated projection functions) a -DDD_DEBUG
        ** build of libcudd 3.0.0 aborts on it too (V-cov: LinearConverge then
        ** Window3Conv, seed 631755711118 of cov_reorder at scale 10), while
        ** release C, which the port follows, goes on. So no assertion here. */

        best
    }

    /// Port of `ddWindow3`: sliding window of width 3. Returns 1 in case of
    /// success; 0 otherwise.
    #[doc(alias = "ddWindow3")]
    fn dd_window3(&mut self, low: i32, high: i32) -> i32 {
        debug_assert!(low >= 0 && high < self.size);

        if high - low < 2 {
            return self.dd_window2(low, high);
        }

        let mut x = low;
        while x + 1 < high {
            let res = self.dd_permute_window3(x);
            if res == 0 {
                return 0;
            }
            x += 1;
        }

        1
    }

    /// Port of `ddWindowConv3`: sliding window of width 3 to convergence,
    /// event driven. Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "ddWindowConv3")]
    fn dd_window_conv3(&mut self, low: i32, high: i32) -> i32 {
        debug_assert!(low >= 0 && high < self.size);

        if high - low < 2 {
            return self.dd_window_conv2(low, high);
        }

        let nwin = (high - low - 1) as usize;
        let mut events = vec![1i32; nwin];

        loop {
            let mut newevent = false;
            for x in 0..nwin {
                if events[x] != 0 {
                    let res = self.dd_permute_window3(x as i32 + low);
                    match res {
                        ABC => {}
                        BAC => {
                            if x < nwin - 1 {
                                events[x + 1] = 1;
                            }
                            if x > 1 {
                                events[x - 2] = 1;
                            }
                            newevent = true;
                        }
                        BCA | CBA | CAB => {
                            if x + 2 < nwin {
                                events[x + 2] = 1;
                            }
                            if x < nwin - 1 {
                                events[x + 1] = 1;
                            }
                            if x > 0 {
                                events[x - 1] = 1;
                            }
                            if x > 1 {
                                events[x - 2] = 1;
                            }
                            newevent = true;
                        }
                        ACB => {
                            if x + 2 < nwin {
                                events[x + 2] = 1;
                            }
                            if x > 0 {
                                events[x - 1] = 1;
                            }
                            newevent = true;
                        }
                        _ => return 0,
                    }
                    events[x] = 0;
                }
            }
            if !newevent {
                break;
            }
        }

        1
    }

    /// Port of `ddPermuteWindow4`: tries all the permutations of the four
    /// variables `w`, `w+1`, `w+2` and `w+3` and retains the best. Returns
    /// the best permutation code (1..24) if successful; 0 otherwise.
    #[doc(alias = "ddPermuteWindow4")]
    fn dd_permute_window4(&mut self, w: i32) -> i32 {
        debug_assert!(self.dead == 0);
        debug_assert!(w + 3 < self.size);

        let mut size = self.keys.wrapping_sub(self.isolated) as i32;
        let x = w + 1;
        let y = x + 1;
        let z = y + 1;

        /* The permutation pattern is:
         * (w,x)(y,z)(w,x)(x,y)
         * (y,z)(w,x)(y,z)(x,y)
         * repeated three times to get all 4! = 24 permutations.
         * This gives a hamiltonian circuit of Cayley's graph.
         * The codes to the permutation are assigned in topological order.
         * The permutations at lower distance from the final permutation are
         * assigned lower codes. This way we can choose, between
         * permutations that give the same size, one that requires the minimum
         * number of swaps from the final permutation of the hamiltonian circuit.
         * There is an exception to this rule: ABCD is given Code 1, to
         * avoid oscillation when convergence is sought.
         */
        let mut best = ABCD;
        /* (code, swap, whether ties with a lower code are taken) */
        let steps: [(i32, (i32, i32), bool); 23] = [
            (BACD, (w, x), false),
            (BADC, (y, z), false),
            (ABDC, (w, x), true),
            (ADBC, (x, y), false),
            (ADCB, (y, z), true),
            (DACB, (w, x), false),
            (DABC, (y, z), false),
            (DBAC, (x, y), false),
            (BDAC, (w, x), true),
            (BDCA, (y, z), true),
            (DBCA, (w, x), false),
            (DCBA, (x, y), true),
            (DCAB, (y, z), true),
            (CDAB, (w, x), true),
            (CDBA, (y, z), true),
            (CBDA, (x, y), true),
            (BCDA, (w, x), true),
            (BCAD, (y, z), true),
            (CBAD, (w, x), true),
            (CABD, (x, y), true),
            (CADB, (y, z), true),
            (ACDB, (w, x), true),
            (ACBD, (y, z), true),
        ];
        for (code, (a, b), ties) in steps {
            let size_new = self.cudd_swap_in_place(a, b);
            if size_new < size || (ties && size_new == size && code < best) {
                if size_new == 0 {
                    return 0;
                }
                best = code;
                size = size_new;
            }
        }

        /* Now take the shortest route to the best permutation.
        ** The initial permutation is ACBD.
        */
        match self.window_route(ROUTE4, best, w) {
            Some(true) => {}
            _ => return 0,
        }

        /* C's DD_DEBUG `assert(table->keys - table->isolated == (unsigned)
        ** size)` is dropped here for the same reason as in
        ** dd_permute_window3: a -DDD_DEBUG libcudd 3.0.0 aborts on it too
        ** after linear sifting (V-cov, cov_reorder
        ** bdd_window_after_linear_lockstep with Window4/Window4Conv). */

        best
    }

    /// Port of `ddWindow4`: sliding window of width 4. Returns 1 in case of
    /// success; 0 otherwise.
    #[doc(alias = "ddWindow4")]
    fn dd_window4(&mut self, low: i32, high: i32) -> i32 {
        debug_assert!(low >= 0 && high < self.size);

        if high - low < 3 {
            return self.dd_window3(low, high);
        }

        let mut w = low;
        while w + 2 < high {
            let res = self.dd_permute_window4(w);
            if res == 0 {
                return 0;
            }
            w += 1;
        }

        1
    }

    /// Port of `ddWindowConv4`: sliding window of width 4 to convergence,
    /// event driven. Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "ddWindowConv4")]
    fn dd_window_conv4(&mut self, low: i32, high: i32) -> i32 {
        debug_assert!(low >= 0 && high < self.size);

        if high - low < 3 {
            return self.dd_window_conv3(low, high);
        }

        let nwin = (high - low - 2) as usize;
        let mut events = vec![1i32; nwin];

        loop {
            let mut newevent = false;
            for x in 0..nwin {
                if events[x] != 0 {
                    let res = self.dd_permute_window4(x as i32 + low);
                    let (p3, p2, p1, m1, m2, m3) = match res {
                        ABCD => (false, false, false, false, false, false),
                        BACD => (false, false, true, false, false, true),
                        BADC => (true, false, true, true, false, true),
                        ABDC => (true, false, false, true, false, false),
                        ADBC | ADCB | ACDB => (true, true, false, true, true, false),
                        DACB | DABC | DBAC | BDAC | BDCA | DBCA | DCBA | DCAB | CDAB | CDBA | CBDA | BCDA
                        | CADB => (true, true, true, true, true, true),
                        BCAD | CBAD | CABD => (false, true, true, false, true, true),
                        ACBD => (false, true, false, false, true, false),
                        _ => return 0,
                    };
                    if res != ABCD {
                        /* Same order of updates as C (they commute). */
                        if p3 && x + 3 < nwin {
                            events[x + 3] = 1;
                        }
                        if p2 && x + 2 < nwin {
                            events[x + 2] = 1;
                        }
                        if p1 && x + 1 < nwin {
                            events[x + 1] = 1;
                        }
                        if m1 && x > 0 {
                            events[x - 1] = 1;
                        }
                        if m2 && x > 1 {
                            events[x - 2] = 1;
                        }
                        if m3 && x > 2 {
                            events[x - 3] = 1;
                        }
                        newevent = true;
                    }
                    events[x] = 0;
                }
            }
            if !newevent {
                break;
            }
        }

        1
    }
}
