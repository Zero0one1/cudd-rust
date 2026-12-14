/* CD-159: Cudd_bddIteConstant, Cudd_addIteConstant and Cudd_addEvalConst document their result as
** "a pointer to the resulting DD (which may or may not be constant) or DD_NON_CONSTANT", and
** Cudd_zddDiffConst as "empty ... or DD_NON_CONSTANT", but DD_NON_CONSTANT ((DdNode *) 1) is
** defined only in the internal cuddInt.h:90, not in the installed cudd.h. The only public test is
** Cudd_IsNonConstant, which these functions' documentation does not mention (only its own @see
** points back to them). The natural test, Cudd_IsConstant(r), dereferences Cudd_Regular(1) == NULL.
** C location: src_c/cudd/cuddInt.h:90 (definition), src_c/cudd/cudd.h (no definition),
** src_c/cudd/cuddBddIte.c:164-165, src_c/cudd/cuddAddIte.c:131-132 and :228-229,
** src_c/cudd/cuddZddSetop.c:208-209 (documented return values), src_c/cudd/cuddAPI.c:550-552
** (Cudd_IsConstant), :555-575 (Cudd_IsNonConstant).
** Trigger: r = Cudd_bddIteConstant(dd, x0, x1, x2) (not constant), then Cudd_IsConstant(r).
** Expected: the documented sentinel is public, or the functions' documentation says to test the
** result with Cudd_IsNonConstant before anything else.
*/
//@ build: plain
//@ timeout: 60
//@ expect: CD-159 REPRODUCED
#include "repro.h"
#include "cudd.h"   /* the public header only */

static void is_constant(void *arg) {
    DdNode *r = (DdNode *) arg;
    printf("    Cudd_IsConstant(r) = %d\n", Cudd_IsConstant(r));
}

int main(void) {
    int public_def;
#ifdef DD_NON_CONSTANT
    public_def = 1;
#else
    public_def = 0;
#endif
    DdManager *dd = Cudd_Init(3, 0, 256, 4096, 0);
    DdNode *x0 = Cudd_bddIthVar(dd, 0), *x1 = Cudd_bddIthVar(dd, 1), *x2 = Cudd_bddIthVar(dd, 2);
    DdNode *r = Cudd_bddIteConstant(dd, x0, x1, x2);
    printf("    DD_NON_CONSTANT defined by cudd.h: %d\n", public_def);
    printf("    Cudd_bddIteConstant(x0, x1, x2) = %p, Cudd_IsNonConstant = %d\n", (void *) r,
           Cudd_IsNonConstant(r));
    cd_outcome o = repro_child(is_constant, r, 10);
    printf("    Cudd_IsConstant on that result: %s\n", cd_describe(o));
    Cudd_Quit(dd);
    cd_result("CD-159", !public_def && r == (DdNode *) 1 && o.sig != 0,
              "the documented result DD_NON_CONSTANT (%p) has no public name in cudd.h, and "
              "Cudd_IsConstant on it is %s", (void *) r, cd_describe(o));
    return 0;
}
