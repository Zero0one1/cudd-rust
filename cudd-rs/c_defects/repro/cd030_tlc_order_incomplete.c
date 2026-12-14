/* CD-030: Cudd_FindTwoLiteralClauses merges clause lists sorted by variable index and assumes
** that index order equals level order. Under another order the result misses implied
** two-literal clauses (sound but incomplete; the doc promises "the two literal clauses").
** C location: src_c/cudd/cuddEssent.c:775-900 (computeClauses merge by index), 1355-1375 (beforep).
** Variable 0 stays on top here, so CD-029's overrun does not occur.
*/
//@ build: plain
//@ expect: CD-030 REPRODUCED
#include "repro.h"
#include "cudd.h"

static DdNode *mk(DdManager *dd, int n, unsigned tt) {
    DdNode *f = Cudd_ReadLogicZero(dd); Cudd_Ref(f);
    for (int m = 0; m < (1 << n); m++) if (tt >> m & 1) {
        DdNode *c = Cudd_ReadOne(dd); Cudd_Ref(c);
        for (int i = 0; i < n; i++) {
            DdNode *v = Cudd_bddIthVar(dd, i);
            DdNode *t = Cudd_bddAnd(dd, c, (m >> i) & 1 ? v : Cudd_Not(v));
            Cudd_Ref(t); Cudd_RecursiveDeref(dd, c); c = t;
        }
        DdNode *g = Cudd_bddOr(dd, f, c); Cudd_Ref(g);
        Cudd_RecursiveDeref(dd, f); Cudd_RecursiveDeref(dd, c); f = g;
    }
    return f;
}

static int show(DdManager *dd, DdNode *f, const char *label) {
    DdTlcInfo *t = Cudd_FindTwoLiteralClauses(dd, f);
    unsigned v1, v2; int p1, p2, i;
    printf("%s:", label);
    for (i = 0; t && Cudd_ReadIthClause(t, i, &v1, &v2, &p1, &p2); i++)
        printf(" (%s%u | %s%u)", p1 ? "~x" : "x", v1, p2 ? "~x" : "x", v2);
    printf("%s\n", i ? "" : " (none)");
    if (t) Cudd_tlcInfoFree(t);
    return i;
}

int main(void) {
    const int n = 4; const unsigned tt = 0xf513; /* truth table, bit m = f(minterm m), x0 = bit 0 */
    int perm[4] = {0, 3, 1, 2}, implied = 1;
    for (int m = 0; m < 16; m++) /* f -> (~x1 | x3) */
        if ((tt >> m & 1) && ((m >> 1) & 1) && !((m >> 3) & 1)) implied = 0;
    printf("f = 0x%04x over x0..x3 implies (~x1 | x3): %s\n", tt, implied ? "yes" : "no");
    DdManager *a = Cudd_Init(n, 0, 256, 4096, 0), *b = Cudd_Init(n, 0, 256, 4096, 0);
    Cudd_ShuffleHeap(b, perm);
    int ka = show(a, mk(a, n, tt), "identity order      ");
    int kb = show(b, mk(b, n, tt), "order x0 x3 x1 x2   ");
    printf("expected: the same clause set under both orders\n");
    cd_result("CD-030", implied && ka == 1 && kb == 0, "implied clause (~x1 | x3) is missed under a non-identity order");
    return 0;
}
