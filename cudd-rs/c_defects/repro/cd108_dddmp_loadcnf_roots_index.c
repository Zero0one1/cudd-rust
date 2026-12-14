/* CD-108: Dddmp_cuddBddLoadCnf with a file holding several roots releases the extra roots with
** Cudd_RecursiveDeref(ddMgr, *rootsPtrPtr[i]), i.e. *(rootsPtrPtr[i]): it indexes the caller's
** single DdNode** variable as an array (stack out-of-bounds read) instead of (*rootsPtrPtr)[i].
** C location: src_c/dddmp/dddmpLoadCnf.c:123 (Dddmp_cuddBddLoadCnf).
** Expected: roots 1.. are released, root 0 returned.
*/
//@ build: san
//@ expect: CD-108 ran
//@ expect: AddressSanitizer: (stack-buffer-overflow|stack-use-after|SEGV|heap-buffer-overflow)
//@ expect: dddmpLoadCnf\.c:123
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

int main(void) {
    DdManager *dd = Cudd_Init(4, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *roots[2] = {Cudd_bddIthVar(dd, 1), Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 2), Cudd_bddIthVar(dd, 3))};
    Cudd_Ref(roots[1]);
    int clauses, newvars;
    if (!Dddmp_cuddBddArrayStoreCnf(dd, roots, 2, DDDMP_CNF_MODE_NODE, 0, NULL, NULL, NULL, NULL, 1, -1, -1,
                                    "two.cnf", NULL, &clauses, &newvars)) {
        printf("store failed\n");
        return 1;
    }
    DdManager *d2 = Cudd_Init(4, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode **loaded = NULL;
    int nroots = 0;
    printf("CD-108 ran: Dddmp_cuddBddLoadCnf on a 2-root file\n");
    fflush(stdout);
    int r = Dddmp_cuddBddLoadCnf(d2, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL, DDDMP_MODE_TEXT, "two.cnf", NULL,
                                 &loaded, &nroots);
    printf("Dddmp_cuddBddLoadCnf -> %d, %d roots\n", r, nroots);
    return 0;
}
