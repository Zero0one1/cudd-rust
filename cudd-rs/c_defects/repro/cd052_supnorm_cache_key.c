/* CD-052: Cudd_EqualSupNorm caches successes on (f, g) without the tolerance, so a later call with
** a smaller tolerance answers 1 from the cache.
** C location: src_c/cudd/cuddSat.c:796-801 (cuddCacheLookup2(dd, Cudd_EqualSupNorm, f, g)) and the
** insert after the recursion.
** Trigger: f = x0 ? 1.25 : 1.0, g = 1: tolerance 0.5 gives 1; then tolerance 0.1 must give 0.
*/
//@ build: plain
//@ expect: CD-052 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(1, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x0 = Cudd_addIthVar(dd, 0); Cudd_Ref(x0);
    DdNode *a = Cudd_addConst(dd, 1.25); Cudd_Ref(a);
    DdNode *g = Cudd_addConst(dd, 1.0); Cudd_Ref(g);
    DdNode *f = Cudd_addIte(dd, x0, a, g); Cudd_Ref(f);
    int fresh;
    {   DdManager *d2 = Cudd_Init(1, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
        DdNode *y0 = Cudd_addIthVar(d2, 0); Cudd_Ref(y0);
        DdNode *b = Cudd_addConst(d2, 1.25); Cudd_Ref(b);
        DdNode *h = Cudd_addConst(d2, 1.0); Cudd_Ref(h);
        DdNode *f2 = Cudd_addIte(d2, y0, b, h); Cudd_Ref(f2);
        fresh = Cudd_EqualSupNorm(d2, f2, h, 0.1, 0); }
    int r1 = Cudd_EqualSupNorm(dd, f, g, 0.5, 0);
    int r2 = Cudd_EqualSupNorm(dd, f, g, 0.1, 0);
    printf("EqualSupNorm(f, 1, 0.5) = %d (expected 1)\n", r1);
    printf("then EqualSupNorm(f, 1, 0.1) = %d (expected 0; fresh manager gives %d)\n", r2, fresh);
    cd_result("CD-052", r1 == 1 && r2 == 1 && fresh == 0, "the tolerance is not part of the cache key");
    return 0;
}
