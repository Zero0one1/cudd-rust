/* CD-064: Cudd_zddIthVar decides between univ[permZ[i]+1] and DD_ONE by testing the *index* i
** against sizeZ - 1, but univ[] is indexed by *level*. With a non-identity ZDD order:
**  (a) the last index at a level above the last gets DD_ONE as its THEN child: the result is not
**      the i-th variable function (wrong family, C is otherwise well defined);
**  (b) an index below sizeZ - 1 at the last level reads univ[sizeZ], past the array.
** C location: src_c/cudd/cuddAPI.c:356 (lower = (i < dd->sizeZ - 1) ? dd->univ[dd->permZ[i]+1] : DD_ONE(dd)).
** Order used: levels hold variables 3,1,2,0 (Cudd_zddShuffleHeap).
*/
//@ build: san
//@ expect: CD-064 REPRODUCED: \(a\)
//@ expect: AddressSanitizer: heap-buffer-overflow
//@ expect: Cudd_zddIthVar .*cuddAPI\.c:356
#include "repro.h"
#include "cudd.h"

int main(void) {
    int n = 4, perm[4] = {3, 1, 2, 0};
    DdManager *dd = Cudd_Init(0, n, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    Cudd_zddShuffleHeap(dd, perm);
    /* (a) variable 3 is now at level 0: its variable function must contain the 8 subsets of
    ** {0,1,2,3} that contain 3. */
    DdNode *v3 = Cudd_zddIthVar(dd, 3); Cudd_Ref(v3);
    int c3 = Cudd_zddCount(dd, v3);
    printf("zddIthVar(3) with 3 on top: %d sets (expected 8)\n", c3);
    cd_result("CD-064", c3 != 8, "(a) wrong variable function for the last index above the last level");
    /* (b) variable 0 is at the last level: reads univ[4] of a 4-entry array. */
    printf("CD-064 (b): calling Cudd_zddIthVar(0) with 0 at the last level\n");
    fflush(stdout);
    DdNode *v0 = Cudd_zddIthVar(dd, 0);
    printf("zddIthVar(0) -> %s\n", v0 ? "node" : "NULL");
    return 0;
}
