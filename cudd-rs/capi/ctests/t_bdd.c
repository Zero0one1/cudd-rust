/* BDD basics: ite/and/or/xor, complement macros, quantification,
 * composition, permutation, cubes, generators, support, cofactors. */
#include "ctest.h"

#define N 8

int main(void)
{
    DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x[N], *f, *g, *h, *t, *cube, *one, *zero;
    int i, perm[N], *cub, *sup, nsup;
    CUDD_VALUE_TYPE val;
    DdGen *gen;
    DdNode *node;

    CHECK(dd != NULL);
    for (i = 0; i < N; i++) x[i] = Cudd_bddNewVar(dd);
    one = Cudd_ReadOne(dd);
    zero = Cudd_ReadLogicZero(dd);

    /* Complement macros on the returned pointers. */
    CHECK(Cudd_Not(one) == zero);
    CHECK(Cudd_Regular(zero) == one);
    CHECK(Cudd_IsComplement(zero) && !Cudd_IsComplement(one));
    CHECK(Cudd_NotCond(one, 1) == zero && Cudd_NotCond(one, 0) == one);
    CHECK(Cudd_Complement(one) == zero && Cudd_Complement(zero) == zero);
    CHECK(Cudd_bddIthVar(dd, 3) == x[3]);
    CHECK(Cudd_NodeReadIndex(x[5]) == 5);
    CHECK(Cudd_T(x[2]) == one && Cudd_E(x[2]) == zero);
    CHECK(Cudd_IsConstant(one) && !Cudd_IsConstant(x[0]));
    printf("V(one)=%g\n", Cudd_V(one));

    /* f = x0 x1 + x2 x3 + x4 x5 + x6 x7 */
    f = Cudd_ReadLogicZero(dd); Cudd_Ref(f);
    for (i = 0; i < N; i += 2) {
        t = Cudd_bddAnd(dd, x[i], x[i + 1]); Cudd_Ref(t);
        h = Cudd_bddOr(dd, f, t); Cudd_Ref(h);
        Cudd_RecursiveDeref(dd, t);
        Cudd_RecursiveDeref(dd, f);
        f = h;
    }
    show(dd, "f", f, N);
    counters(dd, "after f");

    g = Cudd_bddIte(dd, x[0], x[7], Cudd_Not(x[3])); Cudd_Ref(g);
    show(dd, "g=ite(x0,x7,!x3)", g, N);
    h = Cudd_bddXor(dd, f, g); Cudd_Ref(h);
    show(dd, "f^g", h, N);
    t = Cudd_bddXnor(dd, f, g); Cudd_Ref(t);
    CHECK(t == Cudd_Not(h));
    Cudd_RecursiveDeref(dd, t);
    t = Cudd_bddNand(dd, f, g); Cudd_Ref(t); show(dd, "nand", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_bddNor(dd, f, g); Cudd_Ref(t); show(dd, "nor", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_bddAnd(dd, f, g); Cudd_Ref(t);
    printf("leq(f&g,f)=%d leq(f,g)=%d\n", Cudd_bddLeq(dd, t, f), Cudd_bddLeq(dd, f, g));
    { DdNode *u = Cudd_bddSqueeze(dd, t, f); Cudd_Ref(u); show(dd, "squeeze", u, N); Cudd_RecursiveDeref(dd, u); }
    Cudd_RecursiveDeref(dd, t);
    Cudd_RecursiveDeref(dd, h);

    /* Quantification. */
    cube = Cudd_bddComputeCube(dd, x, NULL, 3); Cudd_Ref(cube);
    show(dd, "cube x0x1x2", cube, N);
    t = Cudd_bddExistAbstract(dd, f, cube); Cudd_Ref(t); show(dd, "exists", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_bddUnivAbstract(dd, f, cube); Cudd_Ref(t); show(dd, "forall", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_bddAndAbstract(dd, f, g, cube); Cudd_Ref(t); show(dd, "andabs", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_bddXorExistAbstract(dd, f, g, cube); Cudd_Ref(t); show(dd, "xorexist", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_Cofactor(dd, f, cube); Cudd_Ref(t); show(dd, "cofactor", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_bddConstrain(dd, f, g); Cudd_Ref(t); show(dd, "constrain", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_bddRestrict(dd, f, g); Cudd_Ref(t); show(dd, "restrict", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_bddLICompaction(dd, f, g); Cudd_Ref(t); show(dd, "licomp", t, N); Cudd_RecursiveDeref(dd, t);

    /* Composition, permutation, swapping. */
    t = Cudd_bddCompose(dd, f, g, 1); Cudd_Ref(t); show(dd, "compose x1:=g", t, N); Cudd_RecursiveDeref(dd, t);
    for (i = 0; i < N; i++) perm[i] = N - 1 - i;
    t = Cudd_bddPermute(dd, g, perm); Cudd_Ref(t); show(dd, "permute(g)", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_bddSwapVariables(dd, g, x, x + 4, 4); Cudd_Ref(t); show(dd, "swap(g)", t, N); Cudd_RecursiveDeref(dd, t);
    {
        DdNode *vec[N];
        for (i = 0; i < N; i++) vec[i] = (i % 2) ? x[(i + 3) % N] : Cudd_Not(x[i]);
        t = Cudd_bddVectorCompose(dd, f, vec); Cudd_Ref(t); show(dd, "vectorcompose", t, N); Cudd_RecursiveDeref(dd, t);
    }

    /* Support. */
    t = Cudd_Support(dd, g); Cudd_Ref(t); show(dd, "support(g)", t, N); Cudd_RecursiveDeref(dd, t);
    nsup = Cudd_SupportIndices(dd, g, &sup);
    printf("support indices (%d):", nsup);
    for (i = 0; i < nsup; i++) printf(" %d", sup[i]);
    printf("\n");
    free(sup);
    printf("supportsize(f)=%d\n", Cudd_SupportSize(dd, f));
    {
        DdNode *c, *of, *og;
        CHECK(Cudd_ClassifySupport(dd, f, g, &c, &of, &og));
        Cudd_Ref(c); Cudd_Ref(of); Cudd_Ref(og);
        show(dd, "common", c, N); show(dd, "onlyF", of, N); show(dd, "onlyG", og, N);
        Cudd_RecursiveDeref(dd, c); Cudd_RecursiveDeref(dd, of); Cudd_RecursiveDeref(dd, og);
    }

    /* Generators. */
    printf("cubes of g:\n");
    Cudd_ForeachCube(dd, g, gen, cub, val) {
        for (i = 0; i < N; i++) printf("%d", cub[i]);
        printf(" %g\n", val);
    }
    printf("nodes of f:");
    Cudd_ForeachNode(dd, f, gen, node) {
        if (Cudd_IsConstant(node)) printf(" c");
        else printf(" %u", Cudd_NodeReadIndex(node));
    }
    printf("\n");
    printf("primes of f&g within f:\n");
    {
        DdNode *l = Cudd_bddAnd(dd, f, g); Cudd_Ref(l);
        Cudd_ForeachPrime(dd, l, f, gen, cub) {
            for (i = 0; i < N; i++) printf("%d", cub[i]);
            printf("\n");
        }
        Cudd_RecursiveDeref(dd, l);
    }

    /* Paths and picks. */
    {
        int len;
        char str[N];
        t = Cudd_ShortestPath(dd, f, NULL, NULL, &len); Cudd_Ref(t);
        show(dd, "shortestpath", t, N); printf("len=%d\n", len); Cudd_RecursiveDeref(dd, t);
        t = Cudd_LargestCube(dd, g, &len); Cudd_Ref(t);
        show(dd, "largestcube", t, N); printf("len=%d\n", len); Cudd_RecursiveDeref(dd, t);
        CHECK(Cudd_bddPickOneCube(dd, f, str));
        for (i = 0; i < N; i++) printf("%d", str[i]);
        printf("\n");
        t = Cudd_bddPickOneMinterm(dd, f, x, N); Cudd_Ref(t); show(dd, "pickoneminterm", t, N); Cudd_RecursiveDeref(dd, t);
        printf("density=%g shortestlength=%d\n", Cudd_Density(dd, f, N), Cudd_ShortestLength(dd, f, NULL));
    }

    /* Interval and inequality constructors. */
    t = Cudd_bddInterval(dd, 4, x, 3, 11); Cudd_Ref(t); show(dd, "interval", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_Xgty(dd, 4, NULL, x, x + 4); Cudd_Ref(t); show(dd, "xgty", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_Inequality(dd, 4, 2, x, x + 4); Cudd_Ref(t); show(dd, "inequality", t, N); Cudd_RecursiveDeref(dd, t);

    Cudd_RecursiveDeref(dd, cube);
    Cudd_RecursiveDeref(dd, g);
    Cudd_RecursiveDeref(dd, f);
    counters(dd, "end");
    quit(dd);
    return 0;
}
