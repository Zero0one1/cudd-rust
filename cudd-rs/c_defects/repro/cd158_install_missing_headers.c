/* CD-158: `make install` installs only cudd.h, dddmp.h and cuddObj.hh (Makefile.am:3-8). The
** installed dddmp.h includes "util.h", which includes "config.h"; neither is installed, so a
** program that includes the installed dddmp.h does not compile. mtr.h is not installed either, and
** cudd.h declares Cudd_ReadTree, Cudd_SetTree, Cudd_FreeTree, Cudd_MakeTreeNode, ... only
** `#ifdef MTR_H_` (cudd.h:968-977), so those public functions (and MTR_DEFAULT / MTR_FIXED, the
** values of their `type` argument) cannot be used from the installed headers.
** C location: src_c/Makefile.am:3-8 (include_HEADERS), src_c/dddmp/dddmp.h:40 (#include "util.h"),
** src_c/util/util.h:67 (#include "config.h"), src_c/cudd/cudd.h:968-977 (#ifdef MTR_H_).
** Trigger: compile a one-line program against the install prefix only (-I$PREFIX/include).
** Expected: every installed header compiles on its own; every public function is declared.
** The reproducer runs gcc as a child process (execvp, no shell) on two small sources in CD_OUT.
*/
//@ build: plain
//@ timeout: 120
//@ expect: CD-158 REPRODUCED
#include "repro.h"
#include <fcntl.h>

static const char *prefix(void) {
    const char *p = getenv("CUDD_PREFIX");
    return p ? p : "/utils/trans_proj/.temp/cinstall";
}

static int exists(const char *dir, const char *name) {
    char path[4096];
    snprintf(path, sizeof path, "%s/include/%s", dir, name);
    return access(path, R_OK) == 0;
}

/* Writes src to file and compiles it with -fsyntax-only -I<prefix>/include; returns gcc's status. */
static int try_compile(const char *file, const char *src, const char *extra) {
    FILE *f = fopen(file, "w");
    if (!f) { perror(file); return -1; }
    fputs(src, f);
    fclose(f);
    char inc[4096];
    snprintf(inc, sizeof inc, "-I%s/include", prefix());
    fflush(stdout);
    pid_t pid = fork();
    if (pid == 0) {
        int fd = open("/dev/null", O_WRONLY);
        if (fd >= 0) { dup2(fd, 1); dup2(fd, 2); }
        if (extra)
            execlp("gcc", "gcc", "-std=gnu11", "-fsyntax-only", extra, inc, file, (char *) NULL);
        else
            execlp("gcc", "gcc", "-std=gnu11", "-fsyntax-only", inc, file, (char *) NULL);
        _exit(127);
    }
    int st = 0;
    waitpid(pid, &st, 0);
    return WIFEXITED(st) ? WEXITSTATUS(st) : 128;
}

int main(void) {
    const char *p = prefix();
    printf("    installed: cudd.h %d, dddmp.h %d, cuddObj.hh %d, mtr.h %d, util.h %d, config.h %d\n",
           exists(p, "cudd.h"), exists(p, "dddmp.h"), exists(p, "cuddObj.hh"), exists(p, "mtr.h"),
           exists(p, "util.h"), exists(p, "config.h"));
    /* run_all.sh runs us in the reproducer's own directory under CD_OUT */
    int a = try_compile("cd158_dddmp_only.c", "#include <dddmp.h>\nint main(void) { return 0; }\n", NULL);
    printf("    gcc -fsyntax-only -I<prefix>/include on '#include <dddmp.h>': exit %d (expected 0)\n", a);
    int b = try_compile("cd158_tree.c",
                        "#include <cudd.h>\n"
                        "int main(void) { DdManager *dd = Cudd_Init(4, 0, 256, 4096, 0);\n"
                        "  return Cudd_MakeTreeNode(dd, 0, 2, 0) == 0; }\n",
                        "-Werror=implicit-function-declaration");
    printf("    '#include <cudd.h>' + Cudd_MakeTreeNode(...) with -Werror=implicit-function-declaration: exit %d (expected 0)\n", b);
    int bad = (a != 0) + (b != 0) + !exists(p, "mtr.h");
    cd_result("CD-158", bad > 0,
              "%s; %s; mtr.h %sinstalled (installed headers only)",
              a ? "the installed dddmp.h does not compile (util.h / config.h not installed)" : "dddmp.h compiles",
              b ? "Cudd_MakeTreeNode is not declared by the installed cudd.h (needs MTR_H_)" : "Cudd_MakeTreeNode declared",
              exists(p, "mtr.h") ? "" : "not ");
    return 0;
}
