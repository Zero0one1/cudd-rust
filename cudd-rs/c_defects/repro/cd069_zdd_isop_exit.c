/* CD-069: Cudd_zddIsop with L not contained in U prints "illegal condition for ISOP (U < L)" and
** calls exit(1), terminating the application; the documented failure return is NULL.
** C location: src_c/cudd/cuddZddIsop.c:246-248 (cuddZddIsop: printf + exit(1)).
** Trigger: L = 1, U = x0 (needs ZDD variables for the BDD variables: Cudd_zddVarsFromBddVars(dd, 2)).
** Cudd_bddIsop has no such test: cuddBddIsop (cuddZddIsop.c:570-573 terminal cases only test
** L == 0 and U == 1) recurses into the constants with L = 1, U = 0 and crashes (SIGSEGV).
*/
//@ build: plain
//@ expect: CD-069 REPRODUCED
//@ expect: illegal condition for ISOP
//@ expect: CD-069 REPRODUCED: Cudd_bddIsop crashes
#include "repro.h"
#include "cudd.h"

static void run(void *arg) {
    int bdd = *(int *) arg;
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    Cudd_zddVarsFromBddVars(dd, 2);
    DdNode *L = Cudd_ReadOne(dd), *U = Cudd_bddIthVar(dd, 0), *zi = NULL;
    DdNode *r = bdd ? Cudd_bddIsop(dd, L, U) : Cudd_zddIsop(dd, L, U, &zi);
    printf("%s returned %s\n", bdd ? "Cudd_bddIsop" : "Cudd_zddIsop", r ? "a node" : "NULL");
    fflush(stdout);
    _exit(42); /* marker: the call returned to the caller */
}

int main(void) {
    int z = 0, b = 1;
    cd_outcome oz = repro_child(run, &z, 20);
    printf("Cudd_zddIsop(L = 1, U = x0): child %s (expected: returns to the caller, status 42)\n", cd_describe(oz));
    cd_outcome ob = repro_child(run, &b, 20);
    printf("Cudd_bddIsop(L = 1, U = x0): child %s\n", cd_describe(ob));
    cd_result("CD-069", oz.exited && oz.code == 1, "Cudd_zddIsop terminates the process with exit(1)");
    cd_result("CD-069", ob.sig == SIGSEGV, "Cudd_bddIsop crashes: %s", cd_describe(ob));
    return 0;
}
