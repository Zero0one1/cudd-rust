/* CD-012: when automatic reordering triggers while fewer than 10 nodes are live,
** cuddUniqueInter calls Cudd_ReduceHeap(dd, method, 10), which returns 1 at once (minsize test)
** without setting dd->reordered; cuddUniqueInter still returns NULL, so the caller's retry loop
** stops and the operation returns NULL with CUDD_NO_ERROR. Same for ZDDs (cuddUniqueInterZdd).
** C locations: src_c/cudd/cuddTable.c:1186-1224 (cuddUniqueInter, unconditional return(NULL) at
** 1224), src_c/cudd/cuddTable.c:1458 (ZDD), src_c/cudd/cuddReorder.c:141-142 (minsize exit).
*/
//@ build: plain
//@ expect: CD-012 REPRODUCED: BDD
//@ expect: CD-012 REPRODUCED: ZDD
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(4, 4, 256, 4096, 0);
    Cudd_AutodynEnable(dd, CUDD_REORDER_SIFT);
    Cudd_SetNextReordering(dd, 1);
    DdNode *f = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1));
    int e1 = (int) Cudd_ReadErrorCode(dd);
    printf("Cudd_bddAnd(x0, x1) = %s, error code %d, reorderings %u (expected a node)\n",
           f ? "node" : "NULL", e1, Cudd_ReadReorderings(dd));
    cd_result("CD-012", f == NULL && e1 == CUDD_NO_ERROR, "BDD: NULL without an error code");
    Cudd_AutodynEnableZdd(dd, CUDD_REORDER_SIFT);
    DdNode *z = Cudd_zddChange(dd, Cudd_ReadOne(dd), 2);
    int e2 = (int) Cudd_ReadErrorCode(dd);
    printf("Cudd_zddChange(1, 2) = %s, error code %d (expected a node)\n", z ? "node" : "NULL", e2);
    cd_result("CD-012", z == NULL && e2 == CUDD_NO_ERROR, "ZDD: NULL without an error code");
    return 0;
}
