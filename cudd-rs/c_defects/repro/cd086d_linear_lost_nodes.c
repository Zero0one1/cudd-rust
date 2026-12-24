/* CD-086, third consequence: after linear sifting, Cudd_bddExistAbstract can lose nodes, and the next garbage collection
** aborts ("dead count != deleted").
** C location: src_c/cudd/cuddBddAbs.c:453-460: `res = ITE(vars[i], res1, res2)`, then cuddDeref(res1) and cuddDeref(res2),
** which is right only if res1 and res2 are the children of res. After linear sifting vars[i] can be an XOR of variables, and
** res is built from other nodes. res1 and res2 then have count 0 and are not counted as dead. The same pattern is in many
** other functions (cuddLiteral.c:242, ...).
** Expected: Cudd_DebugCheck is 0, as it is after ordinary sifting.
*/
//@ build: plain
//@ expect: CD-086 REPRODUCED
#include "repro.h"
#include "rnd.h"

int main(void)
{
    int n = 8, bad[2] = {0, 0};
    for (int linear = 0; linear < 2; linear++)
        for (int t = 0; t < 1000; t++) {
            unsigned seed = 1000 + t;
            DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
            FILE *null = fopen("/dev/null", "w");
            Cudd_SetStderr(dd, null);
            Cudd_SetStdout(dd, null);
            DdNode *f = cd_rnd_bdd(dd, n, &seed, 12);
            Cudd_ReduceHeap(dd, linear ? CUDD_REORDER_LINEAR : CUDD_REORDER_SIFT, 0);
            for (int i = 0; i < n; i++) {
                DdNode *x = Cudd_bddIthVar(dd, i);
                if (!Cudd_bddIsVar(dd, x) || Cudd_CheckCube(dd, x) != 1) continue;
                DdNode *r = Cudd_bddExistAbstract(dd, f, x);
                if (r) { Cudd_Ref(r); Cudd_RecursiveDeref(dd, r); }
            }
            bad[linear] += Cudd_DebugCheck(dd) != 0; /* a garbage collection would abort here */
            fclose(null); /* no Cudd_Quit: it is not needed, and the manager is damaged */
        }
    printf("inconsistent managers, of 1000: %d after sifting, %d after linear sifting\n", bad[0], bad[1]);
    cd_result("CD-086", bad[0] == 0 && bad[1] > 0, "Cudd_bddExistAbstract loses nodes after linear sifting");
    return 0;
}
