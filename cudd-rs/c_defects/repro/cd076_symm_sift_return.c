/* CD-076: Cudd_ReduceHeap (and Cudd_zddReduceHeap) with CUDD_REORDER_SYMM_SIFT[_CONV] is
** documented to return "1 plus the number of symmetric variables" on success, but both run
** symmetric sifting through cuddTreeSifting / cuddZddTreeSifting, whose result is the 0/1 of
** the tree traversal, so the count is discarded and the call returns 1.
** C location: src_c/cudd/cuddReorder.c:118-121 (doc) and :221-224 (result = cuddTreeSifting);
** src_c/cudd/cuddZddReord.c:120-122 (doc).
*/
//@ build: plain
//@ expect: CD-076 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(4, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    /* Parity of 4 variables: totally symmetric, all 4 variables in one symmetry group. */
    DdNode *p = Cudd_ReadLogicZero(dd); Cudd_Ref(p);
    for (int i = 0; i < 4; i++) {
        DdNode *t = Cudd_bddXor(dd, p, Cudd_bddIthVar(dd, i)); Cudd_Ref(t);
        Cudd_RecursiveDeref(dd, p); p = t;
    }
    int r1 = Cudd_ReduceHeap(dd, CUDD_REORDER_SYMM_SIFT, 0);
    int r2 = Cudd_ReduceHeap(dd, CUDD_REORDER_SYMM_SIFT_CONV, 0);
    printf("SYMM_SIFT -> %d, SYMM_SIFT_CONV -> %d (doc: 1 + number of symmetric variables, i.e. > 1)\n", r1, r2);
    Cudd_SymmProfile(dd, 0, 3);
    cd_result("CD-076", r1 == 1 && r2 == 1, "symmetric sifting returns 1 although 4 variables are symmetric");
    return 0;
}
