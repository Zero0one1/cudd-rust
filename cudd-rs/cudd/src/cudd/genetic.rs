//! Genetic algorithm for variable reordering (port of `cuddGenetic.c`).
//!
//! The population is a table of orders (each with the size of its DD); the
//! initial population consists of the current (sifted) order, its reverse,
//! and random permutations, each one built and sifted. Children are produced
//! by Partially Matched Crossover (PMX) of parents chosen with a roulette
//! wheel; a child replaces the largest individual if it is smaller. All
//! random choices use `Cudd_Random`, so the result matches C for the same
//! seed.
//!
//! The C computed table is an `st_table` keyed by pointers to rows of
//! `storedd`, hashed and compared by content (`array_hash`,
//! `array_compare`). A row is never modified while it is a key of the table,
//! so the port stores a copy of the row content as the key.

use super::cudd_h::*;
use super::cudd_int::*;
use crate::st::{StTable, ST_OUT_OF_MEM};

/// `GeneticInfo_t`: miscellaneous information for the genetic algorithm.
struct GeneticInfo {
    /// The size of the population.
    popsize: i32,
    /// Number of input variables in the DD.
    numvars: i32,
    /// Table of orders (`STOREDD(i, j)`, `popsize + 2` rows of
    /// `numvars + 1` entries: the order and the size of its DD).
    storedd: Vec<i32>,
    /// Hash table to avoid recomputing the same orders.
    computed: Option<StTable<Vec<i32>, i32>>,
    /// How many times an order is present.
    repeat: Vec<i32>,
    /// Stores the index of the population with the largest number of nodes
    /// in the DD.
    large: i32,
    /// Result of the last call.
    result: i32,
    /// The number of crossovers to perform.
    cross: i32,
}

impl GeneticInfo {
    /// `STOREDD(info, i, j)` (read).
    fn sd(&self, i: i32, j: i32) -> i32 {
        self.storedd[(i * (self.numvars + 1) + j) as usize]
    }

    /// `STOREDD(info, i, j) = v`.
    fn set_sd(&mut self, i: i32, j: i32, v: i32) {
        self.storedd[(i * (self.numvars + 1) + j) as usize] = v;
    }

    /// The order stored in row `i` (`&STOREDD(info, i, 0)` used as a key).
    fn row(&self, i: i32) -> Vec<i32> {
        let start = (i * (self.numvars + 1)) as usize;
        self.storedd[start..start + self.numvars as usize].to_vec()
    }

    /// `st_lookup_int(info->computed, &STOREDD(info, i, 0), &index)`.
    fn lookup_row(&self, i: i32) -> Option<i32> {
        let key = self.row(i);
        self.computed.as_ref().and_then(|t| t.lookup(&key).copied())
    }

    /// `st_insert(info->computed, &STOREDD(info, i, 0), value)`.
    fn insert_row(&mut self, i: i32, value: i32) -> i32 {
        let key = self.row(i);
        self.computed.as_mut().expect("computed table").insert(key, value)
    }
}

/// Port of `largest`: finds the largest DD in the population.
///
/// If an order is repeated, it avoids choosing the copy that is in the
/// computed table (it has `repeat[i] > 1`).
#[doc(alias = "largest")]
fn largest_ga(info: &GeneticInfo) -> i32 {
    let mut big = 0;
    while info.repeat[big as usize] > 1 {
        big += 1;
    }
    for i in (big + 1)..info.popsize {
        if info.sd(i, info.numvars) >= info.sd(big, info.numvars) && info.repeat[i as usize] <= 1 {
            big = i;
        }
    }
    big
}

/// Port of `array_hash`: hash function for the computed table.
///
/// C overflows `int` here (undefined behavior that wraps in practice); the
/// port wraps explicitly.
fn array_hash(array: &Vec<i32>, modulus: i32, numvars: &i32) -> i32 {
    let mut val: i32 = 0;
    for i in 0..*numvars {
        val = val.wrapping_mul(997).wrapping_add(array[i as usize]);
    }
    (if val < 0 { val.wrapping_neg() } else { val }) % modulus
}

/// Port of `array_compare`: comparison function for the computed table.
/// Returns 0 if the two arrays are equal; 1 otherwise.
fn array_compare(array1: &Vec<i32>, array2: &Vec<i32>, numvars: &i32) -> i32 {
    for i in 0..*numvars {
        if array1[i as usize] != array2[i as usize] {
            return 1;
        }
    }
    0
}

