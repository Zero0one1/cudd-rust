/* CD-124 (sub-item a): a dddmp header whose `.mode` is neither 'A' nor 'B' is accepted when the
** caller passes DDDMP_MODE_DEFAULT; the node loop's switch (mode) has no default case, so no node
** is read, the root id maps to a NULL entry of pnodes, and the loader calls cuddRef(NULL).
** (The SYNTH note mentioned "character signedness": the signedness of `char` is irrelevant, any
** byte other than 'A'/'B' crashes, here 'X' and 0xC1.)
** C location: src_c/dddmp/dddmpLoad.c:1316 (Hdr->mode = buf[0], unchecked), :673-677 (mode taken
**             from the header), :890 (switch (mode) without default), :1108 (cuddRef of the root).
** Trigger: store f = x0 & x2 in text mode, change ".mode A" to ".mode X" (or 0xC1), load with
** DDDMP_MODE_DEFAULT.
** Expected: the load fails with an error ("unknown mode"); no NULL dereference.
*/
//@ build: plain
//@ expect: CD-124 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

static void load(void *arg) {
    char byte = *(char *) arg;
    DdManager *dd = Cudd_Init(4, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *f = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 2));
    Cudd_Ref(f);
    Dddmp_cuddBddStore(dd, "f", f, NULL, NULL, DDDMP_MODE_TEXT, DDDMP_VARIDS, "m.bdd", NULL);
    FILE *fp = fopen("m.bdd", "r");
    char b[4096];
    size_t n = fread(b, 1, sizeof b - 1, fp);
    b[n] = 0;
    fclose(fp);
    char *p = strstr(b, ".mode A");
    p[6] = byte;
    fp = fopen("m2.bdd", "w");
    fwrite(b, 1, n, fp);
    fclose(fp);
    DdManager *d2 = Cudd_Init(4, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *g = Dddmp_cuddBddLoad(d2, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL, DDDMP_MODE_DEFAULT, "m2.bdd", NULL);
    printf("load -> %s\n", g ? "node" : "NULL");
}

int main(void) {
    char bytes[2] = {'X', (char) 0xC1};
    int crashed = 0;
    for (int k = 0; k < 2; k++) {
        cd_outcome o = repro_child(load, &bytes[k], 20);
        printf(".mode byte 0x%02x: child %s (expected: load returns NULL)\n", (unsigned char) bytes[k], cd_describe(o));
        if (o.sig == SIGSEGV) crashed++;
    }
    cd_result("CD-124", crashed == 2, "an unknown .mode byte makes the loader dereference a NULL root");
    return 0;
}
