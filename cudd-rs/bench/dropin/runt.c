/* runt OUTFILE PROG ARGS...: runs PROG with stdout and stderr in OUTFILE and prints
 * "<wall seconds> <peak RSS in KiB> <exit status>". A small launcher, because a
 * child's ru_maxrss includes the RSS of the process it was forked from. */
#define _GNU_SOURCE
#include <fcntl.h>
#include <stdio.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

int main(int argc, char **argv) {
    struct timespec a, b;
    struct rusage ru;
    int st, fd;
    pid_t pid;
    if (argc < 3 || (fd = open(argv[1], O_WRONLY | O_CREAT | O_TRUNC, 0644)) < 0) return 2;
    clock_gettime(CLOCK_MONOTONIC, &a);
    if ((pid = fork()) == 0) {
        dup2(fd, 1);
        dup2(fd, 2);
        execv(argv[2], argv + 2);
        _exit(127);
    }
    if (pid < 0 || wait4(pid, &st, 0, &ru) < 0) return 2;
    clock_gettime(CLOCK_MONOTONIC, &b);
    printf("%.6f %ld %d\n", (b.tv_sec - a.tv_sec) + (b.tv_nsec - a.tv_nsec) / 1e9, ru.ru_maxrss,
           WIFEXITED(st) ? WEXITSTATUS(st) : 128 + WTERMSIG(st));
    return 0;
}
