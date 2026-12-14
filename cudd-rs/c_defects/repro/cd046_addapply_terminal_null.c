/* CD-046: an addApply operator returns NULL both for "not a terminal case" and for a failed
** terminal computation; cuddAddApplyRecur reads the failure as "not terminal" and recurses.
** Trigger 1: Cudd_addMinus with F == 0 returns cuddAddNegateRecur(dd, G), which is NULL when a
**   reordering fires inside it; the recursion then continues with the old order's levels.
** Trigger 2: Cudd_addPlus of two constants returns cuddUniqueConst(), NULL when no node can be
**   allocated (free list empty + Cudd_SetMaxLive(0)); the recursion then takes cuddT/cuddE of
**   constants.
** C location: src_c/cudd/cuddAddApply.c:318 (Minus terminal case), :146/:187/:288/:322 (constant
**   terminal cases), :770 (res = (*op)(dd,&f,&g); NULL taken as "no terminal case").
*/
//@ build: plain
//@ timeout: 120
//@ expect: CD-046 REPRODUCED: Minus
//@ expect: CD-046 REPRODUCED: Plus
#include "repro.h"
#include "cuddInt.h"

#define N 8
static unsigned long long s = 0x5eed1234ULL;
static unsigned long long nxt(void) { s ^= s << 13; s ^= s >> 7; s ^= s << 17; return s; }
static DdNode *build(DdManager *dd, int *t, int len, int k) {
    if (len == 1) return t[0] ? Cudd_ReadOne(dd) : Cudd_ReadLogicZero(dd);
    int lo[256], hi[256];
    for (int i = 0; i < len / 2; i++) { lo[i] = t[2 * i]; hi[i] = t[2 * i + 1]; }
    DdNode *e = build(dd, lo, len / 2, k + 1); Cudd_Ref(e);
    DdNode *th = build(dd, hi, len / 2, k + 1); Cudd_Ref(th);
    DdNode *r = Cudd_bddIte(dd, Cudd_bddIthVar(dd, k), th, e); Cudd_Ref(r);
    Cudd_RecursiveDeref(dd, th); Cudd_RecursiveDeref(dd, e); Cudd_Deref(r);
    return r;
}

/* Trigger 1 (from verif/minus_reorder.c): F = 2*A - B with sifting forced inside the call. */
static void minus(void *arg) {
    (void) arg;
    int bad = 0;
    DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    for (int i = 0; i < N; i++) Cudd_bddNewVar(dd);
    Cudd_AutodynEnable(dd, CUDD_REORDER_SIFT);
    for (int round = 0; round < 50; round++) {
        int ta[256], tb[256];
        for (int m = 0; m < 256; m++) { ta[m] = nxt() % 3 == 0; tb[m] = nxt() % 3 == 0; }
        DdNode *a = build(dd, ta, 256, 0); Cudd_Ref(a);
        DdNode *b = build(dd, tb, 256, 0); Cudd_Ref(b);
        DdNode *fa = Cudd_BddToAdd(dd, a); Cudd_Ref(fa);
        DdNode *fb = Cudd_BddToAdd(dd, b); Cudd_Ref(fb);
        DdNode *two = Cudd_addConst(dd, 2.0); Cudd_Ref(two);
        DdNode *fa2 = Cudd_addApply(dd, Cudd_addTimes, two, fa); Cudd_Ref(fa2);
        Cudd_SetNextReordering(dd, 0);
        DdNode *r = Cudd_addApply(dd, Cudd_addMinus, fa2, fb);
        if (r == NULL) { printf("round %d: NULL\n", round); continue; }
        Cudd_Ref(r);
        int in[N];
        for (int m = 0; m < 256; m++) {
            for (int i = 0; i < N; i++) in[i] = (m >> i) & 1;
            if (Cudd_V(Cudd_Eval(dd, r, in)) != 2.0 * ta[m] - tb[m]) bad++;
        }
        Cudd_RecursiveDeref(dd, r); Cudd_RecursiveDeref(dd, fa2); Cudd_RecursiveDeref(dd, two);
        Cudd_RecursiveDeref(dd, fa); Cudd_RecursiveDeref(dd, fb);
        Cudd_RecursiveDeref(dd, a); Cudd_RecursiveDeref(dd, b);
    }
    printf("Minus: 50 rounds finished, %d wrong values\n", bad);
    exit(bad ? 2 : 0);
}

/* Trigger 2 (from trans-v2-gaps verif/apply_const_oom.c): x+2 plus 2y with the free list cut. */
static void plus(void *arg) {
    (void) arg;
    DdManager *dd = Cudd_Init(2, 0, 256, 4096, 0);
    DdNode *x = Cudd_addIthVar(dd, 0); Cudd_Ref(x);
    DdNode *y = Cudd_addIthVar(dd, 1); Cudd_Ref(y);
    DdNode *two = Cudd_addConst(dd, 2.0); Cudd_Ref(two);
    DdNode *f = Cudd_addApply(dd, Cudd_addPlus, x, two); Cudd_Ref(f);  /* leaves 2, 3 */
    DdNode *g = Cudd_addApply(dd, Cudd_addTimes, y, two); Cudd_Ref(g); /* leaves 0, 2 */
    dd->nextFree = NULL;      /* no free node left ... */
    Cudd_SetMaxLive(dd, 0);   /* ... and no new chunk may be allocated */
    DdNode *r = Cudd_addApply(dd, Cudd_addPlus, f, g);
    printf("Plus: returned %s, error code %d (expected NULL with CUDD_TOO_MANY_NODES = %d)\n",
           r ? "a node" : "NULL", Cudd_ReadErrorCode(dd), CUDD_TOO_MANY_NODES);
}

int main(void) {
    cd_outcome o = repro_child(minus, NULL, 60);
    printf("Minus child %s (expected: normal exit, 0 wrong values)\n", cd_describe(o));
    cd_result("CD-046", o.sig != 0 || (o.exited && o.code != 0), "Minus with reordering inside: %s", cd_describe(o));
    o = repro_child(plus, NULL, 30);
    printf("Plus child %s (expected: normal exit, NULL + error code)\n", cd_describe(o));
    cd_result("CD-046", o.sig != 0, "Plus of constants when cuddUniqueConst fails: %s", cd_describe(o));
    return 0;
}
