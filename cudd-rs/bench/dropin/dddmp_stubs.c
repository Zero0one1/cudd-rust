/* nanotrav calls dddmp only for -store and -load, which the benchmark does not
 * use. libcudd_capi exports cudd.h only, so both sides get these stubs. */
#include <stdio.h>
#include <stdlib.h>
#include "util.h"
#include "cudd.h"
#include "dddmp.h"

static void stub(const char *name) {
    fprintf(stderr, "%s: stubbed in the drop-in benchmark\n", name);
    exit(3);
}

int Dddmp_cuddBddStore(DdManager *dd, char *ddname, DdNode *f, char **varnames, int *auxids, int mode,
                       Dddmp_VarInfoType varinfo, char *fname, FILE *fp) {
    (void) dd; (void) ddname; (void) f; (void) varnames; (void) auxids; (void) mode; (void) varinfo; (void) fname; (void) fp;
    stub("Dddmp_cuddBddStore");
    return 0;
}

DdNode *Dddmp_cuddBddLoad(DdManager *dd, Dddmp_VarMatchType varMatchMode, char **varmatchnames, int *varmatchauxids,
                          int *varcomposeids, int mode, char *file, FILE *fp) {
    (void) dd; (void) varMatchMode; (void) varmatchnames; (void) varmatchauxids; (void) varcomposeids; (void) mode; (void) file; (void) fp;
    stub("Dddmp_cuddBddLoad");
    return NULL;
}
