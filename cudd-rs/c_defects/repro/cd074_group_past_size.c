/* CD-074: Cudd_MakeTreeNode accepts groups that extend past the existing variables
** (cuddGroup.c:157-167 extends tree->size to level + size); later reordering code reads
** perm/invperm for levels >= dd->size. Here Cudd_ShuffleHeap -> ddCheckPermuation reads
** table->invperm[i] for i up to low + size - 1 >= size (past the used part of the array; the
** value read is then used as an index into perm -> SEGV).
** C location: src_c/cudd/cuddGroup.c:157-167 (Cudd_MakeTreeNode), src_c/cudd/cuddReorder.c:2045
** (ddCheckPermuation); same pattern: cuddTable.c:2149 (cuddInsertSubtables tree->size += n),
** cuddGroup.c:547 (ddFindNodeHiLo), mtrGroup.c Mtr_PrintGroupedOrder.
*/
//@ build: san
//@ expect: CD-074 ran
//@ expect: AddressSanitizer: (heap-buffer-overflow|SEGV)
//@ expect: ddCheckPermuation .*cuddReorder\.c:20[0-9][0-9]
#include "repro.h"
#include "mtr.h" /* before cudd.h: cudd.h declares the MtrNode functions only after mtr.h */
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(3, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    /* Group of 4 variables starting at index 1 in a manager with 3 variables (levels 1..4). */
    MtrNode *g = Cudd_MakeTreeNode(dd, 1, 4, MTR_DEFAULT);
    printf("CD-074 ran: Cudd_MakeTreeNode(dd, 1, 4) with 3 variables -> %s\n", g ? "group" : "NULL");
    int perm[3] = {2, 1, 0};
    fflush(stdout);
    int r = Cudd_ShuffleHeap(dd, perm);
    printf("Cudd_ShuffleHeap -> %d (expected: a defined result, no out-of-bounds read)\n", r);
    return 0;
}
