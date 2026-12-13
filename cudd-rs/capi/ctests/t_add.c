/* ADDs: constants, apply operators (through DD_AOP pointers), ite,
 * abstraction, BDD<->ADD conversion, matrix ops, arithmetic relations. */
#include "ctest.h"

#define N 6

static DdNode *apply(DdManager *dd, DD_AOP op, DdNode *f, DdNode *g)
{
    DdNode *r = Cudd_addApply(dd, op, f, g);
    CHECK(r != NULL);
    Cudd_Ref(r);
    return r;
}

static void showadd(DdManager *dd, const char *name, DdNode *f)
{
    DdNode *mx = Cudd_addFindMax(dd, f), *mn = Cudd_addFindMin(dd, f);
    show(dd, name, f, N);
    printf("  max=%g min=%g\n", Cudd_V(mx), Cudd_V(mn));
}

int main(void)
{
    DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x[N], *f, *g, *h, *t, *c3, *c5;
    int i;

    for (i = 0; i < N; i++) x[i] = Cudd_addNewVar(dd);
    c3 = Cudd_addConst(dd, 3.0); Cudd_Ref(c3);
    c5 = Cudd_addConst(dd, 5.5); Cudd_Ref(c5);
    printf("V(c3)=%g V(c5)=%g zero=%g one=%g\n", Cudd_V(c3), Cudd_V(c5),
           Cudd_V(Cudd_ReadZero(dd)), Cudd_V(Cudd_ReadOne(dd)));

    /* f = sum_i (i+1) * x_i */
    f = Cudd_ReadZero(dd); Cudd_Ref(f);
    for (i = 0; i < N; i++) {
        DdNode *k = Cudd_addConst(dd, (double)(i + 1)); Cudd_Ref(k);
        t = apply(dd, Cudd_addTimes, k, x[i]);
        h = apply(dd, Cudd_addPlus, f, t);
        Cudd_RecursiveDeref(dd, k); Cudd_RecursiveDeref(dd, t); Cudd_RecursiveDeref(dd, f);
        f = h;
    }
    showadd(dd, "f=sum(i+1)xi", f);
    g = Cudd_addIte(dd, x[0], c3, c5); Cudd_Ref(g);
    showadd(dd, "g=ite(x0,3,5.5)", g);

    t = apply(dd, Cudd_addMinus, f, g); showadd(dd, "f-g", t); Cudd_RecursiveDeref(dd, t);
    t = apply(dd, Cudd_addMaximum, f, g); showadd(dd, "max", t); Cudd_RecursiveDeref(dd, t);
    t = apply(dd, Cudd_addMinimum, f, g); showadd(dd, "min", t); Cudd_RecursiveDeref(dd, t);
    t = apply(dd, Cudd_addDivide, f, g); showadd(dd, "f/g", t); Cudd_RecursiveDeref(dd, t);
    t = apply(dd, Cudd_addThreshold, f, g); showadd(dd, "thr", t); Cudd_RecursiveDeref(dd, t);
    t = apply(dd, Cudd_addDiff, f, g); showadd(dd, "diff", t); Cudd_RecursiveDeref(dd, t);
    t = apply(dd, Cudd_addAgreement, f, g); showadd(dd, "agree", t); Cudd_RecursiveDeref(dd, t);
    t = apply(dd, Cudd_addOneZeroMaximum, f, g); showadd(dd, "1/0max", t); Cudd_RecursiveDeref(dd, t);
    t = apply(dd, Cudd_addSetNZ, g, f); showadd(dd, "setnz", t); Cudd_RecursiveDeref(dd, t);
    t = Cudd_addMonadicApply(dd, Cudd_addLog, g); Cudd_Ref(t); showadd(dd, "log g", t); Cudd_RecursiveDeref(dd, t);
    t = Cudd_addNegate(dd, f); Cudd_Ref(t); showadd(dd, "-f", t); Cudd_RecursiveDeref(dd, t);
    h = Cudd_addConst(dd, 1e-9); Cudd_Ref(h);
    t = Cudd_addScalarInverse(dd, g, h); Cudd_Ref(t); showadd(dd, "1/g", t); Cudd_RecursiveDeref(dd, t);
    Cudd_RecursiveDeref(dd, h);
    printf("leq(g,f)=%d\n", Cudd_addLeq(dd, g, f));

    /* 0-1 ADD logic. */
    t = apply(dd, Cudd_addOr, x[1], x[2]); h = apply(dd, Cudd_addXor, t, x[3]);
    showadd(dd, "(x1|x2)^x3", h);
    Cudd_RecursiveDeref(dd, t); Cudd_RecursiveDeref(dd, h);
    t = apply(dd, Cudd_addNand, x[1], x[2]); showadd(dd, "nand", t); Cudd_RecursiveDeref(dd, t);
    t = apply(dd, Cudd_addNor, x[1], x[2]); showadd(dd, "nor", t); Cudd_RecursiveDeref(dd, t);
    t = apply(dd, Cudd_addXnor, x[1], x[2]); showadd(dd, "xnor", t); Cudd_RecursiveDeref(dd, t);

    /* Abstraction. */
    {
        DdNode *cube = Cudd_addComputeCube(dd, x, NULL, 3); Cudd_Ref(cube);
        t = Cudd_addExistAbstract(dd, f, cube); Cudd_Ref(t); showadd(dd, "sum x0..2", t); Cudd_RecursiveDeref(dd, t);
        t = Cudd_addUnivAbstract(dd, f, cube); Cudd_Ref(t); showadd(dd, "prod x0..2", t); Cudd_RecursiveDeref(dd, t);
        t = Cudd_addOrAbstract(dd, x[4], cube); Cudd_Ref(t); showadd(dd, "or-abs", t); Cudd_RecursiveDeref(dd, t);
        Cudd_RecursiveDeref(dd, cube);
    }

    /* BDD <-> ADD. */
    {
        DdNode *b = Cudd_addBddThreshold(dd, f, 7.0); Cudd_Ref(b);
        show(dd, "f>=7 (bdd)", b, N);
        t = Cudd_BddToAdd(dd, b); Cudd_Ref(t); showadd(dd, "back to add", t); Cudd_RecursiveDeref(dd, t);
        Cudd_RecursiveDeref(dd, b);
        b = Cudd_addBddInterval(dd, f, 4.0, 9.0); Cudd_Ref(b); show(dd, "4<=f<=9", b, N); Cudd_RecursiveDeref(dd, b);
        b = Cudd_addBddStrictThreshold(dd, f, 7.0); Cudd_Ref(b); show(dd, "f>7", b, N); Cudd_RecursiveDeref(dd, b);
        b = Cudd_addBddPattern(dd, f); Cudd_Ref(b); show(dd, "pattern", b, N); Cudd_RecursiveDeref(dd, b);
        b = Cudd_addBddIthBit(dd, f, 2); Cudd_Ref(b); show(dd, "bit2", b, N); Cudd_RecursiveDeref(dd, b);
    }

    /* Matrices: x = rows (x0,x2), y = cols (x1,x3), z = (x4,x5). */
    {
        DdNode *xv[2] = {x[0], x[2]}, *yv[2] = {x[1], x[3]}, *zv[2] = {x[4], x[5]};
        DdNode *A, *B, *P;
        A = Cudd_addXeqy(dd, 2, xv, zv); Cudd_Ref(A);
        showadd(dd, "xeqy", A);
        B = apply(dd, Cudd_addPlus, f, A);
        P = Cudd_addMatrixMultiply(dd, A, B, zv, 2); Cudd_Ref(P); showadd(dd, "matmul", P); Cudd_RecursiveDeref(dd, P);
        P = Cudd_addTimesPlus(dd, A, B, zv, 2); Cudd_Ref(P); showadd(dd, "timesplus", P); Cudd_RecursiveDeref(dd, P);
        P = Cudd_addTriangle(dd, A, B, zv, 2); Cudd_Ref(P); showadd(dd, "triangle", P); Cudd_RecursiveDeref(dd, P);
        { DdNode *bx[2] = {Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 2)}, *by[2] = {Cudd_bddIthVar(dd, 1), Cudd_bddIthVar(dd, 3)};
          P = Cudd_addHamming(dd, bx, by, 2); } Cudd_Ref(P); showadd(dd, "hamming", P); Cudd_RecursiveDeref(dd, P);
        P = Cudd_addSwapVariables(dd, f, xv, yv, 2); Cudd_Ref(P); showadd(dd, "swapvars", P); Cudd_RecursiveDeref(dd, P);
        Cudd_RecursiveDeref(dd, A); Cudd_RecursiveDeref(dd, B);
    }
    t = Cudd_addCompose(dd, f, x[5], 0); Cudd_Ref(t); showadd(dd, "compose", t); Cudd_RecursiveDeref(dd, t);
    /* Cudd_addRestrict: care sets as 0-1 ADDs. */
    {
        DdNode *c = apply(dd, Cudd_addOr, x[0], x[3]);
        t = Cudd_addRestrict(dd, f, c); Cudd_Ref(t); showadd(dd, "restrict(f, x0|x3)", t); Cudd_RecursiveDeref(dd, t);
        t = Cudd_addRestrict(dd, g, c); Cudd_Ref(t); showadd(dd, "restrict(g, x0|x3)", t); Cudd_RecursiveDeref(dd, t);
        t = Cudd_addRestrict(dd, f, x[5]); Cudd_Ref(t); showadd(dd, "restrict(f, x5)", t); Cudd_RecursiveDeref(dd, t);
        h = apply(dd, Cudd_addTimes, x[1], x[2]);
        t = Cudd_addRestrict(dd, g, h); Cudd_Ref(t); showadd(dd, "restrict(g, x1x2) disjoint", t); Cudd_RecursiveDeref(dd, t);
        Cudd_RecursiveDeref(dd, h);
        Cudd_RecursiveDeref(dd, c);
    }
    h = apply(dd, Cudd_addDivide, f, c3);
    t = Cudd_addRoundOff(dd, h, 2); Cudd_Ref(t); showadd(dd, "roundoff", t);
    Cudd_RecursiveDeref(dd, t); Cudd_RecursiveDeref(dd, h);
    printf("epsilon=%g\n", Cudd_ReadEpsilon(dd));
    Cudd_PrintDebug(dd, g, N, 2);

    Cudd_RecursiveDeref(dd, f); Cudd_RecursiveDeref(dd, g);
    Cudd_RecursiveDeref(dd, c3); Cudd_RecursiveDeref(dd, c5);
    counters(dd, "end");
    quit(dd);
    return 0;
}
