/* CD-126: Cudd_SolveEqn leaks the partial solutions G[j] (j > i) that deeper recursion levels
** stored (referenced) when cuddSolveEqnRecur fails at level i; with automatic reordering the
** retry loop of Cudd_SolveEqn then overwrites them, so the references are lost for good.
** C location: src_c/cudd/cuddSolve.c:222-289 (failure returns of cuddSolveEqnRecur release Fm1,
**             Fn, Fv, Fvbar, w, T but never G[i+1..n-1]); retry loop :123-126.
** Trigger: 60 Cudd_SolveEqn calls on random F over 12 variables (6 unknowns), sifting enabled with
** Cudd_SetNextReordering(dd, 1) before each call; every result and G[i] released by the caller.
** Expected: Cudd_CheckZeroRef == 0 after the loop (as without reordering).
*/
//@ build: plain
//@ expect: CD-126 REPRODUCED
#include "repro.h"
#include "cudd.h"

static int run(int autodyn, int *reorderings) {
    DdManager *dd = Cudd_Init(12, 0, 256, 1 << 10, 0);
    DdNode *x[12], *G[6], *F, *Y, *c, *t;
    int *yIndex, i, k;
    unsigned long long s = 6;
    for (i = 0; i < 12; i++) x[i] = Cudd_bddIthVar(dd, i);
    if (autodyn) Cudd_AutodynEnable(dd, CUDD_REORDER_SIFT);
    for (k = 0; k < 60; k++) {
        if (autodyn) Cudd_SetNextReordering(dd, 1);
        F = Cudd_ReadOne(dd);
        Cudd_Ref(F);
        for (i = 0; i < 8; i++) {
            DdNode *a, *b;
            s = s * 6364136223846793005ULL + 1442695040888963407ULL;
            a = Cudd_bddXor(dd, x[(s >> 33) % 12], x[(s >> 40) % 12]);
            Cudd_Ref(a);
            b = (s >> 60) & 1 ? Cudd_bddOr(dd, F, a) : Cudd_bddAnd(dd, F, Cudd_Not(a));
            Cudd_Ref(b);
            Cudd_RecursiveDeref(dd, a);
            Cudd_RecursiveDeref(dd, F);
            F = b;
        }
        Y = Cudd_ReadOne(dd);
        Cudd_Ref(Y);
        for (i = 6; i < 12; i++) {
            t = Cudd_bddAnd(dd, Y, x[i]);
            Cudd_Ref(t);
            Cudd_RecursiveDeref(dd, Y);
            Y = t;
        }
        c = Cudd_SolveEqn(dd, F, Y, G, &yIndex, 6);
        if (c == NULL) { printf("SolveEqn returned NULL\n"); return -1; }
        Cudd_Ref(c);
        Cudd_RecursiveDeref(dd, c);
        for (i = 0; i < 6; i++) Cudd_RecursiveDeref(dd, G[i]);
        free(yIndex);
        Cudd_RecursiveDeref(dd, Y);
        Cudd_RecursiveDeref(dd, F);
    }
    if (autodyn) Cudd_AutodynDisable(dd);
    *reorderings = (int) Cudd_ReadReorderings(dd);
    int leaked = Cudd_CheckZeroRef(dd);
    Cudd_Quit(dd);
    return leaked;
}

int main(void) {
    int r0 = 0, r1 = 0;
    int l0 = run(0, &r0);
    int l1 = run(1, &r1);
    printf("without reordering: CheckZeroRef = %d (reorderings %d)\n", l0, r0);
    printf("with sifting:       CheckZeroRef = %d (reorderings %d) (expected 0)\n", l1, r1);
    cd_result("CD-126", l0 == 0 && l1 > 0, "%d nodes left referenced after 60 SolveEqn calls under reordering", l1);
    return 0;
}
