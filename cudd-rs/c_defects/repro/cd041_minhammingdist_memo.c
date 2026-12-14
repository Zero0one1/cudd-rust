/* CD-041: Cudd_MinHammingDist memoises the distance of each node in a table keyed by the node
** only; a value computed (and truncated) under a smaller residual bound is reused under a larger
** one, so the result can be smaller than the true minimum distance.
** Doc (cuddPriority.c:1256-1262): returns the minimum distance if it is less than upperBound,
** else upperBound.
** C location: src_c/cudd/cuddPriority.c:1826 (cuddMinHammingDistRecur; memo lookup/insert keyed
** by f alone at 1850 / 1882; table created at 1281), Cudd_MinHammingDist at 1271.
** Example: f = minterms {27, 28} over x0..x4 (x0 = bit 0), reference minterm 2, upperBound 3:
** true distances 3 and 4, so the answer must be 3.
*/
//@ build: plain
//@ expect: CD-041 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    int n = 5, ms[2] = {27, 28}, ref = 2, ub = 3, mt[5];
    DdManager *dd = Cudd_Init(n, 0, 256, 4096, 0);
    DdNode *f = Cudd_ReadLogicZero(dd); Cudd_Ref(f);
    for (int k = 0; k < 2; k++) {
        DdNode *c = Cudd_ReadOne(dd); Cudd_Ref(c);
        for (int i = 0; i < n; i++) {
            DdNode *v = Cudd_bddIthVar(dd, i);
            DdNode *t = Cudd_bddAnd(dd, c, (ms[k] >> i) & 1 ? v : Cudd_Not(v));
            Cudd_Ref(t); Cudd_RecursiveDeref(dd, c); c = t;
        }
        DdNode *g = Cudd_bddOr(dd, f, c); Cudd_Ref(g);
        Cudd_RecursiveDeref(dd, f); Cudd_RecursiveDeref(dd, c); f = g;
    }
    for (int i = 0; i < n; i++) mt[i] = (ref >> i) & 1;
    int truemin = 99;
    for (int k = 0; k < 2; k++) { int d = __builtin_popcount(ms[k] ^ ref); if (d < truemin) truemin = d; }
    int r = Cudd_MinHammingDist(dd, f, mt, ub);
    int expected = truemin < ub ? truemin : ub;
    printf("true minimum distance %d, upperBound %d: Cudd_MinHammingDist = %d (expected %d)\n", truemin, ub, r, expected);
    cd_result("CD-041", r < expected, "result %d is below the true minimum %d", r, truemin);
    return 0;
}
