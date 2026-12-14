/* CD-057: Cudd_addRead / Cudd_bddRead accept negative matrix dimensions from the header line and
** compute u = *m - 1 / v = *n - 1 with signed overflow for INT_MIN; the read then "succeeds",
** creating 31 variables for a matrix with -2^31 rows.
** C location: src_c/cudd/cuddRead.c:170 and :193 (Cudd_addRead), :410/:425 (Cudd_bddRead).
*/
//@ build: san
//@ expect: CD-057 ran
//@ expect: cuddRead\.c:170.*runtime error: signed integer overflow
//@ expect: add_read: r=1 .*m=-2147483648
#include "repro.h"
#include "cudd.h"

int main(void) {
    const char *txt = "-2147483648 3\n";
    DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    FILE *fp = fmemopen((void *) txt, strlen(txt), "r");
    DdNode *E, **x = NULL, **y = NULL, **xn = NULL, **yn = NULL;
    int nx = 0, ny = 0, m, n;
    printf("CD-057 ran: Cudd_addRead of header \"-2147483648 3\"\n");
    fflush(stdout);
    int r = Cudd_addRead(fp, dd, &E, &x, &y, &xn, &yn, &nx, &ny, &m, &n, 0, 1, 0, 1);
    printf("add_read: r=%d nx=%d ny=%d m=%d n=%d size=%d (expected r=0: invalid dimension)\n", r, nx, ny, m, n, Cudd_ReadSize(dd));
    return 0;
}
