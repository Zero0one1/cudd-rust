/* CD-156: the failure path of DddmpCnfClauses2Bdd (reached from Dddmp_cuddBddArrayLoadCnf and
** Dddmp_cuddBddLoadCnf) ends with DDDMP_FREE(rootsPtrPtr). rootsPtrPtr is the caller's
** `DdNode ***` out-parameter, i.e. the address of the caller's own `DdNode **` variable (usually on
** the stack), so a failed load frees memory that was never allocated: glibc aborts with
** "free(): invalid pointer". It meant DDDMP_FREE(rootsPtr). The same path also leaks the clause
** BDDs rel[i] and the three cubes.
** C location: src_c/dddmp/dddmpLoadCnf.c:977-979 (the only `goto failure`: rootsPtr allocation),
** :1066-1072 (failure label: DDDMP_FREE(rootsPtrPtr)).
** Trigger: a CNF file written by Dddmp_cuddBddStoreCnf whose ".nroots" is changed to 2^30 and whose
** ".rootids" line is dropped (nothing checks either), loaded in mode 1 with a non-exiting
** out-of-memory handler (Cudd_OutOfMemSilent) and a 1 GB address-space limit, so that the
** allocation of the 2^30 root pointers fails.
** Expected: the load returns DDDMP_FAILURE.
** Control: the unmodified file loads.
*/
//@ build: plain
//@ expect: CD-156 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

static int load(const char *file, int limit) {
    DdManager *d2 = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode **roots = NULL;
    int n = 0;
    Cudd_InstallOutOfMemoryHandler(Cudd_OutOfMemSilent);
    if (limit) cd_limit_memory((size_t) 1 << 30);
    int r = Dddmp_cuddBddArrayLoadCnf(d2, DDDMP_ROOT_MATCHLIST, NULL, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL, 1,
                                      (char *) file, NULL, &roots, &n);
    printf("  load %s: returned %d, %d roots\n", file, r, r ? n : 0);
    fflush(stdout);
    return r;
}
static void good(void *a) { (void) a; _exit(load("cd156.cnf", 0) == DDDMP_SUCCESS ? 0 : 5); }
static void bad(void *a) { (void) a; _exit(load("cd156_bad.cnf", 1) == DDDMP_FAILURE ? 0 : 5); }

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *f = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1));
    Cudd_Ref(f);
    int clauses = 0, newvars = 0;
    if (!Dddmp_cuddBddStoreCnf(dd, f, DDDMP_CNF_MODE_NODE, 0, NULL, NULL, NULL, NULL, -1, -1, -1,
                               "cd156.cnf", NULL, &clauses, &newvars)) {
        printf("store failed\n");
        return 1;
    }
    /* copy the file, changing .nroots and dropping .rootids */
    FILE *in = fopen("cd156.cnf", "r"), *out = fopen("cd156_bad.cnf", "w");
    char line[4096];
    while (fgets(line, sizeof line, in)) {
        if (strncmp(line, "c .nroots", 9) == 0 || strncmp(line, ".nroots", 7) == 0) {
            fprintf(out, "%s 1073741824\n", line[0] == 'c' ? "c .nroots" : ".nroots");
        } else if (strstr(line, ".rootids") == NULL) {
            fputs(line, out);
        }
    }
    fclose(in);
    fclose(out);
    system("grep -n 'nroots\\|rootids' cd156.cnf cd156_bad.cnf");
    fflush(stdout);
    cd_outcome c = repro_child(good, NULL, 30);
    printf("control (stored file): %s\n", cd_describe(c));
    cd_outcome o = repro_child(bad, NULL, 30);
    printf("failing load (.nroots 2^30): %s\n", cd_describe(o));
    cd_result("CD-156", c.exited && c.code == 0 && o.sig != 0,
              "a failed CNF load frees the caller's root-array variable: %s", cd_describe(o));
    return 0;
}
