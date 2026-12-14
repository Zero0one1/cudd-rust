/* CD-031: Cudd_CofMinterm on a constant reads past its one-element result array.
** C location: src_c/cudd/cuddSign.c:126-140 (ddCofMintermAux, constant case reads
** dd->perm[CUDD_CONST_INDEX] and values[size-1] of a 1-entry array).
*/
//@ build: san
//@ expect: CD-031 ran
//@ expect: AddressSanitizer: (heap-buffer-overflow|global-buffer-overflow|SEGV)
//@ expect: cuddSign\.c
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(3, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    printf("CD-031 ran: calling Cudd_CofMinterm(dd, 1) with 3 variables\n");
    fflush(stdout);
    double *v = Cudd_CofMinterm(dd, Cudd_ReadOne(dd));
    printf("values: %g %g %g %g (expected 1 1 1 1)\n", v[0], v[1], v[2], v[3]);
    return 0;
}
