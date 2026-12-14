/* CD-028: Cudd_bddClosestCube with an empty argument converts the "no pair" distance
** CUDD_CONST_INDEX + 1.0 (= 2^31) to int: float-cast overflow (UB). On x86-64 *distance
** becomes INT_MIN.
** C location: src_c/cudd/cuddPriority.c:1363 (*distance = (int) rdist;), bound set at 1323.
*/
//@ build: san
//@ expect: CD-028 ran
//@ expect: cuddPriority\.c:1363:[0-9]+: runtime error: .* is outside the range of representable values of type 'int'
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    int d = 0;
    printf("CD-028 ran: Cudd_bddClosestCube(0, x0)\n"); fflush(stdout);
    DdNode *r = Cudd_bddClosestCube(dd, Cudd_ReadLogicZero(dd), Cudd_bddIthVar(dd, 0), &d);
    printf("result %s, distance %d\n", r ? "node" : "NULL", d);
    return 0;
}
