/* CD-117: Cudd::Hamming(std::vector<ADD> xVars, std::vector<ADD> yVars) passes the ADD
** projection functions to Cudd_addHamming, which uses them as BDDs (Cudd_bddIte(xVars[i],
** !yVars[i], yVars[i])). ADD 0-1 projections are not BDDs (their else child is the ADD zero, not
** a complemented one), so the BDD recursion runs on ADD nodes and the process crashes. The C
** documentation ("The two vectors xVars and yVars identify the variables") does not say that
** they must be BDD variables; the only typed interface (C++) requires ADDs.
** C location: src_c/cplusplus/cuddObj.cc:4843-4855 (Cudd::Hamming), src_c/cudd/cuddPriority.c:1219
**             (Cudd_bddIte on the given variables).
** Expected: the Hamming-distance ADD (H(10,00) = 1), as with BDD variables.
*/
//@ build: cxx
//@ expect: CD-117 REPRODUCED
#include "repro.h"
#include "cuddObj.hh"

static void run(void *arg) {
    (void) arg;
    Cudd mgr(4, 0);
    std::vector<ADD> x{mgr.addVar(0), mgr.addVar(1)}, y{mgr.addVar(2), mgr.addVar(3)};
    ADD h = mgr.Hamming(x, y);
    int in[4] = {1, 0, 0, 0};
    std::printf("child: H(10,00) = %g\n", Cudd_V(Cudd_Eval(mgr.getManager(), h.getNode(), in)));
}

int main() {
    DdManager *dd = Cudd_Init(4, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *bx[2] = {Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1)}, *by[2] = {Cudd_bddIthVar(dd, 2), Cudd_bddIthVar(dd, 3)};
    DdNode *hb = Cudd_addHamming(dd, bx, by, 2);
    int in[4] = {1, 0, 0, 0};
    std::printf("Cudd_addHamming with BDD variables: H(10,00) = %g\n", Cudd_V(Cudd_Eval(dd, hb, in)));
    cd_outcome o = repro_child(run, NULL, 20);
    std::printf("Cudd::Hamming(vector<ADD>, vector<ADD>): child %s (expected: normal exit, H(10,00) = 1)\n", cd_describe(o));
    cd_result("CD-117", o.sig != 0, "the C++ ADD interface crashes: %s", cd_describe(o));
    return 0;
}
