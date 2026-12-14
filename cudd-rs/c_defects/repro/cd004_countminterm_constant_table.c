/* CD-004: Cudd_CountMinterm on an ADD sets the manager's epsilon to 0 and stores scaled minterm
** counts as constants (cuddUniqueConst) in the shared constant table. Once epsilon is restored,
** cuddUniqueConst accepts such a tiny constant as equal to a later request (ddEqualVal with
** epsilon 1e-12), so e.g. Cudd_addConst(dd, 0.0) returns a constant that is not Cudd_ReadZero:
** constant canonicity is lost.
** C locations: src_c/cudd/cuddUtil.c:604-607 (epsilon set to 0), src_c/cudd/cuddUtil.c:3531
** (ddCountMintermAux stores counts with cuddUniqueConst), src_c/cudd/cuddTable.c:1555-1558 (lookup
** with epsilon).
*/
//@ build: plain
//@ expect: CD-004 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    int n = 8;
    DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    /* f(m) = 1 iff (x0 | x1) & (x4 + 2 x5 + 4 x6 + 8 x7 < 9), i.e. 3 * 9 * 4 = 108 minterms */
    DdNode *vars[8];
    for (int i = 0; i < n; i++) vars[i] = Cudd_bddIthVar(dd, i);
    DdNode *b = Cudd_ReadLogicZero(dd); Cudd_Ref(b);
    for (int m = 0; m < 256; m++) {
        if (!((m & 3) != 0 && ((m >> 4) & 15) < 9)) continue;
        int phase[8];
        for (int i = 0; i < n; i++) phase[i] = (m >> i) & 1;
        DdNode *c = Cudd_bddComputeCube(dd, vars, phase, n); Cudd_Ref(c);
        DdNode *t = Cudd_bddOr(dd, b, c); Cudd_Ref(t);
        Cudd_RecursiveDeref(dd, b); Cudd_RecursiveDeref(dd, c); b = t;
    }
    DdNode *f = Cudd_BddToAdd(dd, b); Cudd_Ref(f);
    double cnt = Cudd_CountMinterm(dd, f, n);
    printf("Cudd_CountMinterm(f, 8) = %g (expected 108)\n", cnt);
    DdNode *z = Cudd_addConst(dd, 0.0);
    printf("Cudd_addConst(0.0) = %p with value %g; Cudd_ReadZero = %p (expected the same node, value 0)\n",
           (void *) z, Cudd_V(z), (void *) Cudd_ReadZero(dd));
    cd_result("CD-004", z != Cudd_ReadZero(dd), "after CountMinterm, addConst(0.0) returns a different constant of value %g", Cudd_V(z));
    return 0;
}
