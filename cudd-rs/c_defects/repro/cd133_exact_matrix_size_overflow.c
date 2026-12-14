/* CD-133: cuddExact's getMatrix computes `cols * rows` in int. For exact reordering of
** n = size - unused >= 29 variables, maxBinomial * size exceeds INT_MAX (n = 29: 77558760 * 29 =
** 2249204040): signed overflow (UB). In practice the product wraps: negative for n = 29 or 33
** (the allocation of 2^64 - 8e9 bytes fails and the default out-of-memory handler exits the process:
** "CUDD: out of memory allocating 18446744065526498592 bytes"), but positive and too
** small for n = 30..32 (e.g. 358558304 entries instead of 4653525600), after which the row
** pointers run past the allocation.
** C location: src_c/cudd/cuddExact.c:411 and :414 (getMatrix), called at :179 and :185.
** The reproducer uses n = 29 (the cheap, negative case; the rows array alone is 620 MB).
*/
//@ build: san
//@ env: ASAN_OPTIONS=detect_leaks=0:halt_on_error=0:allocator_may_return_null=1
//@ timeout: 300
//@ expect: CD-133 ran
//@ expect: cuddExact\.c:41[14].*(signed integer overflow|overflow)
#include "repro.h"
#include "cudd.h"

int main(void) {
    int n = 29;
    DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *f = Cudd_ReadOne(dd);
    Cudd_Ref(f);
    for (int i = n - 1; i >= 0; i--) { /* x0 & x1 & ... & x28: every variable used */
        DdNode *t = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, i), f);
        Cudd_Ref(t);
        Cudd_RecursiveDeref(dd, f);
        f = t;
    }
    printf("CD-133 ran: Cudd_ReduceHeap(EXACT) on %d used variables (maxBinomial 77558760, size 29)\n", n);
    fflush(stdout);
    int r = Cudd_ReduceHeap(dd, CUDD_REORDER_EXACT, 0);
    printf("Cudd_ReduceHeap(EXACT) -> %d, error code %d (expected: an exact order, or a clean failure without UB)\n",
           r, (int) Cudd_ReadErrorCode(dd));
    return 0;
}
