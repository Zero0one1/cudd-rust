/* CD-009: Cudd_addNewVarAtLevel (and Cudd_bddNewVarAtLevel) with level >= size call
** Cudd_addIthVar(dd, level): the new variable gets index `level` and every index between the old
** size and `level` is created as well.
** Doc (src_c/cudd/cuddAPI.c:130-131): "The new variable has an index equal to the largest previous
** index plus 1 and is positioned at the specified level in the order."
** C location: src_c/cudd/cuddAPI.c:151 (ADD), src_c/cudd/cuddAPI.c:220 (BDD).
*/
//@ build: plain
//@ expect: CD-009 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *v = Cudd_addNewVarAtLevel(dd, 3);
    printf("empty manager, Cudd_addNewVarAtLevel(dd, 3): index %u, manager size %d (expected index 0, size 1)\n",
           Cudd_NodeReadIndex(v), Cudd_ReadSize(dd));
    DdManager *d2 = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *b = Cudd_bddNewVarAtLevel(d2, 2);
    printf("empty manager, Cudd_bddNewVarAtLevel(dd, 2): index %u, manager size %d (expected index 0, size 1)\n",
           Cudd_NodeReadIndex(b), Cudd_ReadSize(d2));
    cd_result("CD-009", Cudd_NodeReadIndex(v) != 0 || Cudd_ReadSize(dd) != 1,
              "level beyond the size creates index = level and the variables in between");
    return 0;
}
