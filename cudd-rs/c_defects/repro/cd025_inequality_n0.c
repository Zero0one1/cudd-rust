/* CD-025: Cudd_Inequality with N = 0 returns the complement of the documented constant.
** C location: src_c/cudd/cuddPriority.c:730-733 (terminal case for N == 0).
** Doc (cuddPriority.c:682): "Generates a BDD for the function x - y >= c". With N = 0 both
** numbers are 0, so the result must be the constant (0 >= c).
*/
//@ build: plain
//@ expect: CD-025 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *one = Cudd_ReadOne(dd), *zero = Cudd_Not(one);
    DdNode *a = Cudd_Inequality(dd, 0, 1, NULL, NULL);  /* 0 >= 1: expected 0 */
    DdNode *b = Cudd_Inequality(dd, 0, -2, NULL, NULL); /* 0 >= -2: expected 1 */
    printf("Inequality(N=0, c=1)  = %s (expected 0)\n", a == one ? "1" : a == zero ? "0" : "?");
    printf("Inequality(N=0, c=-2) = %s (expected 1)\n", b == one ? "1" : b == zero ? "0" : "?");
    cd_result("CD-025", a == one && b == zero, "N = 0 gives (c >= 0) instead of (0 >= c)");
    Cudd_Quit(dd);
    return 0;
}
