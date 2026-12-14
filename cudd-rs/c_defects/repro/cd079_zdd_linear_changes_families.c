/* CD-079: Cudd_zddReduceHeap accepts CUDD_REORDER_LINEAR / LINEAR_CONVERGE (not among the
** documented ZDD methods) and runs the ZDD linear sifting (cuddZddLinearSifting), whose
** linear transform is not a valid ZDD transformation: the represented families change.
** C location: src_c/cudd/cuddZddReord.c:181-186 (dispatch), src_c/cudd/cuddZddLin.c
** (cuddZddLinearInPlace).
*/
//@ build: plain
//@ expect: CD-079 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    int ms[2] = {CUDD_REORDER_LINEAR, CUDD_REORDER_LINEAR_CONVERGE}, bad = 0;
    for (int k = 0; k < 2; k++) {
        DdManager *dd = Cudd_Init(0, 2, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
        DdNode *b = Cudd_ReadOne(dd); Cudd_Ref(b);
        DdNode *t = Cudd_zddChange(dd, b, 0); Cudd_Ref(t);
        DdNode *f = Cudd_zddChange(dd, t, 1); Cudd_Ref(f); /* {{0,1}} */
        Cudd_RecursiveDerefZdd(dd, t); Cudd_RecursiveDerefZdd(dd, b);
        printf("method %d before: ", ms[k]); fflush(stdout); Cudd_zddPrintMinterm(dd, f);
        int r = Cudd_zddReduceHeap(dd, ms[k], 0);
        printf("returned %d, after: ", r); fflush(stdout); Cudd_zddPrintMinterm(dd, f);
        /* Is {0,1} still a member? Subset1 w.r.t. 0 and then 1 is non-empty iff it is. */
        DdNode *s = Cudd_zddSubset1(dd, f, 0); Cudd_Ref(s);
        DdNode *s2 = Cudd_zddSubset1(dd, s, 1); Cudd_Ref(s2);
        int both = (s2 != Cudd_ReadZero(dd));
        printf("{0,1} in family after reordering: %d (expected 1)\n", both);
        if (r != 0 && !both) bad++;
        Cudd_Quit(dd);
    }
    cd_result("CD-079", bad == 2, "ZDD linear sifting turns {{0,1}} into another family (%d of 2 methods)", bad);
    return 0;
}
