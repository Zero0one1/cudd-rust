/* CD-036: Cudd_bddConstrainDecomp(0) returns all-one components, whose conjunction is 1, not f.
** Doc (cuddGenCof.c:317, "conjunctive decomposition"): f is decomposed into a product (conjunction) of the components.
** C location: src_c/cudd/cuddGenCof.c:1521 (cuddBddConstrainDecomp returns at once for any
** constant, leaving the components initialised to 1 by Cudd_bddConstrainDecomp).
*/
//@ build: plain
//@ expect: CD-036 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(3, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *zero = Cudd_ReadLogicZero(dd);
    DdNode **v = Cudd_bddConstrainDecomp(dd, zero);
    DdNode *conj = Cudd_ReadOne(dd); Cudd_Ref(conj);
    for (int i = 0; i < 3; i++) {
        DdNode *t = Cudd_bddAnd(dd, conj, v[i]); Cudd_Ref(t); Cudd_RecursiveDeref(dd, conj); conj = t;
    }
    printf("ConstrainDecomp(0): conjunction of the components = %s (expected 0)\n",
           conj == Cudd_ReadOne(dd) ? "1" : conj == zero ? "0" : "other");
    cd_result("CD-036", conj == Cudd_ReadOne(dd), "decomposition of 0 conjoins to 1");
    return 0;
}
