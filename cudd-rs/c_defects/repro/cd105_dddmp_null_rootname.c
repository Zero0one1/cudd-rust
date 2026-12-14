/* CD-105: Dddmp_cuddBddArrayStore (and the ADD store) replace a NULL root name by a fresh
** buffer rootnames[i] but write "ROOT<i>" into rootnames[ids[i]], where ids[] is the
** per-variable support table (ids[v] = v for support variables, -1 otherwise): an out-of-bounds
** read of the caller's name array (here rootnames[-1]), a write through whatever pointer is
** found there (SEGV), and rootnames[i] printed uninitialised.
** C location: src_c/dddmp/dddmpStoreBdd.c:557-566 (sprintf(rootnames[ids[i]], ...)),
**             src_c/dddmp/dddmpStoreAdd.c:550-559.
** Trigger: one root f = x1 (ids[0] = -1), rootnames = {NULL} (one entry, heap-allocated).
** Expected: the root is named ROOT0; no access outside rootnames[0].
*/
//@ build: san
//@ expect: CD-105 ran
//@ expect: AddressSanitizer: heap-buffer-overflow
//@ expect: dddmpStoreBdd\.c:56[0-9]
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *f = Cudd_bddIthVar(dd, 1);
    char **names = calloc(1, sizeof(char *));
    printf("CD-105 ran: Dddmp_cuddBddArrayStore with a NULL root name, root x1\n");
    fflush(stdout);
    int r = Dddmp_cuddBddArrayStore(dd, "f", 1, &f, names, NULL, NULL, DDDMP_MODE_TEXT, DDDMP_VARIDS, "f.bdd", NULL);
    printf("store -> %d\n", r);
    return 0;
}
