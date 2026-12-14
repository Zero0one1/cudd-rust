/* AUDIT6 edge cases of the C ABI: callbacks that re-enter the library
 * (hooks, termination callback, timeout handler), out-of-memory callback
 * bookkeeping, per-manager state after Cudd_Quit, generators with garbage
 * collection inside the loop body, malloc'ed strings and arrays freed with
 * free(), and NULL arguments that the C functions accept. */
#define _GNU_SOURCE
#include "ctest.h"

#define NX 11

static DdManager *gdd;

/* x_i == y_i for all i, with all x above all y: exponential in NX. */
static DdNode *hard(DdManager *dd)
{
    DdNode *f = Cudd_ReadOne(dd), *t, *e;
    int i;
    Cudd_Ref(f);
    for (i = 0; i < NX; i++) {
        e = Cudd_bddXnor(dd, Cudd_bddIthVar(dd, i), Cudd_bddIthVar(dd, NX + i));
        if (e == NULL) { Cudd_RecursiveDeref(dd, f); return NULL; }
        Cudd_Ref(e);
        t = Cudd_bddAnd(dd, f, e);
        if (t == NULL) { Cudd_RecursiveDeref(dd, e); Cudd_RecursiveDeref(dd, f); return NULL; }
        Cudd_Ref(t);
        Cudd_RecursiveDeref(dd, e);
        Cudd_RecursiveDeref(dd, f);
        f = t;
    }
    return f;
}

/* Builds and drops many nodes (x_i == y_{i+r}), so that garbage
 * collections happen. */
static int churn_round;
static void churn(DdManager *dd, int rounds)
{
    int r, i;
    for (r = 0; r < rounds; r++) {
        DdNode *f = Cudd_ReadOne(dd), *t, *e;
        int k = ++churn_round;
        Cudd_Ref(f);
        for (i = 0; i < NX; i++) {
            e = Cudd_bddXnor(dd, Cudd_bddIthVar(dd, i), Cudd_bddIthVar(dd, NX + (i + k) % NX));
            Cudd_Ref(e);
            t = Cudd_bddAnd(dd, f, Cudd_NotCond(e, k & 1));
            Cudd_Ref(t);
            Cudd_RecursiveDeref(dd, e);
            Cudd_RecursiveDeref(dd, f);
            f = t;
        }
        Cudd_RecursiveDeref(dd, f);
    }
}

/* ---- hooks -------------------------------------------------------------- */

static int gc_hook_calls, reord_hook_calls;

static int gc_hook(DdManager *dd, const char *s, void *data)
{
    /* Re-enters the library with the manager the hook was given. */
    gc_hook_calls++;
    printf("gc hook %s data=%p size=%d dead>0=%d\n", s, data, Cudd_ReadSize(dd),
           Cudd_ReadDead(dd) > 0);
    return 1;
}

static int reord_hook(DdManager *dd, const char *s, void *data)
{
    reord_hook_calls++;
    /* data is the method for pre-reordering hooks, the elapsed time for
     * post-reordering hooks (not printed). */
    printf("reord hook %s method=%ld nodes=%ld perm0=%d\n", s,
           reord_hook_calls % 2 ? (long) data : -1L, Cudd_ReadNodeCount(dd), Cudd_ReadPerm(dd, 0));
    return 1;
}

static int veto_hook(DdManager *dd, const char *s, void *data)
{
    (void) dd; (void) data;
    printf("veto hook %s\n", s);
    return 0;
}

/* ---- termination and timeout -------------------------------------------- */

static int term_calls, term_limit;

static int term_after(const void *arg)
{
    term_calls++;
    if (term_calls >= *(const int *) arg) {
        /* Re-enters the library (with a saved pointer) and unregisters the
         * callback that is running. */
        printf("terminating at call %d, nodes=%ld\n", term_calls, Cudd_ReadNodeCount(gdd));
        Cudd_UnregisterTerminationCallback(gdd);
        return 1;
    }
    return 0;
}

static int toh_calls;
static void timeout_handler(DdManager *dd, void *arg)
{
    void *a = NULL;
    DD_TOHFP h = Cudd_ReadTimeoutHandler(dd, &a);
    toh_calls++;
    printf("timeout handler: arg ok=%d errcode=%d read-back handler ok=%d arg ok=%d\n",
           arg == (void *) &toh_calls, (int) Cudd_ReadErrorCode(dd),
           h == timeout_handler, a == (void *) &toh_calls);
    Cudd_UnsetTimeLimit(dd);
}

static void my_oom(size_t size) { (void) size; }

