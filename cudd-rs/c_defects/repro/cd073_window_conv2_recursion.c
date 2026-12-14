/* CD-073: ddWindowConv2 calls itself with unchanged arguments when high - low < 1
** (it should call/return like ddWindow2): unbounded recursion until the stack overflows.
** Reached by CUDD_REORDER_WINDOW2_CONV on a group (or range) that spans a single level, e.g. a
** group of size 2 over a single existing variable.
** C location: src_c/cudd/cuddWindow.c:249 (ddWindowConv2).
*/
//@ build: plain
//@ expect: CD-073 REPRODUCED
#include "repro.h"
#include "mtr.h" /* before cudd.h: cudd.h declares the MtrNode functions only after mtr.h */
#include "cudd.h"

static void run(void *arg) {
    (void) arg;
    DdManager *dd = Cudd_Init(1, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    Cudd_MakeTreeNode(dd, 0, 2, MTR_DEFAULT);
    DdNode *x = Cudd_bddIthVar(dd, 0);
    Cudd_Ref(x);
    int r = Cudd_ReduceHeap(dd, CUDD_REORDER_WINDOW2_CONV, 0);
    printf("Cudd_ReduceHeap(WINDOW2_CONV) -> %d\n", r);
}

int main(void) {
    cd_outcome o = repro_child(run, NULL, 30);
    printf("child %s (expected: normal exit; a 1-level window has nothing to permute)\n", cd_describe(o));
    cd_result("CD-073", o.sig == SIGSEGV || o.sig == SIGBUS, "WINDOW2_CONV on a 1-level window: %s", cd_describe(o));
    return 0;
}
