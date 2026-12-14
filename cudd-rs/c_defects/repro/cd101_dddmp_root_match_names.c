/* CD-101: DDDMP_ROOT_MATCHNAMES looks the requested root name up (index j) but then
** takes root i in file order (id = Hdr->rootids[i]), so the names are ignored.
** C location: src_c/dddmp/dddmpLoad.c:1128-1146 (DddmpCuddDdArrayLoad, j is computed, rootids[i] used).
** Trigger: store roots named "a" = x0, "b" = x1; load with rootmatchnames {"b", "a"}.
** Expected: loaded[0] = x1 ("b"), loaded[1] = x0 ("a").
*/
//@ build: plain
//@ expect: CD-101 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *roots[2] = {Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1)};
    char *names[2] = {"a", "b"};
    if (!Dddmp_cuddBddArrayStore(dd, "ab", 2, roots, names, NULL, NULL, DDDMP_MODE_TEXT, DDDMP_VARIDS, "ab.bdd", NULL)) {
        printf("store failed\n");
        return 1;
    }
    char *want[2] = {"b", "a"};
    DdNode **l = NULL;
    int n = Dddmp_cuddBddArrayLoad(dd, DDDMP_ROOT_MATCHNAMES, want, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL,
                                   DDDMP_MODE_TEXT, "ab.bdd", NULL, &l);
    printf("loaded %d roots: [0] is %s, [1] is %s (expected [0] = x1 \"b\", [1] = x0 \"a\")\n", n,
           l[0] == roots[0] ? "x0" : l[0] == roots[1] ? "x1" : "?", l[1] == roots[0] ? "x0" : l[1] == roots[1] ? "x1" : "?");
    cd_result("CD-101", n == 2 && l[0] == roots[0] && l[1] == roots[1], "root names ignored, file order used");
    return 0;
}
