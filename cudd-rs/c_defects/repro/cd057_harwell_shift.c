/* CD-057: Cudd_addHarwell computes 1 << (lny - 1) with lny == 0 when the matrix has one column and
** right-hand sides (shift by -1: undefined behaviour).
** C location: src_c/cudd/cuddHarwell.c:359 (*n = (1 << (lny - 1)) + nrhs) and :496 (v = j + (1<< (lny-1))).
*/
//@ build: san
//@ expect: CD-057 ran
//@ expect: cuddHarwell\.c:359.*runtime error: shift exponent -1
#include "repro.h"
#include "cudd.h"

int main(void) {
    const char *text =
        "Random matrix                                                           RND     \n"
        "             5             1             1             1             1\n"
        "RUA                        2             1             1             0\n"
        "(10I8)          (10I8)          (3E26.16)           (3E26.16)\n"
        "F                          1             0\n"
        "1 2\n1\n1.0\n3.5 1.0\n";
    FILE *fp = fmemopen((void *) text, strlen(text), "r");
    DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *E, **x = NULL, **y = NULL, **xn = NULL, **yn = NULL;
    int nx = 0, ny = 0, m, n;
    printf("CD-057 ran: Cudd_addHarwell on a 2x1 matrix with one right-hand side\n");
    fflush(stdout);
    int r = Cudd_addHarwell(fp, dd, &E, &x, &y, &xn, &yn, &nx, &ny, &m, &n, 0, 2, 1, 2, 0);
    printf("Cudd_addHarwell -> %d, m = %d, n = %d\n", r, m, n);
    return 0;
}
