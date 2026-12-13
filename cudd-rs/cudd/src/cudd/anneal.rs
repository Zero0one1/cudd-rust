//! Reordering by simulated annealing (port of `cuddAnneal.c`).
//!
//! After an initial sifting pass, random exchanges and jumps of variables
//! are performed; uphill moves are accepted with probability
//! `exp(-size_change/temp)` while the temperature is lowered geometrically.
//! All random choices use `Cudd_Random`, so the sequence of moves is the same
//! as in C for the same seed.

use std::io::Write;

use super::cudd_int::*;
use super::reorder::MoveList;

/* Annealing parameters */
const BETA: f64 = 0.6;
const ALPHA: f64 = 0.90;
const EXC_PROB: f64 = 0.4;
const JUMP_UP_PROB: f64 = 0.36;
const MAXGEN_RATIO: f64 = 15.0;
const STOP_TEMP: f64 = 1.0;

/// Port of `stopping_criterion`: checks termination condition.
///
/// If the temperature is STOP_TEMP or less and the last four sizes are equal,
/// the annealing terminates. Returns 1 in case of termination; 0 otherwise.
fn stopping_criterion(c1: i32, c2: i32, c3: i32, c4: i32, temp: f64) -> i32 {
    if STOP_TEMP < temp {
        0
    } else if c1 == c2 && c1 == c3 && c1 == c4 {
        1
    } else {
        0
    }
}

impl DdManager {
    /// Port of `cuddAnnealing`: gets the variable order by simulated
    /// annealing.
    ///
    /// Initial sifting is followed by random exchanges, jumps up and jumps
    /// down chosen with a roulette wheel; the best order seen is restored at
    /// the end. Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "cuddAnnealing")]
    pub(crate) fn cudd_annealing(&mut self, lower: i32, upper: i32) -> i32 {
        let nvars = upper - lower + 1;

        let mut result = self.cudd_sifting(lower, upper);
        if result == 0 {
            return 0;
        }

        let mut size = self.keys.wrapping_sub(self.isolated) as i32;

        /* Keep track of the best order. */
        let mut best_cost = size;
        let mut best_order = vec![0i32; nvars as usize];
        self.copy_order(&mut best_order, lower, upper);

        let mut temp = BETA * size as f64;
        let mut max_gen = (MAXGEN_RATIO * nvars as f64) as i32;

        let mut c1 = size + 10;
        let mut c2 = c1 + 10;
        let mut c3 = size;
        let mut c4 = c2 + 10;
        let (mut ecount, mut ucount, mut dcount) = (0i32, 0i32, 0i32);

        while stopping_criterion(c1, c2, c3, c4, temp) == 0 {
            for _innerloop in 0..max_gen {
                /* Choose x, y  randomly. */
                let mut x = self.random() % nvars;
                let mut y;
                loop {
                    y = self.random() % nvars;
                    if x != y {
                        break;
                    }
                }
                x += lower;
                y += lower;
                if x > y {
                    std::mem::swap(&mut x, &mut y);
                }

                /* Choose move with roulette wheel. */
                let rand1 = self.random_generator();
                if rand1 < EXC_PROB {
                    result = self.dd_exchange(x, y, temp); /* exchange */
                    ecount += 1;
                } else if rand1 < EXC_PROB + JUMP_UP_PROB {
                    result = self.dd_jumping_aux(y, x, y, temp); /* jumping_up */
                    ucount += 1;
                } else {
                    result = self.dd_jumping_aux(x, x, y, temp); /* jumping_down */
                    dcount += 1;
                }

                if result == 0 {
                    return 0;
                }

                size = self.keys.wrapping_sub(self.isolated) as i32; /* keep current size */
                if size < best_cost {
                    /* update best order */
                    best_cost = size;
                    self.copy_order(&mut best_order, lower, upper);
                }
            }
            c1 = c2;
            c2 = c3;
            c3 = c4;
            c4 = size;
            let new_temp = ALPHA * temp;
            if new_temp >= 1.0 {
                max_gen = (new_temp.ln() / temp.ln() * max_gen as f64) as i32;
            }
            temp = new_temp; /* control variable */
        }
        let _ = (ecount, ucount, dcount); /* only reported under DD_STATS */

        result = self.restore_order(&best_order, lower, upper);
        if result == 0 {
            return 0;
        }
        1
    }

    /// Port of `random_generator`: random number generator in `[0, 1]`.
    fn random_generator(&mut self) -> f64 {
        self.random() as f64 / 2147483561.0
    }

