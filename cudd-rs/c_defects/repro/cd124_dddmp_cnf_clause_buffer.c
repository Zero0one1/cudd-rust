/* CD-124 (sub-item b): the CNF loader copies each clause into a buffer of 2 * nVarsCnf + 1 ints
** taken from the "p cnf" header, without bounding the number of literals of a clause; a clause that
** repeats literals (legal DIMACS) is written past the buffer. Dddmp_Assert is compiled out in the
** reference build (no DDDMP_DEBUG), so the range check of each literal does not stop it either.
** C location: src_c/dddmp/dddmpLoadCnf.c:802 (clause = DDDMP_ALLOC(int, 2*Hdr->nVarsCnf+1)),
**             :832 (clause[j++] = var, no bound).
** Trigger: "p cnf 1 1" followed by the clause "1 1 1 1 1 0" (6 entries > 3).
** Expected: the clause is read (duplicate literals are harmless) or the file is rejected.
*/
//@ build: san
//@ expect: CD-124 ran
//@ expect: AddressSanitizer: heap-buffer-overflow
//@ expect: dddmpLoadCnf\.c:83[0-9]
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

int main(void) {
    FILE *fp = fopen("dup.cnf", "w");
    fprintf(fp, "c .ver DDDMP-2.0\nc .nnodes 1\nc .nvars 1\nc .nsuppvars 1\nc .ids 0\nc .permids 0\n"
                "c .cnfids 1\nc .nroots 1\nc .rootids 1\nc .nAddedCnfVar 0\np cnf 1 1\n1 1 1 1 1 0\n");
    fclose(fp);
    DdManager *dd = Cudd_Init(1, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode **roots = NULL;
    int nr = 0;
    printf("CD-124 ran: Dddmp_cuddBddLoadCnf of a clause with 5 copies of literal 1 (p cnf 1 1)\n");
    fflush(stdout);
    int r = Dddmp_cuddBddLoadCnf(dd, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL, 1, "dup.cnf", NULL, &roots, &nr);
    printf("load -> %d, %d roots\n", r, nr);
    return 0;
}
