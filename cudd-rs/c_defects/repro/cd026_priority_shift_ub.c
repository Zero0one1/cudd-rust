/* CD-026: Cudd_Inequality / Cudd_Disequality evaluate shifts with undefined behaviour:
** `1 << (N-1)` with N = 0 (shift exponent -1) and `j << 1` with negative j (left shift of a
** negative value).
** C location: src_c/cudd/cuddPriority.c:724, 912 (invalidIndex = 1 << (N-1));
** cuddPriority.c:764, 779, 794 (Inequality) and 951, 966, 981 (Disequality) (j << 1).
*/
//@ build: san
//@ expect: CD-026 ran
//@ expect: cuddPriority\.c:724:[0-9]+: runtime error: shift exponent -1 is negative
//@ expect: cuddPriority\.c:912:[0-9]+: runtime error: shift exponent -1 is negative
//@ expect: cuddPriority\.c:764:[0-9]+: runtime error: left shift of negative value
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x[2], *y[2];
    for (int i = 0; i < 2; i++) { x[i] = Cudd_bddNewVar(dd); y[i] = Cudd_bddNewVar(dd); }
    printf("CD-026 ran: Inequality(N=0), Disequality(N=0), Inequality(N=2, c=-1)\n");
    fflush(stdout);
    Cudd_Inequality(dd, 0, 5, NULL, NULL);
    Cudd_Disequality(dd, 0, 5, NULL, NULL);
    Cudd_Inequality(dd, 2, -1, x, y);
    Cudd_Quit(dd);
    return 0;
}
