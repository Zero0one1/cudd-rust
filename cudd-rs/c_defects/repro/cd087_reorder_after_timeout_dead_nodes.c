/* CD-087: once the time limit has expired, cuddGarbageCollect returns 0 at once
** (cuddTable.c:760), so ddReorderPreprocess (cuddReorder.c:1783) leaves the dead nodes in the
** unique table, and Cudd_ShuffleHeap still swaps (cuddSwapInPlace requires dead == 0: see its
** DD_DEBUG assertions, cuddReorder.c:743-744). The shuffle reports success, the key count
** jumps, and the manager is corrupted: Cudd_DebugCheck then crashes.
** C location: src_c/cudd/cuddTable.c:760-763 (cuddGarbageCollect), src_c/cudd/cuddReorder.c:1783
** (ddReorderPreprocess ignores the failed GC), :743-744 (precondition of cuddSwapInPlace).
*/
//@ build: plain
//@ expect: CD-087 REPRODUCED
#include "repro.h"
#include "cudd.h"

static void run(void *arg) {
    int expire = *(int *) arg, n = 8;
    DdManager *dd = Cudd_Init(n, 0, 256, 4096, 0);
    DdNode *keep = Cudd_ReadLogicZero(dd); Cudd_Ref(keep);
    unsigned s = 1;
    for (int k = 0; k < 40; k++) { /* random cubes; every other sum becomes garbage */
        DdNode *c = Cudd_ReadOne(dd); Cudd_Ref(c);
        for (int i = 0; i < n; i++) {
            s = s * 1103515245u + 12345u;
            int r = (s >> 16) % 3;
            if (r == 2) continue;
            DdNode *v = Cudd_bddIthVar(dd, i);
            DdNode *t = Cudd_bddAnd(dd, c, r ? v : Cudd_Not(v)); Cudd_Ref(t);
            Cudd_RecursiveDeref(dd, c); c = t;
        }
        DdNode *t = Cudd_bddOr(dd, keep, c); Cudd_Ref(t);
        if (k % 2) { Cudd_RecursiveDeref(dd, keep); keep = t; } else Cudd_RecursiveDeref(dd, t);
        Cudd_RecursiveDeref(dd, c);
    }
    printf("[%s] dead %u keys %u\n", expire ? "expired" : "no limit", Cudd_ReadDead(dd), Cudd_ReadKeys(dd));
    if (expire) {
        Cudd_SetTimeLimit(dd, 1); /* 1 ms of CPU time */
        Cudd_ResetStartTime(dd);
        for (volatile long i = 0; i < 300000000L; i++) ;
    }
    int perm[8] = {7, 6, 5, 4, 3, 2, 1, 0};
    int r = Cudd_ShuffleHeap(dd, perm);
    printf("[%s] Cudd_ShuffleHeap -> %d, error code %d, dead %u keys %u\n", expire ? "expired" : "no limit",
           r, Cudd_ReadErrorCode(dd), Cudd_ReadDead(dd), Cudd_ReadKeys(dd));
    Cudd_UnsetTimeLimit(dd);
    Cudd_ClearErrorCode(dd);
    fflush(stdout);
    int dc = Cudd_DebugCheck(dd);
    printf("[%s] Cudd_DebugCheck -> %d\n", expire ? "expired" : "no limit", dc);
}

int main(void) {
    int no = 0, yes = 1;
    cd_outcome a = repro_child(run, &no, 30);
    printf("control (no time limit): child %s\n", cd_describe(a));
    cd_outcome b = repro_child(run, &yes, 30);
    printf("time limit expired: child %s (expected: shuffle fails cleanly or works; DebugCheck 0)\n", cd_describe(b));
    cd_result("CD-087", a.exited && a.code == 0 && b.sig != 0,
              "Cudd_ShuffleHeap after the time limit expired corrupts the unique table (%s)", cd_describe(b));
    return 0;
}
