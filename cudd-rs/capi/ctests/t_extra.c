/* Wrappers with C-side objects: matrix readers on a FILE *, variable
 * group trees (MtrNode *), two-literal clauses (DdTlcInfo *), and
 * Cudd_PrioritySelect with a DD_PRFP. */
#define _GNU_SOURCE
#include <stdio.h>
#include "mtr.h"   /* MtrNode, MTR_*: header only, from src_c/mtr */
#include "ctest.h"

static const char mat[] =
    "4 5\n0 0 1\n0 3 2\n1 1 3\n2 2 1\n2 4 5\n3 0 2\n3 3 7\n";
/* A malformed entry: both libraries return 0 (C has already set *E). */
static const char bad[] = "2 2\n0 0 1\n1 x 2\n";

int main(void)
{
    DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *E, **x = NULL, **y = NULL, **xn = NULL, **yn = NULL, *t;
    int nx = 0, ny = 0, m, n, i, r;
    FILE *fp;
    char rest[64];

    /* Cudd_addRead from an in-memory stream. */
    fp = fmemopen((void *) mat, sizeof mat - 1, "r");
    CHECK(fp != NULL);
    r = Cudd_addRead(fp, dd, &E, &x, &y, &xn, &yn, &nx, &ny, &m, &n, 0, 2, 1, 2);
    printf("addRead=%d nx=%d ny=%d m=%d n=%d size=%d\n", r, nx, ny, m, n, Cudd_ReadSize(dd));
    printf("at eof: %d\n", fgets(rest, sizeof rest, fp) == NULL);
    fclose(fp);
    show(dd, "E", E, Cudd_ReadSize(dd));
    for (i = 0; i < nx; i++) printf("x[%d]=%u xn[%d]=%u\n", i, Cudd_NodeReadIndex(x[i]), i, Cudd_NodeReadIndex(xn[i]));
    for (i = 0; i < ny; i++) printf("y[%d]=%u\n", i, Cudd_NodeReadIndex(y[i]));

    {
        DdNode *E2 = NULL, **x2 = NULL, **y2 = NULL, **xn2 = NULL, **yn2 = NULL;
        int nx2 = 0, ny2 = 0;
        fp = fmemopen((void *) bad, sizeof bad - 1, "r");
        r = Cudd_addRead(fp, dd, &E2, &x2, &y2, &xn2, &yn2, &nx2, &ny2, &m, &n, 0, 2, 1, 2);
        CHECK(fgets(rest, sizeof rest, fp) != NULL);
        printf("bad addRead=%d E2 set=%d m=%d n=%d left [%.*s]\n", r, E2 != NULL, m, n,
               (int) strcspn(rest, "\n"), rest);
        fclose(fp);
        free(x2); free(y2); free(xn2); free(yn2);
    }

    /* Cudd_bddRead (new BDD variable arrays). */
    fp = fmemopen((void *) mat, sizeof mat - 1, "r");
    {
        DdNode *B, **bx = NULL, **by = NULL;   /* BDD variables (x, y are ADDs) */
        int bnx = 0, bny = 0;
        r = Cudd_bddRead(fp, dd, &B, &bx, &by, &bnx, &bny, &m, &n, 0, 2, 1, 2);
        printf("bddRead=%d nx=%d ny=%d\n", r, bnx, bny);
        Cudd_Ref(B);
        show(dd, "B", B, Cudd_ReadSize(dd));
        Cudd_RecursiveDeref(dd, B);
        free(bx); free(by);
    }
    fclose(fp);
    for (i = 0; i < nx; i++) Cudd_RecursiveDeref(dd, xn[i]);
    for (i = 0; i < ny; i++) Cudd_RecursiveDeref(dd, yn[i]);
    free(xn); free(yn);

    /* Priority select: pick the largest column for every row. */
    {
        DdNode *bx[2], *by[2], *bz[2], *R, *P;
        for (i = 0; i < 2; i++) {
            bx[i] = Cudd_bddIthVar(dd, 2 * i);
            by[i] = Cudd_bddIthVar(dd, 2 * i + 1);
            bz[i] = Cudd_bddNewVar(dd);
        }
        R = Cudd_addBddPattern(dd, E); Cudd_Ref(R);
        P = Cudd_PrioritySelect(dd, R, bx, by, bz, NULL, 2, Cudd_Xgty); Cudd_Ref(P);
        show(dd, "priority xgty", P, Cudd_ReadSize(dd));
        Cudd_RecursiveDeref(dd, P);
        P = Cudd_PrioritySelect(dd, R, bx, by, bz, NULL, 2, Cudd_Dxygtdxz); Cudd_Ref(P);
        show(dd, "priority dxygtdxz", P, Cudd_ReadSize(dd));
        Cudd_RecursiveDeref(dd, P);

        /* Two-literal clauses. */
        {
            DdTlcInfo *tlc;
            unsigned int v1, v2;
            int p1, p2;
            t = Cudd_bddAnd(dd, Cudd_bddOr(dd, bx[0], by[1]), Cudd_Not(bz[0])); Cudd_Ref(t);
            tlc = Cudd_FindTwoLiteralClauses(dd, t);
            CHECK(tlc != NULL);
            for (i = 0; Cudd_ReadIthClause(tlc, i, &v1, &v2, &p1, &p2); i++)
                printf("clause %d: %u/%d %u/%d\n", i, v1, p1, v2, p2);
            Cudd_tlcInfoFree(tlc);
            Cudd_PrintTwoLiteralClauses(dd, t, NULL, stdout);
            Cudd_RecursiveDeref(dd, t);
        }
        Cudd_RecursiveDeref(dd, R);
    }
    Cudd_RecursiveDeref(dd, E);
    free(x); free(y);
    counters(dd, "end of read");
    quit(dd);

    /* Group sifting with a variable tree. */
    {
        DdManager *g = Cudd_Init(8, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
        DdNode *f = Cudd_ReadLogicZero(g), *a, *h;
        MtrNode *tree;
        Cudd_Ref(f);
        for (i = 0; i < 4; i++) {
            a = Cudd_bddAnd(g, Cudd_bddIthVar(g, i), Cudd_bddIthVar(g, i + 4)); Cudd_Ref(a);
            h = Cudd_bddOr(g, f, a); Cudd_Ref(h);
            Cudd_RecursiveDeref(g, a); Cudd_RecursiveDeref(g, f);
            f = h;
        }
        CHECK(Cudd_ReadTree(g) == NULL);
        tree = Cudd_MakeTreeNode(g, 0, 2, MTR_DEFAULT);
        CHECK(tree != NULL);
        CHECK(Cudd_MakeTreeNode(g, 4, 4, MTR_FIXED) != NULL);
        CHECK(Cudd_ReadTree(g) != NULL);
        printf("dag before=%d\n", Cudd_DagSize(f));
        CHECK(Cudd_ReduceHeap(g, CUDD_REORDER_GROUP_SIFT, 1));
        printf("dag after=%d\n", Cudd_DagSize(f));
        order(g, "group_sift");
        Cudd_FreeTree(g);
        CHECK(Cudd_ReadTree(g) == NULL);
        CHECK(Cudd_ReduceHeap(g, CUDD_REORDER_SIFT, 1));
        order(g, "sift");
        Cudd_RecursiveDeref(g, f);
        quit(g);
    }
    return 0;
}
