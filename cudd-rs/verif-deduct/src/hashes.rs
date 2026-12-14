//! Verus-annotated copy of the hash functions of `cudd/src/cudd/cudd_int.rs`
//! (`ddHash`, `ddCHash`, `ddCHash2`) and of `cuddComputeFloorLog2`
//! (`cudd/src/cudd/cache.rs`), which callers use to derive the shift.
use vstd::prelude::*;

verus! {

pub(crate) const DD_P1: u32 = 12582917;
pub(crate) const DD_P2: u32 = 4256249;
pub(crate) const DD_P3: u32 = 741457;

/// `x >> s` lies below `2^(32-s)`, the slot count of a table with shift `s`.
pub proof fn lemma_shr_range(x: u32, s: u32)
    requires
        s < 32,
    ensures
        ((x >> s) as u64) < (1u64 << ((32u64 - s as u64) as u64)),
{
    assert(s < 32u32 ==> ((x >> s) as u64) < (1u64 << ((32u64 - s as u64) as u64))) by (bit_vector);
}

pub(crate) fn dd_hash(f: u32, g: u32, s: i32) -> (r: u32)
    requires
        0 <= s < 32,
    ensures
        r == f.wrapping_mul(DD_P1).wrapping_add(g).wrapping_mul(DD_P2) >> (s as u32),
        (r as u64) < (1u64 << ((32u64 - s as u64) as u64)),
{
    proof {
        let x = (f.wrapping_mul(DD_P1).wrapping_add(g)).wrapping_mul(DD_P2);
        lemma_shr_range(x, s as u32);
    }
    (f.wrapping_mul(DD_P1).wrapping_add(g)).wrapping_mul(DD_P2) >> s
}

pub(crate) fn dd_chash(o: u32, f: u32, g: u32, h: u32, s: i32) -> (r: u32)
    requires
        0 <= s < 32,
    ensures
        (r as u64) < (1u64 << ((32u64 - s as u64) as u64)),
{
    proof {
        let x = ((f.wrapping_add(o).wrapping_mul(DD_P1).wrapping_add(g)).wrapping_mul(DD_P2).wrapping_add(h)).wrapping_mul(DD_P3);
        lemma_shr_range(x, s as u32);
    }
    ((f.wrapping_add(o).wrapping_mul(DD_P1).wrapping_add(g))
        .wrapping_mul(DD_P2)
        .wrapping_add(h))
    .wrapping_mul(DD_P3)
        >> s
}

pub(crate) fn dd_chash2(o: u32, f: u32, g: u32, s: i32) -> (r: u32)
    requires
        0 <= s < 32,
    ensures
        r == f.wrapping_add(o).wrapping_mul(DD_P1).wrapping_add(g).wrapping_mul(DD_P2) >> (s as u32),
        (r as u64) < (1u64 << ((32u64 - s as u64) as u64)),
{
    proof {
        let x = (f.wrapping_add(o).wrapping_mul(DD_P1).wrapping_add(g)).wrapping_mul(DD_P2);
        lemma_shr_range(x, s as u32);
    }
    (f.wrapping_add(o).wrapping_mul(DD_P1).wrapping_add(g)).wrapping_mul(DD_P2) >> s
}

/// Port of `cuddComputeFloorLog2`: returns the floor of the logarithm to the
/// base 2 (0 for `value <= 1`).
pub(crate) fn cudd_compute_floor_log2(value: u32) -> (r: i32)
    ensures
        0 <= r <= 31,
        value >= 1 ==> (value >> (r as u32)) == 1u32,
        value <= 1 ==> r == 0,
{
    let ghost v0 = value;
    let mut value = value;
    let mut floor_log = 0;
    proof {
        let v = v0;
        assert(v >> 0u32 == v) by (bit_vector);
    }
    while value > 1
        invariant
            0 <= floor_log <= 31,
            value == v0 >> (floor_log as u32),
            v0 >= 1 ==> value >= 1,
            floor_log > 0 ==> value >= 1,
            v0 <= 1 ==> floor_log == 0,
        decreases value,
    {
        proof {
            let k = floor_log as u32;
            assert(k <= 31u32 && (v0 >> k) > 1u32 ==> k < 31u32 && (v0 >> k) >> 1u32 == v0 >> ((k + 1u32) as u32)
                && (v0 >> k) >> 1u32 >= 1u32 && (v0 >> k) >> 1u32 < (v0 >> k) && v0 > 1u32) by (bit_vector);
        }
        floor_log += 1;
        value >>= 1;
    }
    proof {
        let v = v0;
        assert(v >> 0u32 == v) by (bit_vector);
    }
    floor_log
}

/* ------------------------------------------------------------------------
 * Laws about the code above.
 * --------------------------------------------------------------------- */

/// `cuddRehash` / `cuddShrinkSubtable` split law: one more bit of shift is
/// one more right shift of the slot, so bucket `j` of the smaller table
/// splits into buckets `2j` and `2j+1` of the larger one.
pub(crate) fn law_rehash_split(f: u32, g: u32, s: i32)
    requires
        1 <= s < 32,
    ensures
        true,
{
    let big = dd_hash(f, g, s - 1);
    let small = dd_hash(f, g, s);
    proof {
        let x = f.wrapping_mul(DD_P1).wrapping_add(g).wrapping_mul(DD_P2);
        let k = s as u32;
        assert(1u32 <= k && k < 32u32 ==> (x >> ((k - 1u32) as u32)) >> 1u32 == x >> k) by (bit_vector);
    }
    assert(big >> 1u32 == small);
}

/// The slot index is in bounds: for a table of `slots = 2^k` buckets
/// (`1 <= k <= 31`), the shift `32 - cuddComputeFloorLog2(slots)` computed
/// by `cuddInitTable` / `cuddInitCache` / `ddResizeTable` lies in `1..=31`
/// and every `ddHash`, `ddCHash`, `ddCHash2` with that shift is `< slots`.
pub(crate) fn law_slot_in_bounds(k: u32, o: u32, f: u32, g: u32, h: u32)
    requires
        1 <= k <= 31,
    ensures
        true,
{
    let slots: u32 = 1u32 << k;
    proof {
        assert(slots >= 1u32) by (bit_vector)
            requires
                k <= 31u32,
                slots == 1u32 << k,
        ;
    }
    let lg = cudd_compute_floor_log2(slots);
    proof {
        let r = lg as u32;
        assert(slots >> r == 1u32);
        assert(r == k) by (bit_vector)
            requires
                1u32 <= k <= 31u32,
                r <= 31u32,
                slots == 1u32 << k,
                slots >> r == 1u32,
        ;
    }
    let shift = 32 - lg;
    let a = dd_hash(f, g, shift);
    let b = dd_chash(o, f, g, h, shift);
    let c = dd_chash2(o, f, g, shift);
    proof {
        assert(1u32 <= k && k <= 31u32 ==> (1u64 << ((32u64 - ((32u64 - k as u64) as u64)) as u64)) == (1u32 << k) as u64) by (bit_vector);
    }
    assert(a < slots && b < slots && c < slots);
}

} // verus!
