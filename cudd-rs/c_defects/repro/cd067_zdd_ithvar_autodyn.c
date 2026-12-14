/* CD-067: Cudd_zddIthVar computes the THEN child `lower` = univ[permZ[i]+1] once, before its
** retry loops. When cuddUniqueInterZdd triggers automatic ZDD reordering and the loop retries,
** `lower` belongs to the old order: the node built from it violates the variable order (an
** illegal ZDD), Cudd_DebugCheck fails, counts are wrong, and later operations can crash.
** C location: src_c/cudd/cuddAPI.c:356-360 (lower computed outside the do/while retry loop),
** and the filler loop :370-386 (j ranges over the old permZ[i]).
** The variable order starts as the identity. After the reordering inside the call the order is
** no longer the identity, so wrong counts can also come from CD-066; the signature specific to
** this defect is DebugCheck's "ZDD node has illegal children" (a node whose child is on a level
** above it). Control (scratch run): the same workload with an explicit Cudd_zddReduceHeap before
** Cudd_zddIthVar (no reordering inside the call) never reports illegal children.
*/
//@ build: plain
//@ timeout: 120
//@ expect: CD-067 REPRODUCED
//@ expect: ZDD node has illegal children
#include "repro.h"
#include "cudd.h"

static int bad, trials_with_reordering;

static void trial(void *arg) {
    int t = *(int *) arg, n = 12;
    DdManager *dd = Cudd_Init(0, n, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    srand(t + 1);
    DdNode *acc = Cudd_ReadZero(dd); Cudd_Ref(acc);
    for (int k = 0; k < 40; k++) {
        DdNode *c = Cudd_ReadOne(dd); Cudd_Ref(c);
        for (int v = 0; v < n; v++)
            if (rand() & 1) { DdNode *x = Cudd_zddChange(dd, c, v); Cudd_Ref(x); Cudd_RecursiveDerefZdd(dd, c); c = x; }
        DdNode *u = Cudd_zddUnion(dd, acc, c); Cudd_Ref(u);
        Cudd_RecursiveDerefZdd(dd, acc); Cudd_RecursiveDerefZdd(dd, c); acc = u;
    }
    Cudd_AutodynEnableZdd(dd, CUDD_REORDER_SIFT);
    Cudd_SetNextReordering(dd, 0);
    int i = rand() % n;
    DdNode *v = Cudd_zddIthVar(dd, i);
    unsigned re = Cudd_ReadReorderings(dd);
    int dc = Cudd_DebugCheck(dd);
    double cnt = v ? Cudd_zddCountDouble(dd, v) : -1;
    int wrong = dc != 0 || cnt != (double) (1 << (n - 1));
    if (wrong) printf("trial %d: zddIthVar(%d) with %u reordering(s): DebugCheck %d, %g sets (expected %d)\n",
                      t, i, re, dc, cnt, 1 << (n - 1));
    fflush(stdout);
    _exit(wrong ? 10 : re ? 11 : 12);
}

int main(void) {
    int crashed = 0;
    for (int t = 0; t < 60; t++) {
        cd_outcome o = repro_child(trial, &t, 20);
        if (o.exited && o.code == 10) bad++;
        else if (!o.exited) { crashed++; printf("trial %d: child %s\n", t, cd_describe(o)); }
        if (!(o.exited && o.code == 12)) trials_with_reordering++;
    }
    printf("%d of 60 trials reordered inside zddIthVar; %d gave an inconsistent manager or wrong family, %d crashed\n",
           trials_with_reordering, bad, crashed);
    cd_result("CD-067", bad + crashed > 0, "zddIthVar under automatic ZDD reordering builds a wrong ZDD");
    return 0;
}
