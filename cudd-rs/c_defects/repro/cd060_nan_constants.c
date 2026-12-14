/* CD-060: NaN leaves break the constant table's canonicity: cuddUniqueConst compares values with
** == and |a - b| < epsilon, both false for NaN, so every NaN result is a new constant node.
** Cudd_addPlus(+inf, -inf) and Cudd_addLog of a negative leaf create NaN leaves; a second identical
** call creates another NaN constant (pointer equality no longer means equal functions, and the
** constant table grows on every call). Cudd_addTimes returns 0 for 0 * inf (IEEE: NaN).
** C location: src_c/cudd/cuddTable.c:1554-1556 (cuddUniqueConst comparison),
**             src_c/cudd/cuddAddApply.c:182 (Times: F == 0 || G == 0 -> 0).
*/
//@ build: plain
//@ expect: CD-060 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include <math.h>

int main(void) {
    DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *pinf = Cudd_addConst(dd, INFINITY); Cudd_Ref(pinf);
    DdNode *minf = Cudd_addConst(dd, -INFINITY); Cudd_Ref(minf);
    unsigned k0 = Cudd_ReadKeys(dd);
    DdNode *a = Cudd_addApply(dd, Cudd_addPlus, pinf, minf); Cudd_Ref(a);
    DdNode *b = Cudd_addConst(dd, Cudd_V(a)); Cudd_Ref(b);
    unsigned k1 = Cudd_ReadKeys(dd);
    DdNode *t = Cudd_addApply(dd, Cudd_addTimes, Cudd_ReadZero(dd), pinf); Cudd_Ref(t);
    printf("+inf + -inf = %g; Cudd_addConst(that value) is %s node; keys grew by %u (expected one NaN constant)\n",
           Cudd_V(a), a == b ? "the same" : "a different", k1 - k0);
    printf("0 * +inf = %g (IEEE: nan)\n", Cudd_V(t));
    cd_result("CD-060", a != b && isnan(Cudd_V(a)), "two NaN constants with the same value are distinct nodes");
    return 0;
}
