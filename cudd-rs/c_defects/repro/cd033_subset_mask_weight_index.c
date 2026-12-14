/* CD-033: Cudd_SubsetWithMaskVars stores the weight of the i-th mask variable in weight[i] but
** reads it as weight[variable index]; the weight slot of the real mask variable stays 0, and a
** weight of 0 selects THEN (">= 0.0"), while the doc says THEN only for weight > 0.
** C location: src_c/cudd/cuddUtil.c:1719-1725 (weight[i] = ...), 1798 and 3991
** (weight[indices[i]], weight[N->index] >= 0.0); doc at cuddUtil.c:1669-1678.
** Example: f = x1 ? (x0 & x2) : x0 with x1 on top, mask = {x1}. Weight of x1 = 2 - 4 = -2, so the
** doc picks the ELSE branch (x1 = 0); C reads weight[1] = 0 and picks THEN (x1 = 1).
*/
//@ build: plain
//@ expect: CD-033 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(3, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    int perm[3] = {1, 0, 2}; /* x1 on top */
    Cudd_ShuffleHeap(dd, perm);
    DdNode *x[3] = {Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1), Cudd_bddIthVar(dd, 2)};
    DdNode *a = Cudd_bddAnd(dd, x[0], x[2]); Cudd_Ref(a);
    DdNode *f = Cudd_bddIte(dd, x[1], a, x[0]); Cudd_Ref(f);
    DdNode *mask[1] = {x[1]};
    DdNode *r = Cudd_SubsetWithMaskVars(dd, f, x, 3, mask, 1); Cudd_Ref(r);
    DdNode *ft = Cudd_Cofactor(dd, f, x[1]); Cudd_Ref(ft);
    DdNode *fe = Cudd_Cofactor(dd, f, Cudd_Not(x[1])); Cudd_Ref(fe);
    double w = Cudd_CountMinterm(dd, ft, 3) - Cudd_CountMinterm(dd, fe, 3);
    int x1_one = Cudd_bddLeq(dd, r, x[1]), x1_zero = Cudd_bddLeq(dd, r, Cudd_Not(x[1]));
    printf("weight(x1) = %g -> doc: choose ELSE (x1 = 0)\n", w);
    printf("result: x1 = %s, result <= f: %d, minterms %g\n", x1_one ? "1" : x1_zero ? "0" : "free",
           Cudd_bddLeq(dd, r, f), Cudd_CountMinterm(dd, r, 3));
    cd_result("CD-033", w < 0 && x1_one, "negative weight but the THEN branch of the mask variable is chosen");
    return 0;
}
