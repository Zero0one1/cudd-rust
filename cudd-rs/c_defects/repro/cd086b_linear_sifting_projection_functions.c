/* CD-086 (second consequence, same root cause): after linear sifting (CUDD_REORDER_LINEAR / LINEAR_CONVERGE) the projection functions
** are no longer single-variable nodes: the linear transformations rewrite the nodes dd->vars[i],
** so Cudd_bddIthVar(dd, i) returns a node that still denotes x_i but is not a variable node. Every
** function whose precondition is "a variable" or "a cube of variables" built from Cudd_bddIthVar
** (Cudd_bddIsVar, cube arguments of abstraction, Cudd_SolveEqn, Cudd_SubsetWithMaskVars,
** Cudd_SplitSet, Cudd_Support used as a cube, ...) then gets a non-variable.
** C location: src_c/cudd/cuddLinear.c (cuddLinearInPlace rewrites the x-level nodes in place,
** including the projection functions); consumers e.g. src_c/cudd/cuddSolve.c:213,
** src_c/cudd/cuddUtil.c:1719, src_c/cudd/cuddSplit.c:564.
** Expected: Cudd_bddIthVar(i) is the variable node of i (Cudd_bddIsVar = 1, DagSize 2).
*/
//@ build: plain
//@ expect: CD-086 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    int n = 6;
    DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x[6]; for (int i = 0; i < n; i++) x[i] = Cudd_bddIthVar(dd, i);
    DdNode *f = Cudd_bddXor(dd, x[0], x[3]); Cudd_Ref(f);
    DdNode *g = Cudd_bddAnd(dd, f, Cudd_bddXor(dd, x[1], x[4])); Cudd_Ref(g);
    DdNode *h = Cudd_bddOr(dd, g, Cudd_bddAnd(dd, x[2], x[5])); Cudd_Ref(h);
    int r = Cudd_ReduceHeap(dd, CUDD_REORDER_LINEAR, 0);
    printf("Cudd_ReduceHeap(LINEAR) -> %d\n", r);
    int notvar = 0;
    for (int i = 0; i < n; i++) {
        DdNode *v = Cudd_bddIthVar(dd, i);
        int isvar = Cudd_bddIsVar(dd, v), size = Cudd_DagSize(v);
        printf("  Cudd_bddIthVar(%d): Cudd_bddIsVar = %d, DagSize = %d\n", i, isvar, size);
        if (!isvar || size != 2) notvar++;
    }
    /* consequence: an existential abstraction with this "cube" */
    DdNode *cube = Cudd_bddIthVar(dd, 0);
    DdNode *e = Cudd_bddExistAbstract(dd, h, cube);
    printf("  ExistAbstract(h, IthVar(0)) -> %s\n", e ? "node" : "NULL");
    cd_result("CD-086", notvar > 0, "%d of %d projection functions are not variable nodes after linear sifting", notvar, n);
    return 0;
}