/// Port of `find_best`: returns the index of the fittest individual.
fn find_best(info: &GeneticInfo) -> i32 {
    let mut small = 0;
    for i in 1..info.popsize {
        if info.sd(i, info.numvars) < info.sd(small, info.numvars) {
            small = i;
        }
    }
    small
}

impl DdManager {
    /// Port of `cuddGa`: genetic algorithm for DD reordering.
    ///
    /// The two children of a crossover are stored in `storedd[popsize]` and
    /// `storedd[popsize+1]`, the last two slots of the population table.
    /// Returns 1 in case of success; 0 otherwise.
    #[doc(alias = "cuddGa")]
    pub(crate) fn cudd_ga(&mut self, lower: i32, upper: i32) -> i32 {
        /* Do an initial sifting to produce at least one reasonable individual. */
        if self.cudd_sifting(lower, upper) == 0 {
            return 0;
        }

        /* Get the initial values. */
        let numvars = upper - lower + 1; /* number of variables to be reordered */
        let mut popsize = if self.population_size == 0 {
            /* population size is 3 times # of vars */
            std::cmp::min(3 * numvars, 120) /* Maximum population size is 120 */
        } else {
            self.population_size /* user specified value */
        };
        if popsize < 4 {
            popsize = 4; /* enforce minimum population size */
        }

        /* Allocate population table. */
        let mut info = GeneticInfo {
            popsize,
            numvars,
            storedd: vec![0; ((popsize + 2) * (numvars + 1)) as usize],
            /* Initialize the computed table. This table is made up of two data
            ** structures: A hash table with the key given by the order, which says
            ** if a given order is present in the population; and the repeat
            ** vector, which says how many copies of a given order are stored in
            ** the population table. If there are multiple copies of an order, only
            ** one has a repeat count greater than 1. This copy is the one pointed
            ** by the computed table.
            */
            computed: Some(StTable::init_table_with_arg(array_compare, array_hash, numvars)),
            repeat: vec![0; popsize as usize],
            large: 0,
            result: 0,
            cross: 0,
        };

        /* Copy the current DD and its size to the population table. */
        for i in 0..numvars {
            info.set_sd(0, i, self.invperm[(i + lower) as usize]); /* order of initial DD */
        }
        info.set_sd(0, numvars, self.keys.wrapping_sub(self.isolated) as i32); /* size of initial DD */

        /* Store the initial order in the computed table. */
        if info.insert_row(0, 0) == ST_OUT_OF_MEM {
            return 0;
        }
        info.repeat[0] += 1;

        /* Insert the reverse order as second element of the population. */
        for i in 0..numvars {
            info.set_sd(1, numvars - 1 - i, self.invperm[(i + lower) as usize]); /* reverse order */
        }

        /* Now create the random orders. make_random fills the population
        ** table with random permutations. The successive loop builds and sifts
        ** the DDs for the reverse order and each random permutation, and stores
        ** the results in the computed table.
        */
        if self.make_random(lower, &mut info) == 0 {
            self.error_code = CUDD_MEMORY_OUT;
            return 0;
        }
        for i in 1..info.popsize {
            info.result = self.build_dd(i, lower, upper, &mut info); /* build and sift order */
            if info.result == 0 {
                return 0;
            }
            if let Some(index) = info.lookup_row(i) {
                info.repeat[index as usize] += 1;
            } else {
                if info.insert_row(i, i) == ST_OUT_OF_MEM {
                    return 0;
                }
                info.repeat[i as usize] += 1;
            }
        }

        /* Decide how many crossovers should be tried. */
        if self.number_xovers == 0 {
            info.cross = 3 * info.numvars;
            if info.cross > 60 {
                /* do a maximum of 50 crossovers */
                info.cross = 60;
            }
        } else {
            info.cross = self.number_xovers; /* use user specified value */
        }
        if info.cross >= info.popsize {
            info.cross = info.popsize;
        }

        /* Perform the crossovers to get the best order. */
        for _m in 0..info.cross {
            let maxvar = self.size;
            if self.pmx(maxvar, &mut info) == 0 {
                /* perform one crossover */
                self.error_code = CUDD_MEMORY_OUT;
                return 0;
            }
            /* The offsprings are left in the last two entries of the
            ** population table. These are now considered in turn.
            */
            for i in info.popsize..=info.popsize + 1 {
                info.result = self.build_dd(i, lower, upper, &mut info); /* build and sift child */
                if info.result == 0 {
                    return 0;
                }
                info.large = largest_ga(&info); /* find the largest DD in population */

                /* If the new child is smaller than the largest DD in the current
                ** population, enter it into the population in place of the
                ** largest DD.
                */
                if info.sd(i, info.numvars) < info.sd(info.large, info.numvars) {
                    /* Look up the largest DD in the computed table.
                    ** Decrease its repetition count. If the repetition count
                    ** goes to 0, remove the largest DD from the computed table.
                    */
                    let index = match info.lookup_row(info.large) {
                        Some(index) => index,
                        None => return 0,
                    };
                    info.repeat[index as usize] -= 1;
                    if info.repeat[index as usize] == 0 {
                        let key = info.row(index);
                        let deleted = info.computed.as_mut().expect("computed table").delete(&key);
                        if deleted.is_none() {
                            return 0;
                        }
                    }
                    /* Copy the new individual to the entry of the
                    ** population table just made available and update the
                    ** computed table.
                    */
                    for n in 0..=info.numvars {
                        let v = info.sd(i, n);
                        info.set_sd(info.large, n, v);
                    }
                    if let Some(index) = info.lookup_row(info.large) {
                        info.repeat[index as usize] += 1;
                    } else {
                        if info.insert_row(info.large, info.large) == ST_OUT_OF_MEM {
                            return 0;
                        }
                        info.repeat[info.large as usize] += 1;
                    }
                }
            }
        }

        /* Find the smallest DD in the population and build it;
        ** that will be the result.
        */
        let small = find_best(&info);

        /* Clean up, build the result DD, and return. */
        info.computed = None;
        info.result = self.build_dd(small, lower, upper, &mut info);
        info.result
    }

