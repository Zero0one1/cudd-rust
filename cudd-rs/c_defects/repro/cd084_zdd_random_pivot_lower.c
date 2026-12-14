/* CD-084: cuddZddSwapping with CUDD_REORDER_RANDOM_PIVOT draws the upper-region variable as
** "x = Cudd_Random() % (pivot - lower - 1)" without adding lower, so inside a group that does
** not start at level 0 it swaps a variable of another group into the group (group constraints
** of the ZDD tree are broken). The BDD counterpart has the same expression
** (src_c/cudd/cuddReorder.c:605).
** C location: src_c/cudd/cuddZddReord.c:735 (cuddZddSwapping).
** Family from glibc rand() with srand(14) (found by a 300-seed search: 2 broken orders,
** 0 for CUDD_REORDER_SIFT on the same inputs).
*/
//@ build: plain
//@ expect: CD-084 REPRODUCED
#include "repro.h"
#include "mtr.h"
#include "cudd.h"

static DdNode *set(DdManager *dd, unsigned m, int nz) {
    DdNode *z = Cudd_ReadOne(dd); Cudd_Ref(z);
    for (int i = 0; i < nz; i++)
        if (m >> i & 1) { DdNode *t = Cudd_zddChange(dd, z, i); Cudd_Ref(t); Cudd_RecursiveDerefZdd(dd, z); z = t; }
    return z;
}

/* Returns 1 if the levels 0..3 do not hold exactly one of the groups {0..3}, {4..7}. */
static int broken(Cudd_ReorderingType method) {
    int nz = 8;
    srand(14);
    DdManager *dd = Cudd_Init(0, nz, 256, 4096, 0);
    Cudd_MakeZddTreeNode(dd, 0, 4, MTR_DEFAULT);
    Cudd_MakeZddTreeNode(dd, 4, 4, MTR_DEFAULT);
    DdNode *f = Cudd_ReadZero(dd); Cudd_Ref(f);
    int ns = 5 + rand() % 40;
    for (int k = 0; k < ns; k++) {
        DdNode *c = set(dd, rand() & 255, nz);
        DdNode *u = Cudd_zddUnion(dd, f, c); Cudd_Ref(u);
        Cudd_RecursiveDerefZdd(dd, f); Cudd_RecursiveDerefZdd(dd, c); f = u;
    }
    int r = Cudd_zddReduceHeap(dd, method, 0);
    printf("method %d -> %d, ZDD order:", (int) method, r);
    int g0 = Cudd_ReadInvPermZdd(dd, 0) / 4, bad = 0;
    for (int l = 0; l < nz; l++) printf(" %d", Cudd_ReadInvPermZdd(dd, l));
    for (int l = 0; l < 4; l++) if (Cudd_ReadInvPermZdd(dd, l) / 4 != g0) bad = 1;
    printf("  groups {0..3},{4..7} contiguous: %s\n", bad ? "no" : "yes");
    Cudd_Quit(dd);
    return bad;
}

int main(void) {
    int sift = broken(CUDD_REORDER_SIFT);
    int pivot = broken(CUDD_REORDER_RANDOM_PIVOT);
    printf("expected: every method keeps both groups contiguous\n");
    cd_result("CD-084", !sift && pivot, "RANDOM_PIVOT moves a variable of another group into a group");
    return 0;
}
