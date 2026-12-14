/* CD-127: Cudd_SubsetWithMaskVars uses the results of Cudd_Cofactor (and Cudd_Support) without a
** NULL check, and indexes its weight array (dd->size entries) by mask position:
** (a) a constant among maskVars makes Cudd_Cofactor(f, 0) fail ("Invalid restriction") and the
**     NULL result is passed to cuddRef -> SIGSEGV (the same happens on allocation failure);
** (b) more mask variables than manager variables (a repeated variable) write past weight[].
** C location: src_c/cudd/cuddUtil.c:1701-1702 (Cudd_Support, cuddRef without check),
**             :1717-1726 (Cudd_Cofactor, cuddRef without check; weight[i] with i < mvars).
** Expected: NULL (with an error code) for invalid arguments; no access outside weight[].
*/
//@ build: san
//@ expect: CD-127 \(a\) ran
//@ expect: AddressSanitizer: SEGV
//@ expect: CD-127 \(b\) ran
//@ expect: AddressSanitizer: heap-buffer-overflow
//@ expect: cuddUtil\.c:17(1[7-9]|2[0-6])
#include "repro.h"
#include "cudd.h"

static void const_mask(void *arg) {
    (void) arg;
    DdManager *dd = Cudd_Init(3, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x[3] = {Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1), Cudd_bddIthVar(dd, 2)};
    DdNode *f = Cudd_bddOr(dd, x[0], x[1]);
    Cudd_Ref(f);
    DdNode *mask[1] = {Cudd_ReadOne(dd)};
    printf("CD-127 (a) ran: Cudd_SubsetWithMaskVars(f, vars, 3, {1}, 1)\n");
    fflush(stdout);
    DdNode *r = Cudd_SubsetWithMaskVars(dd, f, x, 3, mask, 1);
    printf("(a) result -> %s\n", r ? "node" : "NULL");
}

static void many_masks(void *arg) {
    (void) arg;
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x[2] = {Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1)};
    DdNode *f = Cudd_bddOr(dd, x[0], x[1]);
    Cudd_Ref(f);
    DdNode *mask[4] = {x[0], x[1], x[0], x[1]};
    printf("CD-127 (b) ran: Cudd_SubsetWithMaskVars with 4 mask entries in a 2-variable manager\n");
    fflush(stdout);
    DdNode *r = Cudd_SubsetWithMaskVars(dd, f, x, 2, mask, 4);
    printf("(b) result -> %s\n", r ? "node" : "NULL");
}

int main(void) {
    cd_outcome a = repro_child(const_mask, NULL, 20);
    printf("(a) child %s\n", cd_describe(a));
    cd_outcome b = repro_child(many_masks, NULL, 20);
    printf("(b) child %s\n", cd_describe(b));
    return 0;
}
