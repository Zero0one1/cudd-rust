/* CD-160: testdddmp reads every answer, including file names, with
** fgets(localString, DDDMPTEST_MAX_STRING_LENGTH = 80, stdin) (ReadString, testdddmp.c:2281), although
** the file-name buffers are DDDMPTEST_MAX_FILENAME_LENGTH = 256 long. A path of 80 characters or
** more is cut after 79: the load opens a truncated name and fails, and the rest of the line is read
** as the next command ("Command not found: ..."). The dddmp scripts of `make check`
** (dddmp/exp/test*.sh.in) pass ${top_srcdir}/dddmp/exp/<file>, so tests 2 and 4 fail when the source
** tree is at a long path (UPSTREAM-C saw this; its build directories had to be renamed "s").
** C location: src_c/dddmp/testdddmp.c:41-42 (the two lengths), :2258 and :2281 (ReadString),
** also :568, :1956, :2231 (other fgets of 80).
** Trigger: the cbuild testdddmp ("mi 10", "hlb <path>", "hw") on s27deltaDddmp1.bdd, once through a
** short path (a symlink in the run directory) and once through a path longer than 79 characters.
** Expected: the same load result for both paths.
*/
//@ build: plain
//@ timeout: 60
//@ expect: CD-160 REPRODUCED
#include "repro.h"
#include <fcntl.h>
#include <sys/stat.h>
#include <libgen.h>

static char *run_testdddmp(const char *exe, const char *path, const char *tag) {
    char in[64], out[64];
    snprintf(in, sizeof in, "in_%s.txt", tag);
    snprintf(out, sizeof out, "out_%s.txt", tag);
    FILE *f = fopen(in, "w");
    fprintf(f, "mi\n10\nhlb\n%s\nhw\nmq\nquit\n", path);
    fclose(f);
    fflush(stdout);
    pid_t pid = fork();
    if (pid == 0) {
        int i = open(in, O_RDONLY), o = open(out, O_WRONLY | O_CREAT | O_TRUNC, 0644);
        dup2(i, 0); dup2(o, 1); dup2(o, 2);
        alarm(20);
        execl(exe, exe, (char *) NULL);
        _exit(127);
    }
    int st; waitpid(pid, &st, 0);
    static char buf[2][65536];
    static int which = 0;
    char *b = buf[which++ & 1];
    f = fopen(out, "r");
    size_t n = f ? fread(b, 1, sizeof buf[0] - 1, f) : 0;
    b[n] = 0;
    if (f) fclose(f);
    return b;
}

int main(void) {
    const char *cb = getenv("CUDD_CBUILD");
    char exe[4096], bdd[4096], here[4096], cwd[4096], longdir[256], longpath[8192];
    snprintf(exe, sizeof exe, "%s/dddmp/testdddmp", cb ? cb : "/utils/trans_proj/.temp/cbuild");
    snprintf(here, sizeof here, "%s", __FILE__);
    snprintf(bdd, sizeof bdd, "%s/../../../src_c/dddmp/exp/s27deltaDddmp1.bdd", dirname(here));
    if (access(bdd, R_OK) != 0 || access(exe, X_OK) != 0) {
        printf("    missing %s or %s\n", bdd, exe);
        return 0;
    }
    getcwd(cwd, sizeof cwd);
    memset(longdir, 'x', 100); longdir[100] = 0;
    mkdir(longdir, 0755);
    snprintf(longpath, sizeof longpath, "%s/%s/s27.bdd", cwd, longdir);
    symlink(bdd, longpath);   /* EEXIST on a re-run is fine: same target */
    symlink(bdd, "s27.bdd");
    char *a = run_testdddmp(exe, "s27.bdd", "short");
    int short_ok = strstr(a, "Number of roots: 3") != NULL;
    char *b = run_testdddmp(exe, longpath, "long");
    int long_ok = strstr(b, "Number of roots: 3") != NULL;
    int notfound = strstr(b, "Command not found") != NULL;
    printf("    short path (%zu chars): %s\n", strlen("s27.bdd"), short_ok ? "loaded, 3 roots" : "load failed");
    printf("    long path (%zu chars): %s%s\n", strlen(longpath), long_ok ? "loaded, 3 roots" : "load failed",
           notfound ? "; the rest of the line was read as a command (\"Command not found\")" : "");
    cd_result("CD-160", short_ok && !long_ok,
              "testdddmp loads the file through a %zu-character path but not through a %zu-character one "
              "(file names are read with fgets(..., 80))", strlen("s27.bdd"), strlen(longpath));
    return 0;
}
