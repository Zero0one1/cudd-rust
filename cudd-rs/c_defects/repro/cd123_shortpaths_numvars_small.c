/* CD-123: Cudd_SubsetShortPaths / Cudd_SupersetShortPaths size pathLengthArray with numVars + 1
** entries and index it with path lengths of f; when numVars is below the length of a path of f
** (below the support size) the counters are written past the array.
** C location: src_c/cudd/cuddSubsetSP.c:315 (ALLOC(unsigned int, numVars+1)),
**             src_c/cudd/cuddSubsetSP.c:936-945 (CreateBotDist: pathLengthArray[len]++/--).
** Doc (cuddSubsetSP.c:170-174): numVars "should be as close as possible to the size of the support
** of f"; nothing says a smaller value is undefined.
** Trigger: f = x0 & x1 & ... & x7 (one path of length 8), numVars = 2.
** Expected: a subset of f, or NULL with an error code; no out-of-bounds access.
*/
//@ build: san
//@ expect: CD-123 ran
//@ expect: AddressSanitizer: heap-buffer-overflow
//@ expect: cuddSubsetSP\.c:9[34][0-9]
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(8, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *f = Cudd_ReadOne(dd);
    Cudd_Ref(f);
    for (int i = 7; i >= 0; i--) {
        DdNode *t = Cudd_bddAnd(dd, f, Cudd_bddIthVar(dd, i));
        Cudd_Ref(t);
        Cudd_RecursiveDeref(dd, f);
        f = t;
    }
    printf("CD-123 ran: Cudd_SubsetShortPaths(f = x0..x7 conjunction, numVars = 2, threshold = 4)\n");
    fflush(stdout);
    DdNode *r = Cudd_SubsetShortPaths(dd, f, 2, 4, 0);
    printf("result -> %s\n", r ? "node" : "NULL");
    return 0;
}
