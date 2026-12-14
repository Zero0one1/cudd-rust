/* CD-048: Cudd_addResidue ignores CUDD_RESIDUE_TC: the two's-complement adjustment of the MSB
** weight is applied after the last bit has already been used, so it never takes effect.
** C location: src_c/cudd/cuddAddWalsh.c:235-239 (residue update after the layer of bit k).
** Doc (cuddAddWalsh.c:126-132): CUDD_RESIDUE_TC "specifies two's complement residue".
** Trigger: n = 1, m = 4, TC: the 1-bit number "1" is -1, and -1 mod 4 = 3.
*/
//@ build: plain
//@ expect: CD-048 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(1, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *r = Cudd_addResidue(dd, 1, 4, CUDD_RESIDUE_TC, 0);
    Cudd_Ref(r);
    int in1[1] = {1}, in0[1] = {0};
    double v1 = Cudd_V(Cudd_Eval(dd, r, in1)), v0 = Cudd_V(Cudd_Eval(dd, r, in0));
    printf("Residue(n=1, m=4, TC): x0=0 -> %g (expected 0), x0=1 -> %g (expected 3)\n", v0, v1);
    cd_result("CD-048", v1 != 3.0, "two's-complement option has no effect (x0=1 gives %g)", v1);
    return 0;
}