int main(void)
{
    DdManager *dd;
    DdNode *f, *g;
    DdGen *gen;
    int i, n;

    /* Hooks that call back into the library. */
    dd = Cudd_Init(2 * NX, 0, 256, 1 << 10, 0);
    gdd = dd;
    CHECK(Cudd_AddHook(dd, gc_hook, CUDD_PRE_GC_HOOK) == 1);
    CHECK(Cudd_AddHook(dd, gc_hook, CUDD_POST_GC_HOOK) == 1);
    CHECK(Cudd_AddHook(dd, reord_hook, CUDD_PRE_REORDERING_HOOK) == 1);
    CHECK(Cudd_AddHook(dd, reord_hook, CUDD_POST_REORDERING_HOOK) == 1);
    f = hard(dd);
    churn(dd, 4);
    printf("hard: dag=%d gc=%d gc_hook_calls=%d\n", Cudd_DagSize(f),
           Cudd_ReadGarbageCollections(dd), gc_hook_calls);
    printf("reduce=%d\n", Cudd_ReduceHeap(dd, CUDD_REORDER_SIFT, 0));
    printf("after sift: dag=%d reord_hook_calls=%d\n", Cudd_DagSize(f), reord_hook_calls);
    CHECK(Cudd_AddHook(dd, veto_hook, CUDD_PRE_REORDERING_HOOK) == 1);
    printf("vetoed reduce=%d reorderings=%d\n", Cudd_ReduceHeap(dd, CUDD_REORDER_RANDOM, 0),
           Cudd_ReadReorderings(dd));
    CHECK(Cudd_RemoveHook(dd, veto_hook, CUDD_PRE_REORDERING_HOOK) == 1);
    CHECK(Cudd_RemoveHook(dd, veto_hook, CUDD_PRE_REORDERING_HOOK) == 0);
    CHECK(Cudd_RemoveHook(dd, gc_hook, CUDD_PRE_GC_HOOK) == 1);
    CHECK(Cudd_RemoveHook(dd, gc_hook, CUDD_POST_GC_HOOK) == 1);
    CHECK(Cudd_RemoveHook(dd, reord_hook, CUDD_PRE_REORDERING_HOOK) == 1);
    CHECK(Cudd_RemoveHook(dd, reord_hook, CUDD_POST_REORDERING_HOOK) == 1);
    Cudd_RecursiveDeref(dd, f);
    quit(dd);

    /* A termination callback that unregisters itself; the operation fails
     * cleanly and the next one succeeds. */
    dd = Cudd_Init(2 * NX, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    gdd = dd;
    term_limit = 3;
    Cudd_RegisterTerminationCallback(dd, term_after, &term_limit);
    f = hard(dd);
    printf("terminated: f==NULL=%d errcode=%d calls=%d\n", f == NULL,
           (int) Cudd_ReadErrorCode(dd), term_calls);
    Cudd_ClearErrorCode(dd);
    printf("after termination: CheckZeroRef=%d\n", Cudd_CheckZeroRef(dd));
    f = hard(dd);
    CHECK(f != NULL);
    printf("retry: dag=%d calls=%d\n", Cudd_DagSize(f), term_calls);
    Cudd_RecursiveDeref(dd, f);
    quit(dd);

    /* A timeout handler: it reads itself back and lifts the limit. */
    dd = Cudd_Init(2 * NX, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    Cudd_RegisterTimeoutHandler(dd, timeout_handler, &toh_calls);
    {
        void *a = NULL;
        CHECK(Cudd_ReadTimeoutHandler(dd, &a) == timeout_handler && a == &toh_calls);
    }
    Cudd_SetTimeLimit(dd, 0);
    Cudd_ResetStartTime(dd);
    {
        /* Wait until at least 2 ms of CPU time have passed, so the limit has
         * expired before the first check. */
        volatile unsigned long spin = 0;
        unsigned long t0 = Cudd_ReadElapsedTime(dd);
        while (Cudd_ReadElapsedTime(dd) < t0 + 2) spin++;
    }
    f = hard(dd);
    printf("timeout: f==NULL=%d handler calls=%d limit unset=%d\n", f == NULL, toh_calls,
           Cudd_ReadTimeLimit(dd) == ~0UL);
    if (f != NULL) Cudd_RecursiveDeref(dd, f);
    Cudd_ClearErrorCode(dd);
    Cudd_RegisterTimeoutHandler(dd, NULL, NULL);
    {
        void *a = (void *) &a;
        CHECK(Cudd_ReadTimeoutHandler(dd, &a) == NULL && a == NULL);
    }
    quit(dd);

    /* Out-of-memory callbacks: the previous one is returned. */
    dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    printf("oom: initial==Cudd_OutOfMem %d\n", Cudd_RegisterOutOfMemoryCallback(dd, my_oom) == Cudd_OutOfMem);
    printf("oom: prev==my_oom %d\n", Cudd_RegisterOutOfMemoryCallback(dd, Cudd_OutOfMem) == my_oom);
    Cudd_UnregisterOutOfMemoryCallback(dd);
    printf("oom: after unregister==Cudd_OutOfMemSilent %d\n",
           Cudd_RegisterOutOfMemoryCallback(dd, Cudd_OutOfMem) == Cudd_OutOfMemSilent);
    quit(dd);

    /* State that belongs to a manager must not survive Cudd_Quit (a new
     * manager often gets the freed manager's address). */
    for (i = 0; i < 4; i++) {
        dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
        Cudd_SetApplicationHook(dd, (void *) &term_limit);
        (void) Cudd_RegisterOutOfMemoryCallback(dd, my_oom);
        Cudd_Quit(dd);
    }
    dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    /* Not compared: Cudd_ReadApplicationHook of a fresh manager, because C
     * never initialises dd->hooks (an uninitialised read; capi/tests/audit6.rs
     * checks that the Rust layer returns NULL). */
    printf("fresh manager: oom default=%d\n",
           Cudd_RegisterOutOfMemoryCallback(dd, my_oom) == Cudd_OutOfMem);
    quit(dd);

    /* Generators with garbage collection inside the loop body (legal: f is
     * referenced, so the nodes being enumerated stay alive). */
    dd = Cudd_Init(2 * NX, 0, 256, 1 << 10, 0);
    {
        int *cube;
        CUDD_VALUE_TYPE val;
        DdNode *node;
        int gcs = Cudd_ReadGarbageCollections(dd);
        DdNode *t;
        t = Cudd_bddOr(dd, Cudd_bddIthVar(dd, 3), Cudd_bddIthVar(dd, 5));
        Cudd_Ref(t);
        f = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 0), t);
        Cudd_Ref(f);
        Cudd_RecursiveDeref(dd, t);
        t = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 1), Cudd_Not(Cudd_bddIthVar(dd, 2)));
        Cudd_Ref(t);
        g = Cudd_bddOr(dd, f, t);
        Cudd_Ref(g);
        Cudd_RecursiveDeref(dd, t);
        n = 0;
        Cudd_ForeachCube(dd, g, gen, cube, val) {
            printf("cube %d:", n++);
            for (i = 0; i < 6; i++) printf(" %d", cube[i]);
            printf(" val=%g\n", val);
            churn(dd, 2);
        }
        n = 0;
        Cudd_ForeachNode(dd, g, gen, node) {
            n++;
            churn(dd, 1);
            printf("node: const=%d", Cudd_IsConstant(node));
            if (!Cudd_IsConstant(node)) printf(" index=%d", Cudd_NodeReadIndex(node));
            printf("\n");
        }
        n = 0;
        Cudd_ForeachPrime(dd, f, g, gen, cube) {
            printf("prime %d:", n++);
            for (i = 0; i < 6; i++) printf(" %d", cube[i]);
            printf("\n");
            churn(dd, 2);
        }
        /* Early exit from a loop, then Cudd_GenFree. */
        gen = Cudd_FirstCube(dd, g, &cube, &val);
        printf("first cube: empty=%d\n", Cudd_IsGenEmpty(gen));
        printf("genfree=%d genfree(NULL)=%d\n", Cudd_GenFree(gen), Cudd_GenFree(NULL));
        /* The constant zero has no cubes. */
        gen = Cudd_FirstCube(dd, Cudd_ReadLogicZero(dd), &cube, &val);
        printf("zero: empty=%d\n", Cudd_IsGenEmpty(gen));
        Cudd_GenFree(gen);
        printf("gc during generators: %d\n", Cudd_ReadGarbageCollections(dd) > gcs);
        Cudd_RecursiveDeref(dd, g);
        Cudd_RecursiveDeref(dd, f);
    }
    quit(dd);

    /* malloc'ed results and NULL arguments accepted by C. */
    dd = Cudd_Init(6, 4, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    {
        DdNode *x[6], *c, *z;
        int len, *idx, phase[3] = {1, 0, 1};
        char *s;
        for (i = 0; i < 6; i++) x[i] = Cudd_bddIthVar(dd, i);
        {
            DdNode *a = Cudd_bddAnd(dd, x[0], x[1]), *b;
            Cudd_Ref(a);
            b = Cudd_bddAnd(dd, x[2], Cudd_Not(x[4]));
            Cudd_Ref(b);
            f = Cudd_bddOr(dd, a, b);
            Cudd_Ref(f);
            Cudd_RecursiveDeref(dd, a);
            Cudd_RecursiveDeref(dd, b);
        }
        s = Cudd_FactoredFormString(dd, f, NULL);
        printf("ff(NULL names)=%s\n", s);
        free(s);
        s = Cudd_FactoredFormString(dd, Cudd_ReadOne(dd), NULL);
        printf("ff(one)=%s\n", s);
        free(s);
        s = Cudd_FactoredFormString(dd, Cudd_ReadLogicZero(dd), NULL);
        printf("ff(zero)=%s\n", s);
        free(s);
        c = Cudd_ShortestPath(dd, f, NULL, NULL, &len);
        Cudd_Ref(c);
        printf("shortest path: len=%d dag=%d shortest length=%d\n", len, Cudd_DagSize(c),
               Cudd_ShortestLength(dd, f, NULL));
        Cudd_RecursiveDeref(dd, c);
        c = Cudd_bddComputeCube(dd, x, NULL, 3);
        Cudd_Ref(c);
        printf("cube(NULL phase): dag=%d minterms=%.0f\n", Cudd_DagSize(c), Cudd_CountMinterm(dd, c, 6));
        Cudd_RecursiveDeref(dd, c);
        c = Cudd_bddComputeCube(dd, x, phase, 3);
        Cudd_Ref(c);
        printf("cube(phase): dag=%d\n", Cudd_DagSize(c));
        Cudd_RecursiveDeref(dd, c);
        c = Cudd_IndicesToCube(dd, NULL, 0);
        printf("IndicesToCube(NULL,0)==one %d\n", c == Cudd_ReadOne(dd));
        n = Cudd_SupportIndices(dd, Cudd_ReadOne(dd), &idx);
        printf("support of one: n=%d idx==NULL %d\n", n, idx == NULL);
        n = Cudd_SupportIndices(dd, f, &idx);
        printf("support of f: n=%d:", n);
        for (i = 0; i < n; i++) printf(" %d", idx[i]);
        printf("\n");
        free(idx);
        idx = Cudd_SupportIndex(dd, f);
        printf("support index:");
        for (i = 0; i < 6; i++) printf(" %d", idx[i]);
        printf("\n");
        free(idx);
        printf("SharingSize(NULL,0)=%d\n", Cudd_SharingSize(NULL, 0));
        printf("ReadIthClause(NULL)=%d\n", Cudd_ReadIthClause(NULL, 0, NULL, NULL, NULL, NULL));
        z = Cudd_zddIthVar(dd, 1);
        Cudd_Ref(z);
        {
            int path[4] = {2, 1, 2, 0};
            s = Cudd_zddCoverPathToString(dd, path, NULL);
            printf("cover path string=%s\n", s);
            free(s);
        }
        Cudd_RecursiveDerefZdd(dd, z);
        Cudd_RecursiveDeref(dd, f);
    }
    quit(dd);

    /* Cudd_SolveEqn under automatic reordering: cuddSolveEqnRecur fails after
     * a reordering without releasing the solutions G[j] (j > i) that deeper
     * calls stored, and the retry overwrites them (C defect). The leaked
     * count must be the same in C and in the port. */
    dd = Cudd_Init(12, 0, 256, 1 << 10, 0);
    {
        DdNode *x[12], *G[6], *F, *Y, *c, *t;
        int *yIndex, k;
        unsigned long long s = 6;
        for (i = 0; i < 12; i++) x[i] = Cudd_bddIthVar(dd, i);
        Cudd_AutodynEnable(dd, CUDD_REORDER_SIFT);
        for (k = 0; k < 60; k++) {
            Cudd_SetNextReordering(dd, 1);
            F = Cudd_ReadOne(dd);
            Cudd_Ref(F);
            for (i = 0; i < 8; i++) {
                DdNode *a, *b;
                s = s * 6364136223846793005ULL + 1442695040888963407ULL;
                a = Cudd_bddXor(dd, x[(s >> 33) % 12], x[(s >> 40) % 12]);
                Cudd_Ref(a);
                b = (s >> 60) & 1 ? Cudd_bddOr(dd, F, a) : Cudd_bddAnd(dd, F, Cudd_Not(a));
                Cudd_Ref(b);
                Cudd_RecursiveDeref(dd, a);
                Cudd_RecursiveDeref(dd, F);
                F = b;
            }
            Y = Cudd_ReadOne(dd);
            Cudd_Ref(Y);
            for (i = 6; i < 12; i++) {
                t = Cudd_bddAnd(dd, Y, x[i]);
                Cudd_Ref(t);
                Cudd_RecursiveDeref(dd, Y);
                Y = t;
            }
            c = Cudd_SolveEqn(dd, F, Y, G, &yIndex, 6);
            CHECK(c != NULL);
            Cudd_Ref(c);
            Cudd_RecursiveDeref(dd, c);
            for (i = 0; i < 6; i++) Cudd_RecursiveDeref(dd, G[i]);
            free(yIndex);
            Cudd_RecursiveDeref(dd, Y);
            Cudd_RecursiveDeref(dd, F);
        }
        Cudd_AutodynDisable(dd);
        printf("SolveEqn under reordering: reorderings=%d leaked (CheckZeroRef)=%d\n",
               Cudd_ReadReorderings(dd), Cudd_CheckZeroRef(dd));
    }
    Cudd_Quit(dd);
    return 0;
}
