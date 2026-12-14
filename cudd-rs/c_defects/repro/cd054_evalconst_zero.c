/* CD-054: Cudd_addEvalConst(f = 0, g constant) returns g instead of the documented background.
** The terminal test `f == DD_ONE(dd) || cuddIsConstant(g)` comes before `f == DD_ZERO(dd)`.
** C location: src_c/cudd/cuddAddIte.c:252-257; doc src_c/cudd/cuddAddIte.c:223-225
** ("If f is identically 0, the check is assumed to be successful, and the background value is
** returned").
*/
//@ build: plain
//@ expect: CD-054 REPRODUCED
#include "repro.h"
#include "cuddInt.h"

int main(void) {
    DdManager *dd = Cudd_Init(1, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *g = Cudd_addConst(dd, 5.0); Cudd_Ref(g);
    DdNode *r = Cudd_addEvalConst(dd, Cudd_ReadZero(dd), g);
    printf("addEvalConst(0, 5) = %s%g (expected the background %g)\n", r == DD_NON_CONSTANT ? "NON_CONSTANT " : "",
           r != DD_NON_CONSTANT ? Cudd_V(r) : 0.0, Cudd_V(Cudd_ReadBackground(dd)));
    cd_result("CD-054", r == g, "returns g, not the background");
    return 0;
}
