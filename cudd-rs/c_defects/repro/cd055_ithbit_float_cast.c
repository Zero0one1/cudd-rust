/* CD-055: Cudd_addIthBit and Cudd_addBddIthBit convert leaf values to int with a plain cast; for
** infinite, NaN or out-of-range leaves the conversion is undefined behaviour (x86-64 gives INT_MIN).
** C location: src_c/cudd/cuddAddFind.c:258 (addDoIthBit: (unsigned) (int) cuddV(f)),
**             src_c/cudd/cuddBridge.c:771 (addBddDoIthBit: (int) cuddV(f)).
*/
//@ build: san
//@ expect: CD-055 ran
//@ expect: cuddAddFind\.c:258.*runtime error: inf is outside the range
//@ expect: cuddBridge\.c:771.*runtime error: inf is outside the range
#include "repro.h"
#include "cudd.h"
#include <math.h>

int main(void) {
    DdManager *dd = Cudd_Init(1, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x0 = Cudd_addIthVar(dd, 0); Cudd_Ref(x0);
    DdNode *inf = Cudd_addConst(dd, INFINITY); Cudd_Ref(inf);
    DdNode *f = Cudd_addIte(dd, x0, inf, Cudd_ReadZero(dd)); Cudd_Ref(f);
    printf("CD-055 ran: Cudd_addIthBit / Cudd_addBddIthBit on an ADD with a +inf leaf\n");
    fflush(stdout);
    DdNode *a = Cudd_addIthBit(dd, f, 3); Cudd_Ref(a);
    DdNode *b = Cudd_addBddIthBit(dd, f, 3); Cudd_Ref(b);
    printf("bit 3 of +inf: addIthBit %s, addBddIthBit %s\n", a == x0 ? "x0" : "other", b == Cudd_ReadOne(dd) ? "1" : "other");
    return 0;
}
