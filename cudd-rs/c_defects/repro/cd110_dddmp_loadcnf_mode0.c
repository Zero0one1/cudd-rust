/* CD-110: Dddmp_cuddBddLoadCnf / Dddmp_cuddBddArrayLoadCnf with mode 0 ("Return the Clauses
** without Conjunction", dddmpLoadCnf.c:83) return DDDMP_SUCCESS but leave *rootsPtrPtr == NULL:
** the clause BDDs are built and referenced, then dropped (DddmpCnfClauses2Bdd returns before
** storing them; rel[] is leaked with its references).
** C location: src_c/dddmp/dddmpLoadCnf.c:973-975 (if (mode == 0) return (DDDMP_SUCCESS)).
** Expected: an array with one BDD per clause (or at least a non-NULL root array).
*/
//@ build: plain
//@ expect: CD-110 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *f = Cudd_bddOr(dd, Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1));
    Cudd_Ref(f);
    int cl = -1, nv = -1;
    Dddmp_cuddBddStoreCnf(dd, f, DDDMP_CNF_MODE_MAXTERM, 0, NULL, NULL, NULL, NULL, 3, -1, -1, "f.cnf", NULL, &cl, &nv);
    DdManager *d2 = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode **roots = (DdNode **) 1;
    int nr = -1;
    int r = Dddmp_cuddBddLoadCnf(d2, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL, 0, "f.cnf", NULL, &roots, &nr);
    printf("stored %d clause(s); load mode 0 -> %d (DDDMP_SUCCESS = %d), nRoots %d, roots %s; CheckZeroRef %d\n", cl, r,
           DDDMP_SUCCESS, nr, roots ? "non-NULL" : "NULL", Cudd_CheckZeroRef(d2));
    cd_result("CD-110", r == DDDMP_SUCCESS && roots == NULL, "mode 0 reports success but returns no BDDs");
    return 0;
}
