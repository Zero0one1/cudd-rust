/* CD-138: nanotrav's Bellman-Ford shortest paths (ntrBellman) runs at most 2^vars - 1 relaxation
** rounds (loop "i < 2^vars", i starting at 1), so when the longest shortest path has exactly
** 2^vars - 1 arcs the convergence round never runs and it reports "Negative cycle", although every
** arc of the transition relation has weight 1 (no negative cycle exists).
** C location: src_c/nanotrav/ntrShort.c:303-305 (loop bound), :340-343 (detection).
** Trigger: a 2-bit counter (4 states in one chain from the initial state 00), -shortpaths bellman.
** Control: the same network with -shortpaths floyd / square prints no "Negative cycle", and a
** 2-latch network whose states are all one step from the initial state converges with bellman.
** Uses the reference nanotrav binary ($NANOTRAV, default /utils/trans_proj/.temp/cbuild/nanotrav/nanotrav).
*/
//@ build: plain
//@ expect: CD-138 REPRODUCED
#include "repro.h"

static const char *CNT =
    ".model cnt_2\n.inputs i0\n.outputs o0 o1\n.latch n0 s0 0\n.latch n1 s1 0\n"
    ".names s0 s1 i0 n0\n000 1\n001 1\n010 1\n011 1\n.names s0 o0\n1 1\n"
    ".names s0 s1 i0 n1\n100 1\n101 1\n010 1\n011 1\n.names s1 o1\n1 1\n.end\n";
/* next state = (i0, i0): every reachable state is one arc from 00 */
static const char *FLAT =
    ".model flat\n.inputs i0\n.outputs o0 o1\n.latch n0 s0 0\n.latch n1 s1 0\n"
    ".names i0 n0\n1 1\n.names i0 n1\n1 1\n.names s0 o0\n1 1\n.names s1 o1\n1 1\n.end\n";

static int negcycle(const char *nt, const char *file, const char *method) {
    char cmd[1024];
    snprintf(cmd, sizeof cmd, "%s -p 1 -shortpaths %s %s > out_%s_%s.txt 2>&1", nt, method, file, method, file);
    int st = system(cmd);
    snprintf(cmd, sizeof cmd, "out_%s_%s.txt", method, file);
    FILE *fp = fopen(cmd, "r");
    char line[512];
    int neg = 0;
    while (fp && fgets(line, sizeof line, fp)) if (strstr(line, "Negative cycle")) neg = 1;
    if (fp) fclose(fp);
    printf("%-9s %-10s exit %d: %s\n", method, file, WIFEXITED(st) ? WEXITSTATUS(st) : -1,
           neg ? "\"Negative cycle\"" : "no negative cycle reported");
    return neg;
}

int main(void) {
    const char *nt = getenv("NANOTRAV") ? getenv("NANOTRAV") : "/utils/trans_proj/.temp/cbuild/nanotrav/nanotrav";
    FILE *fp = fopen("cnt_2.blif", "w"); fputs(CNT, fp); fclose(fp);
    fp = fopen("flat.blif", "w"); fputs(FLAT, fp); fclose(fp);
    int b = negcycle(nt, "cnt_2.blif", "bellman");
    int f = negcycle(nt, "cnt_2.blif", "floyd");
    int s = negcycle(nt, "cnt_2.blif", "square");
    int c = negcycle(nt, "flat.blif", "bellman");
    printf("expected: no \"Negative cycle\" anywhere (all arc weights are 1)\n");
    cd_result("CD-138", b && !f && !s && !c,
              "bellman reports a negative cycle on a 4-state chain (2^vars - 1 arcs), floyd/square and a short graph do not");
    return 0;
}
