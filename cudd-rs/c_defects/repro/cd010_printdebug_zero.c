/* CD-010: Cudd_PrintDebug of the zero BDD/ADD prints ": is the zero DD" instead of the documented
** statistics (doc, src_c/cudd/cuddUtil.c:286-291: "The statistics are printed if pr > 0",
** "pr = 1: prints counts of nodes and minterms").
** C location: src_c/cudd/cuddUtil.c:327-333 (Cudd_PrintDebug); same in Cudd_PrintSummary
** (src_c/cudd/cuddUtil.c:396-398).
*/
//@ build: plain
//@ expect: : is the zero DD
//@ expect: CD-010 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    printf("Cudd_PrintDebug(dd, 1, 2, 1):\n"); fflush(stdout);
    Cudd_PrintDebug(dd, Cudd_ReadOne(dd), 2, 1);
    printf("Cudd_PrintDebug(dd, 0, 2, 1) (expected \": 1 nodes 1 leaves 0 minterms\"):\n"); fflush(stdout);
    Cudd_PrintDebug(dd, Cudd_ReadLogicZero(dd), 2, 1);
    fflush(stdout);
    cd_result("CD-010", 1, "the zero DD prints no statistics (see the line above)");
    return 0;
}
