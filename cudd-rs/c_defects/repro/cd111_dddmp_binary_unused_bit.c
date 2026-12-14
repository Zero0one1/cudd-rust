/* CD-111: the binary store leaves the Unused bit of struct binary_dd_code uninitialised for
** non-terminal nodes (only the terminal path sets code.Unused = 0), and DddmpWriteCode puts it in
** bit 7 of the written byte: the file content depends on stack garbage (valgrind: uninitialised
** value used in WriteByteBinary / written by write(2)).
** C location: src_c/dddmp/dddmpStoreBdd.c:1008 (struct binary_dd_code code;), :1019 (only the
**             terminal case sets Unused), src_c/dddmp/dddmpBinary.c:105 (c = (code.Unused<<7)|...).
** Expected: every byte written is a defined value (Unused = 0).
** The reproducer re-runs itself under valgrind (memcheck) to observe the uninitialised use.
*/
//@ build: plain
//@ skip: not observable with the reference build (valgrind reports no uninitialised use; the -O2 code yields Unused = 0 in practice)
//@ timeout: 180
//@ expect: CD-111 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

int main(int argc, char **argv) {
    if (argc > 1) {
        DdManager *dd = Cudd_Init(3, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
        DdNode *f = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 0), Cudd_bddOr(dd, Cudd_bddIthVar(dd, 1), Cudd_bddIthVar(dd, 2)));
        Cudd_Ref(f);
        int r = Dddmp_cuddBddStore(dd, "f", f, NULL, NULL, DDDMP_MODE_BINARY, DDDMP_VARIDS, "f.bdd", NULL);
        printf("binary store -> %d\n", r);
        return 0;
    }
    char cmd[4096];
    snprintf(cmd, sizeof cmd, "valgrind --error-exitcode=99 %s child > vg.txt 2>&1; echo $? > vg.status", argv[0]);
    if (system(cmd) == -1) return 1;
    FILE *fp = fopen("vg.txt", "r");
    char line[512];
    int uninit = 0, in_write = 0;
    while (fp && fgets(line, sizeof line, fp)) {
        if (strstr(line, "uninitialised")) { uninit++; fputs(line, stdout); }
        if (strstr(line, "WriteByteBinary") || strstr(line, "DddmpWriteCode")) { in_write++; if (in_write < 4) fputs(line, stdout); }
    }
    if (fp) fclose(fp);
    if (uninit == 0) printf("valgrind output: see vg.txt (no uninitialised-value report)\n");
    cd_result("CD-111", uninit > 0 && in_write > 0, "uninitialised Unused bit reaches the written byte (%d reports)", uninit);
    return 0;
}
