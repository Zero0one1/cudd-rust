/* Minimal unguarded triggers for the C defects that the differential harnesses know about
** (PROGRESS.md Deviations, spec/REPORT.md section 4). The harnesses avoid most of these inputs on
** purpose, so this program checks separately whether ASan/UBSan would flag each defect at all.
**
** Build (see run-san.sh known): gcc -g -fsanitize=address,undefined,float-cast-overflow
**   -I$PREFIX/include known-defects.c $PREFIX/lib/libcudd.a -lm
** Run one case per process: ./known-defects <case> (cases listed by ./known-defects).
*/
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "cudd.h"
#include "dddmp.h"
#include "mtr.h"


static DdManager *mk(int n, int nz) {
    return Cudd_Init(n, nz, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
}

/* Random BDD over n variables from a random truth table. */
static DdNode *rnd_bdd(DdManager *dd, int n, unsigned *seed) {
    DdNode *f = Cudd_ReadLogicZero(dd);
    Cudd_Ref(f);
    for (int m = 0; m < (1 << n); m++) {
        *seed = *seed * 1103515245u + 12345u;
        if ((*seed >> 16) & 1) {
            DdNode *c = Cudd_ReadOne(dd);
            Cudd_Ref(c);
            for (int i = 0; i < n; i++) {
                DdNode *v = Cudd_bddIthVar(dd, i);
                DdNode *t = Cudd_bddAnd(dd, c, (m >> i) & 1 ? v : Cudd_Not(v));
                Cudd_Ref(t);
                Cudd_RecursiveDeref(dd, c);
                c = t;
            }
            DdNode *g = Cudd_bddOr(dd, f, c);
            Cudd_Ref(g);
            Cudd_RecursiveDeref(dd, f);
            Cudd_RecursiveDeref(dd, c);
            f = g;
        }
    }
    return f;
}

static int mtr_long(void) {
    /* fscanf("%s") into char attrib[33]: a 40-character flag token. */
    char text[] = "0 2 DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD\n";
    FILE *fp = fmemopen(text, strlen(text), "r");
    MtrNode *t = Mtr_ReadGroups(fp, 4);
    printf("Mtr_ReadGroups -> %s\n", t ? "tree" : "NULL");
    fclose(fp);
    return 0;
}

static int harwell(void) {
    /* one column and one right-hand side: lny == 0, 1 << (lny - 1) */
    const char *text =
        "Random matrix                                                           RND     \n"
        "             5             1             1             1             1\n"
        "RUA                        2             1             1             0\n"
        "(10I8)          (10I8)          (3E26.16)           (3E26.16)\n"
        "F                          1             0\n"
        "1 2\n1\n1.0\n3.5 1.0\n";
    FILE *fp = fmemopen((void *) text, strlen(text), "r");
    DdManager *dd = mk(0, 0);
    DdNode *E, **x = NULL, **y = NULL, **xn = NULL, **yn = NULL;
    int nx = 0, ny = 0, m, n;
    int r = Cudd_addHarwell(fp, dd, &E, &x, &y, &xn, &yn, &nx, &ny, &m, &n, 0, 2, 1, 2, 0);
    printf("Cudd_addHarwell -> %d, n = %d\n", r, n);
    return 0;
}

static int essent(void) {
    /* FindTwoLiteralClauses with variable 0 not on top (cuddEssent beforep overrun). */
    unsigned seed = 1;
    int n = 5, perm[5] = {3, 1, 4, 0, 2};
    DdManager *dd = mk(n, 0);
    Cudd_ShuffleHeap(dd, perm);
    for (int k = 0; k < 400; k++) {
        DdNode *f = rnd_bdd(dd, n, &seed);
        DdTlcInfo *t = Cudd_FindTwoLiteralClauses(dd, f);
        if (t) Cudd_tlcInfoFree(t);
        Cudd_RecursiveDeref(dd, f);
    }
    printf("FindTwoLiteralClauses: 400 calls done\n");
    return 0;
}

static int cofminterm(void) {
    DdManager *dd = mk(3, 0);
    double *v = Cudd_CofMinterm(dd, Cudd_ReadOne(dd));
    printf("Cudd_CofMinterm(1)[0] = %g\n", v ? v[0] : -1.0);
    return 0;
}

static int nonsim(void) {
    /* Variable 2 (unsubstituted, index >= lastsub = 1) above substituted variable 0. */
    int n = 3, perm[3] = {2, 0, 1};
    DdManager *dd = mk(n, 0);
    Cudd_ShuffleHeap(dd, perm);
    DdNode *x0 = Cudd_addIthVar(dd, 0), *x1 = Cudd_addIthVar(dd, 1), *x2 = Cudd_addIthVar(dd, 2);
    Cudd_Ref(x0); Cudd_Ref(x1); Cudd_Ref(x2);
    DdNode *f = Cudd_addApply(dd, Cudd_addPlus, x0, x2);
    Cudd_Ref(f);
    DdNode *vec[3] = {x1, x1, x2};
    DdNode *r = Cudd_addNonSimCompose(dd, f, vec);
    printf("Cudd_addNonSimCompose -> %s\n", r ? "node" : "NULL");
    return 0;
}

static int nonsim_key(void) {
    /* Wrong result (shared cache key): f = x1, x1 := x0, x0 := x2 (doc: x2). Logic bug only. */
    DdManager *dd = mk(3, 0);
    DdNode *x0 = Cudd_addIthVar(dd, 0), *x1 = Cudd_addIthVar(dd, 1), *x2 = Cudd_addIthVar(dd, 2);
    Cudd_Ref(x0); Cudd_Ref(x1); Cudd_Ref(x2);
    DdNode *vec[3] = {x2, x0, x2};
    DdNode *r = Cudd_addNonSimCompose(dd, x1, vec);
    printf("NonSimCompose(x1; x1:=x0, x0:=x2) %s x2\n", r == x2 ? "==" : "!=");
    return 0;
}

static int zdd_diffconst(void) {
    DdManager *dd = mk(0, 4);
    DdNode *a = Cudd_zddIthVar(dd, 0); Cudd_Ref(a);
    DdNode *b = Cudd_zddIthVar(dd, 1); Cudd_Ref(b);
    DdNode *u = Cudd_zddUnion(dd, a, b); Cudd_Ref(u);
    DdNode *r1 = Cudd_zddDiffConst(dd, u, b);
    DdNode *r2 = Cudd_zddDiffConst(dd, u, b);
    printf("zddDiffConst twice: %p %p\n", (void *) r1, (void *) r2);
    return 0;
}

static int reorder(Cudd_ReorderingType m, int n, int pop) {
    unsigned seed = 7;
    DdManager *dd = mk(n, 0);
    if (pop) Cudd_SetPopulationSize(dd, pop);
    /* Window conv: a group of size 2 over a single existing variable makes low == high. */
    if (m == CUDD_REORDER_WINDOW2_CONV) Cudd_MakeTreeNode(dd, 0, 2, MTR_DEFAULT);
    DdNode *f = rnd_bdd(dd, n < 6 ? n : 6, &seed);
    int r = Cudd_ReduceHeap(dd, m, 0);
    printf("Cudd_ReduceHeap(%d) -> %d, size %d\n", (int) m, r, Cudd_DagSize(f));
    return 0;
}

static int dddmp_loadcnf(void) {
    /* Dddmp_cuddBddLoadCnf with several roots derefs *rootsPtrPtr[i] (should be (*rootsPtrPtr)[i]). */
    const char *fname = "known-defects-2roots.cnf";
    DdManager *dd = mk(4, 0);
    DdNode *roots[2] = {Cudd_bddIthVar(dd, 1), Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 2), Cudd_bddIthVar(dd, 3))};
    Cudd_Ref(roots[1]);
    int clauses, newvars;
    if (!Dddmp_cuddBddArrayStoreCnf(dd, roots, 2, DDDMP_CNF_MODE_NODE, 0, NULL, NULL, NULL, NULL, 1, -1, -1,
                                    (char *) fname, NULL, &clauses, &newvars)) {
        printf("store failed\n");
        return 1;
    }
    DdManager *d2 = mk(4, 0);
    DdNode **loaded = NULL;
    int nroots = 0;
    int r = Dddmp_cuddBddLoadCnf(d2, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL, DDDMP_MODE_TEXT, (char *) fname, NULL,
                                 &loaded, &nroots);
    printf("Dddmp_cuddBddLoadCnf -> %d, %d roots\n", r, nroots);
    return 0;
}

