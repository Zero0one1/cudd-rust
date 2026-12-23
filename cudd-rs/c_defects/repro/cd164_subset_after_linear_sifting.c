/* CD-164: the subset, superset and decomposition functions return wrong results after linear sifting.
** They rebuild the nodes of f as ITE(vars[index], T, E): BuildSubsetBdd (cuddSubsetSP.c:1500-1505,
** cuddSubsetHB.c:1274-1280) and BuildConjuncts / ZeroCase (cuddDecomp.c:1836, :1416). Linear sifting
** (cuddLinearInPlace) rewrites vars[index] to a linear combination of the variables (see CD-086), so
** it is no longer the function that a node with this index tests, and the rebuilt BDD is another function.
** Cudd_SubsetCompress then calls Cudd_bddSqueeze with a lower bound that is not below the upper bound;
** its recursion reads the children of a constant node (wild pointer, cuddGenCof.c:2010).
** C location: src_c/cudd/cuddSubsetSP.c:1500-1505, cuddSubsetHB.c:1274-1280, cuddDecomp.c:1416, :1836.
** Trigger: 3 random functions of 6 variables per manager, Cudd_ReduceHeap(LINEAR_CONVERGE), then each
** function on each BDD. Control: the same with SIFT_CONVERGE.
** Expected: subset <= f, and g AND h == f (g OR h == f for the disjunctive decomposition).
*/
//@ build: plain
//@ timeout: 120
//@ expect: CD-164 REPRODUCED
//@ expect: control, sifting: .* wrong: 0 short paths, 0 heavy branch, 0 conjunctive, 0 disjunctive; .* status 0
#include "repro.h"
#include "cudd.h"

#define NV 6
static unsigned long long seed;
static int rnd(void) {
    seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
    return (int)((unsigned)(seed >> 20) % NV);
}
/* A manager with three random BDDs fs[], reordered with the given method. */
static DdManager *setup(DdNode **fs, Cudd_ReorderingType method) {
    DdManager *dd = Cudd_Init(NV, 0, CUDD_UNIQUE_SLOTS, 1 << 10, 0);
    for (int j = 0; j < 3; j++) {
        DdNode *f = Cudd_ReadLogicZero(dd);
        Cudd_Ref(f);
        for (int c = 0; c < 3; c++) {
            int a = rnd(), b = rnd(), e = rnd();
            DdNode *x = Cudd_bddXor(dd, Cudd_bddIthVar(dd, a), Cudd_bddIthVar(dd, b)); Cudd_Ref(x);
            DdNode *t = Cudd_bddIte(dd, Cudd_bddIthVar(dd, e), x, f); Cudd_Ref(t);
            Cudd_RecursiveDeref(dd, x); Cudd_RecursiveDeref(dd, f);
            f = t;
        }
        fs[j] = f;
    }
    Cudd_ReduceHeap(dd, method, 0);
    return dd;
}
static int not_subset(DdManager *dd, DdNode *r, DdNode *f) {
    Cudd_Ref(r);
    int bad = !Cudd_bddLeq(dd, r, f);
    Cudd_RecursiveDeref(dd, r);
    return bad;
}
/* 1 if the n factors do not combine to f. */
static int bad_factors(DdManager *dd, int n, DdNode **g, DdNode *f, int conj) {
    DdNode *r = conj ? Cudd_ReadOne(dd) : Cudd_ReadLogicZero(dd);
    Cudd_Ref(r);
    for (int i = 0; i < n; i++) {
        DdNode *t = conj ? Cudd_bddAnd(dd, r, g[i]) : Cudd_bddOr(dd, r, g[i]);
        Cudd_Ref(t); Cudd_RecursiveDeref(dd, r); Cudd_RecursiveDeref(dd, g[i]);
        r = t;
    }
    free(g);
    int bad = r != f;
    Cudd_RecursiveDeref(dd, r);
    return bad;
}
/* Child: Cudd_SubsetCompress on the same functions. */
static void compress(void *arg) {
    seed = 88172645463325252ULL;
    for (int k = 0; k < 200; k++) {
        DdNode *fs[3];
        DdManager *dd = setup(fs, *(Cudd_ReorderingType *)arg);
        for (int j = 0; j < 3; j++) Cudd_Ref(Cudd_SubsetCompress(dd, fs[j], 0, 2));
        Cudd_Quit(dd);
    }
}
int main(void) {
    Cudd_ReorderingType method[2] = {CUDD_REORDER_SIFT_CONVERGE, CUDD_REORDER_LINEAR_CONVERGE};
    int total[2] = {0, 0}, bad[2][4] = {{0}};
    cd_outcome o[2];
    for (int m = 0; m < 2; m++) {
        seed = 88172645463325252ULL;
        for (int k = 0; k < 1000; k++) {
            DdNode *fs[3], **g;
            DdManager *dd = setup(fs, method[m]);
            for (int j = 0; j < 3; j++) {
                DdNode *f = fs[j];
                int n;
                if (Cudd_IsConstant(f)) continue;
                total[m]++;
                bad[m][0] += not_subset(dd, Cudd_SubsetShortPaths(dd, f, 0, 2, 0), f);
                bad[m][1] += not_subset(dd, Cudd_SubsetHeavyBranch(dd, f, 0, 2), f);
                n = Cudd_bddGenConjDecomp(dd, f, &g); bad[m][2] += bad_factors(dd, n, g, f, 1);
                n = Cudd_bddGenDisjDecomp(dd, f, &g); bad[m][3] += bad_factors(dd, n, g, f, 0);
            }
            Cudd_Quit(dd);
        }
        o[m] = repro_child(compress, &method[m], 30);
        printf("    %s: %d functions, wrong: %d short paths, %d heavy branch, %d conjunctive, %d disjunctive; "
               "SubsetCompress %s\n", m ? "linear sifting  " : "control, sifting", total[m], bad[m][0], bad[m][1],
               bad[m][2], bad[m][3], cd_describe(o[m]));
    }
    cd_result("CD-164", !bad[0][0] && !bad[0][1] && !bad[0][2] && !bad[0][3] && o[0].exited && o[0].code == 0 &&
                        bad[1][0] && bad[1][1] && bad[1][2] && bad[1][3] && o[1].sig == SIGSEGV,
              "after linear sifting %d / %d of %d \"subsets\" are not contained in f, %d conjunctive and %d disjunctive "
              "decompositions do not give f back, and Cudd_SubsetCompress is %s",
              bad[1][0], bad[1][1], total[1], bad[1][2], bad[1][3], cd_describe(o[1]));
    return 0;
}
