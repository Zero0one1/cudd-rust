/* CD-098: Dddmp_cuddBddArrayLoadCnf builds root i from clauses rootids[i]-1 .. rootids[i+1]-1
** inclusive (toLine = rootids[i+1] instead of rootids[i+1]-1): every root but the last also gets
** the first clause of the next root, and that clause BDD is dereferenced twice. Mode 2 returns
** unreferenced roots (Cudd_bddExistAbstract result never referenced); mode 1 leaks the cubes.
** C location: src_c/dddmp/dddmpLoadCnf.c:986-997 (root ranges), :1037-1039 (mode 2),
** :1008-1010 (mode 1 returns before releasing cubeAllVar/cubeBddVar/cubeCnfVar).
** Trigger: store the two roots x1, x0 with Dddmp_cuddBddArrayStoreCnf, load them back (mode 1).
** Expected: roots x1 and x0; Cudd_DebugCheck() == 0.
*/
//@ build: plain
//@ expect: CD-098 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *roots[2] = {Cudd_bddIthVar(dd, 1), Cudd_bddIthVar(dd, 0)};
    int clauses = 0, newvars = 0;
    if (!Dddmp_cuddBddArrayStoreCnf(dd, roots, 2, DDDMP_CNF_MODE_NODE, 0, NULL, NULL, NULL, NULL, 1, -1, -1,
                                    "two.cnf", NULL, &clauses, &newvars)) {
        printf("store failed\n");
        return 1;
    }
    printf("stored roots x1, x0: %d clauses\n", clauses);
    system("grep -v '^c' two.cnf");
    fflush(stdout);
    int bad = 0;
    for (int mode = 1; mode <= 2; mode++) {
        DdManager *d2 = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
        DdNode **l = NULL;
        int n = 0;
        int r = Dddmp_cuddBddArrayLoadCnf(d2, DDDMP_ROOT_MATCHLIST, NULL, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL, mode,
                                          "two.cnf", NULL, &l, &n);
        int r0 = r && n == 2 && l[0] == Cudd_bddIthVar(d2, 1);
        int r1 = r && n == 2 && l[1] == Cudd_bddIthVar(d2, 0);
        int both = r && n == 2 && l[0] == Cudd_bddAnd(d2, Cudd_bddIthVar(d2, 0), Cudd_bddIthVar(d2, 1));
        int dc = Cudd_DebugCheck(d2);
        printf("load mode %d: ret %d, %d roots; root0 == x1: %d (x0&x1: %d), root1 == x0: %d; DebugCheck %d\n",
               mode, r, n, r0, both, r1, dc);
        if (!r0 || dc != 0) bad++;
    }
    printf("expected: root0 == x1, root1 == x0, DebugCheck 0 in both modes\n");
    cd_result("CD-098", bad == 2, "overlapping clause ranges / reference errors in CNF loads");
    return 0;
}
