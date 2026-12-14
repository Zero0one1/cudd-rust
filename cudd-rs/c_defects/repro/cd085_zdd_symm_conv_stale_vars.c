/* CD-085: cuddZddSymmSiftingConv's convergence passes rebuild var[] with one entry per symmetry
** class (classes entries) but then sift min(siftMaxVar, nvars) entries, i.e. also stale entries
** of the first pass, and without the "x < lower || x > upper" range test of the first pass
** (cuddZddSymm.c:434). Under a ZDD group tree this sifts variables of other groups into the
** current group: the group constraints break and the symmetry rings (subtableZ[].next) get
** corrupted, after which sifting can loop forever.
** C location: src_c/cudd/cuddZddSymm.c:476-492 (cuddZddSymmSiftingConv, second loop).
** Families from glibc rand() (srand(0): broken groups; srand(38): hang). In a 300-seed search
** SYMM_SIFT_CONV broke the groups in 100 runs and hung in 14; SYMM_SIFT: 0 and 0.
*/
//@ build: plain
//@ expect: CD-085 REPRODUCED
#include "repro.h"
#include "mtr.h"
#include "cudd.h"

static DdNode *set(DdManager *dd, unsigned m, int nz) {
    DdNode *z = Cudd_ReadOne(dd); Cudd_Ref(z);
    for (int i = 0; i < nz; i++)
        if (m >> i & 1) { DdNode *t = Cudd_zddChange(dd, z, i); Cudd_Ref(t); Cudd_RecursiveDerefZdd(dd, z); z = t; }
    return z;
}

struct arg { unsigned seed; Cudd_ReorderingType method; };

static void run(void *p) {
    struct arg *a = p;
    int nz = 8;
    srand(a->seed);
    DdManager *dd = Cudd_Init(0, nz, 256, 4096, 0);
    Cudd_MakeZddTreeNode(dd, 0, 4, MTR_DEFAULT);
    Cudd_MakeZddTreeNode(dd, 4, 4, MTR_DEFAULT);
    DdNode *f = Cudd_ReadZero(dd); Cudd_Ref(f);
    int ns = 5 + rand() % 40;
    for (int k = 0; k < ns; k++) {
        DdNode *c = set(dd, rand() & 255, nz);
        DdNode *u = Cudd_zddUnion(dd, f, c); Cudd_Ref(u);
        Cudd_RecursiveDerefZdd(dd, f); Cudd_RecursiveDerefZdd(dd, c); f = u;
    }
    int r = Cudd_zddReduceHeap(dd, a->method, 0);
    int g0 = Cudd_ReadInvPermZdd(dd, 0) / 4, bad = 0;
    printf("seed %u method %d -> %d, ZDD order:", a->seed, (int) a->method, r);
    for (int l = 0; l < nz; l++) printf(" %d", Cudd_ReadInvPermZdd(dd, l));
    for (int l = 0; l < 4; l++) if (Cudd_ReadInvPermZdd(dd, l) / 4 != g0) bad = 1;
    printf("  groups contiguous: %s\n", bad ? "no" : "yes");
    fflush(stdout);
    _exit(bad);
}

int main(void) {
    struct arg a0 = {0, CUDD_REORDER_SYMM_SIFT}, a1 = {0, CUDD_REORDER_SYMM_SIFT_CONV};
    struct arg b0 = {38, CUDD_REORDER_SYMM_SIFT}, b1 = {38, CUDD_REORDER_SYMM_SIFT_CONV};
    cd_outcome o0 = repro_child(run, &a0, 10), o1 = repro_child(run, &a1, 10);
    cd_outcome p0 = repro_child(run, &b0, 10), p1 = repro_child(run, &b1, 10);
    printf("seed 0: SYMM_SIFT %s; SYMM_SIFT_CONV %s\n", o0.exited && !o0.code ? "groups kept" : cd_describe(o0),
           o1.exited && o1.code == 1 ? "groups broken" : cd_describe(o1));
    printf("seed 38: SYMM_SIFT %s; SYMM_SIFT_CONV %s\n", p0.exited && !p0.code ? "groups kept" : cd_describe(p0), cd_describe(p1));
    printf("expected: both methods keep the groups and terminate\n");
    cd_result("CD-085", o0.exited && !o0.code && o1.exited && o1.code == 1 && p0.exited && !p0.code && p1.timedout,
              "SYMM_SIFT_CONV breaks ZDD groups (seed 0) and loops forever (seed 38); SYMM_SIFT does neither");
    return 0;
}
