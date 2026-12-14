/* CD-059: Cudd_addTimesPlus leaks the partial cube when Cudd_addIte fails while building the
** cube of summation variables: the failure path releases tmp but not cube.
** C location: src_c/cudd/cuddMatMult.c:180-184 (w == NULL path: only tmp is released).
** Trigger: no node can be allocated (free list emptied, Cudd_SetMaxLive(0)); A = B = 1 so that
** the product needs no node; z = {x0, x1}: cube = x1 needs no node, Ite(x0, x1, 0) fails.
** Observation: after the failed call and Cudd_SetMaxLive restored, Cudd_CheckZeroRef must be 0.
*/
//@ build: plain
//@ expect: CD-059 REPRODUCED
#include "repro.h"
#include "cuddInt.h"

static int control(void) {
    DdManager *dd = Cudd_Init(2, 0, 256, 4096, 0);
    DdNode *z[2];
    for (int i = 0; i < 2; i++) { z[i] = Cudd_addIthVar(dd, i); Cudd_Ref(z[i]); }
    DdNode *r = Cudd_addTimesPlus(dd, Cudd_ReadOne(dd), Cudd_ReadOne(dd), z, 2);
    Cudd_Ref(r); Cudd_RecursiveDeref(dd, r);
    for (int i = 0; i < 2; i++) Cudd_RecursiveDeref(dd, z[i]);
    return Cudd_CheckZeroRef(dd);
}

int main(void) {
    int ctl = control();
    printf("control (no allocation failure): CheckZeroRef after releasing all = %d\n", ctl);
    DdManager *dd = Cudd_Init(2, 0, 256, 4096, 0);
    DdNode *z[2];
    for (int i = 0; i < 2; i++) { z[i] = Cudd_addIthVar(dd, i); Cudd_Ref(z[i]); }
    int before = Cudd_CheckZeroRef(dd);
    unsigned int maxlive = Cudd_ReadMaxLive(dd);
    dd->nextFree = NULL;
    Cudd_SetMaxLive(dd, 0);
    DdNode *r = Cudd_addTimesPlus(dd, Cudd_ReadOne(dd), Cudd_ReadOne(dd), z, 2);
    int err = Cudd_ReadErrorCode(dd);
    Cudd_SetMaxLive(dd, maxlive);
    Cudd_ClearErrorCode(dd);
    for (int i = 0; i < 2; i++) Cudd_RecursiveDeref(dd, z[i]);
    int after = Cudd_CheckZeroRef(dd);
    printf("Cudd_addTimesPlus -> %s (error code %d); CheckZeroRef before %d, after releasing all: %d (expected 0)\n",
           r ? "node" : "NULL", err, before, after);
    cd_result("CD-059", ctl == 0 && r == NULL && after > 0, "partial cube still referenced after the failed call");
    return 0;
}