    /// Port of `ddExchange`: exchanges the variables at levels `x` and `y`
    /// (`x < y`) by a sequence of swaps, then either keeps the result or
    /// moves back to the best position (see `siftBackwardProb`).
    ///
    /// Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "ddExchange")]
    fn dd_exchange(&mut self, x: i32, y: i32, temp: f64) -> i32 {
        let mut x = x;
        let mut y = y;
        let x_ref = x;
        let y_ref = y;

        let mut x_next = self.cudd_next_high(x);
        let mut y_next = self.cudd_next_low(y);
        let mut moves: MoveList = Vec::new();
        let initial_size = self.keys.wrapping_sub(self.isolated) as i32;
        let mut limit_size = initial_size;
        let mut size;

        /* Performs a swap and records it; jumps to the out-of-memory exit on
        ** failure (C: `goto ddExchangeOutOfMem`). */
        macro_rules! swap_and_record {
            ($a:expr, $b:expr) => {{
                let (a, b) = ($a, $b);
                size = self.cudd_swap_in_place(a, b);
                if size == 0 {
                    self.cudd_free_moves(moves);
                    return 0;
                }
                match self.cudd_new_move(a, b, 0, size) {
                    Some(m) => moves.push(m),
                    None => {
                        self.cudd_free_moves(moves);
                        return 0;
                    }
                }
            }};
        }

        loop {
            if x_next == y_next {
                swap_and_record!(x, x_next);
                swap_and_record!(y_next, y);
                swap_and_record!(x, x_next);

                std::mem::swap(&mut x, &mut y);
            } else if x == y_next {
                swap_and_record!(x, x_next);
                std::mem::swap(&mut x, &mut y);
            } else {
                swap_and_record!(x, x_next);
                swap_and_record!(y_next, y);
                x = x_next;
                y = y_next;
            }

            x_next = self.cudd_next_high(x);
            y_next = self.cudd_next_low(y);
            if x_next > y_ref {
                break;
            }

            if size as f64 > DD_MAX_REORDER_GROWTH * limit_size as f64 {
                break;
            } else if size < limit_size {
                limit_size = size;
            }
        }

        if y_next >= x_ref {
            swap_and_record!(y_next, y);
        }

        /* move backward and stop at best position or accept uphill move */
        let result = self.sift_backward_prob(&moves, initial_size, temp);
        self.cudd_free_moves(moves);
        if result == 0 {
            return 0;
        }
        1
    }

    /// Port of `ddJumpingAux`: moves a variable to a specified position.
    ///
    /// If `x == x_low`, it executes jumping_down. If `x == x_high`, it
    /// executes jumping_up. This function is similar to `ddSiftingAux`.
    /// Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "ddJumpingAux")]
    fn dd_jumping_aux(&mut self, x: i32, x_low: i32, x_high: i32, temp: f64) -> i32 {
        let initial_size = self.keys.wrapping_sub(self.isolated) as i32;

        debug_assert!(self.subtables[x as usize].keys > 0);

        let moves: MoveList;

        if self.cudd_next_low(x) < x_low {
            if self.cudd_next_high(x) > x_high {
                return 1;
            }
            moves = match self.dd_jumping_down(x, x_high, initial_size) {
                /* after that point x --> x_high unless early termination */
                Some(m) if !m.is_empty() => m,
                _ => return 0,
            };
            /* move backward and stop at best position or accept uphill move */
            let result = self.sift_backward_prob(&moves, initial_size, temp);
            if result == 0 {
                self.cudd_free_moves(moves);
                return 0;
            }
        } else if self.cudd_next_high(x) > x_high {
            moves = match self.dd_jumping_up(x, x_low, initial_size) {
                /* after that point x --> x_low unless early termination */
                Some(m) if !m.is_empty() => m,
                _ => return 0,
            };
            /* move backward and stop at best position or accept uphill move */
            let result = self.sift_backward_prob(&moves, initial_size, temp);
            if result == 0 {
                self.cudd_free_moves(moves);
                return 0;
            }
        } else {
            let _ = writeln!(self.err, "Unexpected condition in ddJumping");
            return 0;
        }
        self.cudd_free_moves(moves);
        1
    }

