/* CD-161 (DUPLICATE of CD-119, missed site): `nanotrav -f` without a file name passes argv[2] ==
** argv[argc] == NULL to ntrReadOptionsFile, which calls fopen(NULL, "r") and then
** fprintf(stderr, "... %s\n", NULL): both are undefined behaviour; glibc happens to fail the open
** (EFAULT) and print "(null)", then the program exits with status 255.
** C location: src_c/nanotrav/main.c:625-626 (argv[2] read without checking argc),
** :1062-1063 (fopen(name) and the %s of name).
** Trigger: the cbuild nanotrav with the single argument "-f".
** Expected: the usage message (as for any other missing option value once CD-119 is fixed).
*/
//@ build: plain
//@ timeout: 30
//@ expect: CD-161 REPRODUCED
#include "repro.h"
#include <fcntl.h>

int main(void) {
    const char *cb = getenv("CUDD_CBUILD");
    char exe[4096];
    snprintf(exe, sizeof exe, "%s/nanotrav/nanotrav", cb ? cb : "/utils/trans_proj/.temp/cbuild");
    if (access(exe, X_OK) != 0) { printf("    missing %s\n", exe); return 0; }
    fflush(stdout);
    pid_t pid = fork();
    if (pid == 0) {
        int o = open("out.txt", O_WRONLY | O_CREAT | O_TRUNC, 0644);
        dup2(o, 1); dup2(o, 2);
        alarm(20);
        execl(exe, exe, "-f", (char *) NULL);
        _exit(127);
    }
    int st; waitpid(pid, &st, 0);
    char buf[4096] = {0};
    FILE *f = fopen("out.txt", "r");
    size_t n = f ? fread(buf, 1, sizeof buf - 1, f) : 0;
    buf[n] = 0;
    if (f) fclose(f);
    printf("    nanotrav -f: %s    exit status %d\n", buf, WIFEXITED(st) ? WEXITSTATUS(st) : -1);
    cd_result("CD-161", strstr(buf, "can not find cmd file (null)") != NULL,
              "nanotrav -f passes argv[argc] (NULL) to fopen and to printf %%s");
    return 0;
}