static int zdd_ithvar(void) {
    /* Index below sizeZ-1 moved to the last level: reads univ[sizeZ]. */
    int n = 4, perm[4] = {3, 1, 2, 0};
    DdManager *dd = mk(0, n);
    Cudd_zddShuffleHeap(dd, perm);
    DdNode *v = Cudd_zddIthVar(dd, 0);
    printf("Cudd_zddIthVar(0) -> %s\n", v ? "node" : "NULL");
    return 0;
}

static int isvar_not(void) {
    DdManager *dd = mk(2, 0);
    printf("Cudd_bddIsVar(!x0) = %d\n", Cudd_bddIsVar(dd, Cudd_Not(Cudd_bddIthVar(dd, 0))));
    return 0;
}

static int andabs_negcube(void) {
    DdManager *dd = mk(3, 0);
    DdNode *f = Cudd_bddXor(dd, Cudd_bddIthVar(dd, 1), Cudd_bddIthVar(dd, 2));
    Cudd_Ref(f);
    DdNode *r = Cudd_bddAndAbstract(dd, f, Cudd_ReadOne(dd), Cudd_Not(Cudd_bddIthVar(dd, 1)));
    printf("AndAbstract(neg cube) -> %s\n", r ? "node" : "NULL");
    return 0;
}

