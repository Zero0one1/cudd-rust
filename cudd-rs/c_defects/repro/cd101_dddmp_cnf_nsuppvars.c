/* CD-101: Dddmp_cuddBddArrayStoreCnf counts .nsuppvars once per root and support variable
** (nVarInSupport++ inside the per-root loop) instead of over the union of the supports,
** so the header announces more support variables than it lists in .ids/.permids/.auxids/.cnfids.
** A loader then reads nsuppvars entries from shorter lists.
** C location: src_c/dddmp/dddmpStoreCnf.c:370-386 (support loop), :512 (.nsuppvars), :535-541 (.ids).
** Trigger: store the roots x0 and x0 & x1 (shared variable x0).
** Expected: ".nsuppvars 2" and two ids.
*/
//@ build: plain
//@ expect: CD-101 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

int main(void) {
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *roots[2] = {Cudd_bddIthVar(dd, 0), Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1))};
    Cudd_Ref(roots[1]);
    int clauses = 0, newvars = 0;
    if (!Dddmp_cuddBddArrayStoreCnf(dd, roots, 2, DDDMP_CNF_MODE_NODE, 0, NULL, NULL, NULL, NULL, 1, -1, -1,
                                    "r.cnf", NULL, &clauses, &newvars)) {
        printf("store failed\n");
        return 1;
    }
    FILE *fp = fopen("r.cnf", "r");
    char line[512];
    int nsupp = -1, nids = -1;
    while (fgets(line, sizeof line, fp)) {
        if (strncmp(line, "c .nsuppvars", 12) == 0) { sscanf(line + 12, "%d", &nsupp); fputs(line, stdout); }
        if (strncmp(line, "c .ids", 6) == 0) {
            fputs(line, stdout);
            nids = 0;
            for (char *t = strtok(line + 6, " \n"); t; t = strtok(NULL, " \n")) nids++;
        }
    }
    fclose(fp);
    printf(".nsuppvars = %d, entries in .ids = %d (expected 2 and 2)\n", nsupp, nids);
    cd_result("CD-101", nsupp > nids, ".nsuppvars larger than the support lists");
    return 0;
}
