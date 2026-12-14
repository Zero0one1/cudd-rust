/* CD-142: defects of the test program testcudd (src_c/cudd/testcudd.c), three sub-items:
**  (a) "-d -" makes the dump file stdout (open_file returns stdout for "-"); after the matrix loop
**      testcudd.c:609-611 does fclose(dfp), i.e. fclose(stdout), and keeps printing: everything
**      after it (the Walsh phase, statistics, about 70 lines for r7x8.1.mat) is lost.
**  (b) when Cudd_addRead fails before setting m and n (empty matrix file), testcudd.c:291 prints
**      ":name: %s: %d rows %d columns" with the uninitialised m and n (valgrind).
**  (c) testHamming calls Cudd_bddPickOneMinterm(dd, Cudd_Not(f), ...) and Cudd_Ref's the result
**      without a NULL check (testcudd.c:1007-1008); for a matrix with a full pattern f is the
**      constant 1, PickOneMinterm(0) returns NULL and Cudd_Ref(NULL) segfaults.
** A fourth reported item, testXor reading dd->vars[nvars/2] with 0 variables (testcudd.c:926), reads
** inside the vars array (maxSize >= 10) and has no visible effect (f is constant); not reproduced.
** Uses the real testcudd binary ($TESTCUDD_BIN, default cbuild/cudd/.libs/testcudd) with
** $CUDD_PREFIX/lib, and r7x8.1.mat from the C sources ($CUDD_SRC). (b) needs valgrind.
*/
//@ build: plain
//@ timeout: 240
//@ expect: CD-142a REPRODUCED
//@ expect: CD-142b REPRODUCED
//@ expect: CD-142c REPRODUCED
#include "repro.h"

static int count_lines(const char *file, const char *needle, int *total) {
    FILE *fp = fopen(file, "r");
    char line[2048];
    int hits = 0, n = 0;
    while (fp && fgets(line, sizeof line, fp)) { n++; if (needle && strstr(line, needle)) hits++; }
    if (fp) fclose(fp);
    if (total) *total = n;
    return hits;
}

int main(void) {
    const char *prefix = getenv("CUDD_PREFIX") ? getenv("CUDD_PREFIX") : "/utils/trans_proj/.temp/cinstall";
    const char *bin = getenv("TESTCUDD_BIN") ? getenv("TESTCUDD_BIN") : "/utils/trans_proj/.temp/cbuild/cudd/.libs/testcudd";
    const char *src = getenv("CUDD_SRC") ? getenv("CUDD_SRC") : "/utils/trans_proj/cudd/src_c";
    char cmd[4096];
    int st, n1, n2;

    /* (a) */
    snprintf(cmd, sizeof cmd, "LD_LIBRARY_PATH=%s/lib timeout 60 %s -p 1 %s/cudd/r7x8.1.mat > plain.txt 2>/dev/null", prefix, bin, src);
    st = system(cmd);
    snprintf(cmd, sizeof cmd, "LD_LIBRARY_PATH=%s/lib timeout 60 %s -p 1 -d - %s/cudd/r7x8.1.mat > dash.txt 2>/dev/null", prefix, bin, src);
    st = system(cmd);
    int w1 = count_lines("plain.txt", "Context switch", &n1);
    int w2 = count_lines("dash.txt", "Context switch", &n2);
    printf("(a) without -d: %d lines, final statistics %s; with -d -: %d lines (dumps included), final statistics %s\n",
           n1, w1 ? "present" : "missing", n2, w2 ? "present" : "missing");
    cd_result("CD-142a", w1 && !w2, "fclose(stdout) after the matrix loop drops the rest of the output");

    /* (b) */
    FILE *fp = fopen("empty.mat", "w"); fclose(fp);
    snprintf(cmd, sizeof cmd, "LD_LIBRARY_PATH=%s/lib timeout 60 valgrind %s -p 1 empty.mat > vg.txt 2>&1", prefix, bin);
    st = system(cmd);
    int u = count_lines("vg.txt", "main (testcudd.c:291)", NULL);
    int un = count_lines("vg.txt", "uninitialised", NULL);
    printf("(b) empty matrix under valgrind: %d uninitialised-value reports, %d of them at main (testcudd.c:291)\n", un, u);
    cd_result("CD-142b", u > 0 && un > 0, "m and n printed uninitialised after a failed Cudd_addRead");

    /* (c) */
    fp = fopen("full.mat", "w"); fputs("2 2\n0 0 1\n0 1 1\n1 0 1\n1 1 1\n", fp); fclose(fp);
    snprintf(cmd, sizeof cmd, "LD_LIBRARY_PATH=%s/lib timeout 60 %s -p 1 full.mat > full.txt 2>&1", prefix, bin);
    st = system(cmd);
    int sig = WIFSIGNALED(st) ? WTERMSIG(st) : (WIFEXITED(st) && WEXITSTATUS(st) > 128 ? WEXITSTATUS(st) - 128 : 0);
    printf("(c) 2x2 matrix with all entries non-zero: %s\n", sig ? strsignal(sig) : "no signal");
    cd_result("CD-142c", sig == SIGSEGV, "testHamming does Cudd_Ref(NULL) when the pattern is the constant 1");
    return 0;
}
