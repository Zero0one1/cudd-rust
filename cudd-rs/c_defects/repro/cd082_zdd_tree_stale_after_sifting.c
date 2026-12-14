/* CD-082: ZDD group sifting (cuddZddTreeSifting) only updates the index field of the moved
** groups in the ZDD group tree; unlike BDD reordering (Mtr_ReorderGroups, cuddGroup.c:273) it
** never recomputes low nor re-sorts the siblings (zddFixTree is only called from
** cuddZddAlignToBdd). After a reordering the tree says a group starts at a level it no longer
** occupies; a group made afterwards with Cudd_MakeZddTreeNode (which uses permZ) is inserted
** into this stale tree, and the next ZDD sifting loops forever.
** C location: src_c/cudd/cuddZddGroup.c:1288-1300 (zddMergeGroups: index-only update), src_c/cudd/cuddZddReord.c:345
** (zddFixTree only on realignment); compare src_c/cudd/cuddGroup.c:273.
** The family is generated with glibc rand() (srand(118)); the search that found it
** (seeds 0..399) gave a stale tree in 274 runs and a hang in 5.
*/
//@ build: plain
//@ expect: CD-082 REPRODUCED
#include <stdint.h>
#include "repro.h"
#include "mtrInt.h" /* MtrNode fields (low, index) for the consistency check */
#include "cudd.h"

static DdNode *set(DdManager *dd, unsigned m, int nz) {
    DdNode *z = Cudd_ReadOne(dd); Cudd_Ref(z);
    for (int i = 0; i < nz; i++)
        if (m >> i & 1) { DdNode *t = Cudd_zddChange(dd, z, i); Cudd_Ref(t); Cudd_RecursiveDerefZdd(dd, z); z = t; }
    return z;
}

static int stale_groups;

static void run(void *arg) {
    int phase2 = *(int *) arg, nz = 6;
    srand(118);
    DdManager *dd = Cudd_Init(0, nz, 256, 4096, 0);
    Cudd_MakeZddTreeNode(dd, 0, 2, MTR_DEFAULT);
    Cudd_MakeZddTreeNode(dd, 2, 2, MTR_DEFAULT);
    Cudd_MakeZddTreeNode(dd, 4, 2, MTR_DEFAULT);
    DdNode *f = Cudd_ReadZero(dd); Cudd_Ref(f);
    int ns = 3 + rand() % 20;
    for (int k = 0; k < ns; k++) {
        DdNode *c = set(dd, rand() & 63, nz);
        DdNode *u = Cudd_zddUnion(dd, f, c); Cudd_Ref(u);
        Cudd_RecursiveDerefZdd(dd, f); Cudd_RecursiveDerefZdd(dd, c); f = u;
    }
    Cudd_zddReduceHeap(dd, CUDD_REORDER_SIFT, 0);
    printf("ZDD order after sifting:");
    for (int l = 0; l < nz; l++) printf(" %d", Cudd_ReadInvPermZdd(dd, l));
    printf("\n");
    int stale = 0;
    for (MtrNode *c = Cudd_ReadZddTree(dd)->child; c; c = c->younger) {
        int lvl = Cudd_ReadPermZdd(dd, c->index);
        printf("  group index %d: tree low %d, actual level %d%s\n", c->index, c->low, lvl, c->low != lvl ? "  <- stale" : "");
        stale += c->low != lvl;
    }
    if (!phase2) { fflush(stdout); _exit(stale); }
    int lo = rand() % 5;
    printf("Cudd_MakeZddTreeNode(dd, %d, 2), then Cudd_zddReduceHeap(SIFT) ... ", lo); fflush(stdout);
    Cudd_MakeZddTreeNode(dd, lo, 2, MTR_DEFAULT);
    int r = Cudd_zddReduceHeap(dd, CUDD_REORDER_SIFT, 0);
    printf("returned %d\n", r);
}

int main(void) {
    int no = 0, yes = 1;
    cd_outcome a = repro_child(run, &no, 10);
    printf("stale groups after the first sifting: %d (expected 0)\n", a.exited ? a.code : -1);
    cd_outcome b = repro_child(run, &yes, 10);
    printf("second sifting: child %s (expected: terminates)\n", cd_describe(b));
    cd_result("CD-082", a.exited && a.code > 0 && b.timedout, "ZDD tree left stale by sifting; a new group then makes sifting loop forever");
    return 0;
}
