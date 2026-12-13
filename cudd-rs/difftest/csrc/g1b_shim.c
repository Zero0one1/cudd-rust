/* Shim for the G1b differential tests: Rust has no FFI type for the x87
** `long double` returned by Cudd_LdblCountMinterm, so its 80-bit encoding
** is copied into a byte buffer. */
#include <stdio.h>
#include <string.h>
#include "cudd.h"

void
g1b_ldbl_count_minterm(DdManager const *dd, DdNode *node, int nvars,
                       unsigned char out[16])
{
    long double r = Cudd_LdblCountMinterm(dd, node, nvars);
    memset(out, 0, 16);
    memcpy(out, &r, 10);
}
