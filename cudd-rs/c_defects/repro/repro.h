/* Shared helpers for the C CUDD 3.0 defect reproducers (cudd-rs/C_DEFECTS.md).
**
** Each reproducer prints "CD-NNN REPRODUCED: <what>" when it observes the defect, or
** "CD-NNN NOT REPRODUCED: <what>" otherwise. Crashes, aborts and hangs are observed from a
** parent process (repro_child), so the reproducer itself always exits normally.
** run_all.sh builds every reproducer and checks the "//@ expect:" patterns in its header.
*/
#ifndef CD_REPRO_H
#define CD_REPRO_H

#define _GNU_SOURCE
#include <signal.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <unistd.h>

/* Outcome of a child run. */
typedef struct {
    int exited;   /* 1 if the child exited normally */
    int code;     /* exit code if exited */
    int sig;      /* terminating signal, or 0 */
    int timedout; /* 1 if killed by the alarm */
} cd_outcome;

/* Runs fn(arg) in a child process with an alarm of `secs` seconds and returns its outcome.
** The child's stdout/stderr are inherited (flushed before the fork). */
static cd_outcome repro_child(void (*fn)(void *), void *arg, unsigned secs) {
    cd_outcome o = {0, 0, 0, 0};
    fflush(stdout);
    fflush(stderr);
    pid_t pid = fork();
    if (pid < 0) {
        perror("fork");
        exit(3);
    }
    if (pid == 0) {
        alarm(secs);
        fn(arg);
        fflush(stdout);
        fflush(stderr);
        _exit(0);
    }
    int st = 0;
    waitpid(pid, &st, 0);
    if (WIFEXITED(st)) {
        o.exited = 1;
        o.code = WEXITSTATUS(st);
    } else if (WIFSIGNALED(st)) {
        o.sig = WTERMSIG(st);
        o.timedout = (o.sig == SIGALRM);
    }
    return o;
}

/* Human-readable outcome, e.g. "killed by signal 11 (Segmentation fault)". */
static const char *cd_describe(cd_outcome o) {
    static char buf[128];
    if (o.timedout)
        snprintf(buf, sizeof buf, "did not finish within the alarm (hang)");
    else if (o.sig)
        snprintf(buf, sizeof buf, "killed by signal %d (%s)", o.sig, strsignal(o.sig));
    else
        snprintf(buf, sizeof buf, "exited with status %d", o.code);
    return buf;
}

/* Limits the address space of the current process (bytes); used before huge allocations. */
static void cd_limit_memory(size_t bytes) {
    struct rlimit rl = {bytes, bytes};
    setrlimit(RLIMIT_AS, &rl);
}

static void cd_result(const char *id, int reproduced, const char *fmt, ...) {
    va_list ap;
    printf("%s %s: ", id, reproduced ? "REPRODUCED" : "NOT REPRODUCED");
    va_start(ap, fmt);
    vprintf(fmt, ap);
    va_end(ap);
    printf("\n");
    fflush(stdout);
}

#endif
