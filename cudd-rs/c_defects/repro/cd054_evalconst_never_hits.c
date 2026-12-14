/* CD-054: Cudd_addEvalConst looks up the computed table with cuddConstantLookup(dd,
** DD_ADD_EVAL_CONST_TAG, f, g, g) but inserts with cuddCacheInsert2(dd, Cudd_addEvalConst, f, g, r):
** the two keys never match, so the function never hits its own entries (every call recomputes).
** C location: src_c/cudd/cuddAddIte.c:268 (lookup) vs :289/:295/:299 (inserts).
** Observed through Cudd_ReadCacheLookUps / Cudd_ReadCacheHits around a repeated identical call.
*/
//@ build: plain
//@ expect: CD-054 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(6, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x[6];
    for (int i = 0; i < 6; i++) { x[i] = Cudd_addIthVar(dd, i); Cudd_Ref(x[i]); }
    /* f = x0 & x1 (0-1 ADD); g = x2 + x3 + x4 + x5 restricted so that g is constant where f = 1. */
    DdNode *f = Cudd_addApply(dd, Cudd_addTimes, x[0], x[1]); Cudd_Ref(f);
    DdNode *s = Cudd_addApply(dd, Cudd_addPlus, x[2], x[3]); Cudd_Ref(s);
    DdNode *nx0 = Cudd_addCmpl(dd, x[0]); Cudd_Ref(nx0);
    DdNode *g = Cudd_addApply(dd, Cudd_addTimes, s, nx0); Cudd_Ref(g); /* 0 wherever x0 = 1 */
    DdNode *g2 = Cudd_addApply(dd, Cudd_addPlus, g, x[0]); Cudd_Ref(g2); /* 1 wherever x0 = 1 */
    DdNode *r1 = Cudd_addEvalConst(dd, f, g2);
    double l0 = Cudd_ReadCacheLookUps(dd), h0 = Cudd_ReadCacheHits(dd);
    DdNode *r2 = Cudd_addEvalConst(dd, f, g2);
    double l1 = Cudd_ReadCacheLookUps(dd), h1 = Cudd_ReadCacheHits(dd);
    printf("first call: %s, second call: %s\n", Cudd_IsConstant(r1) ? "constant" : "non-constant",
           Cudd_IsConstant(r2) ? "constant" : "non-constant");
    printf("second identical call: %g cache look-ups, %g hits (expected at least 1 hit)\n", l1 - l0, h1 - h0);
    cd_result("CD-054", l1 - l0 > 0 && h1 - h0 == 0, "repeated addEvalConst never hits the cache");
    return 0;
}
