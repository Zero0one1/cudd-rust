/* CD-090: Cudd_SubsetShortPaths / Cudd_SupersetShortPaths with hardlimit = 1 are documented to
** "ensure that result is never larger than the specified limit" (cuddSubsetSP.c:169-171,
** 221-223), but the limit only stops adding nodes on paths of maximal length: results exceed
** the threshold although smaller valid answers (e.g. 0 resp. 1) exist.
** C location: src_c/cudd/cuddSubsetSP.c:1515-1533 (BuildSubsetBdd: thresholdReached test).
*/
//@ build: plain
//@ expect: CD-090 REPRODUCED
#include "repro.h"
#include "cudd.h"

/* f over n variables from a truth table string, MSB = minterm 2^n - 1. */
static DdNode *fromtt(DdManager *dd, int n, const char *s) {
    DdNode *f = Cudd_ReadLogicZero(dd); Cudd_Ref(f);
    int N = 1 << n;
    for (int m = 0; m < N; m++) if (s[N - 1 - m] == '1') {
        DdNode *c = Cudd_ReadOne(dd); Cudd_Ref(c);
        for (int i = 0; i < n; i++) {
            DdNode *v = Cudd_bddIthVar(dd, i);
            DdNode *t = Cudd_bddAnd(dd, c, (m >> i) & 1 ? v : Cudd_Not(v)); Cudd_Ref(t);
            Cudd_RecursiveDeref(dd, c); c = t;
        }
        DdNode *t = Cudd_bddOr(dd, f, c); Cudd_Ref(t);
        Cudd_RecursiveDeref(dd, f); Cudd_RecursiveDeref(dd, c); f = t;
    }
    return f;
}

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, 256, 4096, 0);
    DdNode *x0 = Cudd_bddIthVar(dd, 0), *x1 = Cudd_bddIthVar(dd, 1);
    DdNode *f = Cudd_bddAnd(dd, x0, x1); Cudd_Ref(f);
    DdNode *r = Cudd_SubsetShortPaths(dd, f, 2, 1, 1);
    int a = r ? Cudd_DagSize(r) - 1 : -1;
    printf("SubsetShortPaths(x0 & x1, numVars 2, threshold 1, hardlimit 1): %d internal nodes, r == f: %d (limit 1)\n", a, r == f);
    DdNode *g = Cudd_bddOr(dd, x0, x1); Cudd_Ref(g);
    DdNode *q = Cudd_SupersetShortPaths(dd, g, 2, 1, 1);
    int b = q ? Cudd_DagSize(q) - 1 : -1;
    printf("SupersetShortPaths(x0 | x1, 2, 1, 1): %d internal nodes, r == g: %d (limit 1)\n", b, q == g);
    Cudd_Quit(dd);
    dd = Cudd_Init(5, 0, 256, 4096, 0);
    DdNode *h = fromtt(dd, 5, "10000001010010000001100000000101");
    DdNode *s = Cudd_SubsetShortPaths(dd, h, 7, 6, 1);
    int c = s ? Cudd_DagSize(s) - 1 : -1;
    printf("n = 5: SubsetShortPaths(f, 7, threshold 6, hardlimit 1): %d internal nodes (f has %d; limit 6)\n", c, Cudd_DagSize(h) - 1);
    cd_result("CD-090", a > 1 && b > 1 && c > 6, "hardlimit = 1 results exceed the threshold (%d > 1, %d > 1, %d > 6)", a, b, c);
    return 0;
}
