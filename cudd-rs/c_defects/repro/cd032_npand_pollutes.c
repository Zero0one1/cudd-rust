/* CD-032: Cudd_bddNPAnd ("non-polluting AND") is not non-polluting: it quantifies only variables
** of g above f's top variable and then switches to plain AND, so the result can depend on
** variables that are not in f, contradicting the doc ("the variables that appear in the result
** also appear in f"). Also NPAnd(f, f) returns 1 instead of f (= f AND f).
** C location: src_c/cudd/cuddGenCof.c:241-246 (doc), 1087 (if (f == g) return(one)),
** 1161-1165 (cuddBddAndRecur on the cofactors, cuddBddNPAndRecur).
*/
//@ build: plain
//@ expect: CD-032 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(3, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x0 = Cudd_bddIthVar(dd, 0), *x2 = Cudd_bddIthVar(dd, 2);
    DdNode *r = Cudd_bddNPAnd(dd, x0, x2); Cudd_Ref(r);
    DdNode *x0x2 = Cudd_bddAnd(dd, x0, x2); Cudd_Ref(x0x2);
    int dep = Cudd_bddVarIsDependent(dd, r, x2) || Cudd_Support(dd, r) != x0;
    printf("NPAnd(x0, x2) %s x0 & x2; support of result %s {x0} (expected: only variables of f = x0)\n",
           r == x0x2 ? "==" : "!=", Cudd_Support(dd, r) == x0 ? "==" : "!=");
    DdNode *s = Cudd_bddNPAnd(dd, x0, x0);
    printf("NPAnd(x0, x0) = %s (expected x0 = x0 AND x0)\n", s == Cudd_ReadOne(dd) ? "1" : s == x0 ? "x0" : "other");
    cd_result("CD-032", r == x0x2 && dep && s == Cudd_ReadOne(dd),
              "result depends on x2, which is not in f; NPAnd(f, f) = 1");
    return 0;
}
