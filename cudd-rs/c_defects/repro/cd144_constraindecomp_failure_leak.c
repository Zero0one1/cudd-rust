/* CD-144: Cudd_bddConstrainDecomp frees the decomposition array without dereferencing the
** components it already holds when cuddBddConstrainDecomp fails: those nodes stay referenced forever.
** C location: src_c/cudd/cuddGenCof.c:362-368 (Cudd_bddConstrainDecomp: `if (res == 0) { FREE(decomp); ...`).
** Trigger: allocation failure inside the decomposition (here: the free list is cut to k nodes and a
** termination callback makes every allocation from the empty free list fail), for k = 0, 1, 2, ...
** Expected: after a failed call, Cudd_CheckZeroRef equals its value before the call.
*/
//@ build: plain
//@ expect: CD-144 REPRODUCED
#include "repro.h"
#include "rnd.h"
#include "cuddInt.h"

static int stop = 0;
static int term(const void *arg) { (void) arg; return stop; }

static void cut(DdManager *dd, int keep) {
    DdNode *p; int k = 0;
    if (keep == 0) { dd->nextFree = NULL; return; }
    for (p = dd->nextFree; p != NULL; p = p->next) if (++k == keep) { p->next = NULL; break; }
}

int main(void) {
    int n = 8, failures = 0, leaky = 0, maxleak = 0, successes = 0;
    for (int keep = 0; keep < 400; keep++) {
        DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
        Cudd_RegisterTerminationCallback(dd, term, NULL);
        unsigned seed = 1234;
        DdNode *f = cd_rnd_bdd(dd, n, &seed, 50);
        int before = Cudd_CheckZeroRef(dd);
        cut(dd, keep);
        stop = 1;
        DdNode **d = Cudd_bddConstrainDecomp(dd, f);
        stop = 0;
        if (d == NULL) {
            failures++;
            int after = Cudd_CheckZeroRef(dd);
            if (after != before) { leaky++; if (after - before > maxleak) maxleak = after - before; }
        } else {
            successes++;
            for (int i = 0; i < n; i++) Cudd_RecursiveDeref(dd, d[i]);
            free(d);
            Cudd_Quit(dd);
            break;
        }
        Cudd_Quit(dd);
    }
    printf("%d failed calls, %d of them leave extra referenced nodes (max %d); expected 0\n", failures, leaky, maxleak);
    cd_result("CD-144", leaky > 0, "%d of %d failed Cudd_bddConstrainDecomp calls leak references (up to %d nodes)",
              leaky, failures, maxleak);
    return 0;
}
