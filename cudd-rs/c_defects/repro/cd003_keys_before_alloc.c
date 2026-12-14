/* CD-003: cuddUniqueConst and cuddUniqueInterZdd increment the key counters before calling
** cuddAllocNode and do not undo it when the allocation fails (termination callback, timeout,
** max live nodes, memory). Afterwards Cudd_DebugCheck / Cudd_CheckKeys report wrong key counts.
** C locations: src_c/cudd/cuddTable.c:1570-1573 (cuddUniqueConst),
**              src_c/cudd/cuddTable.c:1478-1481 (cuddUniqueInterZdd).
** cuddUniqueInter (BDD/ADD) counts after the allocation and is not affected.
*/
//@ build: plain
//@ expect: CD-003 REPRODUCED: constants
//@ expect: CD-003 REPRODUCED: ZDD
//@ expect: [Ww]rong number of keys
#include "repro.h"
#include "cudd.h"

static int stop = 0;
static int term(const void *arg) { (void) arg; return stop; }

int main(void) {
    /* Constants. */
    DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    Cudd_RegisterTerminationCallback(dd, term, NULL);
    stop = 1; /* every allocation from an empty free list fails */
    int made = 0; DdNode *c = NULL;
    for (int i = 0; i < 100000; i++) {
        c = Cudd_addConst(dd, 1000.0 + i);
        if (c == NULL) break;
        Cudd_Ref(c); made++;
    }
    printf("constants: %d created, then NULL with error %d (CUDD_TERMINATION=%d)\n", made,
           (int) Cudd_ReadErrorCode(dd), (int) CUDD_TERMINATION);
    stop = 0;
    fflush(stdout);
    int dc = Cudd_DebugCheck(dd);
    int ck = Cudd_CheckKeys(dd);
    printf("constants: Cudd_DebugCheck = %d, Cudd_CheckKeys = %d (expected 0 and 0)\n", dc, ck);
    cd_result("CD-003", c == NULL && (dc != 0 || ck != 0), "constants: failed cuddUniqueConst leaves keys one too high");
    Cudd_Quit(dd);

    /* ZDD nodes. */
    dd = Cudd_Init(0, 16, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    Cudd_RegisterTerminationCallback(dd, term, NULL);
    DdNode *f = Cudd_ReadZero(dd); Cudd_Ref(f); /* empty family */
    stop = 1;
    DdNode *z = NULL; made = 0;
    for (unsigned k = 1; k < 65536; k++) {
        /* f = f union {set with the bits of k} */
        DdNode *s = Cudd_ReadOne(dd); Cudd_Ref(s);
        for (int v = 0; v < 16 && s != NULL; v++) {
            if (!((k >> v) & 1)) continue;
            DdNode *t = Cudd_zddChange(dd, s, v);
            if (t == NULL) { Cudd_RecursiveDerefZdd(dd, s); s = NULL; break; }
            Cudd_Ref(t); Cudd_RecursiveDerefZdd(dd, s); s = t;
        }
        if (s == NULL) { z = NULL; break; }
        z = Cudd_zddUnion(dd, f, s);
        Cudd_RecursiveDerefZdd(dd, s);
        if (z == NULL) break;
        Cudd_Ref(z); Cudd_RecursiveDerefZdd(dd, f); f = z; made++;
    }
    printf("ZDD: %d unions, then NULL with error %d\n", made, (int) Cudd_ReadErrorCode(dd));
    stop = 0;
    Cudd_ClearErrorCode(dd);
    fflush(stdout);
    dc = Cudd_DebugCheck(dd);
    ck = Cudd_CheckKeys(dd);
    printf("ZDD: %d unions, Cudd_DebugCheck = %d, Cudd_CheckKeys = %d (expected 0 and 0)\n", made, dc, ck);
    cd_result("CD-003", z == NULL && (dc != 0 || ck != 0), "ZDD: failed cuddUniqueInterZdd leaves keysZ one too high");
    return 0;
}
