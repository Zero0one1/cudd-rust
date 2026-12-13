/* BDD variable reordering: every method of Cudd_ReduceHeap from the same
 * bad order, Cudd_ShuffleHeap, automatic dynamic reordering during
 * construction, and C hooks (standard and user-defined). */
#include "ctest.h"

#define NV 12

static int hook_calls = 0;

static int my_hook(DdManager *dd, const char *str, void *data)
{
    hook_calls++;
    printf("my_hook(%s, method=%d) size=%d keys=%u\n", str, (int)(size_t)data,
           Cudd_ReadSize(dd), Cudd_ReadKeys(dd));
    return 1;
}

/* f = x0 x6 + x1 x7 + ... + x5 x11 (bad order: pairs far apart). */
static DdNode *build(DdManager *dd)
{
    DdNode *f = Cudd_ReadLogicZero(dd), *t, *h;
    int i;
    Cudd_Ref(f);
    for (i = 0; i < NV / 2; i++) {
        t = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, i), Cudd_bddIthVar(dd, i + NV / 2)); Cudd_Ref(t);
        h = Cudd_bddOr(dd, f, t); Cudd_Ref(h);
        Cudd_RecursiveDeref(dd, t); Cudd_RecursiveDeref(dd, f);
        f = h;
    }
    return f;
}

static const struct { Cudd_ReorderingType m; const char *name; } methods[] = {
    {CUDD_REORDER_RANDOM, "random"}, {CUDD_REORDER_RANDOM_PIVOT, "random_pivot"},
    {CUDD_REORDER_SIFT, "sift"}, {CUDD_REORDER_SIFT_CONVERGE, "sift_conv"},
    {CUDD_REORDER_SYMM_SIFT, "symm_sift"}, {CUDD_REORDER_SYMM_SIFT_CONV, "symm_sift_conv"},
    {CUDD_REORDER_WINDOW2, "window2"}, {CUDD_REORDER_WINDOW3, "window3"},
    {CUDD_REORDER_WINDOW4, "window4"}, {CUDD_REORDER_WINDOW2_CONV, "window2_conv"},
    {CUDD_REORDER_WINDOW3_CONV, "window3_conv"}, {CUDD_REORDER_WINDOW4_CONV, "window4_conv"},
    {CUDD_REORDER_GROUP_SIFT, "group_sift"}, {CUDD_REORDER_GROUP_SIFT_CONV, "group_sift_conv"},
    {CUDD_REORDER_ANNEALING, "annealing"}, {CUDD_REORDER_GENETIC, "genetic"},
    {CUDD_REORDER_LINEAR, "linear"}, {CUDD_REORDER_LINEAR_CONVERGE, "linear_conv"},
    {CUDD_REORDER_LAZY_SIFT, "lazy_sift"}, {CUDD_REORDER_EXACT, "exact"},
};

int main(void)
{
    size_t k;
    int i;
    Cudd_ReorderingType m;

    for (k = 0; k < sizeof(methods) / sizeof(methods[0]); k++) {
        DdManager *dd = Cudd_Init(NV, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
        DdNode *f = build(dd);
        int before = Cudd_DagSize(f);
        double mt = Cudd_CountMinterm(dd, f, NV);
        int r = Cudd_ReduceHeap(dd, methods[k].m, 1);
        printf("%-16s ret=%d dag %d -> %d minterms %.0f/%.0f swaps=%.0f\n", methods[k].name, r,
               before, Cudd_DagSize(f), mt, Cudd_CountMinterm(dd, f, NV),
               Cudd_ReadSwapSteps(dd));
        order(dd, methods[k].name);
        counters(dd, methods[k].name);
        Cudd_RecursiveDeref(dd, f);
        quit(dd);
    }

    /* Shuffle, automatic reordering, hooks. */
    {
        DdManager *dd = Cudd_Init(NV, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
        DdNode *f;
        int perm[NV];
        for (i = 0; i < NV; i++) perm[i] = (i % 2) ? NV / 2 + i / 2 : i / 2;
        CHECK(Cudd_AddHook(dd, my_hook, CUDD_PRE_REORDERING_HOOK) == 1);
        CHECK(Cudd_AddHook(dd, my_hook, CUDD_PRE_REORDERING_HOOK) == 2);
        CHECK(Cudd_IsInHook(dd, my_hook, CUDD_PRE_REORDERING_HOOK));
        CHECK(!Cudd_IsInHook(dd, my_hook, CUDD_POST_REORDERING_HOOK));
        CHECK(Cudd_AddHook(dd, Cudd_StdPreReordHook, CUDD_PRE_REORDERING_HOOK) == 1);
        f = build(dd);
        printf("shuffle ret=%d\n", Cudd_ShuffleHeap(dd, perm));
        order(dd, "shuffle");
        printf("dag=%d\n", Cudd_DagSize(f));
        Cudd_RecursiveDeref(dd, f);
        CHECK(Cudd_RemoveHook(dd, Cudd_StdPreReordHook, CUDD_PRE_REORDERING_HOOK) == 1);

        Cudd_AutodynEnable(dd, CUDD_REORDER_SIFT);
        Cudd_SetNextReordering(dd, 30);
        i = Cudd_ReorderingStatus(dd, &m);
        printf("autodyn=%d method=%d\n", i, (int)m);
        f = build(dd);
        printf("auto: dag=%d reorderings=%d hook_calls=%d\n", Cudd_DagSize(f),
               Cudd_ReadReorderings(dd), hook_calls);
        order(dd, "auto");
        counters(dd, "auto");
        Cudd_AutodynDisable(dd);
        printf("autodyn=%d\n", Cudd_ReorderingStatus(dd, &m));
        CHECK(Cudd_RemoveHook(dd, my_hook, CUDD_PRE_REORDERING_HOOK) == 1);
        CHECK(!Cudd_IsInHook(dd, my_hook, CUDD_PRE_REORDERING_HOOK));
        Cudd_RecursiveDeref(dd, f);
        quit(dd);
    }
    return 0;
}
