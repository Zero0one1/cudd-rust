/* ZDD reordering (G4b): Cudd_zddReduceHeap (sift, symmetric sift, group
 * sift with a ZDD variable tree), Cudd_zddShuffleHeap, Cudd_zddSymmProfile. */
#include <stdio.h>
#include "mtr.h"   /* MtrNode, MTR_*: header only, from src_c/mtr */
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
        Cudd_zddSymmProfile(z, 0, Cudd_ReadZddSize(z) - 1);
        {
            int perm[8] = {7, 6, 5, 4, 3, 2, 1, 0};
            printf("zddShuffleHeap=%d\n", Cudd_zddShuffleHeap(z, perm));
            zorder(z, "shuffle");
            zshow(z, "pairs after shuffle", s);
        }
        CHECK(Cudd_MakeZddTreeNode(z, 0, 2, MTR_DEFAULT) != NULL);
        CHECK(Cudd_MakeZddTreeNode(z, 4, 4, MTR_FIXED) != NULL);
        CHECK(Cudd_ReadZddTree(z) != NULL);
        CHECK(Cudd_zddReduceHeap(z, CUDD_REORDER_GROUP_SIFT, 0));
        zorder(z, "group_sift");
        zshow(z, "pairs after group sift", s);
        Cudd_FreeZddTree(z);
        CHECK(Cudd_ReadZddTree(z) == NULL);
        CHECK(Cudd_zddReduceHeap(z, CUDD_REORDER_SIFT_CONVERGE, 0));
        zorder(z, "sift_conv");
        printf("zdd nodes=%ld reorderings=%d\n", Cudd_zddReadNodeCount(z), Cudd_ReadReorderings(z));
        Cudd_RecursiveDerefZdd(z, s);
        quit(z);
    }

    return 0;
}
