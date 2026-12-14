/* CD-162: cuddExact's symmetry pruning compares an absolute level with a relative one.
** checkSymmInfo (cuddExact.c:933-934) tests `table->perm[i] <= level`, where perm[i] is an absolute
** level and `level` is the offset size - k inside the range [lower, upper] (cuddExact.c:225, :250).
** For lower > 0 the test is false more often (perm[i] >= lower), so symmetric variables are no longer
** pruned: exact reordering of a range that does not start at level 0 (a group of the group tree,
** ddReorderChildren -> cuddExact(table, lower, upper), cuddGroup.c:509, or unused variables on top)
** does the work of the unpruned search. Since the buggy test can only be false where the intended
** one (perm[i] <= lower + level) is true, it never prunes wrongly: the cost is time, not results.
** C location: src_c/cudd/cuddExact.c:933-934 (checkSymmInfo), :250 (caller, relative `level`).
** Trigger: the same 8-variable function (random, symmetric in some pairs) at levels 0..7 and at
** levels L..L+7 below L used variables; cuddExact on exactly that range (as ddReorderPreprocess
** prepares it); swap count dd->ddTotalNumberSwapping.
** Expected: the same work for every L (it is the same problem); the control without symmetries
** does the same work for every L.
*/
//@ build: plain
//@ timeout: 120
//@ expect: CD-162 REPRODUCED
#include "repro.h"
#include "util.h"
#include "cuddInt.h"

/* L used dummy variables on top (g = AND of them), then 2P block variables at levels L..L+2P-1.
** f = random function of the block, made symmetric in the pairs (b_v, b_{v+P}) for v < NS. */
static unsigned lcg;
static unsigned rnd(void) { lcg = lcg * 1103515245u + 12345u; return lcg >> 16; }
static void trial(int L, int P, int NS, unsigned seed, long *swaps, int *size) {
    int n = L + 2 * P;
    static unsigned char tt[1 << 16];
    DdManager *dd = Cudd_Init(n, 0, 256, 4096, 0);
    DdNode *g = Cudd_ReadOne(dd); Cudd_Ref(g);
    for (int i = 0; i < L; i++) { DdNode *t = Cudd_bddAnd(dd, g, Cudd_bddIthVar(dd, i)); Cudd_Ref(t); Cudd_RecursiveDeref(dd, g); g = t; }
    lcg = seed;
    for (int m = 0; m < (1 << (2 * P)); m++) tt[m] = rnd() & 1;
    DdNode *f = Cudd_ReadLogicZero(dd); Cudd_Ref(f);
    for (int m = 0; m < (1 << (2 * P)); m++) {
        int c = m;
        for (int v = 0; v < NS; v++) if (((c >> v) & 1) && !((c >> (v + P)) & 1)) c ^= (1 << v) | (1 << (v + P));
        if (!tt[c]) continue;
        DdNode *cube = Cudd_ReadOne(dd); Cudd_Ref(cube);
        for (int v = 0; v < 2 * P; v++) {
            DdNode *x = Cudd_NotCond(Cudd_bddIthVar(dd, L + v), !((m >> v) & 1));
            DdNode *t = Cudd_bddAnd(dd, cube, x); Cudd_Ref(t); Cudd_RecursiveDeref(dd, cube); cube = t;
        }
        DdNode *t = Cudd_bddOr(dd, f, cube); Cudd_Ref(t); Cudd_RecursiveDeref(dd, cube); Cudd_RecursiveDeref(dd, f); f = t;
    }
    cuddCacheFlush(dd);
    cuddGarbageCollect(dd, 0);
    dd->isolated = 0;
    for (int i = 0; i < dd->size; i++) if (dd->vars[i]->ref == 1) dd->isolated++;
    cuddInitInteract(dd);
    dd->ddTotalNumberSwapping = 0;
    if (!cuddExact(dd, L, n - 1)) printf("cuddExact failed\n");
    *swaps = dd->ddTotalNumberSwapping;
    FREE(dd->interact);
    *size = Cudd_DagSize(f);
    Cudd_Quit(dd);
}
int main(void) {
    int P = 4, ok = 1;
    long s[2][3]; int z[2][3];
    for (int k = 0; k < 2; k++) {
        int NS = k ? 1 : 0;   /* k = 0: control (no symmetric pair); k = 1: one symmetric pair */
        for (int t = 0; t < 3; t++) {
            int L = 4 * t;
            trial(L, P, NS, 1, &s[k][t], &z[k][t]);
            printf("    %s, lower = %d: %ld swaps, DagSize %d\n", NS ? "one symmetric pair" : "control, no symmetry",
                   L, s[k][t], z[k][t]);
        }
    }
    ok = s[0][0] == s[0][1] && s[0][1] == s[0][2];
    int more = s[1][1] > s[1][0] && s[1][2] > s[1][0];
    cd_result("CD-162", ok && more,
              "with a symmetric pair, exact reordering of the same problem takes %ld swaps at lower = 0 but %ld / %ld at "
              "lower = 4 / 8 (control without symmetry: %ld / %ld / %ld): symmetry pruning is lost for lower > 0",
              s[1][0], s[1][1], s[1][2], s[0][0], s[0][1], s[0][2]);
    return 0;
}
