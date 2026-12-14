/* CD-024: Cudd_bddAndAbstract reads cube->index through a complemented cube pointer.
** C location: src_c/cudd/cuddAndAbs.c:228 (cuddBddAndAbstractRecur: topcube = perm[cube->index]
** without Cudd_Regular); same pattern in cuddSolve.c:213 (cuddSolveEqnRecur: Y->index).
** The sibling Cudd_bddExistAbstract checks the cube and returns NULL ("Can only abstract
** positive cubes"); AndAbstract does not and crashes.
*/
//@ build: plain
//@ expect: CD-024 REPRODUCED
#include "repro.h"
#include "cudd.h"

static void run(void *arg) {
    (void) arg;
    DdManager *dd = Cudd_Init(3, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x1 = Cudd_bddIthVar(dd, 1), *x2 = Cudd_bddIthVar(dd, 2);
    DdNode *f = Cudd_bddXor(dd, x1, x2); Cudd_Ref(f);
    DdNode *e = Cudd_bddExistAbstract(dd, f, Cudd_Not(x1));
    printf("Cudd_bddExistAbstract(f, !x1) -> %s (rejects the cube)\n", e ? "node" : "NULL"); fflush(stdout);
    DdNode *r = Cudd_bddAndAbstract(dd, f, Cudd_ReadOne(dd), Cudd_Not(x1));
    printf("Cudd_bddAndAbstract(f, 1, !x1) -> %s\n", r ? "node" : "NULL");
}

int main(void) {
    cd_outcome o = repro_child(run, NULL, 20);
    printf("child %s (expected: NULL or a result, no crash)\n", cd_describe(o));
    cd_result("CD-024", o.sig == SIGSEGV || o.sig == SIGBUS, "Cudd_bddAndAbstract with complemented cube: %s", cd_describe(o));
    return 0;
}
