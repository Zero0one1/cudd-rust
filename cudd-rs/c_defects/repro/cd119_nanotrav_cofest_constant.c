/* CD-119: nanotrav dereferences NULL in several places where a package call or an input can be
** NULL; this reproducer triggers one of them: "-cofest -dumpfile" on a network whose output is a
** constant. ntrTestCofEstAux leaves errorVar == NULL (the support is empty, the loop never runs)
** and then calls Cudd_Cofactor(dd, f, errorVar) for the dump.
** Other sites of the same kind (source review, PROGRESS G2-reorder/nanotrav): a NULL BDD in an
** output, a NULL Ntr_buildTR result, unchecked package results in ntrShort.c / ntrMflow.c.
** C location: src_c/nanotrav/ntrBddTest.c:1566 (errorVar = NULL), :1610 (Cudd_Cofactor(dd, f, errorVar)).
** Uses the reference nanotrav binary ($NANOTRAV, default /utils/trans_proj/.temp/cbuild/nanotrav/nanotrav).
** Expected: the estimate report and a dump (or an error message), exit status 0 or 1.
*/
//@ build: plain
//@ expect: CD-119 REPRODUCED
#include "repro.h"

int main(void) {
    const char *nt = getenv("NANOTRAV") ? getenv("NANOTRAV") : "/utils/trans_proj/.temp/cbuild/nanotrav/nanotrav";
    FILE *fp = fopen("const.blif", "w");
    fputs(".model c\n.inputs a b\n.outputs f\n.names f\n1\n.end\n", fp);
    fclose(fp);
    char cmd[1024];
    snprintf(cmd, sizeof cmd, "%s -p 2 -cofest -dumpfile dump.txt const.blif > nt.txt 2>&1", nt);
    int st = system(cmd);
    int sig = WIFSIGNALED(st) ? WTERMSIG(st) : (WIFEXITED(st) && WEXITSTATUS(st) > 128 ? WEXITSTATUS(st) - 128 : 0);
    printf("nanotrav -cofest -dumpfile on a constant output: %s (status %d)\n",
           sig ? strsignal(sig) : "no signal", WIFEXITED(st) ? WEXITSTATUS(st) : -1);
    cd_result("CD-119", sig == SIGSEGV, "nanotrav dereferences a NULL variable in the cofactor-estimate dump");
    return 0;
}
