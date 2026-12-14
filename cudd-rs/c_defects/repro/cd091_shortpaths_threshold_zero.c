/* CD-091: Cudd_SubsetShortPaths, Cudd_SupersetShortPaths, Cudd_SubsetCompress and
** Cudd_SupersetCompress fail (NULL, CUDD_INTERNAL_ERROR, "All computations are bogus ...")
** when the threshold is below the length of the shortest path, e.g. threshold 0, although the
** constant 0 (resp. 1) is a valid subset (superset) within any threshold.
** C location: src_c/cudd/cuddSubsetSP.c:383-387 (CreatePathTable/BuildSubsetBdd root check).
*/
//@ build: plain
//@ expect: CD-091 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, 256, 4096, 0);
    DdNode *f = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1)); Cudd_Ref(f);
    DdNode *r1 = Cudd_SubsetShortPaths(dd, f, 2, 0, 0);
    int e1 = Cudd_ReadErrorCode(dd); Cudd_ClearErrorCode(dd);
    DdNode *r2 = Cudd_SubsetCompress(dd, f, 2, 0);
    int e2 = Cudd_ReadErrorCode(dd); Cudd_ClearErrorCode(dd);
    DdNode *g = Cudd_Not(f);
    DdNode *r3 = Cudd_SupersetShortPaths(dd, g, 2, 0, 0);
    int e3 = Cudd_ReadErrorCode(dd); Cudd_ClearErrorCode(dd);
    printf("SubsetShortPaths(x0&x1, 2, 0, 0) = %p, error %d\n", (void *) r1, e1);
    printf("SubsetCompress(x0&x1, 2, 0) = %p, error %d\n", (void *) r2, e2);
    printf("SupersetShortPaths(!(x0&x1), 2, 0, 0) = %p, error %d\n", (void *) r3, e3);
    printf("expected: a subset/superset within the threshold (e.g. 0 / 1), error 0 (CUDD_INTERNAL_ERROR = %d)\n", CUDD_INTERNAL_ERROR);
    cd_result("CD-091", !r1 && !r2 && !r3 && e1 == CUDD_INTERNAL_ERROR && e2 == CUDD_INTERNAL_ERROR && e3 == CUDD_INTERNAL_ERROR,
              "threshold 0 makes ShortPaths/Compress fail with CUDD_INTERNAL_ERROR");
    return 0;
}
