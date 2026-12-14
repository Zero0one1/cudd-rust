/* CD-080: Cudd_SetMaxReorderings is documented as the maximum number of times reordering may be
** invoked, but only the BDD trigger in cuddUniqueInter checks and decrements maxReorderings;
** the ZDD trigger in cuddUniqueInterZdd ignores it.
** C location: src_c/cudd/cuddTable.c:1189-1199 (BDD: checked) vs :1450-1451 (ZDD: not checked).
*/
//@ build: plain
//@ expect: CD-080 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(0, 8, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    Cudd_SetMaxReorderings(dd, 0); /* no automatic reordering at all */
    Cudd_AutodynEnableZdd(dd, CUDD_REORDER_SIFT);
    Cudd_SetNextReordering(dd, 20);
    DdNode *f = Cudd_ReadZero(dd); Cudd_Ref(f);
    for (unsigned m = 0; m < 200; m++) {
        DdNode *c = Cudd_ReadOne(dd); Cudd_Ref(c);
        unsigned bits = (m * 2654435761u) >> 24;
        for (int v = 0; v < 8; v++)
            if (bits >> v & 1) { DdNode *t = Cudd_zddChange(dd, c, v); Cudd_Ref(t); Cudd_RecursiveDerefZdd(dd, c); c = t; }
        DdNode *u = Cudd_zddUnion(dd, f, c); Cudd_Ref(u);
        Cudd_RecursiveDerefZdd(dd, f); Cudd_RecursiveDerefZdd(dd, c); f = u;
    }
    unsigned r = Cudd_ReadReorderings(dd);
    printf("maxReorderings 0, ZDD autodyn: %u reorderings performed (expected 0)\n", r);
    cd_result("CD-080", r > 0, "automatic ZDD reordering ran %u times despite Cudd_SetMaxReorderings(0)", r);
    return 0;
}
