/* CD-099: a binary dddmp load never references the constant one (terminal entries take
** Cudd_ReadOne without Cudd_Ref) but the final loop Cudd_RecursiveDeref's every node,
** so each binary load lowers the reference count of the constant one by one.
** C location: src_c/dddmp/dddmpLoad.c:964-967 (DDDMP_TERMINAL, no Cudd_Ref; the text
** path refs at :933), src_c/dddmp/dddmpLoad.c:1169-1172 (deref of all nodes).
** Expected: the reference count of the constant one is unchanged by a load.
*/
//@ build: plain
//@ expect: CD-099 REPRODUCED
#include "repro.h"
#include "cuddInt.h"
#include "dddmp.h"

static void many_loads(void *arg) {
    (void) arg;
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    for (int k = 0; k < 200; k++) {
        DdNode *f = Dddmp_cuddBddLoad(dd, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL, DDDMP_MODE_BINARY, "f.bdd", NULL);
        Cudd_RecursiveDeref(dd, f);
        cuddGarbageCollect(dd, 1);
    }
    printf("child: 200 loads + GC done, DebugCheck %d\n", Cudd_DebugCheck(dd));
}

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *f = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1));
    Cudd_Ref(f);
    if (!Dddmp_cuddBddStore(dd, "f", f, NULL, NULL, DDDMP_MODE_BINARY, DDDMP_VARIDS, "f.bdd", NULL)) {
        printf("store failed\n");
        return 1;
    }
    DdNode *one = DD_ONE(dd);
    unsigned before = one->ref;
    for (int k = 0; k < 3; k++) {
        DdNode *g = Dddmp_cuddBddLoad(dd, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL, DDDMP_MODE_BINARY, "f.bdd", NULL);
        Cudd_RecursiveDeref(dd, g);
        printf("after binary load %d: ref(one) = %u (expected %u)\n", k + 1, (unsigned) one->ref, before);
    }
    unsigned after = one->ref;
    cd_outcome o = repro_child(many_loads, NULL, 30);
    printf("200 binary loads with GC in a fresh manager: child %s\n", cd_describe(o));
    cd_result("CD-099", after + 3 == before, "each binary load drops one reference of the constant one (%u -> %u)", before, after);
    return 0;
}
