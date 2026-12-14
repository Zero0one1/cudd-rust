/* CD-155: Cudd_DebugCheck crashes when the node with a reference-count error is a constant.
** It calls debugFindParent(table, f), which scans the subtables of the levels above f:
** `for (i = 0; i < cuddI(table, node->index); i++)`. For a constant, cuddI returns
** CUDD_CONST_INDEX (0x7fffffff), so the loop runs past dd->size and reads subtables[] out of
** bounds until it faults. The function meant to diagnose a broken manager crashes on exactly the
** kind of error it reports (e.g. CD-097, a dropped reference of the constant one).
** C location: src_c/cudd/cuddCheck.c:390-395 (ref count error -> debugFindParent),
** :767 (loop bound cuddI(table, node->index)).
** Trigger: c = Cudd_addConst(dd, 5.0) referenced once by the caller and once by
** f = ITE(x0, c, 0); the caller then drops two references of c (c->ref = 0 < 1 edge).
** Expected: Cudd_DebugCheck prints "ref count error at node ..." and returns 1.
** Control: the same error on an internal node (x0 & x1 as the then child) is reported cleanly.
*/
//@ build: plain
//@ expect: CD-155 REPRODUCED
#include "repro.h"
#include "cudd.h"

static int constant_case;

static void check(void *arg) {
    (void) arg;
    DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x0 = Cudd_addIthVar(dd, 0), *x1 = Cudd_addIthVar(dd, 1), *c, *f;
    Cudd_Ref(x0); Cudd_Ref(x1);
    if (constant_case) {
        c = Cudd_addConst(dd, 5.0);
    } else {
        c = Cudd_addApply(dd, Cudd_addTimes, x1, Cudd_addConst(dd, 5.0));
    }
    Cudd_Ref(c);
    f = Cudd_addIte(dd, x0, c, Cudd_ReadZero(dd));
    Cudd_Ref(f);
    Cudd_Deref(c);   /* the caller's reference */
    Cudd_Deref(c);   /* one too many: c->ref = 0, but f still points to c */
    int r = Cudd_DebugCheck(dd);
    printf("  Cudd_DebugCheck = %d\n", r);
    fflush(stdout);
    _exit(0);
}

int main(void) {
    constant_case = 0;
    cd_outcome ctl = repro_child(check, NULL, 30);
    printf("control (internal node with a ref-count error): %s\n", cd_describe(ctl));
    constant_case = 1;
    cd_outcome o = repro_child(check, NULL, 30);
    printf("constant with a ref-count error: %s\n", cd_describe(o));
    cd_result("CD-155", ctl.exited && o.sig != 0,
              "Cudd_DebugCheck on a constant with a reference-count error: %s (control returns normally)",
              cd_describe(o));
    return 0;
}
