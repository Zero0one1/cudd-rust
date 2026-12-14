/* CD-046: cuddAddNonSimComposeRecur allocates the cofactor vectors with `lastsub` entries but
** writes vect1[index]/vect0[index] for the top variable's index, which is >= lastsub when an
** unsubstituted variable lies above a substituted one in the order (heap buffer overflow).
** C location: src_c/cudd/cuddCompose.c:1519/1525 (ALLOC lastsub), :1547 (vect1[index] = vect0[index] = NULL).
*/
//@ build: san
//@ expect: CD-046 ran
//@ expect: AddressSanitizer: heap-buffer-overflow
//@ expect: cuddCompose\.c:154[0-9]
#include "repro.h"
#include "cudd.h"

int main(void) {
    int perm[3] = {2, 0, 1}; /* variable 2 on top, variable 0 substituted below it */
    DdManager *dd = Cudd_Init(3, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    Cudd_ShuffleHeap(dd, perm);
    DdNode *x0 = Cudd_addIthVar(dd, 0), *x1 = Cudd_addIthVar(dd, 1), *x2 = Cudd_addIthVar(dd, 2);
    Cudd_Ref(x0); Cudd_Ref(x1); Cudd_Ref(x2);
    DdNode *f = Cudd_addApply(dd, Cudd_addPlus, x0, x2); Cudd_Ref(f);
    DdNode *vec[3] = {x1, x1, x2}; /* x0 := x1; lastsub = 1, top index 2 */
    printf("CD-046 ran: Cudd_addNonSimCompose(x0 + x2; x0 := x1) with order 2,0,1\n");
    fflush(stdout);
    DdNode *r = Cudd_addNonSimCompose(dd, f, vec);
    printf("result %s\n", r ? "node" : "NULL");
    return 0;
}
