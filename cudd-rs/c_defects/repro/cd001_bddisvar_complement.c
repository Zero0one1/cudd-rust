/* CD-001: Cudd_bddIsVar applies cuddT/cuddE to a possibly complemented pointer (no Cudd_Regular):
** for f = !x it reads the node fields through an odd (misaligned) address.
** C location: src_c/cudd/cuddAPI.c:241 (Cudd_bddIsVar).
** UBSan reports the misaligned member access; the plain build happens to return 0.
*/
//@ build: san
//@ expect: CD-001 ran
//@ expect: cuddAPI\.c:241.*(misaligned|runtime error)
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x = Cudd_bddIthVar(dd, 0);
    printf("CD-001 ran: Cudd_bddIsVar(x) = %d\n", Cudd_bddIsVar(dd, x));
    fflush(stdout);
    int r = Cudd_bddIsVar(dd, Cudd_Not(x));
    printf("Cudd_bddIsVar(!x) = %d (expected 0, computed without reading through !x)\n", r);
    Cudd_Quit(dd);
    return 0;
}
