/* CD-149: Cudd_addResidue does not release its projection function `var` when Cudd_addIte fails
** in the inner loop (it releases the two layer arrays only).
** C location: src_c/cudd/cuddAddWalsh.c:213-224 (Cudd_addResidue, `tmp == NULL` path).
** Trigger: allocation failure (free list cut to k nodes + termination callback), k = 0, 1, 2, ...
** Expected: after a failed call, Cudd_CheckZeroRef equals its value before the call.
*/
//@ build: plain
//@ expect: CD-149 REPRODUCED
#include "repro.h"
#include "cuddInt.h"

static int stop = 0;
static int term(const void *arg) { (void) arg; return stop; }
static void cut(DdManager *dd, int keep) {
    DdNode *p; int k = 0;
    if (keep == 0) { dd->nextFree = NULL; return; }
    for (p = dd->nextFree; p != NULL; p = p->next) if (++k == keep) { p->next = NULL; break; }
}

int main(void) {
    int failures = 0, leaky = 0, maxleak = 0;
    for (int keep = 0; keep < 300; keep++) {
        DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
        Cudd_RegisterTerminationCallback(dd, term, NULL);
        /* create the variables and the constants 0..m-1 beforehand */
        for (int i = 0; i < 6; i++) Cudd_addIthVar(dd, i);
        int before = Cudd_CheckZeroRef(dd);
        cut(dd, keep);
        stop = 1;
        DdNode *r = Cudd_addResidue(dd, 6, 5, CUDD_RESIDUE_DEFAULT, 0);
        stop = 0;
        if (r == NULL) {
            failures++;
            int after = Cudd_CheckZeroRef(dd);
            if (after != before) { leaky++; if (after - before > maxleak) maxleak = after - before; }
        } else {
            Cudd_Quit(dd);
            break;
        }
        Cudd_Quit(dd);
    }
    printf("%d failed calls, %d of them leave extra referenced nodes (max %d); expected 0\n", failures, leaky, maxleak);
    cd_result("CD-149", leaky > 0, "%d of %d failed Cudd_addResidue calls leak references (up to %d nodes)",
              leaky, failures, maxleak);
    return 0;
}
