/* CD-150: Cudd_DumpDDcal computes its node-name mask from the node addresses, then calls
** Cudd_VectorSupport, which builds a cube with Cudd_bddAnd and can trigger automatic reordering.
** The reordering frees and re-creates nodes, so the nodes printed afterwards have addresses the
** mask was not computed for, and two different nodes can be printed with the same name.
** C location: src_c/cudd/cuddExport.c:745-759 (mask), :771 (Cudd_VectorSupport), :802 (dump).
** Expected: every node name is defined once.
** An earlier version (2026-12-14) found no collision in 121 dumps. It built f last, so the new nodes were close to the
** old ones. Here other functions are built after f, and the new nodes come from another part of memory.
*/
//@ build: plain
//@ expect: CD-150 REPRODUCED
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "cudd.h"

#define N 12

/* f OP g, with a reference; f is released. */
static DdNode *step(DdManager *dd, DdNode *(*op)(DdManager *, DdNode *, DdNode *), DdNode *f, DdNode *g)
{
    DdNode *r = op(dd, f, g);
    Cudd_Ref(r);
    Cudd_RecursiveDeref(dd, f);
    return r;
}

int main(void)
{
    int inside = 0, bad = 0;
    for (int seed = 0; seed < 2000; seed++) {
        srand(seed);
        DdManager *dd = Cudd_Init(N, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
        /* f: a sum of products of pairs of variables. */
        DdNode *f = Cudd_ReadLogicZero(dd);
        Cudd_Ref(f);
        for (int i = 0; i < 2 + seed % 4; i++) {
            DdNode *a = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, i), Cudd_bddIthVar(dd, i + N / 2));
            Cudd_Ref(a);
            f = step(dd, Cudd_bddOr, f, a);
            Cudd_RecursiveDeref(dd, a);
        }
        /* Other functions, so that new nodes come from another part of memory. */
        for (int i = rand() % 40; i > 0; i--) {
            DdNode *g = Cudd_ReadOne(dd);
            Cudd_Ref(g);
            for (int v = 0; v < N / 2; v++) {
                g = step(dd, Cudd_bddXor, g, Cudd_bddIthVar(dd, rand() % N));
                g = step(dd, Cudd_bddAnd, g, Cudd_NotCond(Cudd_bddIthVar(dd, rand() % N), rand() % 2));
            }
        }
        Cudd_AutodynEnable(dd, CUDD_REORDER_SIFT);
        Cudd_SetNextReordering(dd, 1);
        unsigned int before = Cudd_ReadReorderings(dd);

        FILE *fp = tmpfile();
        Cudd_DumpDDcal(dd, 1, &f, NULL, NULL, fp);
        inside += Cudd_ReadReorderings(dd) != before;

        /* Is a node name defined twice? */
        static char line[4096][200];
        int n = 0, twice = -1, with = 0;
        rewind(fp);
        while (n < 4096 && fgets(line[n], sizeof line[n], fp)) {
            size_t len = strcspn(line[n], " ");
            if (line[n][0] != 'n') continue;
            for (int i = 0; i < n; i++)
                if (!strncmp(line[i], line[n], len + 1)) { twice = n; with = i; }
            n++;
        }
        fclose(fp);
        if (twice >= 0 && bad++ == 0)
            printf("seed %d, two lines of the file:\n  %s  %s", seed, line[with], line[twice]);
        Cudd_Quit(dd);
    }
    printf("2000 files, %d with a reordering inside, %d with a name for two nodes (expected 0)\n", inside, bad);
    if (bad) printf("CD-150 REPRODUCED\n");
    return 0;
}
