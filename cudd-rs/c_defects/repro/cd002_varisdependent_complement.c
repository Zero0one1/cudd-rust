/* CD-002: Cudd_bddVarIsDependent(f, var) reads var->index without Cudd_Regular; a complemented
** var handle is read through an odd (misaligned) address.
** C location: src_c/cudd/cuddBddAbs.c:321 (Cudd_bddVarIsDependent).
*/
//@ build: san
//@ expect: CD-002 ran
//@ expect: cuddBddAbs\.c:321.*(misaligned|runtime error)
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x0 = Cudd_bddIthVar(dd, 0), *x1 = Cudd_bddIthVar(dd, 1);
    DdNode *f = Cudd_bddAnd(dd, x0, x1); Cudd_Ref(f);
    printf("CD-002 ran\n"); fflush(stdout);
    int r = Cudd_bddVarIsDependent(dd, f, Cudd_Not(x0));
    printf("Cudd_bddVarIsDependent(x0&x1, !x0) = %d\n", r);
    Cudd_Quit(dd);
    return 0;
}
