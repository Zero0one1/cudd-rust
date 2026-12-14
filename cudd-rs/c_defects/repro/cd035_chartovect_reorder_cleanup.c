/* CD-035: Cudd_bddCharToVect: when automatic reordering interrupts the loop, the clean-up
** releases vect[dd->invperm[j]] for j < i with the NEW invperm, i.e. not the slots it filled;
** unfilled slots hold uninitialised malloc memory, which Cudd_IterDerefBdd dereferences.
** C location: src_c/cudd/cuddGenCof.c:501-504 (clean-up loop; vect from ALLOC at 490).
*/
//@ build: plain
//@ expect: CD-035 REPRODUCED
#include "repro.h"
#include "cudd.h"

static unsigned long long s = 0x1234567ULL;
static unsigned long long nxt(void) { s ^= s << 13; s ^= s >> 7; s ^= s << 17; return s; }

static void run(void *arg) {
    (void) arg;
    int n = 10;
    for (int t = 0; t < 50; t++) {
        DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
        DdNode *f = Cudd_ReadLogicZero(dd); Cudd_Ref(f);
        for (int k = 0; k < 40; k++) { /* random sum of 40 cubes */
            DdNode *c = Cudd_ReadOne(dd); Cudd_Ref(c);
            for (int i = 0; i < n; i++) {
                int r = nxt() % 3;
                if (r == 2) continue;
                DdNode *v = Cudd_bddIthVar(dd, i);
                DdNode *u = Cudd_bddAnd(dd, c, r ? v : Cudd_Not(v));
                Cudd_Ref(u); Cudd_RecursiveDeref(dd, c); c = u;
            }
            DdNode *g = Cudd_bddOr(dd, f, c); Cudd_Ref(g);
            Cudd_RecursiveDeref(dd, f); Cudd_RecursiveDeref(dd, c); f = g;
        }
        Cudd_AutodynEnable(dd, CUDD_REORDER_SIFT);
        Cudd_SetNextReordering(dd, Cudd_ReadKeys(dd) - Cudd_ReadDead(dd) + 1 + (nxt() % 40));
        unsigned before = Cudd_ReadReorderings(dd);
        printf("trial %d: calling Cudd_bddCharToVect with a reordering threshold just above the live nodes\n", t);
        fflush(stdout);
        DdNode **v = Cudd_bddCharToVect(dd, f);
        printf("trial %d: %s, %u reorderings\n", t, v ? "ok" : "NULL", Cudd_ReadReorderings(dd) - before);
        if (v) for (int i = 0; i < n; i++) Cudd_RecursiveDeref(dd, v[i]);
        Cudd_Quit(dd);
    }
}

int main(void) {
    cd_outcome o = repro_child(run, NULL, 60);
    printf("child %s (expected: every call returns a vector after retrying)\n", cd_describe(o));
    cd_result("CD-035", o.sig == SIGSEGV || o.sig == SIGBUS || o.sig == SIGABRT,
              "clean-up after a reordering inside Cudd_bddCharToVect: %s", cd_describe(o));
    return 0;
}
