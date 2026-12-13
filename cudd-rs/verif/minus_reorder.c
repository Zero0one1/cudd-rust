/* C reproduction for a CUDD 3.0 defect found by the mutation study
 * (cudd-rs/verif/MUTATION_REPORT.md): Cudd_addApply(Cudd_addMinus, F, G)
 * with automatic reordering firing inside the call (nextDyn = 0).
 * Cudd_addMinus returns cuddAddNegateRecur(dd, G) when F is the zero
 * constant; if that recursion returns NULL because a reordering happened,
 * cuddAddApplyRecur reads the NULL as "no terminal case" and keeps
 * recursing with the levels of the old order. The C library crashes
 * (SIGSEGV in cuddAddApplyRecur); the faithful Rust port returns ADDs
 * with wrong values.
 *
 * Build: cc -O1 -g -I$CINSTALL/include minus_reorder.c -o minus_reorder \
 *            $CINSTALL/lib/libcudd.a -lm
 * (CINSTALL=/utils/trans_proj/.temp/cinstall); run: ./minus_reorder 50
 */
#include <stdio.h>
#include <stdlib.h>
#include "cudd.h"
#define N 8
static unsigned long long s = 0x5eed1234ULL;
static unsigned long long nxt(void) { s ^= s << 13; s ^= s >> 7; s ^= s << 17; return s; }
static DdNode *build(DdManager *dd, int *t, int len, int k) {
    if (len == 1) { DdNode *r = t[0] ? Cudd_ReadOne(dd) : Cudd_ReadLogicZero(dd); return r; }
    int lo[256], hi[256];
    for (int i = 0; i < len / 2; i++) { lo[i] = t[2 * i]; hi[i] = t[2 * i + 1]; }
    DdNode *e = build(dd, lo, len / 2, k + 1); Cudd_Ref(e);
    DdNode *th = build(dd, hi, len / 2, k + 1); Cudd_Ref(th);
    DdNode *r = Cudd_bddIte(dd, Cudd_bddIthVar(dd, k), th, e); Cudd_Ref(r);
    Cudd_RecursiveDeref(dd, th); Cudd_RecursiveDeref(dd, e); Cudd_Deref(r);
    return r;
}
int main(int argc, char **argv) {
    int rounds = argc > 1 ? atoi(argv[1]) : 50, bad = 0, reord = 0;
    DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    for (int i = 0; i < N; i++) Cudd_bddNewVar(dd);
    Cudd_AutodynEnable(dd, CUDD_REORDER_SIFT);
    for (int round = 0; round < rounds; round++) {
        int ta[256], tb[256];
        for (int m = 0; m < 256; m++) { ta[m] = nxt() % 3 == 0; tb[m] = nxt() % 3 == 0; }
        DdNode *a = build(dd, ta, 256, 0); Cudd_Ref(a);
        DdNode *b = build(dd, tb, 256, 0); Cudd_Ref(b);
        DdNode *fa = Cudd_BddToAdd(dd, a); Cudd_Ref(fa);
        DdNode *fb = Cudd_BddToAdd(dd, b); Cudd_Ref(fb);
        DdNode *two = Cudd_addConst(dd, 2.0); Cudd_Ref(two);
        DdNode *fa2 = Cudd_addApply(dd, Cudd_addTimes, two, fa); Cudd_Ref(fa2);
        unsigned before = Cudd_ReadReorderings(dd);
        Cudd_SetNextReordering(dd, 0);
        DdNode *r = Cudd_addApply(dd, Cudd_addMinus, fa2, fb);
        reord += Cudd_ReadReorderings(dd) - before;
        if (r == NULL) { printf("round %d NULL\n", round); return 1; }
        Cudd_Ref(r);
        int wrong = 0, in[N];
        for (int m = 0; m < 256; m++) {
            for (int i = 0; i < N; i++) in[i] = (m >> i) & 1;
            double v = Cudd_V(Cudd_Eval(dd, r, in));
            if (v != 2.0 * ta[m] - tb[m]) wrong++;
        }
        if (wrong) { bad++; printf("round %d: %d wrong values\n", round, wrong); }
        Cudd_RecursiveDeref(dd, r);
        Cudd_RecursiveDeref(dd, fa2); Cudd_RecursiveDeref(dd, two);
        Cudd_RecursiveDeref(dd, fa); Cudd_RecursiveDeref(dd, fb);
        Cudd_RecursiveDeref(dd, a); Cudd_RecursiveDeref(dd, b);
    }
    printf("rounds %d, wrong %d, reorderings inside Minus %d, DebugCheck %d\n", rounds, bad, reord, Cudd_DebugCheck(dd));
    Cudd_Quit(dd);
    return 0;
}
