/* CD-040: Cudd_SplitSet leaks a reference: selectMintermsFromUniverse returns its result
** already referenced (cuddSplit.c:516-517), and the callers reference it again (cuddSplit.c:159-161
** for S == 1; also the recursive callers at 248, 269, 382, 400), while only one reference is
** given back (cuddDeref at 197).
** C location: src_c/cudd/cuddSplit.c:159-161, 516-517.
*/
//@ build: plain
//@ expect: CD-040 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(3, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x[3] = {Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1), Cudd_bddIthVar(dd, 2)};
    int before = Cudd_CheckZeroRef(dd);
    DdNode *r = Cudd_SplitSet(dd, Cudd_ReadOne(dd), x, 3, 1.0);
    Cudd_Ref(r);
    printf("SplitSet(1, 3 vars, m = 1): %g minterm(s)\n", Cudd_CountMinterm(dd, r, 3));
    Cudd_RecursiveDeref(dd, r);
    int after = Cudd_CheckZeroRef(dd);
    printf("Cudd_CheckZeroRef before %d, after releasing the result %d (expected %d)\n", before, after, before);
    cd_result("CD-040", after > before, "%d node(s) keep a leaked reference", after - before);
    return 0;
}
