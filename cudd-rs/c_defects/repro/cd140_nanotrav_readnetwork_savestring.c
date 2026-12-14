/* CD-140 (round 2 candidate, REFUTED for the use-after-free part): the claim was that
** Bnet_ReadNetwork reads the freed `savestring` after .inputs / .outputs / .exdc, at the test
** "if ((!savestring) || savestring[0] != '.')" (bnet.c:405). util.h's FREE is
** "#define FREE(obj) (free(obj), (obj) = 0)" (src_c/util/util.h:172), so savestring is NULL after
** every FREE and the test reads nothing. This probe runs the ASan build of nanotrav on a network
** with .exdc, repeated .inputs/.outputs and a .wire_load_slope, and expects no ASan report.
** The other half of the claim (bnet.c:205-206, :219-220, :280-281, :321-322: memset of a fresh
** ALLOC before its NULL check) is real but needs a malloc failure (SOURCE-ONLY).
*/
//@ build: plain
//@ expect: CD-140 REFUTED
#include "repro.h"

int main(void) {
    const char *prefix = getenv("CUDD_SAN_PREFIX") ? getenv("CUDD_SAN_PREFIX") : "/utils/trans_proj/.temp/cinstall-san";
    const char *bin = getenv("NANOTRAV_SAN_BIN") ? getenv("NANOTRAV_SAN_BIN")
                                                  : "/utils/trans_proj/.temp/cbuild-san/nanotrav/.libs/nanotrav";
    FILE *fp = fopen("exdc.blif", "w");
    fputs(".model m\n.inputs a\n.inputs b\n.outputs f\n.outputs g\n.wire_load_slope 0.5\n"
          ".names a b f\n11 1\n.names a b g\n1- 1\n"
          ".exdc\n.inputs a b\n.outputs f g\n.end\n", fp);
    fclose(fp);
    char cmd[2048];
    snprintf(cmd, sizeof cmd,
             "env -u LD_PRELOAD ASAN_OPTIONS=detect_leaks=0 LD_LIBRARY_PATH=%s/lib timeout 60 %s -p 2 exdc.blif > asan.txt 2>&1",
             prefix, bin);
    int st = system(cmd);
    fp = fopen("asan.txt", "r");
    char line[1024];
    int asan = 0, parsed = 0;
    while (fp && fgets(line, sizeof line, fp)) {
        if (strstr(line, "AddressSanitizer")) asan = 1;
        if (strstr(line, "f: ") || strstr(line, "g: ") || strstr(line, "BDD")) parsed = 1;
    }
    if (fp) fclose(fp);
    printf("ASan nanotrav on a BLIF with .exdc/.inputs/.outputs/.wire_load_slope: status %d, ASan report %s\n",
           WIFEXITED(st) ? WEXITSTATUS(st) : -1, asan ? "yes" : "no");
    if (!asan && WIFEXITED(st) && WEXITSTATUS(st) == 0)
        printf("CD-140 REFUTED: no read of a freed savestring (FREE sets the pointer to NULL)\n");
    else
        printf("CD-140 REPRODUCED or inconclusive: see asan.txt\n");
    (void) parsed;
    return 0;
}
