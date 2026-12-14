/* CD-029: Cudd_FindTwoLiteralClauses (computeClauses) reads past the clause arrays when
** variable 0 is not the top variable: beforep() orders the end-of-list sentinel (0,+0) before a
** clause whose first literal is ~x0, so the merge steps past the sentinel.
** C location: src_c/cudd/cuddEssent.c:793-825 (computeClauses merge loop), 1368 (beforep).
*/
//@ build: san
//@ expect: CD-029 ran
//@ expect: AddressSanitizer: heap-buffer-overflow
//@ expect: cuddEssent\.c
#include "repro.h"
#include "cudd.h"

static DdNode *rnd_bdd(DdManager *dd, int n, unsigned *seed) {
    DdNode *f = Cudd_ReadLogicZero(dd);
    Cudd_Ref(f);
    for (int m = 0; m < (1 << n); m++) {
        *seed = *seed * 1103515245u + 12345u;
        if ((*seed >> 16) & 1) {
            DdNode *c = Cudd_ReadOne(dd);
            Cudd_Ref(c);
            for (int i = 0; i < n; i++) {
                DdNode *v = Cudd_bddIthVar(dd, i);
                DdNode *t = Cudd_bddAnd(dd, c, (m >> i) & 1 ? v : Cudd_Not(v));
                Cudd_Ref(t); Cudd_RecursiveDeref(dd, c); c = t;
            }
            DdNode *g = Cudd_bddOr(dd, f, c);
            Cudd_Ref(g); Cudd_RecursiveDeref(dd, f); Cudd_RecursiveDeref(dd, c); f = g;
        }
    }
    return f;
}

int main(void) {
    unsigned seed = 1;
    int n = 5, perm[5] = {3, 1, 4, 0, 2};
    DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    Cudd_ShuffleHeap(dd, perm);
    printf("CD-029 ran: 400 random f over 5 variables, order 3 1 4 0 2\n"); fflush(stdout);
    for (int k = 0; k < 400; k++) {
        DdNode *f = rnd_bdd(dd, n, &seed);
        DdTlcInfo *t = Cudd_FindTwoLiteralClauses(dd, f);
        if (t) Cudd_tlcInfoFree(t);
        Cudd_RecursiveDeref(dd, f);
    }
    printf("400 calls done\n");
    return 0;
}
