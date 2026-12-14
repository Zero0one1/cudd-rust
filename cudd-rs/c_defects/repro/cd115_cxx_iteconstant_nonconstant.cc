/* CD-115: BDD::IteConstant, ADD::IteConstant, ADD::EvalConst and ZDD::DiffConst wrap the
** C result in a DD without testing for DD_NON_CONSTANT ((DdNode *) 1, "not a constant"):
** checkReturnValue only rejects NULL, and the DD constructor calls Cudd_Ref((DdNode *) 1),
** i.e. increments a reference count at address 1 (misaligned write near address 0 -> SIGSEGV).
** C location: src_c/cplusplus/cuddObj.cc:3449-3459 (BDD::IteConstant), :2906-2916
**             (ADD::IteConstant), :2920-2928 (ADD::EvalConst), :6038-6046 (ZDD::DiffConst),
**             :154-155 (DD::DD -> Cudd_Ref).
** Trigger: x0.IteConstant(x1, x2) (the ITE is not a constant).
** Expected: a defined "not constant" answer (the C API's DD_NON_CONSTANT), no crash.
*/
//@ build: cxx
//@ expect: CD-115 REPRODUCED
#include "repro.h"
#include "cuddObj.hh"

static void run(void *arg) {
    (void) arg;
    Cudd mgr(3, 0);
    BDD x0 = mgr.bddVar(0), x1 = mgr.bddVar(1), x2 = mgr.bddVar(2);
    std::printf("C API: Cudd_bddIteConstant = %p (DD_NON_CONSTANT = %p, cuddInt.h)\n",
                (void *) Cudd_bddIteConstant(mgr.getManager(), x0.getNode(), x1.getNode(), x2.getNode()),
                (void *) 1);
    std::fflush(stdout);
    BDD r = x0.IteConstant(x1, x2);
    std::printf("child: BDD::IteConstant returned a BDD wrapping %p\n", (void *) r.getNode());
}

int main() {
    cd_outcome o = repro_child(run, NULL, 20);
    std::printf("BDD::IteConstant(x0, x1, x2): child %s (expected: normal exit)\n", cd_describe(o));
    cd_result("CD-115", o.sig == SIGSEGV || o.sig == SIGBUS, "the wrapper references DD_NON_CONSTANT: %s", cd_describe(o));
    return 0;
}
