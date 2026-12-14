/* CD-021: Cudd_EpdCountMinterm of the zero function computes max - max with EpdSubtract3, and
** EpdNormalize turns the exact 0.0 into the normalised mantissa 1.0 with binary exponent -1023, so a
** tiny non-zero count (2^-1023) is returned instead of 0.
** C locations: src_c/cudd/cuddUtil.c:697-698 (Cudd_EpdCountMinterm), src_c/epd/epd.c:802-817
** (EpdNormalize has no zero case).
*/
//@ build: plain
//@ expect: CD-021 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include "epd.h"
#include "epdInt.h"

int main(void) {
    DdManager *dd = Cudd_Init(3, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    EpDouble e;
    int r = Cudd_EpdCountMinterm(dd, Cudd_ReadLogicZero(dd), 3, &e);
    printf("Cudd_EpdCountMinterm(0, 3) = %d; mantissa %g, binary exponent %d, EpdIsZero = %d (expected 0, i.e. EpdIsZero = 1)\n",
           r, e.type.value, e.exponent, EpdIsZero(&e));
    EpDouble one;
    Cudd_EpdCountMinterm(dd, Cudd_ReadOne(dd), 3, &one);
    printf("for comparison Cudd_EpdCountMinterm(1, 3): mantissa %g, binary exponent %d (= 8)\n", one.type.value, one.exponent);
    cd_result("CD-021", !EpdIsZero(&e), "the count of the zero function is the non-zero %g * 2^%d", e.type.value, e.exponent);
    return 0;
}
