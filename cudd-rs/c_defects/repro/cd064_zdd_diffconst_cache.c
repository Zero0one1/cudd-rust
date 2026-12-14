/* CD-064: Cudd_zddDiffConst stores DD_NON_CONSTANT in the computed table under the tag of
** cuddZddDiff; the next lookup of the same pair "reclaims" Cudd_Regular(DD_NON_CONSTANT)
** and dereferences address 0 -> SIGSEGV.
** C location: src_c/cudd/cuddZddSetop.c:259 (insert), src_c/cudd/cuddCache.c:558 (reclaim).
*/
//@ build: plain
//@ expect: CD-064 REPRODUCED
#include "repro.h"
#include "cudd.h"

static void run(void *arg) {
    (void) arg;
    DdManager *dd = Cudd_Init(0, 4, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *a = Cudd_zddIthVar(dd, 0); Cudd_Ref(a);
    DdNode *b = Cudd_zddIthVar(dd, 1); Cudd_Ref(b);
    DdNode *u = Cudd_zddUnion(dd, a, b); Cudd_Ref(u);
    DdNode *r1 = Cudd_zddDiffConst(dd, u, b);
    printf("first zddDiffConst returned %p\n", (void *) r1); fflush(stdout);
    DdNode *r2 = Cudd_zddDiffConst(dd, u, b);
    printf("second zddDiffConst returned %p\n", (void *) r2);
}

int main(void) {
    cd_outcome o = repro_child(run, NULL, 20);
    printf("child %s (expected: normal exit, both calls returning the same value)\n", cd_describe(o));
    cd_result("CD-064", o.sig == SIGSEGV || o.sig == SIGBUS, "second identical Cudd_zddDiffConst crashes: %s", cd_describe(o));
    return 0;
}
