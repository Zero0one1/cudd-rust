/* CD-044 (fault-injection reproducer for two of its sites):
**  (a) addWalshInt tests `u` instead of `t` after `t = Cudd_addIte(...)`
**      (src_c/cudd/cuddAddWalsh.c:357-358): when that Cudd_addIte fails, NULL is referenced;
**  (b) BuildConjuncts dereferences factorsNv->g and factorsNnv->h a second time when the last
**      cuddBddIteRecur fails (src_c/cudd/cuddDecomp.c:1878-1879 then :1883-1886), reached
**      through Cudd_bddGenConjDecomp.
** Trigger: the free list is cut to k nodes and a termination callback makes every allocation
** from the empty free list fail, for k = 0, 1, 2, ...; each call runs in a child process.
** Expected: the call returns NULL and the manager stays usable (DebugCheck clean).
** Note: (b) counts every crash or corruption after a failed GenConjDecomp; BuildConjuncts' double
** deref is the site found by review, other failure paths of cuddDecomp.c may contribute.
*/
//@ build: plain
//@ timeout: 300
//@ expect: CD-044 REPRODUCED: \(a\)
//@ expect: CD-044 REPRODUCED: \(b\)
#include "repro.h"
#include "rnd.h"
#include "cuddInt.h"

static int stop = 0;
static int term(const void *arg) { (void) arg; return stop; }
static void cut(DdManager *dd, int keep) {
    DdNode *p; int k = 0;
    if (keep == 0) { dd->nextFree = NULL; return; }
    for (p = dd->nextFree; p != NULL; p = p->next) if (++k == keep) { p->next = NULL; break; }
}

static void walsh(void *arg) {
    int keep = *(int *) arg, n = 4;
    DdManager *dd = Cudd_Init(2 * n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    Cudd_RegisterTerminationCallback(dd, term, NULL);
    DdNode *x[4], *y[4];
    for (int i = 0; i < n; i++) { x[i] = Cudd_addIthVar(dd, 2 * i); Cudd_Ref(x[i]); y[i] = Cudd_addIthVar(dd, 2 * i + 1); Cudd_Ref(y[i]); }
    cut(dd, keep); stop = 1;
    DdNode *r = Cudd_addWalsh(dd, x, y, n);
    stop = 0;
    if (r != NULL) _exit(10);   /* success: no more failures to inject */
    _exit(Cudd_DebugCheck(dd) == 0 ? 0 : 7);
}

static void conj(void *arg) {
    int keep = *(int *) arg, n = 10;
    DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    Cudd_RegisterTerminationCallback(dd, term, NULL);
    unsigned seed = 99;
    DdNode *f = cd_rnd_bdd(dd, n, &seed, 50);
    cut(dd, keep); stop = 1;
    DdNode **parts = NULL;
    int np = Cudd_bddGenConjDecomp(dd, f, &parts);
    stop = 0;
    if (np != 0) _exit(10);
    _exit(Cudd_DebugCheck(dd) == 0 ? 0 : 7);
}

static void sweep(const char *tag, void (*fn)(void *), int maxk, int count_debug) {
    int crashes = 0, bad = 0, failures = 0, k;
    for (k = 0; k < maxk; k++) {
        int fd = dup(1); freopen("/dev/null", "w", stdout);
        cd_outcome o = repro_child(fn, &k, 20);
        fflush(stdout); dup2(fd, 1); close(fd);
        if (o.exited && o.code == 10) break;
        failures++;
        if (!o.exited) { crashes++; if (crashes == 1) printf("%s: k = %d: child %s\n", tag, k, cd_describe(o)); }
        else if (o.code == 7) bad++;
    }
    printf("%s: %d failing calls, %d crashed, %d left DebugCheck errors\n", tag, failures, crashes, bad);
    int hit = crashes + (count_debug ? bad : 0);
    cd_result("CD-044", hit > 0, "%s %d of %d injected failures crash%s", tag, hit, failures, count_debug ? " or corrupt the manager" : "");
}

int main(void) {
    /* (a): only crashes count; DebugCheck errors after a failed ADD call are CD-003 (constant keys). */
    sweep("(a) Cudd_addWalsh", walsh, 400, 0);
    sweep("(b) Cudd_bddGenConjDecomp", conj, 3000, 1);
    return 0;
}
