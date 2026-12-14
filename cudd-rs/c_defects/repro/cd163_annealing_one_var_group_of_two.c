/* CD-163 (DUPLICATE of CD-132): CUDD_REORDER_ANNEALING on a manager with one variable and a group
** of size 2 (levels 0..1, only level 0 exists) never returns. ddFindNodeHiLo clamps the group to the
** one-level range [0, 0] and cuddAnnealing then draws y until y != x with nvars == 1
** (cuddAnneal.c:172-175). Same root cause and same loop as CD-132; UPSTREAM-B (fork F3) saw it as
** "ANNEALING not finishing within 20 s on 1 variable with a group of size 2".
** Controls: the same manager without the group, and 2 variables with the same group, return 1.
** C location: src_c/cudd/cuddAnneal.c:172-175 (`do y = ... % nvars; while (x == y)`), range from
** src_c/cudd/cuddGroup.c ddFindNodeHiLo (upper clamped to size - 1).
*/
//@ build: plain
//@ timeout: 60
//@ expect: CD-163 REPRODUCED
#include "repro.h"
#include "util.h"
#include "mtr.h"
#include "cudd.h"

static int mode;
static void run(void *arg) {
    (void) arg;
    DdManager *dd = Cudd_Init(1, 0, 256, 4096, 0);
    if (mode == 2) Cudd_bddNewVar(dd);
    if (mode >= 1) Cudd_MakeTreeNode(dd, 0, 2, MTR_DEFAULT);
    DdNode *f = Cudd_bddIthVar(dd, 0);
    Cudd_Ref(f);
    printf("    Cudd_ReduceHeap(ANNEALING) -> %d\n", Cudd_ReduceHeap(dd, CUDD_REORDER_ANNEALING, 0));
}

int main(void) {
    static const char *what[] = {"1 variable, no group", "1 variable, group of levels 0..1",
                                 "2 variables, group of levels 0..1"};
    cd_outcome o[3];
    for (mode = 0; mode < 3; mode++) {
        o[mode] = repro_child(run, NULL, 5);
        printf("    %s: %s\n", what[mode], cd_describe(o[mode]));
    }
    cd_result("CD-163", o[1].timedout && o[0].exited && o[2].exited,
              "ANNEALING hangs on 1 variable with a group of size 2 (one-level range, CD-132); controls return");
    return 0;
}
