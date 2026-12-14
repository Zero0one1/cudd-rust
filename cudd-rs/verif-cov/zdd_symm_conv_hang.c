/* Reproducer (V-cov): Cudd_zddReduceHeap(CUDD_REORDER_SYMM_SIFT_CONV) with a
 * ZDD variable group tree can loop forever in cuddZddSymmSummary.
 *
 * cuddZddSymmSiftingConv (cuddZddSymm.c) sifts, in its convergence pass,
 * `ddMin(siftMaxVar, nvars)` entries of `var[]` although only the first
 * `classes` entries were refilled for the range [lower, upper]; the stale
 * entries make it call cuddZddSymmSiftingConvAux on variables outside the
 * range (it also lacks the `x < lower || x > upper` test of the first pass).
 * The symmetry rings in subtableZ[].next then no longer close inside the
 * range and cuddZddSymmSummary's do/while never terminates. The BDD version
 * (cuddSymmSiftingConv) uses ddMin(siftMaxVar, classes).
 *
 * Update (V-cov follow-up): with the broken rings C also loops forever in
 * the ring walks of zddGroupSiftingDown / cuddZddSymmSifting_up/_down and in
 * group-sifting rounds that swap nothing (seed 27: zddGroupSiftingDown of the
 * root group). The port now stops those loops where they provably never end
 * (C_DEFECTS CD-085; cudd/tests/zdd_symm_conv_hang.rs).
 *
 * Build: cc -O1 -I$CINSTALL/include -I$SRC_C/mtr zdd_symm_conv_hang.c $CINSTALL/lib/libcudd.a -lm
 * Run:   ./a.out SEED   (prints "done" or hangs; run under `timeout 5`)
 */
#include <stdio.h>
#include <stdlib.h>
#include "mtr.h"
#include "cudd.h"

static unsigned long long st;
static unsigned rnd(unsigned n) {
    st ^= st << 13; st ^= st >> 7; st ^= st << 17;
    return (unsigned) (st % n);
}

int main(int argc, char **argv) {
    int n = 9, i, j, k;
    DdNode *f[4], *z[4];
    st = (argc > 1 ? strtoull(argv[1], 0, 10) : 1) * 0x9E3779B97F4A7C15ULL | 1;
    DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    for (k = 0; k < 4; k++) {            /* random sums of products of pairs */
        f[k] = Cudd_ReadLogicZero(dd); Cudd_Ref(f[k]);
        for (j = 0; j < 4; j++) {
            DdNode *a = Cudd_bddIthVar(dd, rnd(n)), *b = Cudd_bddIthVar(dd, rnd(n));
            DdNode *t = Cudd_bddAnd(dd, a, b); Cudd_Ref(t);
            DdNode *g = Cudd_bddOr(dd, f[k], t); Cudd_Ref(g);
            Cudd_RecursiveDeref(dd, t); Cudd_RecursiveDeref(dd, f[k]); f[k] = g;
        }
    }
    Cudd_zddVarsFromBddVars(dd, 1);
    for (k = 0; k < 4; k++) { z[k] = Cudd_zddPortFromBdd(dd, f[k]); Cudd_Ref(z[k]); }
    Cudd_MakeZddTreeNode(dd, 3, 3, MTR_DEFAULT);
    for (i = 0; i < 3; i++)
        Cudd_zddReduceHeap(dd, CUDD_REORDER_SYMM_SIFT_CONV, 0);
    printf("done\n");
    for (k = 0; k < 4; k++) { Cudd_RecursiveDerefZdd(dd, z[k]); Cudd_RecursiveDeref(dd, f[k]); }
    Cudd_Quit(dd);
    return 0;
}
