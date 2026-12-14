/* CD-013: st_strhash returns ((val < 0) ? -val : val) % modulus. For a string whose hash is exactly
** INT_MIN the negation overflows (UB) and in practice stays INT_MIN, so the bin index is negative
** and st_insert writes before the bins array (heap buffer underflow). "dOhCPJ" hashes to INT_MIN;
** used as a BLIF signal name it crashes nanotrav (SIGSEGV in st_insert).
** C location: src_c/st/st.c:923 (overflowing hash), src_c/st/st.c:926 (negation), write at
** src_c/st/st.c:536 (st_insert, via ADD_DIRECT/bins[hash_val]).
*/
//@ build: san
//@ expect: CD-013 ran
//@ expect: st\.c:926.*negation of -2147483648
//@ expect: AddressSanitizer: (heap-buffer-overflow|SEGV)
#include "repro.h"
#include "st.h"

int main(void) {
    printf("CD-013 ran: st_strhash(\"dOhCPJ\", 11) = %d (expected a bin index in [0, 11))\n", st_strhash("dOhCPJ", 11));
    fflush(stdout);
    st_table *t = st_init_table((st_compare_t) strcmp, st_strhash);
    st_insert(t, (void *) "dOhCPJ", NULL);
    printf("inserted\n");
    return 0;
}
