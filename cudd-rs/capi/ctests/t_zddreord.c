/* ZDD reordering (Cudd_zddReduceHeap). Expected to differ until G4b
 * (cuddZddReord.c) is ported: the core stub cuddZddTreeSifting returns
 * success without reordering. */
#include "ctest.h"

static void zshow(DdManager *dd, const char *name, DdNode *z)
{
    CHECK(z != NULL);
    printf("%s: zdag=%d count=%d\n", name, Cudd_zddDagSize(z), Cudd_zddCount(dd, z));
    fflush(stdout);
    Cudd_zddPrintMinterm(dd, z);
    fflush(stdout);
}

int main(void)
{
    int i;
    {
        DdManager *z = Cudd_Init(0, 8, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
        DdNode *s = Cudd_ReadZero(z), *v; Cudd_Ref(s);
        for (i = 0; i < 8; i++) {
            DdNode *p = Cudd_zddIthVar(z, i); Cudd_Ref(p);
            DdNode *q = Cudd_zddIthVar(z, (i * 3 + 1) % 8); Cudd_Ref(q);
            DdNode *pq = Cudd_zddProduct(z, p, q); Cudd_Ref(pq);
            v = Cudd_zddUnion(z, s, pq); Cudd_Ref(v);
            Cudd_RecursiveDerefZdd(z, p); Cudd_RecursiveDerefZdd(z, q);
            Cudd_RecursiveDerefZdd(z, pq); Cudd_RecursiveDerefZdd(z, s);
            s = v;
        }
        zshow(z, "pairs", s);
        zorder(z, "before");
        CHECK(Cudd_zddReduceHeap(z, CUDD_REORDER_SIFT, 0));
        zorder(z, "sift");
        zshow(z, "pairs after sift", s);
        CHECK(Cudd_zddReduceHeap(z, CUDD_REORDER_SYMM_SIFT, 0));
        zorder(z, "symmsift");
        printf("zdd nodes=%ld\n", Cudd_zddReadNodeCount(z));
        Cudd_RecursiveDerefZdd(z, s);
        quit(z);
    }

    return 0;
}
