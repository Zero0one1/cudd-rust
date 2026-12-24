/* CD-171: Cudd_bddIthVar creates several variables and fails halfway. It removes them again, but unique->keys and
** unique->dead still count them: the next garbage collection aborts ("dead count != deleted").
** C location: src_c/cudd/cuddTable.c:2793-2810 (ddResizeTable).
** Expected: the counters are as before the call.
*/
//@ build: plain
//@ expect: CD-171 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void)
{
    DdManager *dd = Cudd_Init(4, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    unsigned int keys = Cudd_ReadKeys(dd), dead = Cudd_ReadDead(dd), keys1, dead1;
    /* Variable 1999: CUDD creates the variables 4 to 1999, and runs into the limit. */
    Cudd_SetMaxLive(dd, 1000);
    DdNode *x = Cudd_bddIthVar(dd, 1999);
    keys1 = Cudd_ReadKeys(dd);
    dead1 = Cudd_ReadDead(dd);
    printf("Cudd_bddIthVar(1999): %s, %d variables; before %u nodes, %u dead; after %u nodes, %u dead\n",
           x ? "ok" : "NULL", Cudd_ReadSize(dd), keys, dead, keys1, dead1);
    cd_result("CD-171", x == NULL && (keys1 != keys || dead1 != dead), "removed variables are still counted");
    return 0; /* no Cudd_Quit needed; Cudd_ReduceHeap(dd, CUDD_REORDER_SIFT, 0) aborts here */
}