    /// Port of `make_random`: generates the random sequences for the
    /// initial population.
    ///
    /// The sequences are permutations of the indices between `lower` and
    /// `upper` in the current order.
    fn make_random(&mut self, lower: i32, info: &mut GeneticInfo) -> i32 {
        let mut used = vec![0i32; info.numvars as usize]; /* is a number already in a permutation */
        for i in 2..info.popsize {
            for u in used.iter_mut() {
                *u = 0;
            }
            /* Generate a permutation of {0...numvars-1} and use it to
            ** permute the variables in the layesr from lower to upper.
            */
            for j in 0..info.numvars {
                let mut next;
                loop {
                    next = self.rand_int(info.numvars - 1);
                    if used[next as usize] == 0 {
                        break;
                    }
                }
                used[next as usize] = 1;
                info.set_sd(i, j, self.invperm[(next + lower) as usize]);
            }
        }
        1
    }

    /// Port of `sift_up`: takes a variable from position `x` and sifts it
    /// up to position `x_low`; `x_low` should be less than `x`. Returns 1 if
    /// successful; 0 otherwise.
    #[doc(alias = "sift_up")]
    fn ga_sift_up(&mut self, x: i32, x_low: i32) -> i32 {
        let mut x = x;
        let mut y = self.cudd_next_low(x);
        while y >= x_low {
            let size = self.cudd_swap_in_place(y, x);
            if size == 0 {
                return 0;
            }
            x = y;
            y = self.cudd_next_low(x);
        }
        1
    }

    /// Port of `build_dd`: builds a DD from a given order.
    ///
    /// This procedure also sifts the final order and inserts into the array
    /// the size in nodes of the result. Returns 1 if successful; 0
    /// otherwise.
    fn build_dd(&mut self, num: i32, lower: i32, upper: i32, info: &mut GeneticInfo) -> i32 {
        /* Check the computed table. If the order already exists, it
        ** suffices to copy the size from the existing entry.
        */
        if let Some(index) = info.lookup_row(num) {
            let v = info.sd(index, info.numvars);
            info.set_sd(num, info.numvars, v);
            return 1;
        }

        /* Stop if the DD grows 20 times larges than the reference size. */
        let limit = 20 * info.sd(0, info.numvars);

        /* Sift up the variables so as to build the desired permutation.
        ** First the variable that has to be on top is sifted to the top.
        ** Then the variable that has to occupy the secon position is sifted
        ** up to the second position, and so on.
        */
        for j in 0..info.numvars {
            let i = info.sd(num, j);
            let position = self.perm[i as usize];
            info.result = self.ga_sift_up(position, j + lower);
            if info.result == 0 {
                return 0;
            }
            let size = self.keys.wrapping_sub(self.isolated) as i32;
            if size > limit {
                break;
            }
        }

        /* Sift the DD just built. */
        info.result = self.cudd_sifting(lower, upper);
        if info.result == 0 {
            return 0;
        }

        /* Copy order and size to table. */
        for j in 0..info.numvars {
            info.set_sd(num, j, self.invperm[(lower + j) as usize]);
        }
        info.set_sd(num, info.numvars, self.keys.wrapping_sub(self.isolated) as i32); /* size of new DD */
        1
    }

