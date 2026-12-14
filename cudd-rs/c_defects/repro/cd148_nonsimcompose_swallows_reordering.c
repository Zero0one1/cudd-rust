/* CD-148: cuddAddNonSimComposeRecur calls the public Cudd_addIthVar inside the recursion. Its own
** retry loop absorbs a reordering triggered there (it resets dd->reordered to 0 and retries), so
** the outer retry loop of Cudd_addNonSimCompose never learns that the order changed and the
** recursion continues with levels and cofactors of the old order.
** C location: src_c/cudd/cuddCompose.c:1494 (Cudd_addIthVar inside cuddAddNonSimComposeRecur),
**             src_c/cudd/cuddAPI.c (Cudd_addIthVar retry loop), :722-731 (outer retry loop).
** Trigger: automatic reordering that fires inside the composition. The odd variables are substituted
** by functions of the even variables (never substituted themselves, so CD-047 cannot interfere), and
** the highest index is substituted, so lastsub = N and the CD-046 overflow cannot happen either.
** Controls: no reordering; and an explicit sifting before the call (changed order, no reordering
** inside the call).
** Expected: the correct composition, a consistent manager.
*/
//@ build: plain
//@ timeout: 300
//@ expect: CD-148 REPRODUCED
//@ skip: not reproduced: 82 of 150 runs reordered inside the call, all results correct and DebugCheck clean; a first version without the lastsub guard crashed 64/150 runs, which is the CD-046 heap overflow after the order change, not this mechanism
#include "repro.h"
#include "rnd.h"
#include "cudd.h"

#define N 8
static int bad_value, bad_check;

static DdNode *rnd_add(DdManager *dd, unsigned *seed, int dens) {
    DdNode *b = cd_rnd_bdd(dd, N, seed, dens);
    DdNode *a = Cudd_BddToAdd(dd, b); Cudd_Ref(a);
    Cudd_RecursiveDeref(dd, b);
    return a;
}

static void trial(void *arg) {
    int t = ((int *) arg)[0], autodyn = ((int *) arg)[1];
    DdManager *dd = Cudd_Init(N, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    unsigned seed = 4000 + t / 50;
    DdNode *f = rnd_add(dd, &seed, 50);
    DdNode *vec[N];
    for (int i = 0; i < N; i++) {
        if (i % 2 == 1) {
            /* image over even variables only */
            DdNode *b = Cudd_ReadOne(dd); Cudd_Ref(b);
            for (int j = 0; j < N; j += 2) {
                seed = seed * 1103515245u + 12345u;
                if ((seed >> 16) & 1) continue;
                DdNode *v = Cudd_bddIthVar(dd, j);
                DdNode *c = ((seed >> 17) & 1) ? Cudd_bddOr(dd, b, v) : Cudd_bddXor(dd, b, v);
                Cudd_Ref(c); Cudd_RecursiveDeref(dd, b); b = c;
            }
            vec[i] = Cudd_BddToAdd(dd, b); Cudd_Ref(vec[i]); Cudd_RecursiveDeref(dd, b);
        } else {
            vec[i] = Cudd_addIthVar(dd, i); Cudd_Ref(vec[i]);
        }
    }
    if (autodyn == 1) Cudd_ReduceHeap(dd, CUDD_REORDER_SIFT, 0);
    if (autodyn == 2) {
        Cudd_AutodynEnable(dd, CUDD_REORDER_SIFT);
        Cudd_SetNextReordering(dd, Cudd_ReadKeys(dd) - Cudd_ReadDead(dd) + 1 + t % 50);
    }
    DdNode *r = Cudd_addNonSimCompose(dd, f, vec);
    if (r == NULL) _exit(3);
    if (autodyn == 2 && Cudd_ReadReorderings(dd) == 0) _exit(4);
    Cudd_Ref(r);
    Cudd_AutodynDisable(dd);
    int wrong = 0, in[N], sub[N];
    for (int m = 0; m < (1 << N); m++) {
        for (int i = 0; i < N; i++) in[i] = (m >> i) & 1;
        for (int i = 0; i < N; i++) sub[i] = Cudd_V(Cudd_Eval(dd, vec[i], in)) != 0.0;
        if (Cudd_V(Cudd_Eval(dd, r, in)) != Cudd_V(Cudd_Eval(dd, f, sub))) wrong++;
    }
    int dc = Cudd_DebugCheck(dd);
    _exit((wrong ? 1 : 0) | (dc ? 2 : 0));
}

int main(void) {
    int noreord = 0, crashes[3] = {0}, wrong[3] = {0}, inconsistent[3] = {0}, nulls[3] = {0};
    for (int a = 0; a < 3; a++)
        for (int t = 0; t < 150; t++) {
            int arg[2] = {t, a};
            int fd = dup(1); freopen("/dev/null", "w", stdout); /* silence DebugCheck output */
            cd_outcome o = repro_child(trial, arg, 20);
            fflush(stdout); dup2(fd, 1); close(fd);
            if (!o.exited) crashes[a]++;
            else if (o.code == 3) nulls[a]++;
            else if (o.code == 4) noreord++;
            else { if (o.code & 1) wrong[a]++; if (o.code & 2) inconsistent[a]++; }
        }
    printf("control (no autodyn): %d crashes, %d wrong results, %d DebugCheck failures, %d NULL of 150\n",
           crashes[0], wrong[0], inconsistent[0], nulls[0]);
    printf("control (sifting before the call): %d crashes, %d wrong results, %d DebugCheck failures, %d NULL of 150\n",
           crashes[1], wrong[1], inconsistent[1], nulls[1]);
    printf("autodyn inside the call: %d crashes, %d wrong results, %d DebugCheck failures, %d NULL of 150\n",
           crashes[2], wrong[2], inconsistent[2], nulls[2]);
    printf("autodyn runs without any reordering: %d\n", noreord);
    int clean_control = crashes[0] + wrong[0] + inconsistent[0] + crashes[1] + wrong[1] + inconsistent[1] == 0;
    cd_result("CD-148", clean_control && crashes[2] + wrong[2] + inconsistent[2] > 0,
              "reordering inside Cudd_addNonSimCompose is swallowed by Cudd_addIthVar");
    return 0;
}
