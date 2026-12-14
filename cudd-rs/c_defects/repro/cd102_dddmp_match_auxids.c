/* CD-102: DDDMP_VAR_MATCHAUXIDS builds the inverse aux-id table from the file's support ids
** (invauxids[varmatchauxids[Hdr->ids[i]]] = Hdr->ids[i]) instead of from every variable of the
** reading manager, so matching works only when the reading variable has the same index as the
** stored one.
** C location: src_c/dddmp/dddmpLoad.c:764-766 (DddmpCuddDdArrayLoad).
** Trigger: store x0 with auxids {10, 11}; load into a manager whose variable 1 has aux id 10.
** Expected (doc, dddmpLoad.c:162-165): the loaded BDD is x1.
*/
//@ build: plain
//@ expect: CD-102 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    int aux[2] = {10, 11};
    if (!Dddmp_cuddBddStore(dd, "f", Cudd_bddIthVar(dd, 0), NULL, aux, DDDMP_MODE_TEXT, DDDMP_VARIDS, "f.bdd", NULL)) {
        printf("store failed\n");
        return 1;
    }
    DdManager *d2 = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    int match[2] = {11, 10}; /* reading variable 1 has aux id 10 */
    DdNode *g = Dddmp_cuddBddLoad(d2, DDDMP_VAR_MATCHAUXIDS, NULL, match, NULL, DDDMP_MODE_TEXT, "f.bdd", NULL);
    printf("loaded %s (expected x1)\n", g == Cudd_bddIthVar(d2, 1) ? "x1" : g == Cudd_bddIthVar(d2, 0) ? "x0" : "?");
    cd_result("CD-102", g != Cudd_bddIthVar(d2, 1), "aux-id matching failed for a variable with another index");
    return 0;
}
