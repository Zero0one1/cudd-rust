/* CD-083: Cudd_zddShuffleHeap neither checks the permutation against the ZDD group tree (the
** BDD Cudd_ShuffleHeap calls ddCheckPermuation) nor updates the tree. A permutation that
** splits a group leaves the tree inconsistent with the order, and the next ZDD sifting
** (cuddZddTreeSifting) loops forever.
** C location: src_c/cudd/cuddZddReord.c:259-274 (Cudd_zddShuffleHeap; compare
** src_c/cudd/cuddReorder.c:321 for BDDs).
*/
//@ build: plain
//@ expect: CD-083 REPRODUCED
#include "repro.h"
#include "mtr.h"
#include "cudd.h"

static DdNode *set(DdManager *dd, unsigned m, int nz) {
    DdNode *z = Cudd_ReadOne(dd); Cudd_Ref(z);
    for (int i = 0; i < nz; i++)
        if (m >> i & 1) { DdNode *t = Cudd_zddChange(dd, z, i); Cudd_Ref(t); Cudd_RecursiveDerefZdd(dd, z); z = t; }
    return z;
}

static void run(void *arg) {
    int shuffle = *(int *) arg, nz = 6;
    DdManager *dd = Cudd_Init(0, nz, 256, 4096, 0);
    Cudd_MakeZddTreeNode(dd, 4, 2, MTR_FIXED);   /* group {4,5}, fixed */
    Cudd_MakeZddTreeNode(dd, 5, 1, MTR_DEFAULT); /* subgroup {5} */
    int perm[6] = {0, 2, 1, 5, 3, 4};             /* variable 5 moves to level 3: splits {4,5} */
    if (shuffle) printf("Cudd_zddShuffleHeap -> %d\n", Cudd_zddShuffleHeap(dd, perm));
    DdNode *f = Cudd_ReadZero(dd); Cudd_Ref(f);
    unsigned s = 6;
    for (int k = 0; k < 30; k++) {
        s = s * 1103515245u + 12345u;
        DdNode *c = set(dd, (s >> 16) & 63, nz);
        DdNode *u = Cudd_zddUnion(dd, f, c); Cudd_Ref(u);
        Cudd_RecursiveDerefZdd(dd, f); Cudd_RecursiveDerefZdd(dd, c); f = u;
    }
    printf("Cudd_zddReduceHeap(SIFT) ... "); fflush(stdout);
    int r = Cudd_zddReduceHeap(dd, CUDD_REORDER_SIFT, 0);
    printf("returned %d\n", r);
}

int main(void) {
    int no = 0, yes = 1;
    cd_outcome a = repro_child(run, &no, 10);
    printf("without the shuffle: child %s\n", cd_describe(a));
    cd_outcome b = repro_child(run, &yes, 10);
    printf("after the group-splitting shuffle: child %s (expected: shuffle refused or sifting terminates)\n", cd_describe(b));
    cd_result("CD-083", a.exited && a.code == 0 && b.timedout, "ZDD sifting loops forever after Cudd_zddShuffleHeap split a group");
    return 0;
}
