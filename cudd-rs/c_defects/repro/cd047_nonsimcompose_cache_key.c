/* CD-047: Cudd_addNonSimCompose gives a wrong result when a substituted function depends on a
** substituted variable: both cofactors w.r.t. that variable recur with the same cache key
** (the replacement relation with the variable abstracted), so the else branch reuses the
** then branch's result.
** C location: src_c/cudd/cuddCompose.c:1494-1506 (key1/key0 built by abstraction), :1464
** (cuddCacheLookup(dd,DD_ADD_NON_SIM_COMPOSE_TAG,f,key,cube)).
** Doc (cuddCompose.c:636-641): non-simultaneous composition, "the variables farther from the
** roots in the order are substituted first". With the identity order, f = x1 with x1 := x0 and
** x0 := x2 is first x0 (x1 replaced), then x2 (x0 replaced): the result must be x2.
*/
//@ build: plain
//@ expect: CD-047 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(3, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x0 = Cudd_addIthVar(dd, 0), *x1 = Cudd_addIthVar(dd, 1), *x2 = Cudd_addIthVar(dd, 2);
    Cudd_Ref(x0); Cudd_Ref(x1); Cudd_Ref(x2);
    DdNode *vec[3] = {x2, x0, x2}; /* x0 := x2, x1 := x0, x2 unchanged */
    DdNode *r = Cudd_addNonSimCompose(dd, x1, vec);
    const char *got = r == x0 ? "x0" : r == x2 ? "x2" : r == Cudd_ReadOne(dd) ? "1" : r == Cudd_ReadZero(dd) ? "0" : "other";
    printf("NonSimCompose(f = x1; x0 := x2, x1 := x0) = %s (expected x2)\n", got);
    cd_result("CD-047", r != x2, "result %s instead of x2", got);
    return 0;
}
