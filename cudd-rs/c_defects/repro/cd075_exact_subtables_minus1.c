/* CD-075: cuddExact's "skip unused variables" test reads level j+lower-1, i.e.
** table->subtables[-1] when lower == 0 and j == 0 (every exact reordering of the whole order).
** Because the test looks at the wrong level, unused variables can also make the subset
** matrix overflow (updateEntry) and the result non-optimal.
** C location: src_c/cudd/cuddExact.c:241 (cuddExact).
*/
//@ build: san
//@ expect: CD-075 ran
//@ expect: AddressSanitizer: heap-buffer-overflow
//@ expect: cuddExact .*cuddExact\.c:241
#include "repro.h"
#include "cudd.h"

int main(void) {
    int n = 4;
    DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *a = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 2)); Cudd_Ref(a);
    DdNode *b = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 1), Cudd_bddIthVar(dd, 3)); Cudd_Ref(b);
    DdNode *f = Cudd_bddOr(dd, a, b); Cudd_Ref(f);
    printf("CD-075 ran: exact reordering of a 4-variable function\n");
    fflush(stdout);
    int r = Cudd_ReduceHeap(dd, CUDD_REORDER_EXACT, 0);
    printf("Cudd_ReduceHeap(EXACT) -> %d, size %d\n", r, Cudd_DagSize(f));
    return 0;
}
