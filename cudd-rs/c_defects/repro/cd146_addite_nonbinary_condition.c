/* CD-146: cuddAddIteRecur applies cuddT/cuddE to a constant condition that is neither 0 nor 1:
** the constant's value bits are read as child pointers.
** C location: src_c/cudd/cuddAddIte.c:484-486 (cofactors of f), reached when f is a constant
** other than DD_ONE/DD_ZERO and g, h are distinct constants (topf <= v).
** Doc (cuddAddIte.c:92): "This procedure assumes that f is a 0-1 ADD" -- the precondition is
** documented for Cudd_addIte, but Cudd_addXeqy, Cudd_addWalsh and Cudd_addComputeCube pass their
** ADD "variable" arguments on as ITE conditions without checking them.
*/
//@ build: san
//@ expect: CD-146 ran
//@ expect: (AddressSanitizer: (SEGV|heap-buffer-overflow|wild|unknown-crash)|runtime error: member access within misaligned)
//@ expect: cuddAddIte\.c
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *two = Cudd_addConst(dd, 2.0); Cudd_Ref(two);
    DdNode *three = Cudd_addConst(dd, 3.0); Cudd_Ref(three);
    DdNode *four = Cudd_addConst(dd, 4.0); Cudd_Ref(four);
    printf("CD-146 ran: Cudd_addIte(dd, const 2, const 3, const 4) (expected: rejected or a defined result)\n");
    fflush(stdout);
    DdNode *r = Cudd_addIte(dd, two, three, four);
    printf("Cudd_addIte returned %p\n", (void *) r);
    return 0;
}
