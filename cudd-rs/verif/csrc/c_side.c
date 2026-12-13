/* C side of the C-vs-Rust equivalence harnesses (VERIF-1).
 * Uses the real macros of src_c/cudd/cuddInt.h; Cudd_Prime comes from the
 * real src_c/cudd/cuddTable.c. Both files are preprocessed by
 * verif/run_ffi.sh with the reference build's config.h (64-bit pointers). */
#include "cuddInt.h"

/* Pseudo pointer of a Rust handle n: (n >> 1) << 4 | (n & 1). */
static DdNode *as_ptr(unsigned long long p) { return (DdNode *) (ptruint) p; }

unsigned c_ddHash(unsigned long long f, unsigned long long g, int s)
{
    return ddHash(as_ptr(f), as_ptr(g), s);
}

/* Slot computed by cuddCacheLookup2 / cuddCacheInsert2. */
unsigned c_cache_posn2(unsigned long long op, unsigned long long f,
                       unsigned long long g, int shift)
{
    return ddCHash2(op, as_ptr(f), as_ptr(g), shift);
}

/* Slot computed by cuddCacheLookup / cuddCacheInsert (3 operands + tag). */
unsigned c_cache_posn3(unsigned long long op, unsigned long long f,
                       unsigned long long g, unsigned long long h, int shift)
{
    ptruint uf, ug, uh;
    uf = (ptruint) as_ptr(f) | (op & 0xe);
    ug = (ptruint) as_ptr(g) | (op >> 4);
    uh = (ptruint) as_ptr(h);
    return ddCHash2(uh, uf, ug, shift);
}

/* Kani's c-ffi cannot link Rust declarations of `void` C functions (it
 * declares them as returning a unit struct), so void Apa functions are
 * called through int-returning wrappers. */
int c_ApaShiftRight(int digits, DdApaDigit in, DdConstApaNumber a, DdApaNumber b)
{
    Cudd_ApaShiftRight(digits, in, a, b);
    return 0;
}

int c_ApaPowerOfTwo(int digits, DdApaNumber number, int power)
{
    Cudd_ApaPowerOfTwo(digits, number, power);
    return 0;
}
