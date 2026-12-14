/* CD-068: ZDD division by the empty family (g = 0) is not a terminal case: cuddZddDivide,
** cuddZddDivideF, cuddZddWeakDiv and cuddZddWeakDivF take v = g->index, which for the constant 0
** is CUDD_CONST_INDEX, and compute cofactors with respect to that "variable"
** (cuddZddSubset1/0 -> cuddZddGetNode with index CUDD_CONST_INDEX -> unique-table resizing for a
** variable that does not exist: a huge allocation, out-of-memory exit or crash).
** C location: src_c/cudd/cuddZddFuncs.c:1139 (cuddZddDivide: v = (int) g->index), :747
** (cuddZddWeakDiv), and the same line in cuddZddDivideF / cuddZddWeakDivF.
** The child runs with a 2 GB address-space limit.
*/
//@ build: plain
//@ timeout: 120
//@ expect: CD-068 REPRODUCED
//@ expect: out of memory allocating
#include "repro.h"
#include "cudd.h"

static void run(void *arg) {
    int which = *(int *) arg;
    cd_limit_memory((size_t) 2 << 30);
    DdManager *dd = Cudd_Init(0, 3, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *f = Cudd_zddChange(dd, Cudd_ReadOne(dd), 0); Cudd_Ref(f); /* {{0}} */
    DdNode *g = Cudd_ReadZero(dd);
    DdNode *r = which == 0 ? Cudd_zddDivide(dd, f, g) : which == 1 ? Cudd_zddDivideF(dd, f, g)
              : which == 2 ? Cudd_zddWeakDiv(dd, f, g) : Cudd_zddWeakDivF(dd, f, g);
    printf("returned %s, error code %d, ZDD variables now %d\n", r ? "a node" : "NULL", Cudd_ReadErrorCode(dd), Cudd_ReadZddSize(dd));
}

int main(void) {
    const char *names[4] = {"Cudd_zddDivide", "Cudd_zddDivideF", "Cudd_zddWeakDiv", "Cudd_zddWeakDivF"};
    int bad = 0;
    for (int k = 0; k < 4; k++) {
        cd_outcome o = repro_child(run, &k, 60);
        int ok = o.exited && o.code == 0;
        printf("%s({{0}}, empty): child %s\n", names[k], cd_describe(o));
        if (!ok) bad++;
    }
    cd_result("CD-068", bad > 0, "%d of 4 division functions fail abnormally on the empty divisor (expected: a defined result or NULL with an error code)", bad);
    return 0;
}
