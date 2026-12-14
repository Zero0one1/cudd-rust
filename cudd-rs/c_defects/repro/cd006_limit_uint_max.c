/* CD-006: the *Limit functions compute maxLive = (keys - dead) + (keysZ - deadZ) + limit in
** unsigned int. With limit near UINT_MAX (the natural "no limit" value) the sum wraps to a small
** number, so the call fails with CUDD_TOO_MANY_NODES as soon as cuddAllocNode finds the free list
** empty, although the unlimited operation succeeds.
** C locations: src_c/cudd/cuddBddIte.c:147 (Cudd_bddIteLimit), :356 (Cudd_bddAndLimit),
** :426 (Cudd_bddOrLimit), :593 (Cudd_bddXnorLimit); src_c/cudd/cuddBddAbs.c:157
** (Cudd_bddExistAbstractLimit); src_c/cudd/cuddAndAbs.c:150 (Cudd_bddAndAbstractLimit).
*/
//@ build: plain
//@ expect: CD-006 REPRODUCED
#include <limits.h>
#include "repro.h"
#include "rnd.h"

int main(void) {
    int n = 12, fails = 0, rounds = 20, wrongref = 0;
    DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    /* Without garbage collection the free list runs empty regularly (a legal configuration;
    ** with garbage collection the same happens whenever a call needs more than the free nodes). */
    Cudd_DisableGarbageCollection(dd);
    unsigned seed = 2026;
    DdNode *fs[21];
    for (int k = 0; k <= rounds; k++) fs[k] = cd_rnd_bdd(dd, n, &seed, 50);
    printf("operand sizes: %d, %d, ...\n", Cudd_DagSize(fs[0]), Cudd_DagSize(fs[1]));
    for (int k = 0; k < rounds; k++) {
        DdNode *lim = Cudd_bddAndLimit(dd, fs[k], fs[k + 1], UINT_MAX);
        int err = (int) Cudd_ReadErrorCode(dd);
        if (lim == NULL) { fails++; Cudd_ClearErrorCode(dd); if (fails == 1) printf("first failure: error code %d (CUDD_TOO_MANY_NODES = %d)\n", err, (int) CUDD_TOO_MANY_NODES); }
        else Cudd_Ref(lim);
        DdNode *plain = Cudd_bddAnd(dd, fs[k], fs[k + 1]);
        if (plain == NULL) wrongref++;
        if (lim) Cudd_RecursiveDeref(dd, lim);
    }
    printf("Cudd_bddAndLimit(f, g, UINT_MAX) returned NULL in %d of %d calls; Cudd_bddAnd failed in %d (expected 0 and 0)\n",
           fails, rounds, wrongref);
    cd_result("CD-006", fails > 0 && wrongref == 0, "limit = UINT_MAX wraps maxLive and fails");
    return 0;
}
