/* CD-122: loading a BDD with DDDMP_VAR_MATCHPERMIDS into a manager with fewer variables than the
** file's variable positions: Cudd_ReadInvPerm(dd, permid) returns -1 for a level the manager does
** not have, convertids[] gets -1, and the loader writes invconvertids[-1] (heap underflow).
** C location: src_c/dddmp/dddmpLoad.c:733-736 (convertids from Cudd_ReadInvPerm, no -1 check),
**             src_c/dddmp/dddmpLoad.c:859-861 (invconvertids[convertids[i]] = i).
** Trigger: f = x3 stored (text) from a 4-variable manager; loaded with MATCHPERMIDS into a
** 2-variable manager.
** Expected: the load fails cleanly (or creates the missing levels); no access outside
** invconvertids.
*/
//@ build: san
//@ expect: CD-122 ran
//@ expect: AddressSanitizer: heap-buffer-overflow
//@ expect: dddmpLoad\.c:86[01]
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

int main(void) {
    DdManager *dd = Cudd_Init(4, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *f = Cudd_bddIthVar(dd, 3);
    int r = Dddmp_cuddBddStore(dd, "f", f, NULL, NULL, DDDMP_MODE_TEXT, DDDMP_VARIDS, "f.bdd", NULL);
    printf("store -> %d\n", r);
    DdManager *d2 = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    printf("CD-122 ran: Dddmp_cuddBddLoad(MATCHPERMIDS) of x3 into a 2-variable manager\n");
    fflush(stdout);
    DdNode *g = Dddmp_cuddBddLoad(d2, DDDMP_VAR_MATCHPERMIDS, NULL, NULL, NULL, DDDMP_MODE_TEXT, "f.bdd", NULL);
    printf("load -> %s, size %d\n", g ? "node" : "NULL", Cudd_ReadSize(d2));
    return 0;
}
