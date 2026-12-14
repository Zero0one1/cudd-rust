/* CD-005: cuddDestroySubtables checks the variables of the range one by one and calls
** Cudd_RecursiveDeref on each projection function as soon as its variable passes the check.
** If a later variable of the range is still in use, it returns 0 ("refused") with the earlier
** projection functions already dead. The next garbage collection frees them while
** dd->vars[] still points to them, so Cudd_bddIthVar returns a recycled node.
** C location: src_c/cudd/cuddTable.c:2205-2225 (cuddDestroySubtables, deref at 2224,
** early returns at 2208/2216/2219). Internal function (cuddInt.h).
*/
//@ build: plain
//@ expect: CD-005 REPRODUCED
#include "repro.h"
#include "cuddInt.h"

int main(void) {
    int n = 6;
    DdManager *dd = Cudd_Init(n, 0, 256, 1024, 0);
    DdNode *f = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, n - 1));
    Cudd_Ref(f); /* keeps variable 5 in use */
    DdNode *v4 = Cudd_bddIthVar(dd, 4);
    printf("dead before: %u\n", Cudd_ReadDead(dd));
    int r = cuddDestroySubtables(dd, 2); /* destroy variables 4 and 5: must be refused */
    printf("cuddDestroySubtables(dd, 2) = %d (refused), dead after: %u (expected unchanged), ref of vars[4] = %d\n",
           r, Cudd_ReadDead(dd), (int) v4->ref);
    int freed = cuddGarbageCollect(dd, 1);
    printf("garbage collection freed %d node(s)\n", freed);
    /* Allocate new nodes: the free list hands out the freed projection node again. */
    DdNode *keep[64]; int k = 0;
    for (int i = 0; i < 4 && k < 64; i++)
        for (int j = i + 1; j < 4 && k < 64; j++) {
            keep[k] = Cudd_bddXor(dd, Cudd_bddIthVar(dd, i), Cudd_bddIthVar(dd, j)); Cudd_Ref(keep[k]); k++;
        }
    DdNode *x4 = Cudd_bddIthVar(dd, 4);
    printf("Cudd_bddIthVar(dd, 4): index %u, ref %d, is var %d (expected index 4, a live projection function)\n",
           Cudd_NodeReadIndex(x4), (int) Cudd_Regular(x4)->ref, Cudd_bddIsVar(dd, x4));
    fflush(stdout);
    int dc = Cudd_DebugCheck(dd);
    printf("Cudd_DebugCheck = %d\n", dc);
    cd_result("CD-005", r == 0 && (v4->ref == 0 || freed > 0) &&
              (Cudd_NodeReadIndex(x4) != 4 || !Cudd_bddIsVar(dd, x4) || dc != 0 || Cudd_Regular(x4)->ref == 0),
              "a refused destruction leaves vars[4] dead/freed but still installed");
    return 0;
}
