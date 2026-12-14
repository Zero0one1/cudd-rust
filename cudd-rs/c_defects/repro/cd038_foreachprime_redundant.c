/* CD-038: Cudd_FirstPrime/Cudd_NextPrime document "a prime and irredundant cover"
** (src_c/cudd/cuddUtil.c:2090), while Cudd_ForeachPrime in cudd.h:404 says "a prime, but not
** necessarily irredundant, cover". The greedy cover is redundant in practice.
** C location: src_c/cudd/cuddUtil.c:2090 (doc of Cudd_FirstPrime at 2107) vs src_c/cudd/cudd.h:404.
** Example: f over x0..x3 with truth table 0x0e67 (bit m = f(minterm m), x0 = bit 0).
*/
//@ build: plain
//@ expect: CD-038 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    int n = 4; unsigned tt = 0x0e67;
    DdManager *dd = Cudd_Init(n, 0, 256, 4096, 0);
    DdNode *f = Cudd_ReadLogicZero(dd); Cudd_Ref(f);
    for (int m = 0; m < 16; m++) if (tt >> m & 1) {
        DdNode *c = Cudd_ReadOne(dd); Cudd_Ref(c);
        for (int i = 0; i < n; i++) {
            DdNode *v = Cudd_bddIthVar(dd, i);
            DdNode *t = Cudd_bddAnd(dd, c, (m >> i) & 1 ? v : Cudd_Not(v));
            Cudd_Ref(t); Cudd_RecursiveDeref(dd, c); c = t;
        }
        DdNode *g = Cudd_bddOr(dd, f, c); Cudd_Ref(g);
        Cudd_RecursiveDeref(dd, f); Cudd_RecursiveDeref(dd, c); f = g;
    }
    DdNode *cubes[64]; char str[64][8]; int nc = 0, *cube; DdGen *gen;
    Cudd_ForeachPrime(dd, f, f, gen, cube) {
        cubes[nc] = Cudd_CubeArrayToBdd(dd, cube); Cudd_Ref(cubes[nc]);
        for (int i = 0; i < n; i++) str[nc][i] = "01-"[cube[i]];
        str[nc][n] = 0; nc++;
    }
    printf("primes (x0..x3):");
    for (int j = 0; j < nc; j++) printf(" %s", str[j]);
    printf("\n");
    int redundant = -1;
    for (int i = 0; i < nc && redundant < 0; i++) {
        DdNode *u = Cudd_ReadLogicZero(dd); Cudd_Ref(u);
        for (int j = 0; j < nc; j++) if (j != i) {
            DdNode *t = Cudd_bddOr(dd, u, cubes[j]); Cudd_Ref(t); Cudd_RecursiveDeref(dd, u); u = t;
        }
        if (Cudd_bddLeq(dd, cubes[i], u)) redundant = i;
        Cudd_RecursiveDeref(dd, u);
    }
    if (redundant >= 0) printf("prime %s is covered by the other primes (expected: irredundant cover)\n", str[redundant]);
    cd_result("CD-038", redundant >= 0, "Cudd_ForeachPrime cover is redundant although cuddUtil.c promises irredundant");
    return 0;
}
