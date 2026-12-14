/* CD-102: Dddmp_cuddBddDisplayBinary stops copying the text header at ".rootids" and then
** decodes the remaining header lines (".rootnames ...", ".nodes") as binary node codes; it also
** reads an integer for T/E codes DDDMP_TERMINAL (test "<= DDDMP_RELATIVE_ID"). Header bytes
** with five consecutive continuation bits (odd bytes, e.g. a root name "aaaaa") reach the plain
** assert(i<4) of DddmpReadInt, which aborts the process on a file the library wrote itself
** (here: a random 20-variable BDD, generator seed 6, found by a search over seeds).
** C location: src_c/dddmp/dddmpDbg.c:98-106 (header loop), :121-140 (int reads),
**             src_c/dddmp/dddmpBinary.c:226 (assert).
** Expected: a text dump of the binary file (or a 0 return for a bad file), never an abort.
*/
//@ build: plain
//@ expect: CD-102 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

static unsigned long long s;
static unsigned nx(void) { s ^= s << 13; s ^= s >> 7; s ^= s << 17; return (unsigned) s; }

/* Random sum of `terms` random cubes over n variables. */
static DdNode *rnd(DdManager *dd, int n, int terms) {
    DdNode *f = Cudd_ReadLogicZero(dd); Cudd_Ref(f);
    for (int t = 0; t < terms; t++) {
        DdNode *c = Cudd_ReadOne(dd); Cudd_Ref(c);
        for (int i = 0; i < n; i++) {
            int r = nx() % 3;
            if (r == 2) continue;
            DdNode *v = Cudd_bddIthVar(dd, i);
            DdNode *u = Cudd_bddAnd(dd, c, r ? v : Cudd_Not(v)); Cudd_Ref(u);
            Cudd_RecursiveDeref(dd, c); c = u;
        }
        DdNode *g = Cudd_bddOr(dd, f, c); Cudd_Ref(g);
        Cudd_RecursiveDeref(dd, f); Cudd_RecursiveDeref(dd, c); f = g;
    }
    return f;
}

static void display(void *arg) {
    (void) arg;
    int r = Dddmp_cuddBddDisplayBinary("f.bdd", "f.txt");
    printf("child: Dddmp_cuddBddDisplayBinary -> %d\n", r);
}

int main(void) {
    int seed = 6;
    s = 0x9e3779b97f4a7c15ULL ^ (unsigned long long) seed * 2654435761ULL;
    DdManager *dd = Cudd_Init(20, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *f = rnd(dd, 20, 1 + seed % 12);
    if (!Dddmp_cuddBddStore(dd, "f", f, NULL, NULL, DDDMP_MODE_BINARY, DDDMP_VARIDS, "f.bdd", NULL)) {
        printf("store failed\n");
        return 1;
    }
    DdNode *g = Dddmp_cuddBddLoad(dd, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL, DDDMP_MODE_BINARY, "f.bdd", NULL);
    printf("the binary file written by C (%d nodes) loads back to the same BDD: %s\n", Cudd_DagSize(f), g == f ? "yes" : "no");
    cd_outcome o = repro_child(display, NULL, 20);
    printf("Dddmp_cuddBddDisplayBinary on it: child %s (expected: normal exit)\n", cd_describe(o));
    cd_result("CD-102", g == f && o.sig == SIGABRT, "DisplayBinary aborts on a valid binary file: %s", cd_describe(o));
    return 0;
}
