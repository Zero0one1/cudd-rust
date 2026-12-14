/* CD-088: after linear sifting (CUDD_REORDER_LINEAR) the projection functions of the
** transformed variables are no longer single nodes: cuddLinearInPlace rewrites vars[x] as
** x XOR y, whose internal nodes carry references that belong to no user DD. Cudd_CheckZeroRef,
** documented as "checks the unique table for nodes with non-zero reference counts ... normally
** called before Cudd_Quit to make sure that there are no memory leaks due to missing
** Cudd_RecursiveDeref's", only exempts vars[i] itself and therefore reports leaks although
** every user reference has been released.
** C location: src_c/cudd/cuddRef.c:447-463 (Cudd_CheckZeroRef), src_c/cudd/cuddLinear.c
** (cuddLinearInPlace changes the projection functions).
*/
//@ build: plain
//@ expect: CD-088 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(6, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x[6];
    for (int i = 0; i < 6; i++) x[i] = Cudd_bddIthVar(dd, i);
    DdNode *f = Cudd_bddXor(dd, x[0], x[3]); Cudd_Ref(f);
    DdNode *t = Cudd_bddXor(dd, x[1], x[4]); Cudd_Ref(t);
    DdNode *g = Cudd_bddAnd(dd, f, t); Cudd_Ref(g);
    DdNode *a = Cudd_bddAnd(dd, x[2], x[5]); Cudd_Ref(a);
    DdNode *h = Cudd_bddOr(dd, g, a); Cudd_Ref(h);
    printf("CheckZeroRef before reordering (user refs held): %d\n", Cudd_CheckZeroRef(dd));
    int r = Cudd_ReduceHeap(dd, CUDD_REORDER_LINEAR, 0);
    printf("Cudd_ReduceHeap(LINEAR) -> %d; projection DAG sizes:", r);
    for (int i = 0; i < 6; i++) printf(" %d", Cudd_DagSize(Cudd_bddIthVar(dd, i)));
    printf("\n");
    Cudd_RecursiveDeref(dd, f); Cudd_RecursiveDeref(dd, t); Cudd_RecursiveDeref(dd, g);
    Cudd_RecursiveDeref(dd, a); Cudd_RecursiveDeref(dd, h);
    int z = Cudd_CheckZeroRef(dd);
    printf("all user references released: Cudd_CheckZeroRef = %d (expected 0)\n", z);
    cd_result("CD-088", z != 0, "Cudd_CheckZeroRef reports %d referenced nodes after linear sifting", z);
    return 0;
}
