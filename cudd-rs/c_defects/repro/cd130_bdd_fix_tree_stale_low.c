/* CD-130: cuddBddAlignToZdd ends with bddFixTree, which sets each group's low to
** perm[index], where index is the group's first variable at creation, not the variable at its
** top level. After ZDD reordering with BDD realignment has permuted the variables inside a
** group, the group's low is stale and the root can start above level 0 and extend past the last
** level; Cudd_PrintGroupedOrder then reads invperm past the variables (CD-131 symptom) and the
** following BDD sifting moves variables out of their groups.
** C location: src_c/cudd/cuddReorder.c:1946-1964 (bddFixTree), called at :1244 (cuddBddAlignToZdd).
** The ZDD twin zddFixTree (src_c/cudd/cuddZddReord.c:1561-1579) has the same rule.
*/
//@ build: plain
//@ expect: CD-130 REPRODUCED
#include "repro.h"
#include <stdint.h>
#include "util.h"
#include "mtr.h"
#include "mtrInt.h"
#include "cudd.h"

static void pt(MtrNode *n, int d) {
    for (; n; n = n->younger) {
        printf("  %*s(low %d size %d index %d%s)\n", 2 * d, "", n->low, n->size, n->index, n->flags & MTR_FIXED ? " FIXED" : "");
        pt(n->child, d + 1);
    }
}
static MtrNode *find(MtrNode *n, int size) {
    for (; n; n = n->younger) {
        if (n->size == size) return n;
        MtrNode *c = find(n->child, size);
        if (c) return c;
    }
    return NULL;
}

static DdManager *setup(void) {
    DdManager *dd = Cudd_Init(6, 0, 256, 4096, 0);
    Cudd_zddVarsFromBddVars(dd, 2);                     /* ZDD variables 2i, 2i+1 for BDD variable i */
    Cudd_MakeTreeNode(dd, 0, 6, MTR_DEFAULT);
    Cudd_MakeTreeNode(dd, 0, 3, MTR_DEFAULT);           /* group {x0, x1, x2} */
    Cudd_MakeTreeNode(dd, 3, 2, MTR_FIXED);             /* group {x3, x4} */
    int zp[12] = {2, 3, 0, 1, 4, 5, 6, 7, 8, 9, 10, 11}; /* ZDD pair of x1 above the pair of x0 */
    Cudd_zddShuffleHeap(dd, zp);
    DdNode *z = Cudd_zddIthVar(dd, 0); Cudd_Ref(z);
    Cudd_bddRealignEnable(dd);
    Cudd_zddReduceHeap(dd, CUDD_REORDER_SIFT, 0);     /* realigns the BDD order to the ZDD order */
    return dd;
}

static void zdd_sift_child(void *arg) {
    (void) arg;
    DdManager *dd = setup();
    Cudd_bddRealignDisable(dd);
    Cudd_ReduceHeap(dd, CUDD_REORDER_SIFT, 0);
    printf("child: second ZDD sifting...\n"); fflush(stdout);
    int r = Cudd_zddReduceHeap(dd, CUDD_REORDER_SIFT, 0);
    printf("child: returned %d\n", r);
}

int main(void) {
    DdManager *dd = setup();
    int p[6];
    for (int i = 0; i < 6; i++) p[i] = Cudd_ReadPerm(dd, i);
    printf("BDD order after ZDD sifting with realignment: perm = %d %d %d %d %d %d\n", p[0], p[1], p[2], p[3], p[4], p[5]);
    printf("BDD group tree:\n"); pt(Cudd_ReadTree(dd), 0);
    MtrNode *g = find(Cudd_ReadTree(dd), 3);
    int mn = p[0] < p[1] ? p[0] : p[1]; if (p[2] < mn) mn = p[2];
    MtrNode *root = Cudd_ReadTree(dd);
    int stale = g && g->low != mn;
    int past = root->low + root->size > Cudd_ReadSize(dd);
    printf("group {x0,x1,x2}: tree low %d, actual top level %d (expected %d)\n", g ? g->low : -1, mn, mn);
    printf("root: levels %d..%d on a %d-variable manager (expected 0..%d)\n", root->low, root->low + root->size - 1,
           Cudd_ReadSize(dd), Cudd_ReadSize(dd) - 1);
    printf("Cudd_PrintGroupedOrder: "); fflush(stdout);
    Cudd_PrintGroupedOrder(dd, "BDD", NULL); fflush(stdout);

    /* Next BDD sifting with the stale tree. */
    Cudd_bddRealignDisable(dd);
    Cudd_ReduceHeap(dd, CUDD_REORDER_SIFT, 0);
    for (int i = 0; i < 6; i++) p[i] = Cudd_ReadPerm(dd, i);
    printf("after BDD sifting: perm = %d %d %d %d %d %d\n", p[0], p[1], p[2], p[3], p[4], p[5]);
    int split = abs(p[3] - p[4]) != 1;
    printf("fixed group {x3,x4} at levels %d and %d: %s\n", p[3], p[4], split ? "split (expected adjacent)" : "adjacent");
    cd_outcome o = repro_child(zdd_sift_child, NULL, 10);
    printf("second ZDD sifting (child): %s\n", cd_describe(o));
    cd_result("CD-130", stale && past && split, "bddFixTree leaves group low %d for a group whose top level is %d; root extends to level %d; next BDD sifting splits the FIXED group",
              g ? g->low : -1, mn, root->low + root->size - 1);
    return 0;
}
