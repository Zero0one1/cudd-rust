/* CD-114: the C++ wrapper Cudd::Xeqy(std::vector<ADD> x, std::vector<ADD> y) calls
** Cudd_addXeqy(mgr, N, X, X): it passes x twice and ignores y, so the result is the constant 1.
** C location: src_c/cplusplus/cuddObj.cc:4691.
** Trigger: x = (x0), y = (x1).
** Expected: the 0-1 ADD of (x0 == x1), which is 0 at x0 = 1, x1 = 0.
*/
//@ build: cxx
//@ expect: CD-114 REPRODUCED
#include <cstdio>
#include "cuddObj.hh"

int main() {
    Cudd mgr(2, 0);
    std::vector<ADD> x{mgr.addVar(0)}, y{mgr.addVar(1)};
    ADD r = mgr.Xeqy(x, y);
    int in[2] = {1, 0};
    double v = Cudd_V(Cudd_Eval(mgr.getManager(), r.getNode(), in));
    bool constant_one = r == mgr.addOne();
    std::printf("Cudd::Xeqy({x0}, {x1}) at x0=1, x1=0 = %g (expected 0); result is the constant 1: %s\n", v,
                constant_one ? "yes" : "no");
    std::printf("CD-114 %s: Cudd::Xeqy(vector<ADD>) ignores y\n", (constant_one && v == 1.0) ? "REPRODUCED" : "NOT REPRODUCED");
    return 0;
}
