/* CD-008: Cudd_bddVarIsBound has the opposite polarity of its documentation.
** Doc (src_c/cudd/cuddAPI.c:4283-4291): "returns 1 if a variable is enabled for sifting. Initially
** all variables can be sifted. This function returns 0 if there has been a previous call to
** Cudd_bddBindVar for that variable not followed by a call to Cudd_bddUnbindVar."
** C location: src_c/cudd/cuddAPI.c:4303 (returns the bindVar flag itself).
*/
//@ build: plain
//@ expect: CD-008 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(3, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    int fresh = Cudd_bddVarIsBound(dd, 1);
    Cudd_bddBindVar(dd, 1);
    int bound = Cudd_bddVarIsBound(dd, 1);
    printf("fresh variable: Cudd_bddVarIsBound = %d (doc: 1, can be sifted)\n", fresh);
    printf("after Cudd_bddBindVar: Cudd_bddVarIsBound = %d (doc: 0)\n", bound);
    cd_result("CD-008", fresh == 0 && bound == 1, "returns the bind flag, the opposite of the documented value");
    Cudd_Quit(dd);
    return 0;
}
