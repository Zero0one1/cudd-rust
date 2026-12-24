/* CD-169: the dddmp loaders use the id lists of the file header (.ids, .permids, .auxids, .rootids,
** .cnfids) as array indices without checking that the lists exist, are complete, and are in range.
** They also call cuddRef on NULL for the root id 0, and read .rootnames without a NULL check, so
** that DDDMP_ROOT_MATCHNAMES crashes on a valid file that was stored without root names.
** C location: src_c/dddmp/dddmpLoad.c:690 (.permids), :730 and :860 (writes through .permids and
** .ids), :770 (.auxids), :1132 (.rootnames), :1146 (.rootids), :1160 (root id 0);
** src_c/dddmp/dddmpLoadCnf.c:927 (.cnfids), :943 (.ids), :983 and :993 (.rootids);
** src_c/dddmp/dddmpUtil.c:387 (a short list leaves entries unset).
** Trigger: two small valid files (one variable; BDD text and CNF) with one or two header lines
** changed, each loaded in a child process. The wrong values are -9000000, so that the access leaves
** the heap whatever the heap contains. For .permids 5 the index is an entry that was never set;
** MALLOC_PERTURB_ makes it non-zero.
** Expected: every load returns 0, or 1 where the loader has a fallback (.auxids, root id 0,
** .rootnames).
** Control: the two unchanged files load (returned 1).
*/
//@ build: plain
//@ env: MALLOC_PERTURB_=85
//@ timeout: 120
//@ expect: control BDD: exited with status 1
//@ expect: control CNF: exited with status 1
//@ expect: CD-169 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

#define BDD ".ver DDDMP-2.0\n.mode A\n.varinfo 0\n.nnodes 2\n.nvars 2\n.nsuppvars 1\n"
#define NODES ".nodes\n1 T 1 0 0\n2 0 0 1 -1\n.end\n"
#define CNF "c .ver DDDMP-2.0\nc .nnodes 2\nc .nvars 2\nc .nsuppvars 1\n"
#define CLAUSES "p cnf 1 1\n1 0\n"
enum { LIST = DDDMP_ROOT_MATCHLIST, NAMES = DDDMP_ROOT_MATCHNAMES };
enum { IDS = DDDMP_VAR_MATCHIDS, AUXIDS = DDDMP_VAR_MATCHAUXIDS };

typedef struct { const char *what, *text; int cnf, roots, vars; } job;

/* The child exits with the return value of the loader. */
static void run(void *arg) {
    job *j = arg;
    int auxids[] = {10, 11}, n = 0;
    char *names[] = {"f"};
    DdNode **roots = NULL;
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    if (j->cnf)
        _exit(Dddmp_cuddBddArrayLoadCnf(dd, j->roots, names, j->vars, NULL, auxids, NULL, 1, "cd169.txt",
                                        NULL, &roots, &n));
    _exit(Dddmp_cuddBddArrayLoad(dd, j->roots, names, j->vars, NULL, auxids, NULL, DDDMP_MODE_TEXT,
                                 "cd169.txt", NULL, &roots));
}

int main(void) {
    static job jobs[] = {
        {"control BDD", BDD ".ids 1\n.permids 1\n.nroots 1\n.rootids 2\n" NODES, 0, LIST, IDS},
        {"control CNF", CNF "c .ids 1\nc .cnfids 1\nc .nroots 1\nc .rootids 1\n" CLAUSES, 1, LIST, IDS},
        {".permids 5", BDD ".ids 1\n.permids 5\n.nroots 1\n.rootids 2\n" NODES, 0, LIST, IDS},
        {".ids -9000000", BDD ".ids -9000000\n.permids 1\n.nroots 1\n.rootids 2\n" NODES, 0, LIST, IDS},
        {"no .ids, .permids", BDD ".nroots 1\n.rootids 2\n" NODES, 0, LIST, IDS},
        {".auxids -9000000", BDD ".ids 1\n.permids 1\n.auxids -9000000\n.nroots 1\n.rootids 2\n" NODES, 0, LIST, AUXIDS},
        {"no .rootids", BDD ".ids 1\n.permids 1\n.nroots 1\n" NODES, 0, LIST, IDS},
        {".rootids 0", BDD ".ids 1\n.permids 1\n.nroots 1\n.rootids 0\n" NODES, 0, LIST, IDS},
        {"valid file without .rootnames, load by root name", BDD ".ids 1\n.permids 1\n.nroots 1\n.rootids 2\n" NODES, 0, NAMES, IDS},
        {"CNF, no .cnfids", CNF "c .ids 1\nc .nroots 1\nc .rootids 1\n" CLAUSES, 1, LIST, IDS},
        {"CNF, .ids -9000000", CNF "c .ids -9000000\nc .cnfids 1\nc .nroots 1\nc .rootids 1\n" CLAUSES, 1, LIST, IDS},
        {"CNF, no .rootids", CNF "c .ids 1\nc .cnfids 1\nc .nroots 1\n" CLAUSES, 1, LIST, IDS},
        {"CNF, .rootids -9000000", CNF "c .ids 1\nc .cnfids 1\nc .nroots 1\nc .rootids -9000000\n" CLAUSES, 1, LIST, IDS},
    };
    int n = sizeof jobs / sizeof *jobs, ok = 0, crashed = 0;
    for (int i = 0; i < n; i++) {
        FILE *f = fopen("cd169.txt", "w");
        fputs(jobs[i].text, f);
        fclose(f);
        cd_outcome o = repro_child(run, &jobs[i], 15);
        printf("%s: %s\n", jobs[i].what, cd_describe(o));
        if (i < 2) ok += o.exited && o.code == 1;
        else crashed += o.sig == SIGSEGV;
    }
    cd_result("CD-169", ok == 2 && crashed == n - 2,
              "%d of %d files with a missing or wrong header list crash the BDD or CNF load", crashed, n - 2);
    return 0;
}
