/* CD-076: genetic reordering's roulette computes the first spin from wheel[numvars-1] instead
** of wheel[popsize-1]: with a population smaller than the number of variables it reads past
** the wheel array (popsize entries).
** C location: src_c/cudd/cuddGenetic.c:882 (roulette).
*/
//@ build: san
//@ expect: CD-076 ran
//@ expect: AddressSanitizer: heap-buffer-overflow
//@ expect: roulette .*cuddGenetic\.c:882
#include "repro.h"
#include "cudd.h"

int main(void) {
    int n = 8;
    DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    Cudd_SetPopulationSize(dd, 3); /* population 3 < 8 variables */
    /* f = sum of x_i * x_{i+4}: needs all 8 variables. */
    DdNode *f = Cudd_ReadLogicZero(dd); Cudd_Ref(f);
    for (int i = 0; i < 4; i++) {
        DdNode *t = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, i), Cudd_bddIthVar(dd, i + 4)); Cudd_Ref(t);
        DdNode *g = Cudd_bddOr(dd, f, t); Cudd_Ref(g);
        Cudd_RecursiveDeref(dd, t); Cudd_RecursiveDeref(dd, f); f = g;
    }
    printf("CD-076 ran: genetic reordering, population 3, 8 variables\n");
    fflush(stdout);
    int r = Cudd_ReduceHeap(dd, CUDD_REORDER_GENETIC, 0);
    printf("Cudd_ReduceHeap(GENETIC) -> %d, size %d\n", r, Cudd_DagSize(f));
    return 0;
}
