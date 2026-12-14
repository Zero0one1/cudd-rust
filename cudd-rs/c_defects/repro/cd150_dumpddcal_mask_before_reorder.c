/* CD-150: Cudd_DumpDDcal computes its node-name mask from the node addresses, then calls
** Cudd_VectorSupport, which builds a cube with Cudd_bddAnd and can trigger automatic reordering.
** The reordering frees and re-creates nodes, so the nodes printed afterwards have addresses the
** mask was not computed for: names can collide (two different nodes printed with the same name).
** C location: src_c/cudd/cuddExport.c:745-759 (mask), :771 (Cudd_VectorSupport), :802 (dump).
** Expected: every node name is defined once.
*/
//@ build: plain
//@ expect: CD-150 REPRODUCED
//@ skip: not reproduced (200 trials, 121 with a reordering inside the dump, 0 name collisions); the mask is computed too early in the source, but the re-created nodes stayed inside the masked address range
#include "repro.h"
#include "rnd.h"
#include "cudd.h"

int main(int argc, char **argv) {
    int trials = argc > 1 ? atoi(argv[1]) : 200, dup_runs = 0, reord_runs = 0;
    for (int t = 0; t < trials; t++) {
        int n = 12;
        DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
        unsigned seed = 1000 + t;
        DdNode *f[3];
        for (int k = 0; k < 3; k++) f[k] = cd_rnd_bdd(dd, n, &seed, 30);
        /* garbage, so that a reordering frees and re-creates nodes */
        for (int k = 0; k < 3; k++) { DdNode *g = cd_rnd_bdd(dd, n, &seed, 40); Cudd_RecursiveDeref(dd, g); }
        Cudd_AutodynEnable(dd, CUDD_REORDER_SIFT);
        Cudd_SetNextReordering(dd, Cudd_ReadKeys(dd) - Cudd_ReadDead(dd) + 1);
        unsigned before = Cudd_ReadReorderings(dd);
        char *buf = NULL; size_t len = 0;
        FILE *fp = open_memstream(&buf, &len);
        int r = Cudd_DumpDDcal(dd, 3, f, NULL, NULL, fp);
        fclose(fp);
        int reord = Cudd_ReadReorderings(dd) != before;
        reord_runs += reord;
        /* count names defined more than once ("name = ..." lines) */
        char names[20000][32]; int nn = 0, dup = 0;
        for (char *line = strtok(buf, "\n"); line && nn < 20000; line = strtok(NULL, "\n")) {
            char nm[32];
            if (sscanf(line, "%31s =", nm) == 1 && strchr(line, '=')) {
                for (int i = 0; i < nn; i++) if (strcmp(names[i], nm) == 0) { dup++; break; }
                strcpy(names[nn++], nm);
            }
        }
        if (dup && reord) dup_runs++;
        if (dup && t < 1000 && dup_runs <= 3)
            printf("trial %d: DumpDDcal -> %d, reordering inside: %d, %d of %d names defined twice\n", t, r, reord, dup, nn);
        free(buf);
        Cudd_Quit(dd);
    }
    printf("%d trials, %d with a reordering inside DumpDDcal, %d of those with duplicate names\n", trials, reord_runs, dup_runs);
    cd_result("CD-150", dup_runs > 0, "reordering inside Cudd_DumpDDcal makes node names collide");
    return 0;
}
