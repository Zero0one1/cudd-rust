/* CD-050: Cudd_addRoundOff caches on f only (cuddCacheLookup1 keyed by Cudd_addRoundOff), not on
** the number of digits N, so a second call with another N returns the first call's result.
** C location: src_c/cudd/cuddAddNeg.c:238-239 (cuddCacheLookup1(dd, Cudd_addRoundOff, f)).
** Trigger: f = x0 ? 2.0 : 0.123; RoundOff(f, 0) then RoundOff(f, 2) (expected x0 ? 2 : 0.13).
*/
//@ build: plain
//@ expect: CD-050 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(1, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x0 = Cudd_addIthVar(dd, 0); Cudd_Ref(x0);
    DdNode *c2 = Cudd_addConst(dd, 2.0); Cudd_Ref(c2);
    DdNode *c1 = Cudd_addConst(dd, 0.123); Cudd_Ref(c1);
    DdNode *f = Cudd_addIte(dd, x0, c2, c1); Cudd_Ref(f);
    DdNode *r0 = Cudd_addRoundOff(dd, f, 0); Cudd_Ref(r0);
    DdNode *r2 = Cudd_addRoundOff(dd, f, 2); Cudd_Ref(r2);
    int in0[1] = {0};
    double v0 = Cudd_V(Cudd_Eval(dd, r0, in0)), v2 = Cudd_V(Cudd_Eval(dd, r2, in0));
    printf("RoundOff(f, 0) at x0=0: %g\n", v0);
    printf("RoundOff(f, 2) at x0=0: %g (expected 0.13)\n", v2);
    cd_result("CD-050", r0 == r2 && v2 != 0.13, "RoundOff(f, 2) returned the RoundOff(f, 0) result");
    return 0;
}
