/* CD-072: The ZDD cover operations assume that the two ZDD variables of BDD variable i (2i for the
** positive literal, 2i+1 for the negative one) sit on levels (2k, 2k+1) with 2i on top:
** cuddZddGetCofactors3 and cuddZddWeakDiv(F)/cuddZddProduct compare `level >> 1` / `top >> 1`
** (pair numbers computed from levels) and pick the positive/negative literal by level. The doc only
** requires the two variables to be adjacent ("Those two ZDD variables should be adjacent in the
** order", cuddZddFuncs.c:91-93). With adjacent but swapped pairs (2i+1 above 2i), which ZDD
** reordering of the multiplicity groups can produce, Cudd_zddProduct builds nodes whose children
** lie above them: Cudd_DebugCheck reports "ZDD node has illegal children" (a non-canonical ZDD).
** C location: src_c/cudd/cuddZddFuncs.c:1325-1329 (cuddZddGetCofactors3: hv = level >> 1; ht = top >> 1),
**             :910-911 (cuddZddWeakDivF: vf = top_f >> 1; vg = top_g >> 1), cuddZddProduct.
** Control: the same covers under the identity order, and under a permutation of whole aligned pairs
** (4,5,0,1,6,7,2,3), give no DebugCheck error (scratch run: 0 of 300).
*/
//@ build: plain
//@ timeout: 120
//@ expect: CD-072 REPRODUCED
//@ expect: ZDD node has illegal children
#include "repro.h"
#include "cudd.h"

#define NV 4
static DdNode *set(DdManager *dd, unsigned m) {
    DdNode *s = Cudd_ReadOne(dd); Cudd_Ref(s);
    for (int i = 2 * NV - 1; i >= 0; i--)
        if (m >> i & 1) { DdNode *t = Cudd_zddChange(dd, s, i); Cudd_Ref(t); Cudd_RecursiveDerefZdd(dd, s); s = t; }
    return s;
}
static unsigned rcube(void) {
    unsigned m = 0;
    for (int i = 0; i < NV; i++) { int r = rand() % 3; if (r == 1) m |= 1u << (2 * i); if (r == 2) m |= 1u << (2 * i + 1); }
    return m;
}
static DdNode *cover(DdManager *dd, const unsigned *c, int n) {
    DdNode *f = Cudd_ReadZero(dd); Cudd_Ref(f);
    for (int k = 0; k < n; k++) {
        DdNode *s = set(dd, c[k]); DdNode *u = Cudd_zddUnion(dd, f, s); Cudd_Ref(u);
        Cudd_RecursiveDerefZdd(dd, f); Cudd_RecursiveDerefZdd(dd, s); f = u;
    }
    return f;
}

int main(void) {
    int bad[2] = {0, 0};
    srand(1);
    for (int t = 0; t < 100; t++) {
        unsigned F[3], G[3];
        for (int k = 0; k < 3; k++) { F[k] = rcube(); G[k] = rcube(); }
        for (int sw = 0; sw < 2; sw++) {
            DdManager *dd = Cudd_Init(NV, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
            Cudd_zddVarsFromBddVars(dd, 2);
            int swapped[8] = {1, 0, 3, 2, 5, 4, 7, 6};
            if (sw) Cudd_zddShuffleHeap(dd, swapped);
            DdNode *f = cover(dd, F, 3), *g = cover(dd, G, 3);
            DdNode *r = Cudd_zddProduct(dd, f, g); Cudd_Ref(r);
            if (Cudd_DebugCheck(dd)) bad[sw]++;
            Cudd_Quit(dd);
        }
    }
    printf("Cudd_zddProduct of 100 random covers: DebugCheck failures %d with the identity order, %d with swapped pairs (expected 0)\n",
           bad[0], bad[1]);
    cd_result("CD-072", bad[0] == 0 && bad[1] > 0, "adjacent but swapped literal pairs give illegal ZDDs");
    return 0;
}
