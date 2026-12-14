/* CD-087 (second trigger): a pre-GC hook that returns 0 vetoes the garbage collection that
** ddReorderPreprocess runs before reordering; the failure is ignored and the swaps work on
** subtables that still hold dead nodes. Same root cause as the expired-time-limit trigger:
** cuddGarbageCollect's failure is not checked.
** C location: src_c/cudd/cuddTable.c:770-774 (cuddGarbageCollect returns 0 when a pre-GC hook
** returns 0), src_c/cudd/cuddReorder.c:1783 (ddReorderPreprocess ignores the result).
** Expected: the reordering fails cleanly, or collects anyway; the manager stays consistent.
*/
//@ build: plain
//@ expect: CD-087 REPRODUCED
#include "repro.h"
#include "rnd.h"
#include "cudd.h"

static int veto(DdManager *dd, const char *s, void *p) { (void) dd; (void) s; (void) p; return 0; }

static void run(void *arg) {
    int with_veto = *(int *) arg, n = 10;
    DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    unsigned seed = 77;
    DdNode *keep = cd_rnd_bdd(dd, n, &seed, 50);
    for (int k = 0; k < 4; k++) { DdNode *g = cd_rnd_bdd(dd, n, &seed, 50); Cudd_RecursiveDeref(dd, g); }
    printf("  before: keys %u dead %u\n", Cudd_ReadKeys(dd), Cudd_ReadDead(dd));
    if (with_veto) Cudd_AddHook(dd, veto, CUDD_PRE_GC_HOOK);
    int r = Cudd_ReduceHeap(dd, CUDD_REORDER_SIFT, 0);
    printf("  Cudd_ReduceHeap(SIFT) -> %d, keys %u dead %u\n", r, Cudd_ReadKeys(dd), Cudd_ReadDead(dd));
    fflush(stdout);
    if (with_veto) Cudd_RemoveHook(dd, veto, CUDD_PRE_GC_HOOK);
    int dc = Cudd_DebugCheck(dd);
    printf("  Cudd_DebugCheck -> %d\n", dc);
    fflush(stdout);
    _exit(dc == 0 ? 0 : 7);
    (void) keep;
}

int main(void) {
    int no = 0, yes = 1;
    printf("control (no hook):\n");
    cd_outcome a = repro_child(run, &no, 60);
    printf("control %s\nwith a vetoing pre-GC hook:\n", cd_describe(a));
    cd_outcome b = repro_child(run, &yes, 60);
    printf("veto %s\n", cd_describe(b));
    int control_ok = a.exited && a.code == 0;
    int veto_bad = !(b.exited && b.code == 0);
    cd_result("CD-087", control_ok && veto_bad,
              "reordering with a vetoed GC leaves the manager inconsistent (control clean: %d)", control_ok);
    return 0;
}
