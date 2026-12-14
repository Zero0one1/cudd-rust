/* CD-139: nanotrav Bnet_bddDump writes past its outputs/onames arrays when a latch's next-state
** signal is also a primary output. Bnet_ReadNetwork counts such a signal once in
** network->noutputs (bnet.c:430-448 skips latch inputs already listed as outputs), but
** Bnet_bddDump allocates noutputs entries and stores nlatches + npos of them.
** C location: src_c/nanotrav/bnet.c:856-860 (ALLOC noutputs), :864-877 (stores nlatches + npos).
** Trigger: ".outputs n0" plus ".latch n0 s0 0", then nanotrav -dumpfile d.out (any dump format).
** Expected: one output dumped once (or both names), no out-of-bounds write.
** Observed with the ASan+UBSan build of nanotrav (.temp/cbuild-san): heap-buffer-overflow WRITE
** at bnet.c:872. $NANOTRAV_SAN_BIN overrides the binary, $CUDD_SAN_PREFIX/lib holds libcudd.so.
*/
//@ build: plain
//@ expect: CD-139 REPRODUCED
#include "repro.h"

int main(void) {
    const char *prefix = getenv("CUDD_SAN_PREFIX") ? getenv("CUDD_SAN_PREFIX") : "/utils/trans_proj/.temp/cinstall-san";
    const char *bin = getenv("NANOTRAV_SAN_BIN") ? getenv("NANOTRAV_SAN_BIN")
                                                  : "/utils/trans_proj/.temp/cbuild-san/nanotrav/.libs/nanotrav";
    FILE *fp = fopen("po.blif", "w");
    fputs(".model po\n.inputs a\n.outputs n0\n.latch n0 s0 0\n.names a s0 n0\n11 1\n.end\n", fp);
    fclose(fp);
    char cmd[2048];
    snprintf(cmd, sizeof cmd,
             "env -u LD_PRELOAD ASAN_OPTIONS=detect_leaks=0 LD_LIBRARY_PATH=%s/lib timeout 60 %s -p 1 -dumpfile d.out po.blif > asan.txt 2>&1",
             prefix, bin);
    int st = system(cmd);
    fp = fopen("asan.txt", "r");
    char line[1024];
    int overflow = 0, site = 0;
    while (fp && fgets(line, sizeof line, fp)) {
        if (strstr(line, "AddressSanitizer: heap-buffer-overflow")) { overflow = 1; printf("%s", strstr(line, "AddressSanitizer")); }
        if (strstr(line, "#0") && strstr(line, "Bnet_bddDump") && strstr(line, "bnet.c:")) { site = 1; printf("  at %s", strstr(line, "Bnet_bddDump")); }
    }
    if (fp) fclose(fp);
    printf("nanotrav (ASan) -dumpfile with a latch input that is a PO: status %d\n", WIFEXITED(st) ? WEXITSTATUS(st) : -1);
    cd_result("CD-139", overflow && site, "Bnet_bddDump writes nlatches + npos entries into an array of noutputs");
    return 0;
}
