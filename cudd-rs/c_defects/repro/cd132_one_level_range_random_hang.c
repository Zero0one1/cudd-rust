/* CD-132: RANDOM, ANNEALING and GENETIC reordering never end on a one-level range: they draw two
** distinct positions in [lower, upper] (`while (x == y)`, `while (cut1 == cut2)`). A leaf group of a
** tree that only partly exists is clamped by ddFindNodeHiLo to one level, so any tree reordering
** with these methods hangs. RANDOM_PIVOT on the same range swaps level `upper` with the
** non-existent level `upper + 1` and corrupts the permutation.
** C location: src_c/cudd/cuddReorder.c:609-612 (cuddSwapping, random pair loop) and :585-606
** (RANDOM_PIVOT), src_c/cudd/cuddAnneal.c:175 (`while (x == y)`), src_c/cudd/cuddGenetic.c:776
** (`while (cut1 == cut2)`); range from src_c/cudd/cuddGroup.c ddFindNodeHiLo (upper clamped to
** size - 1), guard only for upper == -1 in ddReorderChildren.
*/
//@ build: plain
//@ timeout: 120
//@ expect: CD-132 REPRODUCED
#include "repro.h"
#include "util.h"
#include "mtr.h"
#include "cudd.h"

static int method;
static void run(void *arg) {
    (void) arg;
    DdManager *dd = Cudd_Init(4, 0, 256, 4096, 0);
    /* Group of levels 3..4 on a 4-variable manager: only level 3 exists. */
    Cudd_MakeTreeNode(dd, 3, 2, MTR_DEFAULT);
    DdNode *f = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 0), Cudd_bddXor(dd, Cudd_bddIthVar(dd, 1), Cudd_bddIthVar(dd, 3)));
    Cudd_Ref(f);
    int r = Cudd_ReduceHeap(dd, method, 0);
    printf("    Cudd_ReduceHeap -> %d, DebugCheck %d\n", r, Cudd_DebugCheck(dd));
}

int main(void) {
    struct { int m; const char *name; } ms[] = {{CUDD_REORDER_RANDOM, "RANDOM"}, {CUDD_REORDER_ANNEALING, "ANNEALING"},
                                                 {CUDD_REORDER_GENETIC, "GENETIC"}, {CUDD_REORDER_RANDOM_PIVOT, "RANDOM_PIVOT"}};
    int hangs = 0;
    for (int k = 0; k < 4; k++) {
        method = ms[k].m;
        printf("%s with a tree group clamped to one level:\n", ms[k].name);
        cd_outcome o = repro_child(run, NULL, 5);
        printf("  child %s (expected: returns 1 at once)\n", cd_describe(o));
        if (k < 3 && o.timedout) hangs++;
    }
    cd_result("CD-132", hangs == 3, "%d of RANDOM/ANNEALING/GENETIC loop forever on a one-level range", hangs);
    return 0;
}
