/* CD-097: dddmp stores relink every stored constant with next = NULL, cutting the
** collision chain of the constant table (and of the BDD constant one).
** C location: src_c/dddmp/dddmpNodeAdd.c:409 (RestoreInUniqueRecurAdd),
**             src_c/dddmp/dddmpNodeBdd.c:410 (RestoreInUniqueRecurBdd).
** Trigger: a manager with many live constants (long collision chains), then
** Dddmp_cuddAddStore of an ADD with some of them as leaves.
** Expected: the manager is unchanged by a store; Cudd_addConst(v) returns the existing constant.
*/
//@ build: plain
//@ expect: CD-097 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

#define NC 4000

int main(void) {
    DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *c[NC];
    for (int i = 0; i < NC; i++) { c[i] = Cudd_addConst(dd, i * 0.5); Cudd_Ref(c[i]); }
    DdNode *x = Cudd_addIthVar(dd, 0); Cudd_Ref(x);
    DdNode *f = Cudd_ReadZero(dd); Cudd_Ref(f);
    for (int i = 0; i < NC; i += 97) {
        DdNode *t = Cudd_addApply(dd, Cudd_addTimes, x, c[i]); Cudd_Ref(t);
        DdNode *m = Cudd_addApply(dd, Cudd_addMaximum, f, t); Cudd_Ref(m);
        DdNode *g = Cudd_addApply(dd, Cudd_addPlus, m, c[i]); Cudd_Ref(g);
        Cudd_RecursiveDeref(dd, t); Cudd_RecursiveDeref(dd, m); Cudd_RecursiveDeref(dd, f);
        f = g;
    }
    printf("before store: DebugCheck %d CheckKeys %d\n", Cudd_DebugCheck(dd), Cudd_CheckKeys(dd));
    FILE *fp = fopen("f.add", "w");
    int r = Dddmp_cuddAddStore(dd, "f", f, NULL, NULL, DDDMP_MODE_TEXT, DDDMP_VARIDS, NULL, fp);
    fclose(fp);
    printf("Dddmp_cuddAddStore -> %d\n", r);
    int dup = 0;
    for (int i = 0; i < NC; i++) {
        DdNode *d = Cudd_addConst(dd, i * 0.5);
        if (d != c[i]) dup++;
    }
    int dc = Cudd_DebugCheck(dd), ck = Cudd_CheckKeys(dd);
    printf("after store: %d of %d constants duplicated by Cudd_addConst; DebugCheck %d CheckKeys %d\n", dup, NC, dc, ck);
    printf("expected: 0 duplicated, DebugCheck 0, CheckKeys 0\n");
    cd_result("CD-097", dup > 0, "an ADD store cut the constant-table chains (%d duplicates)", dup);
    return 0;
}
