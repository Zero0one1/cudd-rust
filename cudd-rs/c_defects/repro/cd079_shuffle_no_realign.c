/* CD-079: with ZDD realignment enabled (Cudd_zddRealignEnable: "realignment of the ZDD variable
** order to the BDD variable order after the BDDs and ADDs have been reordered"), Cudd_ReduceHeap
** realigns the ZDD order but Cudd_ShuffleHeap, which also reorders the BDDs, does not.
** C location: src_c/cudd/cuddAPI.c:1158-1165 (doc), src_c/cudd/cuddReorder.c:245 (realign only in
** Cudd_ReduceHeap), cuddReorder.c:290-335 (Cudd_ShuffleHeap, no realignment).
*/
//@ build: plain
//@ expect: CD-079 REPRODUCED
#include "repro.h"
#include "cudd.h"

static void zorder(DdManager *dd, char *buf) {
    buf[0] = 0;
    for (int l = 0; l < Cudd_ReadZddSize(dd); l++) sprintf(buf + strlen(buf), " %d", Cudd_ReadInvPermZdd(dd, l));
}

int main(void) {
    char a[64], b[64];
    DdManager *dd = Cudd_Init(3, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    Cudd_zddVarsFromBddVars(dd, 1);
    Cudd_zddRealignEnable(dd);
    zorder(dd, a);
    int perm[3] = {2, 0, 1};
    int r = Cudd_ShuffleHeap(dd, perm);
    zorder(dd, b);
    printf("BDD order after Cudd_ShuffleHeap -> %d: %d %d %d\n", r, Cudd_ReadInvPerm(dd, 0), Cudd_ReadInvPerm(dd, 1), Cudd_ReadInvPerm(dd, 2));
    printf("ZDD order before:%s, after:%s (expected after realignment: 2 0 1)\n", a, b);
    int unchanged = strcmp(a, b) == 0;
    cd_result("CD-079", r == 1 && unchanged, "Cudd_ShuffleHeap leaves the ZDD order unaligned with realignment enabled");
    return 0;
}
