/* CD-166: Cudd_bddMakePrime fails when a reordering starts inside it.
** cuddBddMakePrime (cuddSat.c:964-1012) walks down the cube with `scan` while it calls the public
** functions Cudd_bddExistAbstract and Cudd_bddLeq. A reordering in one of them rewrites the nodes of
** the cube: `scan` is not referenced, and the variable abstracted (reg->index, read before the call) is
** not the top variable of `scan` any more when its branches are read after the call. The public
** functions repeat themselves and leave dd->reordered == 0, so the retry loop of Cudd_bddMakePrime
** never runs again.
** C location: src_c/cudd/cuddSat.c:976-1000.
** Trigger: a random function f of 6 variables and the cube of its first minterm; automatic SIFT set
** to start at the k-th new node of Cudd_bddMakePrime, for every k until none starts.
** Expected: a prime p with cube <= p <= f. Control: the last k of each seed (no reordering starts).
*/
//@ build: plain
//@ timeout: 120
//@ expect: CD-166 REPRODUCED
#include "repro.h"
#include "cudd.h"

#define N 6
static unsigned long long s;
static int rnd(int n) { s ^= s << 13; s ^= s >> 7; s ^= s << 17; return (int)(s % (unsigned)n); }

/* 1 if p is an implicant of f that no longer is one when any of its literals is dropped. */
static int is_prime(DdManager *dd, DdNode *p, DdNode *f) {
    if (!Cudd_bddLeq(dd, p, f)) return 0;
    for (int i = 0; i < N; i++) {
        DdNode *q = Cudd_bddExistAbstract(dd, p, Cudd_bddIthVar(dd, i)); Cudd_Ref(q);
        int larger = q != p && Cudd_bddLeq(dd, q, f);
        Cudd_RecursiveDeref(dd, q);
        if (larger) return 0;
    }
    return 1;
}
/* One call with the reordering set to start at the k-th new node. Exit status: 0 correct, 1 NULL,
** 2 not an implicant of f or does not contain the cube, 3 implicant, but not prime; + 4 if no
** reordering started. */
struct arg { int seed, k; };
static void one_call(void *p) {
    struct arg *a = p;
    s = a->seed * 0x9e3779b97f4a7c15ULL;
    DdManager *dd = Cudd_Init(N, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *f = Cudd_ReadLogicZero(dd), *cube = NULL; Cudd_Ref(f);
    for (int m = 0; m < 1 << N; m++) {
        if (rnd(3) == 0) continue;
        int phase[N];
        DdNode *x[N];
        for (int i = 0; i < N; i++) { phase[i] = (m >> i) & 1; x[i] = Cudd_bddIthVar(dd, i); }
        DdNode *c = Cudd_bddComputeCube(dd, x, phase, N); Cudd_Ref(c);
        DdNode *t = Cudd_bddOr(dd, f, c); Cudd_Ref(t);
        Cudd_RecursiveDeref(dd, f); f = t;
        if (cube) Cudd_RecursiveDeref(dd, c); else cube = c;
    }
    Cudd_ReduceHeap(dd, CUDD_REORDER_SIFT, 0);
    Cudd_AutodynEnable(dd, CUDD_REORDER_SIFT);
    Cudd_SetNextReordering(dd, Cudd_ReadKeys(dd) - Cudd_ReadDead(dd) + a->k);
    unsigned before = Cudd_ReadReorderings(dd);
    DdNode *r = Cudd_bddMakePrime(dd, cube, f);
    int none = Cudd_ReadReorderings(dd) == before, code;
    Cudd_AutodynDisable(dd);
    if (!r) code = 1;
    else {
        Cudd_Ref(r);
        code = !Cudd_bddLeq(dd, r, f) || !Cudd_bddLeq(dd, cube, r) ? 2 : !is_prime(dd, r, f) ? 3 : 0;
    }
    _exit(code + 4 * none);
}
int main(void) {
    int runs = 0, crashed = 0, n[4] = {0}, control = 0, control_bad = 0;
    for (int seed = 1; seed <= 40; seed++) {
        for (int k = 0, again = 1; again && k < 400; k++) {
            struct arg a = {seed, k};
            cd_outcome o = repro_child(one_call, &a, 10);
            if (!o.exited) { runs++; crashed++; printf("    seed %d, node %d: %s\n", seed, k, cd_describe(o)); }
            else if (o.code & 4) { again = 0; control++; control_bad += o.code != 4; }
            else { runs++; n[o.code & 3]++; }
        }
    }
    cd_result("CD-166", n[1] + n[2] + n[3] + crashed > 0 && control == 40 && !control_bad,
              "%d calls of Cudd_bddMakePrime with a reordering inside: %d right, %d NULL, %d wrong cubes, %d not prime, "
              "%d crashes; %d calls without a reordering: %d wrong",
              runs, n[0], n[1], n[2], n[3], crashed, control, control_bad);
    return 0;
}
