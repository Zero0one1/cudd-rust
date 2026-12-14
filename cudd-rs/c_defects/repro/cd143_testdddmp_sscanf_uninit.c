/* CD-143: testdddmp's "bc" (BDD create) command reads the variable range with
** sscanf(row, "%d-%d", &vi0, &vi1) without checking the result; on input that does not match
** (e.g. "x"), vi0 and vi1 stay uninitialised (garbage nv: in one run 6.6 million variables, 15 GB, so the probe runs under ulimit -v) and nv = vi1 - vi0 + 1 sizes DDDMP_ALLOC and the
** Cudd_bddIthVar loop.
** C location: src_c/dddmp/testdddmp.c:572-573 (sscanf, nv), :576-579 (ALLOC and loop).
** Trigger: stdin "mi / 4 / bc / 0 / x / 2 / mq / quit".
** Expected: the bad range is rejected.
** Observed with valgrind on the real binary (cbuild/dddmp/.libs/testdddmp): uninitialised values
** used in BddCreate (testdddmp.c:577). Needs valgrind. $TESTDDDMP_BIN overrides the binary.
*/
//@ build: plain
//@ timeout: 120
//@ expect: CD-143 REPRODUCED
#include "repro.h"

int main(void) {
    const char *prefix = getenv("CUDD_PREFIX") ? getenv("CUDD_PREFIX") : "/utils/trans_proj/.temp/cinstall";
    const char *bin = getenv("TESTDDDMP_BIN") ? getenv("TESTDDDMP_BIN") : "/utils/trans_proj/.temp/cbuild/dddmp/.libs/testdddmp";
    FILE *fp = fopen("cmds.txt", "w"); fputs("mi\n4\nbc\n0\nx\n2\nmq\nquit\n", fp); fclose(fp);
    char cmd[2048];
    snprintf(cmd, sizeof cmd, "ulimit -v 6000000; LD_LIBRARY_PATH=%s/lib timeout -k 5 30 valgrind %s < cmds.txt > vg.txt 2>&1", prefix, bin);
    int st = system(cmd);
    fp = fopen("vg.txt", "r");
    char line[2048];
    int hits = 0;
    while (fp && fgets(line, sizeof line, fp))
        if (strstr(line, "BddCreate (testdddmp.c:")) { if (!hits) printf("valgrind: ... %s", strstr(line, "BddCreate")); hits++; }
    if (fp) fclose(fp);
    printf("testdddmp bc with range \"x\": status %d, %d valgrind frames in BddCreate\n", WIFEXITED(st) ? WEXITSTATUS(st) : -1, hits);
    cd_result("CD-143", hits > 0, "vi0/vi1 used uninitialised after an unchecked sscanf");
    return 0;
}
