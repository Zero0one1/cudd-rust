//! Verus-annotated copy of the edge-handle encoding of
//! `cudd/src/cudd/cudd_int.rs` (`DdNode`, `index << 4 | complement`) and
//! `cudd/src/cudd/raw_handle.rs` (`DdNode::from_raw`).
//!
//! Each method carries its exact functional postcondition, proved from its
//! body. The algebraic laws are then proved as `law_*` exec functions that
//! call the copied methods, so the laws are about the code, not about a
//! model. The derives and the `Debug` impl of the port are not copied
//! (attributes are not compared by `check_sync.py`; Verus only needs the
//! field, and the derived `PartialEq`/`Ord` of a one-field tuple struct are
//! those of `u32`).
use vstd::prelude::*;

verus! {

pub(crate) const DD_MAX_ARENA_NODES: usize = 1 << 28;

#[derive(Clone, Copy)]
pub struct DdNode(pub(crate) u32);

/// Arena index encoded in a handle (spec).
pub open spec fn index_of(h: DdNode) -> u32 {
    h.bits() >> 4u32
}

/// Complement bit of a handle (spec).
pub open spec fn comp_of(h: DdNode) -> bool {
    h.bits() & 1u32 == 1u32
}

/// A valid handle: bits 1..3 are clear (they carry cache tags).
pub open spec fn valid(h: DdNode) -> bool {
    h.bits() & 0xeu32 == 0u32
}

impl DdNode {
    /// The handle bits, for specifications (body visible crate-wide only: the field is crate-private).
    pub open(crate) spec fn bits(self) -> u32 {
        self.0
    }

    /// The C `NULL` pointer (also the unique-table sentinel slot).
    pub(crate) const NULL: DdNode = DdNode(0);

    pub fn not(self) -> (r: DdNode)
        ensures
            r.bits() == self.bits() ^ 1u32,
    {
        DdNode(self.0 ^ 1)
    }

    pub fn not_cond(self, c: bool) -> (r: DdNode)
        ensures
            r.bits() == (if c { self.bits() ^ 1u32 } else { self.bits() }),
    {
        proof {
            let x = self.bits();
            assert(x ^ 0u32 == x) by (bit_vector);
        }
        DdNode(self.0 ^ (c as u32))
    }

    pub fn regular(self) -> (r: DdNode)
        ensures
            r.bits() == self.bits() & !1u32,
    {
        DdNode(self.0 & !1)
    }

    pub fn complement(self) -> (r: DdNode)
        ensures
            r.bits() == self.bits() | 1u32,
    {
        DdNode(self.0 | 1)
    }

    pub fn is_complement(self) -> (r: bool)
        ensures
            r == comp_of(self),
    {
        proof {
            let x = self.bits();
            assert((x & 1u32 != 0u32) == (x & 1u32 == 1u32)) by (bit_vector);
        }
        self.0 & 1 != 0
    }

    pub(crate) fn is_null(self) -> (r: bool)
        ensures
            r == (self.bits() == 0),
    {
        self.0 == 0
    }

    pub(crate) fn idx(self) -> (r: usize)
        ensures
            r == index_of(self),
            r < 0x1000_0000,
    {
        proof {
            let x = self.bits();
            assert(x >> 4u32 < 0x1000_0000u32) by (bit_vector);
        }
        (self.0 >> 4) as usize
    }

    pub(crate) fn from_idx(i: usize) -> (r: DdNode)
        requires
            i < DD_MAX_ARENA_NODES,
        ensures
            index_of(r) == i,
            !comp_of(r),
            valid(r),
            r.bits() == (i as u32) << 4u32,
    {
        proof {
            assert(DD_MAX_ARENA_NODES == 0x1000_0000usize) by (compute);
            let x = i as u32;
            assert(x < 0x1000_0000u32 ==> ((x << 4u32) >> 4u32 == x && (x << 4u32) & 1u32 == 0u32
                && (x << 4u32) & 0xeu32 == 0u32)) by (bit_vector);
        }
        debug_assert!(i < DD_MAX_ARENA_NODES);
        DdNode((i as u32) << 4)
    }

    pub fn raw(self) -> (r: u32)
        ensures
            r == self.bits(),
    {
        self.0
    }

    pub(crate) fn ptr(self) -> (r: u64)
        ensures
            r == self.bits() as u64,
    {
        self.0 as u64
    }

    pub(crate) fn from_ptr(p: u64) -> (r: DdNode)
        ensures
            r.bits() == (((p >> 4u64) << 4u64) | (p & 1u64)) as u32,
    {
        DdNode(((p >> 4) << 4 | (p & 1)) as u32)
    }

    pub fn from_raw(raw: u32) -> (r: DdNode)
        ensures
            r.bits() == raw,
    {
        DdNode(raw)
    }
}

pub(crate) fn uptr(p: u64) -> (r: u32)
    ensures
        r == p as u32,
{
    p as u32
}

pub(crate) fn cudd_clean(p: u64) -> (r: u64)
    ensures
        r == p & !0xfu64,
{
    p & !0xf
}

/* ------------------------------------------------------------------------
 * Laws, proved about the code above (each function is a theorem for all
 * inputs; its body calls the real methods).
 * --------------------------------------------------------------------- */

/// `Cudd_Not` is an involution, has no fixed point, flips only the
/// complement bit and keeps the node index.
pub(crate) fn law_not(x: DdNode)
    ensures
        true,
{
    let y = x.not();
    let z = y.not();
    proof {
        let a = x.bits();
        assert((a ^ 1u32) ^ 1u32 == a) by (bit_vector);
        assert(a ^ 1u32 != a) by (bit_vector);
        assert((a ^ 1u32) >> 4u32 == a >> 4u32) by (bit_vector);
        assert(((a ^ 1u32) & 1u32 == 1u32) == !(a & 1u32 == 1u32)) by (bit_vector);
        assert(((a ^ 1u32) & 0xeu32) == (a & 0xeu32)) by (bit_vector);
    }
    assert(z == x);
    assert(y != x);
    assert(index_of(y) == index_of(x));
    assert(comp_of(y) == !comp_of(x));
    assert(valid(y) == valid(x));
}

/// `Cudd_Regular` and `Cudd_Complement` are idempotent, keep the index,
/// and `x` is `Regular(x)` or `Not(Regular(x))`; `IsComplement(x)` iff
/// `x != Regular(x)`; `Regular(Not(x)) == Regular(x)`; `Regular(x) <= x`.
pub(crate) fn law_regular_complement(x: DdNode)
    ensures
        true,
{
    let r = x.regular();
    let rr = r.regular();
    let c = x.complement();
    let cc = c.complement();
    let nr = r.not();
    let rn = x.not().regular();
    let ic = x.is_complement();
    proof {
        let a = x.bits();
        assert((a & !1u32) & !1u32 == a & !1u32) by (bit_vector);
        assert((a | 1u32) | 1u32 == a | 1u32) by (bit_vector);
        assert(a == a & !1u32 || a == (a & !1u32) ^ 1u32) by (bit_vector);
        assert((a & 1u32 == 1u32) == (a != a & !1u32)) by (bit_vector);
        assert((a ^ 1u32) & !1u32 == a & !1u32) by (bit_vector);
        assert((a & !1u32) >> 4u32 == a >> 4u32) by (bit_vector);
        assert((a | 1u32) >> 4u32 == a >> 4u32) by (bit_vector);
        assert(a & !1u32 <= a) by (bit_vector);
        assert(!((a & !1u32) & 1u32 == 1u32)) by (bit_vector);
        assert((a | 1u32) & 1u32 == 1u32) by (bit_vector);
    }
    assert(rr == r);
    assert(cc == c);
    assert(x == r || x == nr);
    assert(ic == (x != r));
    assert(rn == r);
    assert(index_of(r) == index_of(x) && index_of(c) == index_of(x));
    assert(r.bits() <= x.bits());
    assert(!comp_of(r) && comp_of(c));
}

/// `Cudd_NotCond(Regular(f), IsComplement(f)) == f`, and `NotCond(x, c)`
/// is `Not(x)` when `c` and `x` otherwise.
pub(crate) fn law_not_cond(f: DdNode, c: bool)
    ensures
        true,
{
    let g = f.regular().not_cond(f.is_complement());
    let h = f.not_cond(c);
    let n = f.not();
    proof {
        let a = f.bits();
        assert((a & 1u32 == 1u32) ==> (a & !1u32) ^ 1u32 == a) by (bit_vector);
        assert(!(a & 1u32 == 1u32) ==> (a & !1u32) == a) by (bit_vector);
    }
    assert(g == f);
    assert(c ==> h == n);
    assert(!c ==> h == f);
}

/// The complement bit is independent of the index: for every index below
/// the 2^28 cap and every bit, the handle built from them decodes back to
/// both, and the handle is valid (bits 1..3 free for cache tags).
pub(crate) fn law_encoding(i: usize, c: bool)
    requires
        i < DD_MAX_ARENA_NODES,
    ensures
        true,
{
    let h = DdNode::from_idx(i).not_cond(c);
    let k = h.idx();
    let b = h.is_complement();
    proof {
        assert(DD_MAX_ARENA_NODES == 0x1000_0000usize) by (compute);
        let iu = i as u32;
        assert(iu < 0x1000_0000u32 ==> ((iu << 4u32) ^ 1u32) >> 4u32 == iu
            && ((iu << 4u32) ^ 1u32) & 1u32 == 1u32 && ((iu << 4u32) ^ 1u32) & 0xeu32 == 0u32
            && (iu << 4u32) >> 4u32 == iu && (iu << 4u32) & 1u32 == 0u32 && (iu << 4u32) & 0xeu32 == 0u32) by (bit_vector);
    }
    assert(k == i);
    assert(b == c);
    assert(valid(h));
}

/// Pseudo-pointer round trip and order: for valid handles `from_ptr(ptr(x))
/// == x`, `uptr(ptr(x)) == raw(x)`, and handle order is pointer order.
pub(crate) fn law_ptr(x: DdNode, y: DdNode)
    requires
        valid(x),
    ensures
        true,
{
    let p = x.ptr();
    let z = DdNode::from_ptr(p);
    let u = uptr(p);
    let cl = cudd_clean(p);
    let xr = x.regular();
    let q = y.ptr();
    proof {
        let a = x.bits();
        let pa = a as u64;
        assert(a & 0xeu32 == 0u32 ==> (((pa >> 4u64) << 4u64) | (pa & 1u64)) as u32 == a) by (bit_vector)
            requires
                pa == a as u64,
        ;
        assert((pa & !0xfu64) == ((a & !1u32) as u64)) by (bit_vector)
            requires
                pa == a as u64,
                a & 0xeu32 == 0u32,
        ;
    }
    assert(z == x);
    assert(u == x.bits());
    assert(cl == xr.bits() as u64);
    assert((x.bits() < y.bits()) == (p < q));
}

/// The 2^28 cap is tight: without it, `from_idx` would alias. Index 2^28
/// encodes like index 0 (as a value computation; the port's
/// `debug_assert!` and `cuddAllocNode`'s arena limit prevent it).
pub proof fn law_cap_is_tight()
    ensures
        ((0x1000_0000u32 << 4u32) >> 4u32) == 0u32,
        ((0x0fff_ffffu32 << 4u32) >> 4u32) == 0x0fff_ffffu32,
{
    assert(((0x1000_0000u32 << 4u32) >> 4u32) == 0u32) by (bit_vector);
    assert(((0x0fff_ffffu32 << 4u32) >> 4u32) == 0x0fff_ffffu32) by (bit_vector);
}

} // verus!
