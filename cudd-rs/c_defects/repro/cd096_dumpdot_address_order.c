/* CD-096: Cudd_DumpDot collects the nodes with cuddCollectNodes / st tables keyed by pointer and
** lists the nodes of each level in unique-table bucket order, i.e. in an order that depends on
** heap addresses. The same DD dumped by the same program gives different files when only the
** heap layout differs (ASLR, earlier allocations), even after renaming the node names in order
** of first appearance.
** C location: src_c/cudd/cuddExport.c:328-520 (Cudd_DumpDot: st_init_gen over the visited
** table and the per-level nodelist scan, ~cuddExport.c:430-470).
*/
//@ build: plain
//@ expect: CD-096 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include <ctype.h>

static char out[8][65536];

/* Builds a random 8-variable function after a heap allocation of `pad` bytes and dumps it. */
static void run(void *arg) {
    int k = *(int *) arg, n = 8;
    void *pad = malloc(4096 + 4096 * (size_t) k); /* shifts later heap addresses */
    (void) pad;
    DdManager *dd = Cudd_Init(n, 0, 256, 4096, 0);
    DdNode *f = Cudd_ReadLogicZero(dd); Cudd_Ref(f);
    unsigned s = 99;
    for (int m = 0; m < 256; m++) {
        s = s * 1103515245u + 12345u;
        if (!((s >> 16) & 1)) continue;
        DdNode *c = Cudd_ReadOne(dd); Cudd_Ref(c);
        for (int i = 0; i < n; i++) {
            DdNode *v = Cudd_bddIthVar(dd, i);
            DdNode *t = Cudd_bddAnd(dd, c, (m >> i) & 1 ? v : Cudd_Not(v)); Cudd_Ref(t);
            Cudd_RecursiveDeref(dd, c); c = t;
        }
        DdNode *t = Cudd_bddOr(dd, f, c); Cudd_Ref(t);
        Cudd_RecursiveDeref(dd, f); Cudd_RecursiveDeref(dd, c); f = t;
    }
    char name[64];
    snprintf(name, sizeof name, "dump%d.dot", k);
    FILE *fp = fopen(name, "w");
    Cudd_DumpDot(dd, 1, &f, NULL, NULL, fp);
    fclose(fp);
}

/* Reads dump k and renames every 0x... token by order of first appearance. */
static void canon(int k, char *dst) {
    char name[64], raw[65536], seen[2048][24];
    int nseen = 0;
    snprintf(name, sizeof name, "dump%d.dot", k);
    FILE *fp = fopen(name, "r");
    size_t len = fread(raw, 1, sizeof raw - 1, fp);
    fclose(fp);
    raw[len] = 0;
    char *d = dst;
    for (char *p = raw; *p;) {
        if (p[0] == '"' && p[1] == '0' && p[2] == '"') { /* %#lx prints a masked 0 as "0" */
            p++;
            const char *tok = "0";
            int id = -1;
            for (int i = 0; i < nseen; i++) if (!strcmp(seen[i], tok)) id = i;
            if (id < 0 && nseen < 2048) { strcpy(seen[nseen], tok); id = nseen++; }
            d += sprintf(d, "\"N%d", id);
            p++;
        } else if (p[0] == '0' && p[1] == 'x') {
            char tok[24]; int t = 0;
            while (isxdigit((unsigned char) *p) || *p == 'x') { if (t < 23) tok[t++] = *p; p++; }
            tok[t] = 0;
            int id = -1;
            for (int i = 0; i < nseen; i++) if (!strcmp(seen[i], tok)) id = i;
            if (id < 0 && nseen < 2048) { strcpy(seen[nseen], tok); id = nseen++; }
            d += sprintf(d, "N%d", id);
        } else {
            *d++ = *p++;
        }
    }
    *d = 0;
}

int main(void) {
    int differ = 0, runs = 8;
    for (int k = 0; k < runs; k++) {
        cd_outcome o = repro_child(run, &k, 20);
        if (!o.exited) { printf("run %d: %s\n", k, cd_describe(o)); return 0; }
        canon(k, out[k]);
        if (k > 0 && strcmp(out[k], out[0]) != 0) differ++;
    }
    printf("%d of %d dumps of the same BDD differ from the first after renaming node names by first appearance\n",
           differ, runs - 1);
    printf("expected: identical dumps (a deterministic listing order)\n");
    cd_result("CD-096", differ > 0, "Cudd_DumpDot output depends on the heap layout");
    return 0;
}
