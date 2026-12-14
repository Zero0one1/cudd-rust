/* CD-157: Dddmp_cuddBddDisplayBinary returns 0 on every error without closing its files: when the
** output file cannot be opened the input file stays open, and every later error (EOF, a bad node
** code, a missing ".end") leaves both open. Each failed call leaks a FILE (descriptor and buffer),
** and the text already written to the output is never flushed while the process runs. (If the
** header has no ".nnodes" line, the node loop also reads the uninitialised `nnodes`.)
** C location: src_c/dddmp/dddmpDbg.c:93-96 (fopen of fileOut fails, fp not closed),
** :108-148 (seven `return (0)` without fclose).
** Trigger: (a) 20 calls with an output path in a missing directory; (b) 20 calls on a header-only
** file (".nnodes 0", ".rootids 1", no ".end").
** Expected: each call returns 0 and the number of open descriptors does not change.
*/
//@ build: plain
//@ expect: CD-157 REPRODUCED
#include "repro.h"
#include <dirent.h>
#include "cudd.h"
#include "dddmp.h"

static int open_fds(void) {
    int n = 0;
    DIR *d = opendir("/proc/self/fd");
    struct dirent *e;
    if (d == NULL) return -1;
    while ((e = readdir(d)) != NULL) if (e->d_name[0] != '.') n++;
    closedir(d);
    return n - 1; /* the DIR's own descriptor */
}

int main(void) {
    FILE *f = fopen("cd157_hdr.bdd", "w");
    fprintf(f, ".ver DDDMP-2.0\n.mode B\n.varinfo 0\n.nnodes 0\n.nvars 1\n.nsuppvars 0\n.nroots 1\n.rootids 1\n");
    fclose(f);
    int r1 = 1, r2 = 1;
    int before = open_fds();
    for (int i = 0; i < 20; i++) r1 &= !Dddmp_cuddBddDisplayBinary("cd157_hdr.bdd", "no_such_dir/out.txt");
    int mid = open_fds();
    for (int i = 0; i < 20; i++) r2 &= !Dddmp_cuddBddDisplayBinary("cd157_hdr.bdd", "cd157_out.txt");
    int after = open_fds();
    printf("open descriptors: %d before; %d after 20 calls with a bad output path (all returned 0: %d); "
           "%d after 20 calls on a header-only file (all returned 0: %d)\n", before, mid, r1, after, r2);
    printf("expected: %d each time\n", before);
    cd_result("CD-157", mid > before && after > mid,
              "failed Dddmp_cuddBddDisplayBinary calls leak their FILEs: +%d descriptors (bad output path), "
              "+%d (missing .end)", mid - before, after - mid);
    return 0;
}
