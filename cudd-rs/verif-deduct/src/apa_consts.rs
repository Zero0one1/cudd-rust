//! Constants of `cudd/src/cudd/apa.rs` whose values need a bit-vector proof
//! (Verus cannot evaluate `1 << DD_APA_BITS` in a later constant's body).
//! Kept in their own module so that a module-level `broadcast use` in
//! `apa.rs` can expose their values without a definition cycle.
use vstd::prelude::*;

verus! {

/// Type of digits of arbitrary-precision integers (`DdApaDigit`).
pub type DdApaDigit = u32;
/// Type used for intermediate results (`DdApaDoubleDigit`).
pub type DdApaDoubleDigit = u64;

/// Number of bits in a digit (`DD_APA_BITS`).
pub const DD_APA_BITS: i32 = 32;
/// Base of the digits (`DD_APA_BASE`).
pub const DD_APA_BASE: DdApaDoubleDigit = 1 << DD_APA_BITS;

pub broadcast proof fn lemma_apa_base()
    ensures
        #[trigger] DD_APA_BASE == 0x1_0000_0000u64,
{
    assert((1u64 << 32i32) == 0x1_0000_0000u64) by (bit_vector);
}

} // verus!
