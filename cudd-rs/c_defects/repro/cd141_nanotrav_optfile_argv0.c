/* CD-141: nanotrav "-f <options file>" builds a new argv in ntrReadOptionsFile but fills slots from
** index 1 on and never sets slot[0]; ntrReadOptions then echoes the command line with
** printf(" %s", argv[i]) for i = 0, passing an uninitialised pointer to %s (glibc prints "(null)"
** only when the fresh malloc block happens to be zero).
** C location: src_c/nanotrav/main.c:1066-1067 (ALLOC slot, index = 1), :1012-1014 (echo of argv[0]).
** Trigger: nanotrav -f opts.txt, where opts.txt holds "-p 1 cnt_2.blif".
** Expected: the echo shows the program name (or the options only), no uninitialised read.
** Observed with valgrind (memcheck) on the real binary: "Conditional jump or move depends on
** uninitialised value(s)" in ntrReadOptions (main.c:1014). Needs valgrind.
*/
//@ build: plain
//@ timeout: 180
//@ expect: CD-141 REPRODUCED
#include "repro.h"

int main(void) {
    const char *prefix = getenv("CUDD_PREFIX") ? getenv("CUDD_PREFIX") : "/utils/trans_proj/.temp/cinstall";
    const char *bin = getenv("NANOTRAV_BIN") ? getenv("NANOTRAV_BIN") : "/utils/trans_proj/.temp/cbuild/nanotrav/.libs/nanotrav";
    FILE *fp = fopen("cnt_2.blif", "w");
    fputs(".model cnt_2\n.inputs i0\n.outputs o0 o1\n.latch n0 s0 0\n.latch n1 s1 0\n"
          ".names s0 s1 i0 n0\n000 1\n001 1\n010 1\n011 1\n.names s0 o0\n1 1\n"
          ".names s0 s1 i0 n1\n100 1\n101 1\n010 1\n011 1\n.names s1 o1\n1 1\n.end\n", fp);
    fclose(fp);
    fp = fopen("opts.txt", "w"); fputs("-p 1 cnt_2.blif\n", fp); fclose(fp);
    char cmd[2048];
    snprintf(cmd, sizeof cmd, "LD_LIBRARY_PATH=%s/lib timeout 120 valgrind %s -f opts.txt > vg.txt 2>&1", prefix, bin);
    int st = system(cmd);
    fp = fopen("vg.txt", "r");
    char line[1024], prev[1024] = "";
    int hit = 0;
    while (fp && fgets(line, sizeof line, fp)) {
        if (line[0] == '#' && line[1] == ' ' && strstr(line, "cnt_2.blif")) printf("echo: %s", line);
        if (strstr(line, "ntrReadOptions (main.c:") && strstr(prev, "uninitialised")) {
            hit = 1;
            printf("valgrind: %s          %s", strstr(prev, "Conditional") ? strstr(prev, "Conditional") : prev,
                   strstr(line, "ntrReadOptions"));
        }
        if (strstr(line, "uninitialised")) strcpy(prev, line);
    }
    if (fp) fclose(fp);
    printf("nanotrav -f opts.txt under valgrind: status %d\n", WIFEXITED(st) ? WEXITSTATUS(st) : -1);
    cd_result("CD-141", hit, "argv[0] of the options-file argv is never set and is printed");
    return 0;
}
