/* CD-085: cuddZddAlignToBdd builds the new ZDD order block by block: BDD variable i (level i)
** takes the M-level block that currently holds ZDD variable i*M. When two such ZDD variables
** lie in the same block, the "permutation" invpermZ passed to zddShuffle repeats that block and
** never mentions the other one, so the realignment silently leaves the ZDD order unaligned
** (and zddFixTree, which only recomputes low, splits groups that are not exactly one block).
** C location: src_c/cudd/cuddZddReord.c:325-333 (invpermZ construction), :340 (zddShuffle),
** :345 (zddFixTree).
*/
//@ build: plain
//@ expect: CD-085 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(2, 4, 256, 4096, 0); /* M = 2: ZDD vars {0,1} <-> BDD 0, {2,3} <-> BDD 1 */
    int pz[4] = {0, 2, 1, 3};                       /* ZDD vars 0 and 2 both in the first block */
    printf("Cudd_zddShuffleHeap(0 2 1 3) -> %d\n", Cudd_zddShuffleHeap(dd, pz));
    DdNode *f = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1)); Cudd_Ref(f);
    Cudd_zddRealignEnable(dd);
    int r = Cudd_ReduceHeap(dd, CUDD_REORDER_SIFT, 0);
    printf("Cudd_ReduceHeap(SIFT) with realignment -> %d; BDD order %d %d; ZDD order",
           r, Cudd_ReadInvPerm(dd, 0), Cudd_ReadInvPerm(dd, 1));
    int z[4];
    for (int l = 0; l < 4; l++) { z[l] = Cudd_ReadInvPermZdd(dd, l); printf(" %d", z[l]); }
    printf("\n");
    /* Aligned: the block of BDD variable at level k holds ZDD variables 2*index, 2*index+1. */
    int aligned = 1;
    for (int k = 0; k < 2; k++) {
        int b = Cudd_ReadInvPerm(dd, k);
        for (int j = 0; j < 2; j++) if (z[2 * k + j] / 2 != b) aligned = 0;
    }
    printf("ZDD order aligned with the BDD order: %d (expected 1)\n", aligned);
    cd_result("CD-085", r >= 1 && !aligned, "realignment returns success but leaves the ZDD order unaligned");
    return 0;
}
