/* CD-007: the node limits (`limit` of the *Limit functions, Cudd_SetMaxLive) are checked only
** when cuddAllocNode finds the free list empty, so an operation can create up to a whole memory
** chunk (DD_MEM_CHUNK = 1022 nodes) beyond the limit and still return a result.
** Doc: "NULL if the intermediate result blows up or more new nodes than limit are required"
** (src_c/cudd/cuddBddIte.c:337-339); "When this number is exceeded, the package returns NULL"
** (src_c/cudd/cuddAPI.c:4168-4170).
** C location: src_c/cudd/cuddTable.c:234-249 (cuddAllocNode: limits only on an empty free list).
*/
//@ build: plain
//@ expect: CD-007 REPRODUCED: limit
//@ expect: CD-007 REPRODUCED: maxLive
#include "repro.h"
#include "rnd.h"

int main(void) {
    int n = 10;
    DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    unsigned seed = 7;
    DdNode *f = cd_rnd_bdd(dd, n, &seed, 50), *g = cd_rnd_bdd(dd, n, &seed, 50);
    unsigned before = Cudd_ReadKeys(dd) - Cudd_ReadDead(dd);
    DdNode *r = Cudd_bddAndLimit(dd, f, g, 0);
    unsigned after = Cudd_ReadKeys(dd) - Cudd_ReadDead(dd);
    printf("Cudd_bddAndLimit(f, g, 0) = %s, live nodes %u -> %u (%u new; expected NULL when any new node is needed)\n",
           r ? "a result" : "NULL", before, after, after - before);
    cd_result("CD-007", r != NULL && after > before, "limit: limit 0 returned a result that needed %u new nodes", after - before);

    DdManager *d2 = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    unsigned live0 = Cudd_ReadKeys(d2) - Cudd_ReadDead(d2);
    unsigned lim = live0 + 10;
    Cudd_SetMaxLive(d2, lim);
    /* Accumulate acc = acc ^ (x_i & x_j) with correct reference counting until the first NULL. */
    DdNode *acc = Cudd_ReadLogicZero(d2); Cudd_Ref(acc);
    unsigned maxseen = live0; int steps = 0;
    for (int k = 0; k < 4000; k++) {
        DdNode *p = Cudd_bddAnd(d2, Cudd_bddIthVar(d2, k % n), Cudd_bddIthVar(d2, (k / n + k + 1) % n));
        if (p == NULL) break;
        Cudd_Ref(p);
        DdNode *t = Cudd_bddXor(d2, acc, p);
        Cudd_RecursiveDeref(d2, p);
        if (t == NULL) break;
        Cudd_Ref(t); Cudd_RecursiveDeref(d2, acc); acc = t; steps++;
        unsigned live = Cudd_ReadKeys(d2) - Cudd_ReadDead(d2);
        if (live > maxseen) maxseen = live;
    }
    printf("Cudd_SetMaxLive(%u): %d operations succeeded, up to %u live nodes (expected NULL once live nodes exceed %u); error code %d\n",
           lim, steps, maxseen, lim, (int) Cudd_ReadErrorCode(d2));
    cd_result("CD-007", maxseen > lim, "maxLive: %u live nodes with maxLive %u", maxseen, lim);
    return 0;
}
