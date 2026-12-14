/* CD-109: Dddmp_cuddBddStoreCnf in DDDMP_CNF_MODE_NODE uses the CNF id 1 both for the constant
** (DddmpReadNodeIndexCnf returns 1 for constants) and for a node whose two children are
** constants (numbered with its variable's CNF id). When that variable has CNF id 1 (the default
** cnfIds = bddIds + 1 gives it to variable 0), StoreCnfOneNode takes the node for a terminal
** ("idTAbs == 1 && idEAbs == 1") and drops its clauses. Variable 0 is such a bottom node whenever
** it is the last level, i.e. the result is wrong for some variable orders (spec3 found it as
** "node mode is wrong when the order is not the identity").
** C location: src_c/dddmp/dddmpNodeCnf.c:383-387 (constant id 1), :421-423 (cnfIds[index] for a
**             node with constant children), src_c/dddmp/dddmpStoreCnf.c:983 (terminal test on id 1).
** Trigger: f = !x0 & !x1 with the order (x1, x0), cnfIds {1, 2}; store, load back (mode 2).
** Expected: the loaded BDD is f.
*/
//@ build: plain
//@ expect: CD-109 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

static int roundtrip(int shuffle, int cnf0) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    int perm[2] = {1, 0};
    if (shuffle) Cudd_ShuffleHeap(dd, perm);
    DdNode *f = Cudd_bddAnd(dd, Cudd_Not(Cudd_bddIthVar(dd, 0)), Cudd_Not(Cudd_bddIthVar(dd, 1)));
    Cudd_Ref(f);
    int ids[2] = {0, 1}, cnf[2] = {cnf0, cnf0 + 1}, cl = -1, nv = -1;
    char name[32];
    snprintf(name, sizeof name, "f%d%d.cnf", shuffle, cnf0);
    Dddmp_cuddBddStoreCnf(dd, f, DDDMP_CNF_MODE_NODE, 0, NULL, ids, NULL, cnf, cnf0 + 2, -1, -1, name, NULL, &cl, &nv);
    DdManager *d2 = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode **roots = NULL;
    int nr = 0;
    int r = Dddmp_cuddBddLoadCnf(d2, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL, 2, name, NULL, &roots, &nr);
    DdNode *want = Cudd_bddAnd(d2, Cudd_Not(Cudd_bddIthVar(d2, 0)), Cudd_Not(Cudd_bddIthVar(d2, 1)));
    int ok = r == 1 && nr == 1 && roots[0] == want;
    printf("order %s, cnfIds {%d,%d}: %d clauses stored, loaded root %s f%s\n", shuffle ? "(x1,x0)" : "(x0,x1)",
           cnf0, cnf0 + 1, cl, ok ? "==" : "!=", ok ? "" : (roots && roots[0] == Cudd_ReadOne(d2) ? " (it is the constant 1)" : ""));
    return ok;
}

int main(void) {
    int a = roundtrip(0, 1), b = roundtrip(1, 1), c = roundtrip(1, 2);
    printf("expected: all three round trips give f\n");
    cd_result("CD-109", a && !b && c, "CNF node mode loses the clauses of a bottom node with CNF id 1");
    return 0;
}
