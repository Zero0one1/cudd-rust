/* CD-108: Dddmp_cuddBddStoreCnf of a constant writes ".rootids -1" and "p cnf -1 0" (varMax
** keeps its initial -1, no clause), the same file for the constants 1 and 0 (0 needs an empty
** clause); loading that file allocates 2*nVarsCnf+1 = -1 ints, i.e. 2^64-4 bytes, and the
** out-of-memory handler exits the process.
** C location: src_c/dddmp/dddmpStoreCnf.c:626 (varMax = -1), :788 (constants skipped),
**             :667-673 (.rootids -1), src_c/dddmp/dddmpLoadCnf.c:802 (ALLOC(int, 2*nVarsCnf+1)).
** Expected: a valid DIMACS file for each constant (e.g. "p cnf 0 0" / "p cnf 0 1" with "0"),
** loading back to the constant.
*/
//@ build: plain
//@ expect: CD-108 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

static void load(void *arg) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode **roots = NULL;
    int nr = -1;
    int r = Dddmp_cuddBddLoadCnf(dd, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL, 1, (char *) arg, NULL, &roots, &nr);
    printf("child: load -> %d, %d roots\n", r, nr);
}

static int store(DdManager *dd, DdNode *f, const char *name, char *pline, size_t n) {
    int ids[2] = {0, 1}, cnf[2] = {1, 2}, cl = -1, nv = -1;
    int r = Dddmp_cuddBddStoreCnf(dd, f, DDDMP_CNF_MODE_NODE, 0, NULL, ids, NULL, cnf, 3, -1, -1, (char *) name, NULL, &cl, &nv);
    FILE *fp = fopen(name, "r");
    char line[256];
    pline[0] = 0;
    while (fgets(line, sizeof line, fp))
        if (line[0] == 'p') snprintf(pline, n, "%s", line);
    fclose(fp);
    printf("%s: store -> %d, %d clauses, header line: %s", name, r, cl, pline);
    return r;
}

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    char p1[256], p0[256];
    store(dd, Cudd_ReadOne(dd), "one.cnf", p1, sizeof p1);
    store(dd, Cudd_Not(Cudd_ReadOne(dd)), "zero.cnf", p0, sizeof p0);
    cd_outcome o = repro_child(load, "one.cnf", 20);
    printf("loading one.cnf: child %s (expected: exit 0 with the constant 1)\n", cd_describe(o));
    int bad_header = strstr(p1, "-1") != NULL && strcmp(p1, p0) == 0;
    cd_result("CD-108", bad_header && !(o.exited && o.code == 0),
              "constants stored as 'p cnf -1 0' (1 and 0 identical); loading the file exits");
    return 0;
}
