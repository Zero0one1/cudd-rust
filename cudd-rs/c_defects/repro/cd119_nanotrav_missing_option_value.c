/* CD-119: nanotrav's option parser reads the value of an option from argv[++i] without checking
** i < argc. A value-taking option given last reads argv[argc] (NULL): atoi(NULL) for "-p",
** util_strsav(NULL) for "-clip <q> <file>" / "-dctest <file>" / "-second <file>", and a NULL
** option->file1 reaches open_file(NULL) -> strcmp(NULL, "-") when only the second file is given.
** C location: src_c/nanotrav/main.c:629-1022 (ntrReadOptions, e.g. :755-759 for -clip, :996-998 for -p),
**             src_c/nanotrav/main.c:1158 (open_file: strcmp(filename, "-")).
** Uses the reference nanotrav binary ($NANOTRAV, default /utils/trans_proj/.temp/cbuild/nanotrav/nanotrav).
** Expected: the usage message and exit(-1), as for an unknown option (main.c:1024-1031).
*/
//@ build: plain
//@ expect: CD-119 REPRODUCED
#include "repro.h"

int main(void) {
    const char *nt = getenv("NANOTRAV") ? getenv("NANOTRAV") : "/utils/trans_proj/.temp/cbuild/nanotrav/nanotrav";
    FILE *fp = fopen("c.blif", "w");
    fputs(".model c\n.inputs a b\n.outputs f\n.names a b f\n11 1\n.end\n", fp);
    fclose(fp);
    const char *cases[] = {"c.blif -p", "c.blif -clip 0.5", "c.blif -dctest", "-clip 0.5 c.blif"};
    int crashes = 0;
    for (int k = 0; k < 4; k++) {
        char cmd[1024];
        snprintf(cmd, sizeof cmd, "%s %s > out%d.txt 2>&1", nt, cases[k], k);
        int st = system(cmd);
        int sig = WIFSIGNALED(st) ? WTERMSIG(st) : (WIFEXITED(st) && WEXITSTATUS(st) > 128 ? WEXITSTATUS(st) - 128 : 0);
        printf("nanotrav %-18s -> %s\n", cases[k], sig ? strsignal(sig) : "no signal");
        if (sig == SIGSEGV) crashes++;
    }
    printf("expected: usage message and exit status 255 for every case\n");
    cd_result("CD-119", crashes == 4, "%d of 4 incomplete command lines crash nanotrav", crashes);
    return 0;
}
