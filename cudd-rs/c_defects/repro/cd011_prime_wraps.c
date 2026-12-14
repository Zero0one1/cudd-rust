/* CD-011: Cudd_Prime tests divisors while (unsigned)(i * i) <= p. Above 65535^2 the 32-bit square
** wraps, so every prime there is rejected, the search wraps past 2^32 and returns 1.
** Also Cudd_Prime(2) == 3 and Cudd_Prime(0) == 1 (even numbers are never prime).
** C location: src_c/cudd/cuddTable.c:154 (Cudd_Prime). Used by CUDD only for small table sizes.
*/
//@ build: plain
//@ timeout: 300
//@ expect: CD-011 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    unsigned r = Cudd_Prime(4294967291u); /* largest 32-bit prime */
    printf("Cudd_Prime(4294967291) = %u (expected 4294967291)\n", r);
    printf("Cudd_Prime(2) = %u (expected 2), Cudd_Prime(0) = %u (expected 2), Cudd_Prime(100) = %u\n",
           Cudd_Prime(2), Cudd_Prime(0), Cudd_Prime(100));
    cd_result("CD-011", r != 4294967291u, "the trial-division square wraps above 65535^2");
    return 0;
}