    /// Port of `rand_int`: generates a random number between 0 and the
    /// integer `a`.
    fn rand_int(&mut self, a: i32) -> i32 {
        self.random() % (a + 1)
    }

    /// Port of `PMX`: performs the crossover between two randomly chosen
    /// parents, and creates two children, x1 and x2. Uses the Partially
    /// Matched Crossover operator.
    #[doc(alias = "PMX")]
    fn pmx(&mut self, maxvar: i32, info: &mut GeneticInfo) -> i32 {
        /* inverse permutations for repair algo */
        let mut inv1 = vec![0i32; maxvar as usize];
        let mut inv2 = vec![0i32; maxvar as usize];

        /* Choose two orders from the population using roulette wheel. */
        let (mom, dad) = match self.roulette(info) {
            Some(p) => p,
            None => return 0,
        };

        /* Choose two random cut positions. A cut in position i means that
        ** the cut immediately precedes position i.  If cut1 < cut2, we
        ** exchange the middle of the two orderings; otherwise, we
        ** exchange the beginnings and the ends.
        */
        let cut1 = self.rand_int(info.numvars - 1);
        let mut cut2;
        loop {
            cut2 = self.rand_int(info.numvars - 1);
            if cut1 != cut2 {
                break;
            }
        }

        /* Initialize the inverse permutations: -1 means yet undetermined. */
        for i in 0..maxvar as usize {
            inv1[i] = -1;
            inv2[i] = -1;
        }

        let popsize = info.popsize;
        let nv = info.numvars;
        let next = move |i: i32| if i == nv - 1 { 0 } else { i + 1 };

        /* Copy the portions whithin the cuts. */
        let mut i = cut1;
        while i != cut2 {
            let d = info.sd(dad, i);
            info.set_sd(popsize, i, d);
            inv1[d as usize] = i;
            let m = info.sd(mom, i);
            info.set_sd(popsize + 1, i, m);
            inv2[m as usize] = i;
            i = next(i);
        }

        /* Now apply the repair algorithm outside the cuts. */
        let mut i = cut2;
        while i != cut1 {
            let mut v = i;
            let mut u;
            loop {
                u = info.sd(mom, v);
                v = inv1[u as usize];
                if v == -1 {
                    break;
                }
            }
            info.set_sd(popsize, i, u);
            inv1[u as usize] = i;
            v = i;
            loop {
                u = info.sd(dad, v);
                v = inv2[u as usize];
                if v == -1 {
                    break;
                }
            }
            info.set_sd(popsize + 1, i, u);
            inv2[u as usize] = i;
            i = next(i);
        }

        1
    }

    /// Port of `roulette`: selects two distinct parents with the roulette
    /// wheel method. Returns the indices of the selected parents.
    ///
    /// C computes the first spin from `wheel[numvars-1]` (not
    /// `wheel[popsize-1]`); this is reproduced. When a user-specified
    /// population is smaller than the number of variables, that read is
    /// past the end of the C array (undefined behavior); the port then uses
    /// the last wheel entry.
    fn roulette(&mut self, info: &GeneticInfo) -> Option<(i32, i32)> {
        let popsize = info.popsize as usize;
        let mut wheel = vec![0.0f64; popsize];

        /* The fitness of an individual is the reciprocal of its size. */
        wheel[0] = 1.0 / info.sd(0, info.numvars) as f64;

        for i in 1..popsize {
            wheel[i] = wheel[i - 1] + 1.0 / info.sd(i as i32, info.numvars) as f64;
        }

        /* Get a random number between 0 and wheel[popsize-1] (that is,
        ** the sum of all fitness values. 2147483561 is the largest number
        ** returned by Cudd_Random.
        */
        let top = *wheel.get((info.numvars - 1) as usize).unwrap_or(&wheel[popsize - 1]);
        let spin = top * self.random() as f64 / 2147483561.0;

        /* Find the lucky element by scanning the wheel. */
        let mut i = 0;
        while i < popsize {
            if spin <= wheel[i] {
                break;
            }
            i += 1;
        }
        let p1 = i as i32;

        /* Repeat the process for the second parent, making sure it is
        ** distinct from the first.
        */
        loop {
            let spin = wheel[popsize - 1] * self.random() as f64 / 2147483561.0;
            i = 0;
            while i < popsize {
                if spin <= wheel[i] {
                    break;
                }
                i += 1;
            }
            if i as i32 != p1 {
                break;
            }
        }
        let p2 = i as i32;

        Some((p1, p2))
    }
}
