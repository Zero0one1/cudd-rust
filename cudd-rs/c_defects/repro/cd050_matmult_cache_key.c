/* CD-050: Cudd_addMatrixMultiply keys its computed-table entries on (A, B) only, not on the
** summation variables z, so a later call with a different z returns an earlier call's result.
** C location: src_c/cudd/cuddMatMult.c:378-380 (cuddCacheLookup2(dd, addMMRecur, A, B)) and the
** matching cuddCacheInsert2 in addMMRecur.
** Trigger: A = (x0 XNOR x1), B = 1. Sum over {x0,x1} = 2; then sum over {x1} must be 1.
*/
//@ build: plain
//@ expect: CD-050 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x0 = Cudd_addIthVar(dd, 0), *x1 = Cudd_addIthVar(dd, 1);
    Cudd_Ref(x0); Cudd_Ref(x1);
    DdNode *A = Cudd_addApply(dd, Cudd_addXnor, x0, x1); Cudd_Ref(A);
    DdNode *B = Cudd_ReadOne(dd);
    DdNode *z2[2] = {x0, x1}, *z1[1] = {x1};
    DdNode *r1 = Cudd_addMatrixMultiply(dd, A, B, z2, 2); Cudd_Ref(r1);
    DdNode *r2 = Cudd_addMatrixMultiply(dd, A, B, z1, 1); Cudd_Ref(r2);
    /* Fresh manager: the second product alone. */
    DdManager *d2 = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *y0 = Cudd_addIthVar(d2, 0), *y1 = Cudd_addIthVar(d2, 1);
    Cudd_Ref(y0); Cudd_Ref(y1);
    DdNode *A2 = Cudd_addApply(d2, Cudd_addXnor, y0, y1); Cudd_Ref(A2);
    DdNode *w1[1] = {y1};
    DdNode *r3 = Cudd_addMatrixMultiply(d2, A2, Cudd_ReadOne(d2), w1, 1); Cudd_Ref(r3);
    printf("MM(A,1,{x0,x1}) = %s %g\n", Cudd_IsConstant(r1) ? "const" : "non-const", Cudd_IsConstant(r1) ? Cudd_V(r1) : -1);
    printf("then MM(A,1,{x1}) = %s %g (expected constant 1)\n", Cudd_IsConstant(r2) ? "const" : "non-const", Cudd_IsConstant(r2) ? Cudd_V(r2) : -1);
    printf("MM(A,1,{x1}) in a fresh manager = %s %g\n", Cudd_IsConstant(r3) ? "const" : "non-const", Cudd_IsConstant(r3) ? Cudd_V(r3) : -1);
    cd_result("CD-050", Cudd_IsConstant(r2) && Cudd_V(r2) == 2.0 && Cudd_IsConstant(r3) && Cudd_V(r3) == 1.0,
              "second product reuses the first (z = {x0,x1}) result");
    return 0;
}
