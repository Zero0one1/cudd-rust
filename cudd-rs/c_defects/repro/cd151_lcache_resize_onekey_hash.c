/* CD-151: cuddHashTableResize rehashes the items of a one-key local hash table with
** ddLCHash2(key, key), but cuddHashTableInsert1 / cuddHashTableLookup1 use ddLCHash1(key).
** After a resize most entries sit in buckets where lookups never find them: the memo silently
** forgets results (recomputation; which entries are lost depends on the node addresses).
** C location: src_c/cudd/cuddLCache.c:1340-1350 (resize, keysize 1) vs :762 / :800 (Insert1 / Lookup1).
** Users: Cudd_addPermute / Cudd_bddPermute / vector compose (cuddAddPermuteRecur etc. memo tables).
** Expected: every inserted key is found again.
*/
//@ build: plain
//@ expect: CD-151 REPRODUCED
#include "repro.h"
#include "cuddInt.h"

int main(void) {
    int n = 200;
    DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdHashTable *h = cuddHashTableInit(dd, 1, 2);
    for (int i = 0; i < n; i++) {
        DdNode *x = Cudd_bddIthVar(dd, i);
        if (!cuddHashTableInsert1(h, x, x, (ptrint) 2)) { printf("insert failed\n"); return 1; }
    }
    int missing = 0;
    for (int i = 0; i < n; i++) {
        DdNode *x = Cudd_bddIthVar(dd, i);
        if (cuddHashTableLookup1(h, x) == NULL) missing++;
    }
    printf("%d one-key entries inserted (the table resized from 2 buckets), %d not found again (expected 0)\n", n, missing);
    cd_result("CD-151", missing > 0, "%d of %d entries lost by the one-key resize", missing, n);
    return 0;
}
