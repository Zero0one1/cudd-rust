/* CD-137: nanotrav Ntr_getStateCube reads uninitialised memory when the sink file is empty or shorter
** than the number of latches. The read loop stores c[0] into state[i] even when fscanf returns EOF
** (c is uninitialised on an empty file, stale otherwise), breaks at EOF without checking that
** nlatches characters were read, and then echoes and switches on state[i..nlatches-1], which ALLOC
** left uninitialised.
** C location: src_c/nanotrav/ntr.c:1469-1474 (loop), :1486 (echo), :1496 (switch on state[i]).
** Trigger: nanotrav -maxflow -sink <file> on a 2-latch counter with an empty sink file, and on a
** 3-latch counter with the one-character sink file "1".
** Expected: the sink file is rejected (NULL, "Unable to ..."), or every latch gets a defined value.
** Observed with valgrind (memcheck) on the real binary (cbuild/nanotrav/.libs/nanotrav):
** "Conditional jump or move depends on uninitialised value(s)" in Ntr_getStateCube (ntr.c:1486/1496).
** Needs valgrind. $NANOTRAV_BIN overrides the binary, $CUDD_PREFIX/lib holds libcudd.so.
*/
//@ build: plain
//@ timeout: 240
//@ expect: CD-137 REPRODUCED
#include "repro.h"

static const char *CNT2 =
    ".model cnt_2\n.inputs i0\n.outputs o0 o1\n.latch n0 s0 0\n.latch n1 s1 0\n"
    ".names s0 s1 i0 n0\n000 1\n001 1\n010 1\n011 1\n.names s0 o0\n1 1\n"
    ".names s0 s1 i0 n1\n100 1\n101 1\n010 1\n011 1\n.names s1 o1\n1 1\n.end\n";
static const char *CNT3 =
    ".model c3\n.inputs i0\n.outputs o0 o1 o2\n.latch n0 s0 0\n.latch n1 s1 0\n.latch n2 s2 0\n"
    ".names s0 n0\n0 1\n.names s0 s1 n1\n10 1\n01 1\n.names s0 s1 s2 n2\n110 1\n0-1 1\n-01 1\n"
    ".names s0 o0\n1 1\n.names s1 o1\n1 1\n.names s2 o2\n1 1\n.end\n";

static int uninit_in_getstatecube(const char *bin, const char *lib, const char *sink, const char *blif) {
    char cmd[2048];
    snprintf(cmd, sizeof cmd,
             "LD_LIBRARY_PATH=%s timeout 120 valgrind --error-exitcode=0 %s -p 1 -maxflow -sink %s %s > vg_%s.txt 2>&1",
             lib, bin, sink, blif, sink);
    int st = system(cmd);
    snprintf(cmd, sizeof cmd, "vg_%s.txt", sink);
    FILE *fp = fopen(cmd, "r");
    char line[1024], prev[1024] = "";
    int hits = 0, ran = 0;
    while (fp && fgets(line, sizeof line, fp)) {
        if (strstr(line, "ERROR SUMMARY")) ran = 1;
        if (strstr(line, "Sink(s):")) printf("  nanotrav echo: %s", strstr(line, "Sink(s):"));
        if (strstr(line, "Ntr_getStateCube (ntr.c:") && strstr(prev, "uninitialised")) {
            hits++;
            printf("  valgrind: %s", strstr(prev, "Conditional") ? strstr(prev, "Conditional") : prev);
            printf("            %s", strstr(line, "Ntr_getStateCube"));
        }
        if (strstr(line, "uninitialised") || !strstr(line, "by 0x")) strcpy(prev, line);
    }
    if (fp) fclose(fp);
    printf("sink file %-9s on %s: status %d, valgrind ran %d, %d uninitialised uses in Ntr_getStateCube\n",
           sink, blif, WIFEXITED(st) ? WEXITSTATUS(st) : -1, ran, hits);
    return hits;
}

int main(void) {
    const char *prefix = getenv("CUDD_PREFIX") ? getenv("CUDD_PREFIX") : "/utils/trans_proj/.temp/cinstall";
    const char *bin = getenv("NANOTRAV_BIN") ? getenv("NANOTRAV_BIN") : "/utils/trans_proj/.temp/cbuild/nanotrav/.libs/nanotrav";
    char lib[1024];
    snprintf(lib, sizeof lib, "%s/lib", prefix);
    FILE *fp = fopen("cnt_2.blif", "w"); fputs(CNT2, fp); fclose(fp);
    fp = fopen("c3.blif", "w"); fputs(CNT3, fp); fclose(fp);
    fp = fopen("empty.txt", "w"); fclose(fp);
    fp = fopen("short.txt", "w"); fputs("1\n", fp); fclose(fp);
    int a = uninit_in_getstatecube(bin, lib, "empty.txt", "cnt_2.blif");
    int b = uninit_in_getstatecube(bin, lib, "short.txt", "c3.blif");
    cd_result("CD-137", a > 0 && b > 0, "uninitialised sink state used for an empty (%d reports) and a short (%d reports) sink file", a, b);
    return 0;
}
