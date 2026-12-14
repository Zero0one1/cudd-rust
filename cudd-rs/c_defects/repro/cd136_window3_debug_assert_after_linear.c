/* CD-136: the DD_DEBUG assertions `table->keys - table->isolated == size` at the end of
** ddPermuteWindow3/4 fail after linear sifting: a -DDD_DEBUG build of CUDD aborts in
** Cudd_ReduceHeap(WINDOW3_CONV) after Cudd_ReduceHeap(LINEAR_CONVERGE) on ordinary BDDs. Release
** builds skip the check (the window code then keeps an order whose live-node count differs from
** the size it compared), so the C library is internally inconsistent about its own invariant.
** Without the linear step the same BDDs pass.
** C location: src_c/cudd/cuddWindow.c:396-398 (ddPermuteWindow3), :795-797 (ddPermuteWindow4).
**
** Needs the -DDD_DEBUG library: c_defects/build-c-debug.sh, then
**   gcc -O1 -g -I c_defects/repro -I src_c/{cudd,mtr,st,epd,util} -I $CBUILD \
**       cd136_window3_debug_assert_after_linear.c $CDEBUG/lib/libcudd.a -lm
** run_all.sh has no "debug" build kind, so this file is skipped there.
*/
//@ build: debug
//@ expect: CD-136 REPRODUCED
#include "repro.h"
#include "cudd.h"

static int linear;
static void run(void *arg) {
    (void) arg;
    int n = 8;
    unsigned s = 1;
    DdManager *dd = Cudd_Init(n, 0, 256, 4096, 0);
    for (int k = 0; k < 4; k++) { /* 4 random sums of 6 random cubes, kept referenced */
        DdNode *f = Cudd_ReadLogicZero(dd); Cudd_Ref(f);
        for (int c = 0; c < 6; c++) {
            DdNode *cu = Cudd_ReadOne(dd); Cudd_Ref(cu);
            for (int i = 0; i < n; i++) {
                s = s * 1103515245u + 12345u;
                int r = (s >> 16) % 3;
                if (r == 2) continue;
                DdNode *v = Cudd_bddIthVar(dd, i);
                DdNode *t = Cudd_bddAnd(dd, cu, r ? v : Cudd_Not(v)); Cudd_Ref(t);
                Cudd_RecursiveDeref(dd, cu); cu = t;
            }
            s = s * 1103515245u + 12345u;
            DdNode *t = ((s >> 16) & 1) ? Cudd_bddOr(dd, f, cu) : Cudd_bddXor(dd, f, cu); Cudd_Ref(t);
            Cudd_RecursiveDeref(dd, f); Cudd_RecursiveDeref(dd, cu); f = t;
        }
    }
    if (linear) printf("  LINEAR_CONVERGE -> %d\n", Cudd_ReduceHeap(dd, CUDD_REORDER_LINEAR_CONVERGE, 0));
    fflush(stdout);
    printf("  WINDOW3_CONV -> %d\n", Cudd_ReduceHeap(dd, CUDD_REORDER_WINDOW3_CONV, 0));
}

int main(void) {
    linear = 0;
    printf("control (no linear sifting):\n");
    cd_outcome c = repro_child(run, NULL, 30);
    printf("  child %s\n", cd_describe(c));
    linear = 1;
    printf("after linear sifting:\n");
    cd_outcome o = repro_child(run, NULL, 30);
    printf("  child %s (expected: normal exit)\n", cd_describe(o));
    cd_result("CD-136", c.exited && c.code == 0 && o.sig == SIGABRT,
              "DD_DEBUG assertion keys - isolated == size fails in ddPermuteWindow3 after linear sifting");
    return 0;
}