static int closest_empty(void) {
    DdManager *dd = mk(2, 0);
    int d = 0;
    DdNode *r = Cudd_bddClosestCube(dd, Cudd_ReadLogicZero(dd), Cudd_bddIthVar(dd, 0), &d);
    printf("ClosestCube(0, x0) -> %s, distance %d\n", r ? "node" : "NULL", d);
    return 0;
}

static int apa_negprec(void) {
    DdApaNumber a = Cudd_NewApaNumber(2);
    Cudd_ApaSetToLiteral(2, a, 12345);
    int r = Cudd_ApaPrintExponential(stdout, 2, a, -40);
    printf("\nApaPrintExponential(-40) -> %d\n", r);
    return 0;
}

static int tree_past_size(void) {
    /* Group covering levels beyond the existing variables, then ShuffleHeap. */
    DdManager *dd = mk(3, 0);
    Cudd_MakeTreeNode(dd, 1, 4, MTR_DEFAULT);
    int perm[3] = {2, 1, 0};
    int r = Cudd_ShuffleHeap(dd, perm);
    printf("ShuffleHeap with group past size -> %d\n", r);
    return 0;
}

static int splitset(void) {
    /* m above the minterm count of S: recursion until the stack overflows. */
    DdManager *dd = mk(3, 0);
    DdNode *x[3] = {Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1), Cudd_bddIthVar(dd, 2)};
    DdNode *r = Cudd_SplitSet(dd, x[0], x, 3, 100.0);
    printf("SplitSet -> %s\n", r ? "node" : "NULL");
    return 0;
}

static int zdd_vars_from_bdd(void) {
    DdManager *dd = mk(0, 0);
    printf("zddVarsFromBddVars(2) -> %d\n", Cudd_zddVarsFromBddVars(dd, 2));
    return 0;
}

struct kase { const char *name; int (*fn)(void); };
static int r_exact(void) { return reorder(CUDD_REORDER_EXACT, 6, 0); }
static int r_conv2(void) { return reorder(CUDD_REORDER_WINDOW2_CONV, 1, 0); }
static int r_genetic(void) { return reorder(CUDD_REORDER_GENETIC, 8, 3); }
static struct kase cases[] = {
    {"mtr_long", mtr_long}, {"harwell", harwell}, {"essent", essent}, {"cofminterm", cofminterm},
    {"nonsim", nonsim}, {"nonsim_key", nonsim_key}, {"zdd_diffconst", zdd_diffconst},
    {"exact", r_exact}, {"window2conv", r_conv2}, {"genetic", r_genetic},
    {"dddmp_loadcnf", dddmp_loadcnf}, {"zdd_ithvar", zdd_ithvar}, {"isvar_not", isvar_not},
    {"andabs_negcube", andabs_negcube}, {"closest_empty", closest_empty}, {"apa_negprec", apa_negprec},
    {"tree_past_size", tree_past_size}, {"splitset", splitset}, {"zdd_vars_from_bdd", zdd_vars_from_bdd},
};

int main(int argc, char **argv) {
    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++)
        if (argc > 1 && strcmp(argv[1], cases[i].name) == 0) return cases[i].fn();
    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) printf("%s\n", cases[i].name);
    return 2;
}
