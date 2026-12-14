/* CD-039: Cudd_SplitSet with m larger than the number of minterms of S (but <= 2^n) recurses
** until the stack overflows. The doc only says m must not exceed 2^n ("If m is greater than
** 2^n, NULL is returned"); an infeasible m below 2^n is not rejected.
** C location: src_c/cudd/cuddSplit.c:133 (only m > max is rejected), 176-184 (no m > num
** check before cuddSplitSetRecur), cuddSplitSetRecur at 224 (333-336 / 356-359 recurse on the
** missing difference forever).
*/
//@ build: plain
//@ expect: CD-039 REPRODUCED
#include "repro.h"
#include "cudd.h"

static void run(void *arg) {
    (void) arg;
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x[2] = {Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1)};
    printf("Cudd_SplitSet(S = x1 (2 minterms), vars x0 x1, m = 3)\n"); fflush(stdout);
    DdNode *r = Cudd_SplitSet(dd, x[1], x, 2, 3.0);
    printf("returned %s\n", r ? "node" : "NULL");
}

int main(void) {
    cd_outcome o = repro_child(run, NULL, 30);
    printf("child %s (expected: NULL, since S has only 2 minterms)\n", cd_describe(o));
    cd_result("CD-039", o.sig == SIGSEGV || o.sig == SIGBUS || o.timedout, "infeasible m: %s", cd_describe(o));
    return 0;
}
