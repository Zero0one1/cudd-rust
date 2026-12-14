/* CD-118: the C++ two-way decompositions (BDD::ApproxConjDecomp, ApproxDisjDecomp,
** IterConjDecomp, IterDisjDecomp, GenConjDecomp, GenDisjDecomp, VarConjDecomp, VarDisjDecomp)
** require the C function to return 2 pieces (checkReturnValue(result == 2)). For a trivial
** decomposition the C functions legitimately return 1 piece (documented: "the number of
** conjuncts"), so the wrapper reports "Unexpected error." (the default handler throws) and leaks
** the piece and the array.
** C location: src_c/cplusplus/cuddObj.cc:3909 (and :3927, :3945, :3963, :3981, :3999, :4017, :4035),
**             src_c/cudd/cuddDecomp.c:205-223 (one-piece results).
** Trigger: x0.ApproxConjDecomp(&g, &h).
** Expected: g = x0, h = 1 (or another valid pair), no error.
*/
//@ build: cxx
//@ expect: CD-118 REPRODUCED
#include <cstdio>
#include <stdexcept>
#include "cuddObj.hh"

int main() {
    Cudd mgr(2, 0);
    BDD f = mgr.bddVar(0), g, h;
    DdNode **pieces = nullptr;
    int n = Cudd_bddApproxConjDecomp(mgr.getManager(), f.getNode(), &pieces);
    std::printf("C: Cudd_bddApproxConjDecomp(x0) returns %d piece(s)\n", n);
    bool threw = false;
    try {
        f.ApproxConjDecomp(&g, &h);
        std::printf("C++: ApproxConjDecomp succeeded\n");
    } catch (const std::exception &e) {
        threw = true;
        std::printf("C++: ApproxConjDecomp threw: %s (expected: no exception)\n", e.what());
    }
    std::printf("CD-118 %s: a valid one-piece decomposition is reported as an error\n",
                (n == 1 && threw) ? "REPRODUCED" : "NOT REPRODUCED");
    return 0;
}
