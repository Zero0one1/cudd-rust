/* CD-106: a text store with varinfo DDDMP_VARAUXIDS (or DDDMP_VARNAMES) but auxids (varnames)
** == NULL writes ".varinfo 2" in the header but node lines without the aux-id column
** (outids = auxids = NULL), so the file cannot be read back by the library itself.
** C location: src_c/dddmp/dddmpStoreBdd.c:364-369 (outids = auxids / outvarnames = varnames,
** no NULL check), :400 (.varinfo written as requested).
** Loading the file back crashes (SIGSEGV in the text loader, which expects the extra column).
** Expected: either the store fails (missing auxids) or the file loads back to f.
*/
//@ build: plain
//@ expect: CD-106 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

static void load(void *arg) {
    DdManager *dd = arg;
    DdNode *g = Dddmp_cuddBddLoad(dd, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL, DDDMP_MODE_TEXT, "f.bdd", NULL);
    printf("child: load -> %s\n", g == NULL ? "NULL (load failed)" : "a BDD");
    exit(g == Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1)) ? 0 : 1);
}

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *f = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1));
    Cudd_Ref(f);
    int r = Dddmp_cuddBddStore(dd, "f", f, NULL, NULL, DDDMP_MODE_TEXT, DDDMP_VARAUXIDS, "f.bdd", NULL);
    printf("Dddmp_cuddBddStore(varinfo = DDDMP_VARAUXIDS, auxids = NULL) -> %d\n", r);
    system("grep -A10 '^.nodes' f.bdd; grep '^.varinfo' f.bdd");
    fflush(stdout);
    cd_outcome o = repro_child(load, dd, 20);
    printf("loading it back: child %s (expected: exit 0, the loaded BDD is f)\n", cd_describe(o));
    cd_result("CD-106", r == 1 && !(o.exited && o.code == 0), "store succeeded but loading the file back fails: %s", cd_describe(o));
    return 0;
}
