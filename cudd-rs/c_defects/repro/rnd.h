/* Random BDD helper shared by some reproducers: a function over n variables (n <= 16) from a
** pseudo-random truth table (LCG), built as an OR of minterm cubes. Returns a referenced node. */
#ifndef CD_RND_H
#define CD_RND_H
#include "cudd.h"
static DdNode *cd_rnd_bdd(DdManager *dd, int n, unsigned *seed, int density_percent) {
    DdNode *vars[16];
    for (int i = 0; i < n; i++) vars[i] = Cudd_bddIthVar(dd, i);
    DdNode *f = Cudd_ReadLogicZero(dd);
    Cudd_Ref(f);
    for (int m = 0; m < (1 << n); m++) {
        *seed = *seed * 1103515245u + 12345u;
        if ((int) ((*seed >> 16) % 100) >= density_percent) continue;
        int phase[16];
        for (int i = 0; i < n; i++) phase[i] = (m >> i) & 1;
        DdNode *c = Cudd_bddComputeCube(dd, vars, phase, n);
        Cudd_Ref(c);
        DdNode *g = Cudd_bddOr(dd, f, c);
        Cudd_Ref(g);
        Cudd_RecursiveDeref(dd, f);
        Cudd_RecursiveDeref(dd, c);
        f = g;
    }
    return f;
}
#endif
