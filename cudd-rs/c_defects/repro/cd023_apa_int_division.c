/* CD-023: Cudd_ApaIntDivision (deprecated) divides through double. Once remainder * 2^32 exceeds
** 2^53 the partial dividend is rounded, and the quotient digit can even round up to 2^32 and wrap
** to 0. Not called inside CUDD except by Cudd_ApaCompareRatios.
** C location: src_c/cudd/cuddApa.c:325-327 (Cudd_ApaIntDivision).
*/
//@ build: plain
//@ expect: CD-023 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdApaDigit d1[2] = {0xFFFFFFFEu, 0xFFFFFFFFu}, q[2];
    unsigned r = Cudd_ApaIntDivision(2, d1, 0xFFFFFFFFu, q);
    printf("0xfffffffe_ffffffff / 0xffffffff: q = %08x_%08x, r = %08x (expected q = 00000000_ffffffff, r = fffffffe)\n",
           q[0], q[1], r);
    DdApaDigit d2[2] = {0xFFFFFFFEu, 0x12345679u};
    unsigned r2 = Cudd_ApaIntDivision(2, d2, 0xFFFFFFFFu, q);
    printf("0xfffffffe_12345679 / 0xffffffff: q = %08x_%08x, r = %08x (expected q = 00000000_ffffffff, r = 12345678)\n",
           q[0], q[1], r2);
    cd_result("CD-023", r != 0xFFFFFFFEu || r2 != 0x12345678u, "division through double is inexact");
    return 0;
}
