/* CD-053: Cudd_EqualSupNorm tests |f - g| < tolerance, while its doc says "less than or equal".
** C location: src_c/cudd/cuddSat.c:780 (ddEqualVal), src_c/cudd/cuddInt.h:893
** (#define ddEqualVal(x,y,e) (ddAbs((x)-(y))<(e))); doc src_c/cudd/cuddSat.c:752-754.
** Trigger: f = 1, g = 1.5, tolerance 0.5: the difference equals the tolerance.
*/
//@ build: plain
//@ expect: CD-053 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *f = Cudd_addConst(dd, 1.0); Cudd_Ref(f);
    DdNode *g = Cudd_addConst(dd, 1.5); Cudd_Ref(g);
    int r = Cudd_EqualSupNorm(dd, f, g, 0.5, 0);
    printf("EqualSupNorm(1, 1.5, 0.5) = %d (expected 1: sup norm 0.5 <= 0.5)\n", r);
    cd_result("CD-053", r == 0, "difference equal to the tolerance is reported as unequal");
    return 0;
}
