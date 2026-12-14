/* CD-135: Cudd_EpdPrintMinterm / Cudd_EpdCountMinterm of an ADD with a background (zero) leaf
** aborts: ddEpdCountMintermAux returns EpdMakeZero for the background leaf (exponent field 0)
** and then calls EpdMultiply(&minT, 0.5), whose assert requires a normalised value
** (exponent == EPD_MAX_BIN).
** C location: src_c/cudd/cuddUtil.c:3637-3653 (ddEpdCountMintermAux), src_c/epd/epd.c:172 (EpdMultiply assert).
** Doc (cuddUtil.c): "Prints a disjoint sum of products with extended precision" / counts the minterms of
** an ADD whose leaves differ from the background: x0 as a 0-1 ADD has 1 minterm out of 2 for nvars = 1.
*/
//@ build: plain
//@ expect: CD-135 REPRODUCED
#include "repro.h"
#include "cudd.h"

static void run(void *arg) {
    (void) arg;
    DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x = Cudd_addIthVar(dd, 0); Cudd_Ref(x);  /* 0-1 ADD: leaves 1 and background 0 */
    printf("Cudd_EpdPrintMinterm(x0 as ADD, nvars = 1):\n"); fflush(stdout);
    int r = Cudd_EpdPrintMinterm(dd, x, 1);
    printf("\nreturned %d\n", r);
}

int main(void) {
    cd_outcome o = repro_child(run, NULL, 20);
    printf("child %s (expected: prints 1 minterm and returns 1)\n", cd_describe(o));
    cd_result("CD-135", o.sig == SIGABRT, "EpdMultiply assertion on the background leaf: %s", cd_describe(o));
    return 0;
}
