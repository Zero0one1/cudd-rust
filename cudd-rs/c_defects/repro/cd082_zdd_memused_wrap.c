/* CD-082: zddReorderPostprocess halves sparse ZDD subtables and updates the memory count with
** "table->memused += (slots - oldslots) * sizeof(DdNode *)" where slots and oldslots are
** unsigned int: the negative difference wraps to 2^32 - d, so Cudd_ReadMemoryInUse jumps by
** about 32 GiB instead of shrinking.
** C location: src_c/cudd/cuddZddReord.c:1426 (zddReorderPostprocess; also :1427 table->slots).
*/
//@ build: plain
//@ expect: CD-082 REPRODUCED
#include "repro.h"
#include "cuddInt.h"

int main(void) {
    int nz = 12;
    DdManager *dd = Cudd_Init(0, nz, 16, CUDD_CACHE_SLOTS, 0);
    /* Grow the ZDD subtables with many nodes, then free them. */
    DdNode *f = Cudd_ReadZero(dd); Cudd_Ref(f);
    unsigned s = 12345;
    for (int k = 0; k < 600; k++) {
        DdNode *c = Cudd_ReadOne(dd); Cudd_Ref(c);
        s = s * 1103515245u + 12345u;
        for (int v = 0; v < nz; v++)
            if ((s >> (v + 8)) & 1) { DdNode *t = Cudd_zddChange(dd, c, v); Cudd_Ref(t); Cudd_RecursiveDerefZdd(dd, c); c = t; }
        DdNode *u = Cudd_zddUnion(dd, f, c); Cudd_Ref(u);
        Cudd_RecursiveDerefZdd(dd, f); Cudd_RecursiveDerefZdd(dd, c); f = u;
    }
    Cudd_RecursiveDerefZdd(dd, f);
    DdNode *g = Cudd_zddChange(dd, Cudd_ReadOne(dd), 0); Cudd_Ref(g); /* keep something alive */
    cuddGarbageCollect(dd, 1);
    unsigned zs = 0, zk = 0;
    for (int i = 0; i < dd->sizeZ; i++) { zs += dd->subtableZ[i].slots; zk += dd->subtableZ[i].keys; }
    printf("ZDD subtables after GC: %u slots, %u keys (initSlots %u), reclaimed %.0f allocated %.0f\n",
           zs, zk, dd->initSlots, dd->reclaimed, (double) dd->allocated);
    size_t before = Cudd_ReadMemoryInUse(dd);
    unsigned slotsBefore = Cudd_ReadSlots(dd);
    int r = Cudd_zddReduceHeap(dd, CUDD_REORDER_SIFT, 0);
    size_t after = Cudd_ReadMemoryInUse(dd);
    unsigned slotsAfter = Cudd_ReadSlots(dd);
    printf("zddReduceHeap -> %d; unique slots %u -> %u; memory in use %zu -> %zu (delta %+.0f bytes)\n",
           r, slotsBefore, slotsAfter, before, after, (double) after - (double) before);
    printf("expected: memory in use decreases when subtables shrink\n");
    cd_result("CD-082", after > before + ((size_t) 1 << 32), "memory in use grows by %.3g bytes after the subtables shrank",
              (double) after - (double) before);
    return 0;
}
