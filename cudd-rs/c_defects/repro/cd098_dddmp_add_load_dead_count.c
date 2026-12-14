/* CD-098: loading an ADD whose node is a projection function leaves a dead count one too high:
** DddmpCuddDdArrayLoad does Cudd_Ref(var), Cudd_addIte(var, T, E), Cudd_RecursiveDeref(var),
** cuddRef(result). When the result is the projection node itself and nothing else holds it,
** the deref kills it (dead++) and cuddRef revives it without cuddReclaim (dead not decremented).
** C location: src_c/dddmp/dddmpLoad.c:1095-1100 (case DDDMP_ADD), src_c/dddmp/dddmpLoad.c:1108 (cuddRef).
** Expected: Cudd_DebugCheck() == 0 after the load and GC works.
*/
//@ build: plain
//@ expect: CD-098 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

static const char *text =
    ".ver DDDMP-2.0\n.add\n.mode A\n.varinfo 0\n.nnodes 3\n.nvars 2\n.nsuppvars 1\n"
    ".suppvarnames v1\n.orderedvarnames v0 v1\n.ids 1\n.permids 1\n.nroots 1\n.rootids 3\n"
    ".nodes\n1 T 0 0 0\n2 T 1 0 0\n3 1 0 2 1\n.end\n";

static void gc_after(void *arg) {
    (void) arg;
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    FILE *fp = fmemopen((void *) text, strlen(text), "r");
    DdNode *f = Dddmp_cuddAddLoad(dd, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL, DDDMP_MODE_TEXT, NULL, fp);
    Cudd_RecursiveDeref(dd, f);
    printf("child: root released, running a reordering (starts with a garbage collection)\n");
    fflush(stdout);
    Cudd_ReduceHeap(dd, CUDD_REORDER_SIFT, 0);
    printf("child: reordering returned\n");
}

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    FILE *fp = fmemopen((void *) text, strlen(text), "r");
    DdNode *f = Dddmp_cuddAddLoad(dd, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL, DDDMP_MODE_TEXT, NULL, fp);
    fclose(fp);
    printf("loaded root %s the projection function of variable 1\n", f == Cudd_addIthVar(dd, 1) ? "is" : "is not");
    int dc = Cudd_DebugCheck(dd);
    printf("Cudd_DebugCheck after the load = %d (expected 0)\n", dc);
    cd_outcome o = repro_child(gc_after, NULL, 20);
    printf("load, release, garbage collection: child %s (expected: normal exit)\n", cd_describe(o));
    cd_result("CD-098", dc != 0 && o.sig == SIGABRT, "dead count off by one after an ADD load; the next GC aborts");
    return 0;
}
