//! Verus-annotated copy of `Cudd_Random` / `Cudd_Srandom`
//! (`cudd/src/cudd/util.rs`, port of cuddUtil.c: L'Ecuyer's two-LCG
//! generator with Bays-Durham shuffle, "ran2" of Numerical Recipes).
//!
//! The methods only touch four manager fields. Here they are methods of a
//! reduced `DdManager` with exactly those fields; because the copied bodies
//! are textually identical (`check_sync.py`) and type-check against it,
//! they read and write nothing else. In the port these fields are written
//! only by `cuddInitTable` (all zero) and by these two methods (checked by
//! grep, see REPORT.md), so the invariant below is a whole-manager
//! invariant.
use vstd::prelude::*;

verus! {

pub(crate) const STAB_SIZE: usize = 64;

/* Random generator constants. */
const MODULUS1: i32 = 2147483563;
const LEQA1: i32 = 40014;
const LEQQ1: i32 = 53668;
const LEQR1: i32 = 12211;
const MODULUS2: i32 = 2147483399;
const LEQA2: i32 = 40692;
const LEQQ2: i32 = 52774;
const LEQR2: i32 = 3791;
const STAB_DIV: i32 = 1 + (MODULUS1 - 1) / STAB_SIZE as i32;

/// TRUSTED (not in vstd): two's-complement negation, as documented for
/// `i32::wrapping_neg`.
pub assume_specification[ <i32>::wrapping_neg ](x: i32) -> (r: i32)
    ensures
        r == (if x == i32::MIN { x as int } else { -x }),
;

pub struct DdManager {
    pub cudd_rand: i32,
    pub cudd_rand2: i32,
    pub shuffle_select: i32,
    pub shuffle_table: [i32; STAB_SIZE],
}

/// Generator invariant. `cudd_rand == 0` means "not seeded yet" (the state
/// `cuddInitTable` leaves); `cudd_rand2` is unconstrained.
pub open spec fn inv(m: &DdManager) -> bool {
    m.cudd_rand == 0 || (
        0 <= m.cudd_rand < 2147483563
        && 1 <= m.shuffle_select <= 2147483562
        && forall|i: int| 0 <= i < 64 ==> 0 <= #[trigger] m.shuffle_table[i] < 2147483563
    )
}

/// One Schrage step of the first generator, as exec `i32` arithmetic
/// (truncating division) would compute it.
pub open spec fn step1(z: i32) -> int {
    let w = z / 53668;
    let t = 40014 * (z - w * 53668) - w * 12211;
    if t < 0 { t + 2147483563 } else { t }
}

/// Schrage's method is exact for generator 1 on every non-negative i32:
/// with `z = w*Q + u`, `A*z = t + w*M` where `t = A*u - w*R` lies in
/// `(-M, M)` because `A*Q = M - R` and `w*R < M`.
pub proof fn lemma_schrage1(z: int)
    requires
        0 <= z <= 2147483647,
    ensures
        ({
            let w = z / 53668;
            let t = 40014 * (z - w * 53668) - w * 12211;
            (if t < 0 { t + 2147483563 } else { t }) == (40014 * z) % 2147483563
        }),
{
    let w = z / 53668;
    let u = z - w * 53668;
    let t = 40014 * u - w * 12211;
    let m = 2147483563int;
    assert(0 <= u < 53668);
    assert(0 <= w <= 40015);
    assert(40014 * z == t + w * m);
    assert(-m < t < m);
    vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(w, t, m);
    if t < 0 {
        vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(1, t, m);
        vstd::arithmetic::div_mod::lemma_small_mod((t + m) as nat, m as nat);
    } else {
        vstd::arithmetic::div_mod::lemma_small_mod(t as nat, m as nat);
    }
}

/// Same for generator 2.
pub proof fn lemma_schrage2(z: int)
    requires
        0 <= z <= 2147483647,
    ensures
        ({
            let w = z / 52774;
            let t = 40692 * (z - w * 52774) - w * 3791;
            (if t < 0 { t + 2147483399 } else { t }) == (40692 * z) % 2147483399
        }),
{
    let w = z / 52774;
    let u = z - w * 52774;
    let t = 40692 * u - w * 3791;
    let m = 2147483399int;
    assert(0 <= u < 52774);
    assert(0 <= w <= 40693);
    assert(40692 * z == t + w * m);
    assert(-m < t < m);
    vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(w, t, m);
    if t < 0 {
        vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(1, t, m);
        vstd::arithmetic::div_mod::lemma_small_mod((t + m) as nat, m as nat);
    } else {
        vstd::arithmetic::div_mod::lemma_small_mod(t as nat, m as nat);
    }
}

/// State of generator 1 after `n` steps from seed 1.
pub open spec fn lcg1(n: nat) -> int
    decreases n,
{
    if n == 0 { 1 } else { (40014 * lcg1((n - 1) as nat)) % 2147483563 }
}

impl DdManager {
    pub fn random(&mut self) -> (r: i32)
        requires
            inv(old(self)),
        ensures
            inv(final(self)),
            0 <= r <= 2147483561,
            // Schrage's method computes the Lehmer LCGs exactly, for every
            // non-negative state (also states >= the modulus, which
            // Srandom can leave in cudd_rand2).
            old(self).cudd_rand != 0 ==> final(self).cudd_rand == (40014 * old(self).cudd_rand) % 2147483563,
            old(self).cudd_rand != 0 && old(self).cudd_rand2 >= 0 ==> final(self).cudd_rand2 == (40692 * old(self).cudd_rand2) % 2147483399,
    {
        proof {
            assert(STAB_DIV == 33554431) by (compute);
        }
        /* dd->cuddRand == 0 if the geneartor has not been initialized yet. */
        if self.cudd_rand == 0 {
            self.srandom(1);
            proof {
                assert(lcg1(75) != 0) by (compute);
            }
        }

        /* Compute cuddRand = (cuddRand * LEQA1) % MODULUS1 avoiding
        ** overflows by Schrage's method.
        */
        let ghost z1 = self.cudd_rand as int;
        proof {
            lemma_schrage1(z1);
        }
        let w = self.cudd_rand / LEQQ1;
        proof {
            assert(w == z1 / 53668);
        }
        self.cudd_rand = LEQA1 * (self.cudd_rand - w * LEQQ1) - w * LEQR1;
        self.cudd_rand += (self.cudd_rand < 0) as i32 * MODULUS1;
        proof {
            assert(self.cudd_rand == (40014 * z1) % 2147483563);
        }

        /* Compute dd->cuddRand2 = (dd->cuddRand2 * LEQA2) % MODULUS2 avoiding
        ** overflows by Schrage's method.
        */
        let ghost z2 = self.cudd_rand2 as int;
        proof {
            if z2 >= 0 {
                lemma_schrage2(z2);
            }
        }
        let w = self.cudd_rand2 / LEQQ2;
        proof {
            if z2 >= 0 {
                assert(w == z2 / 52774);
            }
        }
        self.cudd_rand2 = LEQA2 * (self.cudd_rand2 - w * LEQQ2) - w * LEQR2;
        self.cudd_rand2 += (self.cudd_rand2 < 0) as i32 * MODULUS2;
        proof {
            if z2 >= 0 {
                assert(self.cudd_rand2 == (40692 * z2) % 2147483399);
            }
        }
        proof {
            assert(0 <= self.cudd_rand2 < 2147483399);
            assert(0 <= self.cudd_rand < 2147483563);
            assert(1 <= self.shuffle_select <= 2147483562);
            assert(self.shuffle_select / STAB_DIV < 64);
        }

        /* dd->cuddRand is shuffled with the Bays-Durham algorithm.
        ** dd->shuffleSelect and cuddRand2 are combined to generate the output.
        */

        /* Pick one element from the shuffle table; "i" will be in the range
        ** from 0 to STAB_SIZE-1.
        */
        let ghost old_table = self.shuffle_table;
        let i = (self.shuffle_select / STAB_DIV) as usize;
        /* Mix the element of the shuffle table with the current iterate of
        ** the second sub-generator, and replace the chosen element of the
        ** shuffle table with the current iterate of the first sub-generator.
        */
        proof {
            assert(0 <= self.shuffle_table[i as int] < 2147483563);
        }
        self.shuffle_select = self.shuffle_table[i] - self.cudd_rand2;
        proof {
            assert(-2147483399 < self.shuffle_select < 2147483563);
        }
        self.shuffle_table[i] = self.cudd_rand;
        self.shuffle_select += (self.shuffle_select < 1) as i32 * (MODULUS1 - 1);
        proof {
            assert(1 <= self.shuffle_select <= 2147483562);
            assert forall|j: int| 0 <= j < 64 implies 0 <= #[trigger] self.shuffle_table[j] < 2147483563 by {
                if j != i as int {
                    assert(self.shuffle_table[j] == old_table[j]);
                }
            }
        }
        /* Since dd->shuffleSelect != 0, and we want to be able to return 0,
        ** here we subtract 1 before returning.
        */
        self.shuffle_select - 1
    }

    pub fn srandom(&mut self, seed: i32)
        ensures
            inv(final(self)),
            0 <= final(self).cudd_rand < 2147483563,
            0 <= final(self).shuffle_select < 2147483563,
            final(self).cudd_rand != 0 ==> 1 <= final(self).shuffle_select <= 2147483562,
            forall|i: int| 0 <= i < 64 ==> 0 <= #[trigger] final(self).shuffle_table[i] < 2147483563,
            final(self).cudd_rand2 == (if seed == 0 { 1 } else if seed == i32::MIN { seed as int } else if seed < 0 { -seed } else { seed as int }),
            // The seed quirk: Srandom(+-MODULUS1) leaves the first generator
            // at 0, so the next Cudd_Random call reseeds with 1.
            (seed == 2147483563 || seed == -2147483563) ==> final(self).cudd_rand == 0,
            seed == 1 ==> final(self).cudd_rand == lcg1(75),
    {
        if seed < 0 {
            self.cudd_rand = seed.wrapping_neg();
        } else if seed == 0 {
            self.cudd_rand = 1;
        } else {
            self.cudd_rand = seed;
        }
        self.cudd_rand2 = self.cudd_rand;
        let ghost r2 = self.cudd_rand2;
        /* Load the shuffle table (after 11 warm-ups). */
        for i in it: 0..STAB_SIZE + 11
            invariant
                self.cudd_rand2 == r2,
                it.index() == 0 ==> (self.cudd_rand >= 1 || self.cudd_rand == i32::MIN),
                it.index() > 0 ==> 0 <= self.cudd_rand < 2147483563,
                forall|k: int| 0 <= k < it.seq().len() ==> it.seq()[k] == k,
                it.seq().len() == 75,
                0 <= it.index() <= 75,
                forall|j: int| 0 <= j < 64 && j < it.index() ==> 0 <= #[trigger] self.shuffle_table[j] < 2147483563,
                self.cudd_rand != 0 ==> forall|j: int| 0 <= j < 64 && j < it.index() ==> 1 <= #[trigger] self.shuffle_table[j],
                (seed == 2147483563 || seed == -2147483563) ==> self.cudd_rand == (if it.index() == 0 { 2147483563int } else { 0int }),
                seed == 1 ==> self.cudd_rand == lcg1(it.index() as nat),
        {
            let ghost z = self.cudd_rand as int;
            proof {
                if z >= 0 {
                    lemma_schrage1(z);
                }
            }
            let w = self.cudd_rand / LEQQ1;
            proof {
                if z >= 0 {
                    assert(w == z / 53668);
                }
            }
            self.cudd_rand = LEQA1 * (self.cudd_rand - w * LEQQ1) - w * LEQR1;
            self.cudd_rand += (self.cudd_rand < 0) as i32 * MODULUS1;
            proof {
                if seed == 1 {
                    assert(self.cudd_rand == (40014 * z) % 2147483563);
                    assert(lcg1((it.index() + 1) as nat) == (40014 * lcg1(it.index() as nat)) % 2147483563);
                }
            }
            self.shuffle_table[i % STAB_SIZE] = self.cudd_rand;
        }
        self.shuffle_select = self.shuffle_table[1 % STAB_SIZE];
    }
}

} // verus!
