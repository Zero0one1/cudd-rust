/* CD-165: Cudd_addOuterSum returns a wrong ADD when a reordering starts in its inner Cudd_addApply.
** When r and c are constant and M is not, cuddAddOuterSumRecur calls the public Cudd_addApply
** (cuddMatMult.c:646). That function repeats itself after a reordering and leaves dd->reordered == 0,
** so the callers up the recursion do not see that the order has changed. They go on with the old
** levels v and the old cofactors, and build nodes with index invperm[v] of the new order: the result is
** another function, and nodes can have children above them, on which later recursions can crash. Which of
** these happens depends on node addresses and varies between runs.
** C location: src_c/cudd/cuddMatMult.c:646 (call), :660-680 (stale v), :679 (index = dd->invperm[v]).
** Trigger: random ADDs M, r (0, 0.375, ..., 4.125) and c (0 or 1) of 6 variables; automatic SIFT set
** to start at the k-th new node of Cudd_addOuterSum, for every k until none starts.
** Expected: min(M, r + c) on every assignment and Cudd_DebugCheck == 0. Control: the last k of each
** seed, where no reordering starts.
*/
//@ build: plain
//@ timeout: 120
//@ expect: CD-165 REPRODUCED
#include "repro.h"
#include "cudd.h"

#define N 6
static unsigned long long s;
static int rnd(int n) { s ^= s << 13; s ^= s >> 7; s ^= s << 17; return (int)(s % (unsigned)n); }

/* Random ADD with the values 0, step, ..., (n - 1) * step (referenced). */
static DdNode *random_add(DdManager *dd, int n, double step) {
    DdNode *r[1 << N];
    for (int m = 0; m < 1 << N; m++) { r[m] = Cudd_addConst(dd, rnd(n) * step); Cudd_Ref(r[m]); }
    for (int v = N - 1; v >= 0; v--) {
        for (int m = 0; m < 1 << v; m++) {
            DdNode *x = Cudd_addIthVar(dd, v); Cudd_Ref(x);
            DdNode *t = Cudd_addIte(dd, x, r[2 * m + 1], r[2 * m]); Cudd_Ref(t);
            Cudd_RecursiveDeref(dd, r[2 * m]); Cudd_RecursiveDeref(dd, r[2 * m + 1]); Cudd_RecursiveDeref(dd, x);
            r[m] = t;
        }
    }
    return r[0];
}
static double eval(DdManager *dd, DdNode *f, int m) {
    int in[N];
    for (int i = 0; i < N; i++) in[i] = (m >> i) & 1;
    return Cudd_V(Cudd_Eval(dd, f, in));
}
/* One call with the reordering set to start at the k-th new node. Exit status: 0 correct, 1 wrong
** values, 2 right values but Cudd_DebugCheck fails; + 4 if no reordering started. */
struct arg { int seed, k; };
static void one_call(void *p) {
    struct arg *a = p;
    FILE *null = fopen("/dev/null", "w");
    s = a->seed * 0x9e3779b97f4a7c15ULL;
    DdManager *dd = Cudd_Init(N, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *M = random_add(dd, 12, 0.375), *r = random_add(dd, 12, 0.375), *c = random_add(dd, 2, 1.0);
    Cudd_ReduceHeap(dd, CUDD_REORDER_SIFT, 0);
    Cudd_AutodynEnable(dd, CUDD_REORDER_SIFT);
    Cudd_SetNextReordering(dd, Cudd_ReadKeys(dd) - Cudd_ReadDead(dd) + a->k);
    unsigned before = Cudd_ReadReorderings(dd);
    DdNode *res = Cudd_addOuterSum(dd, M, r, c); Cudd_Ref(res);
    int none = Cudd_ReadReorderings(dd) == before, bad = 0;
    for (int m = 0; m < 1 << N; m++) {
        double e = eval(dd, r, m) + eval(dd, c, m), g = eval(dd, M, m);
        bad += eval(dd, res, m) != (e < g ? e : g);
    }
    if (bad) printf("    seed %d, reordering at new node %d: %d of 64 values wrong\n", a->seed, a->k, bad);
    fflush(stdout);
    Cudd_SetStderr(dd, null); Cudd_SetStdout(dd, null);
    _exit((bad ? 1 : Cudd_DebugCheck(dd) ? 2 : 0) + 4 * none);
}
int main(void) {
    int runs = 0, wrong = 0, broken = 0, crashed = 0, control = 0, control_bad = 0;
    for (int seed = 1; seed <= 20; seed++) {
        for (int k = 0, again = 1; again && k < 400; k++) {
            struct arg a = {seed, k};
            cd_outcome o = repro_child(one_call, &a, 10);
            if (!o.exited) {
                runs++; crashed++;
                printf("    seed %d, reordering at new node %d: %s\n", seed, k, cd_describe(o));
            } else if (o.code & 4) {
                again = 0; control++; control_bad += o.code != 4;
            } else {
                runs++; wrong += o.code == 1; broken += o.code == 2;
            }
        }
    }
    cd_result("CD-165", wrong + crashed > 0 && control == 20 && !control_bad,
              "%d calls of Cudd_addOuterSum with a reordering inside: %d wrong results, %d crashes, %d right results in "
              "an inconsistent manager; %d calls without a reordering: %d wrong",
              runs, wrong, crashed, broken, control, control_bad);
    return 0;
}
