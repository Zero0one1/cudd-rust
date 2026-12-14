/* CD-037: Cudd_bddLargestPrimeUnate(0, phases) returns the constant 1, which is not an implicant
** of 0 (doc: "Finds a largest prime implicant of a unate function").
** C location: src_c/cudd/cuddSat.c:1683-1690 (ddGetLargestCubeUnate starts with res = DD_ONE and
** never enters its loop for a constant f); entry point Cudd_bddLargestPrimeUnate at 910.
*/
//@ build: plain
//@ expect: CD-037 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *phase = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1)); Cudd_Ref(phase);
    DdNode *r = Cudd_bddLargestPrimeUnate(dd, Cudd_ReadLogicZero(dd), phase);
    printf("LargestPrimeUnate(0) = %s (expected 0 / no implicant)\n",
           r == NULL ? "NULL" : r == Cudd_ReadOne(dd) ? "1" : r == Cudd_ReadLogicZero(dd) ? "0" : "other");
    cd_result("CD-037", r == Cudd_ReadOne(dd), "returns 1, which does not imply 0");
    return 0;
}