    /// Port of `ddJumpingUp`: performs sifting up of `x` to `x_low`; does
    /// not use lower bounding. Returns the set of moves in case of success
    /// (`Some`, possibly empty = C NULL); `None` if memory is full.
    #[doc(alias = "ddJumpingUp")]
    fn dd_jumping_up(&mut self, x: i32, x_low: i32, initial_size: i32) -> Option<MoveList> {
        let mut x = x;
        let mut moves: MoveList = Vec::new();
        let mut limit_size = initial_size;
        let mut y = self.cudd_next_low(x);
        while y >= x_low {
            let size = self.cudd_swap_in_place(y, x);
            if size == 0 {
                self.cudd_free_moves(moves);
                return None;
            }
            match self.cudd_new_move(y, x, 0, size) {
                Some(m) => moves.push(m),
                None => {
                    self.cudd_free_moves(moves);
                    return None;
                }
            }
            if size as f64 > self.max_growth * limit_size as f64 {
                break;
            } else if size < limit_size {
                limit_size = size;
            }
            x = y;
            y = self.cudd_next_low(x);
        }
        Some(moves)
    }

    /// Port of `ddJumpingDown`: performs sifting down of `x` to `x_high`;
    /// does not use lower bounding. Returns the set of moves in case of
    /// success (`Some`, possibly empty = C NULL); `None` if memory is full.
    #[doc(alias = "ddJumpingDown")]
    fn dd_jumping_down(&mut self, x: i32, x_high: i32, initial_size: i32) -> Option<MoveList> {
        let mut x = x;
        let mut moves: MoveList = Vec::new();
        let mut limit_size = initial_size;
        let mut y = self.cudd_next_high(x);
        while y <= x_high {
            let size = self.cudd_swap_in_place(x, y);
            if size == 0 {
                self.cudd_free_moves(moves);
                return None;
            }
            match self.cudd_new_move(x, y, 0, size) {
                Some(m) => moves.push(m),
                None => {
                    self.cudd_free_moves(moves);
                    return None;
                }
            }
            if size as f64 > self.max_growth * limit_size as f64 {
                break;
            } else if size < limit_size {
                limit_size = size;
            }
            x = y;
            y = self.cudd_next_high(x);
        }
        Some(moves)
    }

    /// Port of `siftBackwardProb`: returns the DD to the best position
    /// encountered during sifting if there was improvement.
    ///
    /// Otherwise, "tosses a coin" to decide whether to keep the current
    /// configuration or return the DD to the original one. Returns 1 in case
    /// of success; 0 otherwise.
    #[doc(alias = "siftBackwardProb")]
    fn sift_backward_prob(&mut self, moves: &MoveList, size: i32, temp: f64) -> i32 {
        let mut best_size = size;

        /* Look for best size during the last sifting */
        for m in moves.iter().rev() {
            if m.size < best_size {
                best_size = m.size;
            }
        }

        /* If best_size equals size, the last sifting did not produce any
        ** improvement. We now toss a coin to decide whether to retain
        ** this change or not.
        */
        if best_size == size {
            let coin = self.random_generator();
            /* C: (double)(table->keys - table->isolated - (unsigned) size),
            ** an unsigned difference. */
            let delta = self.keys.wrapping_sub(self.isolated).wrapping_sub(size as u32);
            let threshold = (-(delta as f64) / temp).exp();
            if coin < threshold {
                return 1;
            }
        }

        /* Either there was improvement, or we have decided not to
        ** accept the uphill move. Go to best position.
        */
        let mut res = self.keys.wrapping_sub(self.isolated) as i32;
        for m in moves.iter().rev() {
            if res == best_size {
                return 1;
            }
            res = self.cudd_swap_in_place(m.x, m.y);
            if res == 0 {
                return 0;
            }
        }

        1
    }

    /// Port of `copyOrder`: copies the current variable order to `array`.
    /// At the same time computes the cost of the order.
    #[doc(alias = "copyOrder")]
    fn copy_order(&self, array: &mut [i32], lower: i32, upper: i32) {
        let nvars = upper - lower + 1;
        for i in 0..nvars {
            array[i as usize] = self.invperm[(i + lower) as usize];
        }
    }

    /// Port of `restoreOrder`: restores the variable order in `array` by a
    /// series of sifts up. Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "restoreOrder")]
    fn restore_order(&mut self, array: &[i32], lower: i32, upper: i32) -> i32 {
        let nvars = upper - lower + 1;

        for i in 0..nvars {
            let mut x = self.perm[array[i as usize] as usize];
            debug_assert!(x >= lower && x <= upper);
            let mut y = self.cudd_next_low(x);
            while y >= i + lower {
                let size = self.cudd_swap_in_place(y, x);
                if size == 0 {
                    return 0;
                }
                x = y;
                y = self.cudd_next_low(x);
            }
        }

        1
    }
}
