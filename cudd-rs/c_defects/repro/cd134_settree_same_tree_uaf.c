/* CD-134: Cudd_SetTree(dd, Cudd_ReadTree(dd)) frees the tree and then keeps it: fixVarTree
** writes into the freed nodes at once, and the manager later reorders with (and finally frees
** again) a dangling tree. Cudd_SetZddTree has the same code.
** C location: src_c/cudd/cuddAPI.c:2399-2405 (Cudd_SetTree: Mtr_FreeTree(dd->tree) without
** checking tree != dd->tree), :2462-2468 (Cudd_SetZddTree).
*/
//@ build: san
//@ expect: CD-134 ran
//@ expect: AddressSanitizer: heap-use-after-free
//@ expect: (fixVarTree|cuddAPI\.c)
#include "repro.h"
#include "util.h"
#include "mtr.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(4, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    Cudd_MakeTreeNode(dd, 0, 2, MTR_DEFAULT);
    MtrNode *t = Cudd_ReadTree(dd);
    printf("CD-134 ran: Cudd_SetTree(dd, Cudd_ReadTree(dd)) with tree %p\n", (void *) t);
    fflush(stdout);
    Cudd_SetTree(dd, t);
    printf("Cudd_SetTree returned; Cudd_ReadTree = %p (expected: the same, still valid tree)\n", (void *) Cudd_ReadTree(dd));
    return 0;
}
