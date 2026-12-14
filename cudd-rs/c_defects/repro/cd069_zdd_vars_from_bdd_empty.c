/* CD-069: Cudd_zddVarsFromBddVars(dd, m) with m > 1 in a manager without BDD variables creates a
** group tree for 0 ZDD variables and reads dd->invpermZ[0] of an empty array; addMultiplicityGroups
** then works on it (heap overflow / crash).
** C location: src_c/cudd/cuddAPI.c:474 (dd->treeZ->index = dd->invpermZ[0]), :4735 (addMultiplicityGroups).
*/
//@ build: san
//@ expect: CD-069 ran
//@ expect: AddressSanitizer: SEGV
//@ expect: addMultiplicityGroups .*cuddAPI\.c:4751
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    printf("CD-069 ran: Cudd_zddVarsFromBddVars(dd, 2) with 0 BDD variables\n");
    fflush(stdout);
    int r = Cudd_zddVarsFromBddVars(dd, 2);
    printf("returned %d (expected 1 with no variables, or 0 with CUDD_INVALID_ARG)\n", r);
    return 0;
}
