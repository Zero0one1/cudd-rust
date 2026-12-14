/* CD-145: Cudd_addNonSimCompose leaks references when building its replacement relation (key) or
** its cube fails: the `piece == NULL` path and the second `tmp == NULL` path do not release `cube`.
** C location: src_c/cudd/cuddCompose.c:698-711 (Cudd_addNonSimCompose, key/cube construction loop).
** Trigger: allocation failure (free list cut to k nodes + termination callback), k = 0, 1, 2, ...
** Expected: after a failed call, Cudd_CheckZeroRef equals its value before the call.
*/
//@ build: plain
//@ expect: CD-145 REPRODUCED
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
    int n = 6, failures = 0, leaky = 0, maxleak = 0;
    for (int keep = 0; keep < 300; keep++) {
        DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
        Cudd_RegisterTerminationCallback(dd, term, NULL);
        DdNode *x[6];
        for (int i = 0; i < n; i++) { x[i] = Cudd_addIthVar(dd, i); Cudd_Ref(x[i]); }
        /* f = x0 + 2 x2 + 4 x4 ; substitute x0 := x1 * x3, x2 := x5, x4 := x1 */
        DdNode *two = Cudd_addConst(dd, 2.0); Cudd_Ref(two);
        DdNode *four = Cudd_addConst(dd, 4.0); Cudd_Ref(four);
        DdNode *a = Cudd_addApply(dd, Cudd_addTimes, two, x[2]); Cudd_Ref(a);
        DdNode *b = Cudd_addApply(dd, Cudd_addTimes, four, x[4]); Cudd_Ref(b);
        DdNode *c = Cudd_addApply(dd, Cudd_addPlus, a, b); Cudd_Ref(c);
        DdNode *f = Cudd_addApply(dd, Cudd_addPlus, c, x[0]); Cudd_Ref(f);
        DdNode *x13 = Cudd_addApply(dd, Cudd_addTimes, x[1], x[3]); Cudd_Ref(x13);
        DdNode *vec[6] = {x13, x[1], x[5], x[3], x[1], x[5]};
        int before = Cudd_CheckZeroRef(dd);
        cut(dd, keep);
        stop = 1;
        DdNode *r = Cudd_addNonSimCompose(dd, f, vec);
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
    cd_result("CD-145", leaky > 0, "%d of %d failed Cudd_addNonSimCompose calls leak references (up to %d nodes)",
              leaky, failures, maxleak);
    return 0;
}
