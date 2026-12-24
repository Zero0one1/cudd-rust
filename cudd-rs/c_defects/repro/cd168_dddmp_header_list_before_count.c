/* CD-168: the dddmp header readers read each list (.orderedvarnames, .suppvarnames, .ids, ...) with
** the count known at that point, but use and free it later with the final count. A count line
** (.nvars, .nsuppvars, .nroots) that comes after its list, or that is given again with a larger
** value, makes them read past the end of the list. A negative count, or any other error in the
** header (e.g. a file that is not a DDDMP file), makes the readers return NULL, and the callers
** dereference it.
** C location: src_c/dddmp/dddmpLoad.c:1351, :1359, :1409 (counts), :1367-1425 (lists), :455 (one of
** the reads past the end, Dddmp_cuddHeaderLoad), :414 and :652 (NULL header);
** src_c/dddmp/dddmpLoadCnf.c:620, :628, :684, :636-700, :291, :249 and :444.
** Trigger: small text files with the header lines in an unusual order, read with
** Dddmp_cuddHeaderLoad (h) or Dddmp_cuddBddArrayLoad (l) in a child process. The late count is
** 10000000, so that the read leaves the heap whatever the heap contains.
** Expected: every load returns 0 (DDDMP_FAILURE, or no roots).
** Control: the same header lines in the usual order load (returned 1).
*/
//@ build: plain
//@ timeout: 120
//@ expect: control .*: exited with status 1
//@ expect: CD-168 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

typedef struct { const char *what, *lines; int load; } job;

/* The child exits with the return value of the loader. */
static void run(void *arg) {
    job *j = arg;
    if (j->load) {
        DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
        DdNode **roots = NULL;
        _exit(Dddmp_cuddBddArrayLoad(dd, DDDMP_ROOT_MATCHLIST, NULL, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL,
                                     DDDMP_MODE_TEXT, "cd168.bdd", NULL, &roots));
    }
    Dddmp_DecompType type;
    int nvars, nsupp, nroots, *ids, *permids, *auxids;
    char **supp, **ordered;
    _exit(Dddmp_cuddHeaderLoad(&type, &nvars, &nsupp, &supp, &ordered, &ids, &permids, &auxids, &nroots,
                               "cd168.bdd", NULL));
}

int main(void) {
    static job jobs[] = {
        {"control h", ".nvars 1\n.orderedvarnames a\n.nsuppvars 0\n.ids\n.permids\n.nroots 1\n.rootids 1\n", 0},
        {"control l", ".nvars 1\n.orderedvarnames a\n.nsuppvars 0\n.ids\n.permids\n.nroots 1\n.rootids 1\n", 1},
        {".orderedvarnames before .nvars (h)", ".orderedvarnames\n.nvars 10000000\n", 0},
        {".nvars given again (h)", ".nvars 1\n.orderedvarnames a\n.nvars 10000000\n", 0},
        {".ids before .nsuppvars (h)", ".nvars 1\n.ids\n.nsuppvars 10000000\n", 0},
        {".rootids before .nroots (l)", ".nvars 1\n.nsuppvars 0\n.ids\n.permids\n.rootids\n.nroots 10000000\n", 1},
        {"not a DDDMP header (h)", "hello\n", 0},
        {"not a DDDMP header (l)", "hello\n", 1},
    };
    int n = sizeof jobs / sizeof *jobs, ok = 0, crashed = 0;
    for (int i = 0; i < n; i++) {
        FILE *f = fopen("cd168.bdd", "w");
        fprintf(f, ".ver DDDMP-2.0\n.mode A\n.varinfo 0\n.nnodes 1\n%s.nodes\n1 T 1 0 0\n.end\n", jobs[i].lines);
        fclose(f);
        cd_outcome o = repro_child(run, &jobs[i], 15);
        printf("%s: %s\n", jobs[i].what, cd_describe(o));
        if (i < 2) ok += o.exited && o.code == 1;
        else crashed += o.sig == SIGSEGV;
    }
    cd_result("CD-168", ok == 2 && crashed == n - 2,
              "%d of %d malformed headers crash the header load or the BDD load (list read with another "
              "count than the final one, or NULL header)", crashed, n - 2);
    return 0;
}
