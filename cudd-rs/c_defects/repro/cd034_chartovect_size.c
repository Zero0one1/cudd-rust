/* CD-034: Cudd_bddCharToVect breaks its documented size bound: "Each BDD in the vector is not
** larger than the BDD of the given characteristic function." f = 1 gives projection functions
** (2 nodes) although f has 1 node; with 0 variables it returns NULL.
** C location: src_c/cudd/cuddGenCof.c:461-470 (doc), Cudd_bddCharToVect at 480.
** n = 4, f = 0x959A (x0 = bit 0) gives a 7-node component for a 6-node f.
*/
//@ build: plain
//@ expect: CD-034 REPRODUCED
#include "repro.h"
#include "cudd.h"

static DdNode *from_tt(DdManager *dd, int n, unsigned tt) {
    DdNode *f = Cudd_ReadLogicZero(dd); Cudd_Ref(f);
    for (int m = 0; m < (1 << n); m++) if (tt >> m & 1) {
        DdNode *c = Cudd_ReadOne(dd); Cudd_Ref(c);
        for (int i = 0; i < n; i++) {
            DdNode *v = Cudd_bddIthVar(dd, i);
            DdNode *t = Cudd_bddAnd(dd, c, (m >> i) & 1 ? v : Cudd_Not(v));
            Cudd_Ref(t); Cudd_RecursiveDeref(dd, c); c = t;
        }
        DdNode *g = Cudd_bddOr(dd, f, c); Cudd_Ref(g);
        Cudd_RecursiveDeref(dd, f); Cudd_RecursiveDeref(dd, c); f = g;
    }
    return f;
}

static int max_comp(DdManager *dd, DdNode *f, int n, const char *label) {
    DdNode **v = Cudd_bddCharToVect(dd, f);
    int mx = 0;
    printf("%s: |f| = %d, components:", label, Cudd_DagSize(f));
    if (!v) { printf(" NULL\n"); return -1; }
    for (int i = 0; i < n; i++) { int s = Cudd_DagSize(v[i]); printf(" %d", s); if (s > mx) mx = s; }
    printf("\n");
    return mx;
}

int main(void) {
    DdManager *dd = Cudd_Init(4, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    int one_max = max_comp(dd, Cudd_ReadOne(dd), 4, "f = 1     ");
    DdNode *f = from_tt(dd, 4, 0x959A);
    int f_max = max_comp(dd, f, 4, "f = 0x959A");
    DdManager *d0 = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode **v0 = Cudd_bddCharToVect(d0, Cudd_ReadOne(d0));
    printf("0 variables, f = 1: %s (expected an empty vector, not a failure)\n", v0 ? "vector" : "NULL");
    printf("expected: every component size <= |f|\n");
    cd_result("CD-034", one_max > 1 && f_max > Cudd_DagSize(f) && v0 == NULL, "components larger than f (f = 1: %d > 1; f = 0x959A: %d vs %d)",
              one_max, f_max, Cudd_DagSize(f));
    return 0;
}
