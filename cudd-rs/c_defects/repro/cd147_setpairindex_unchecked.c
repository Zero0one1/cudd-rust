/* CD-147: Cudd_bddSetPairIndex checks index but not pairIndex; lazy sifting then reads
** table->perm[pairIndex] out of bounds.
** C location: src_c/cudd/cuddAPI.c:4462-4471 (Cudd_bddSetPairIndex, no check of pairIndex),
**             src_c/cudd/cuddGroup.c:1629-1630 (ddGroupSifting: perm[Cudd_bddReadPairIndex(...)]).
*/
//@ build: san
//@ expect: CD-147 ran
//@ expect: AddressSanitizer: (heap-buffer-overflow|SEGV)
//@ expect: cuddGroup\.c:16[0-9][0-9]
#include "repro.h"
#include "rnd.h"
#include "cudd.h"

int main(void) {
    int n = 8;
    DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    unsigned seed = 11;
    DdNode *f = cd_rnd_bdd(dd, n, &seed, 50);
    for (int i = 0; i < n; i++) Cudd_bddSetPairIndex(dd, i, 100000 + i);
    printf("CD-147 ran: Cudd_bddSetPairIndex(i, 100000 + i) accepted (pair index of 0 now %d); "
           "Cudd_ReduceHeap(LAZY_SIFT)\n", Cudd_bddReadPairIndex(dd, 0));
    fflush(stdout);
    int r = Cudd_ReduceHeap(dd, CUDD_REORDER_LAZY_SIFT, 0);
    printf("Cudd_ReduceHeap -> %d, size %d\n", r, Cudd_DagSize(f));
    return 0;
}
