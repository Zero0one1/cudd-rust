/* ZDDs: set operations, unate products, BDD<->ZDD, ISOP covers, paths,
 * paths (ZDD reordering is in t_zddreord.c). */
#include "ctest.h"

#define NB 5

static void zshow(DdManager *dd, const char *name, DdNode *z)
{
    CHECK(z != NULL);
    printf("%s: zdag=%d count=%d countd=%g minterm=%g\n", name, Cudd_zddDagSize(z),
           Cudd_zddCount(dd, z), Cudd_zddCountDouble(dd, z),
           Cudd_zddCountMinterm(dd, z, Cudd_ReadZddSize(dd)));
    fflush(stdout);
    Cudd_zddPrintMinterm(dd, z);
    fflush(stdout);
}

int main(void)
{
    DdManager *dd = Cudd_Init(NB, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *b[NB], *f, *g, *zf, *zg, *t, *u;
    int i, *path;
    DdGen *gen;

    for (i = 0; i < NB; i++) b[i] = Cudd_bddIthVar(dd, i);
    CHECK(Cudd_zddVarsFromBddVars(dd, 2) == 1);
    printf("zdd vars=%d\n", Cudd_ReadZddSize(dd));
    zorder(dd, "init");

    /* f = b0 b1 + !b2 b3 + b4 */
    t = Cudd_bddAnd(dd, b[0], b[1]); Cudd_Ref(t);
    u = Cudd_bddAnd(dd, Cudd_Not(b[2]), b[3]); Cudd_Ref(u);
    f = Cudd_bddOr(dd, t, u); Cudd_Ref(f);
    Cudd_RecursiveDeref(dd, t); Cudd_RecursiveDeref(dd, u);
    t = Cudd_bddOr(dd, f, b[4]); Cudd_Ref(t); Cudd_RecursiveDeref(dd, f); f = t;
    g = Cudd_bddXor(dd, b[0], b[3]); Cudd_Ref(g);

    /* ISOP covers. */
    t = Cudd_zddIsop(dd, f, f, &zf); Cudd_Ref(t); Cudd_Ref(zf);
    show(dd, "isop bdd(f)", t, NB);
    zshow(dd, "zf", zf);
    Cudd_zddPrintCover(dd, zf);
    Cudd_RecursiveDeref(dd, t);
    t = Cudd_bddIsop(dd, g, g); Cudd_Ref(t); show(dd, "bddIsop(g)", t, NB); Cudd_RecursiveDeref(dd, t);
    t = Cudd_zddIsop(dd, g, g, &zg); Cudd_Ref(t); Cudd_Ref(zg); Cudd_RecursiveDeref(dd, t);
    zshow(dd, "zg", zg);

    /* Set operations on covers. */
    t = Cudd_zddUnion(dd, zf, zg); Cudd_Ref(t); zshow(dd, "union", t); Cudd_RecursiveDerefZdd(dd, t);
    t = Cudd_zddIntersect(dd, zf, zg); Cudd_Ref(t); zshow(dd, "intersect", t); Cudd_RecursiveDerefZdd(dd, t);
    t = Cudd_zddDiff(dd, zf, zg); Cudd_Ref(t); zshow(dd, "diff", t); Cudd_RecursiveDerefZdd(dd, t);
    t = Cudd_zddProduct(dd, zf, zg); Cudd_Ref(t); zshow(dd, "product", t); Cudd_RecursiveDerefZdd(dd, t);
    t = Cudd_zddUnateProduct(dd, zf, zg); Cudd_Ref(t); zshow(dd, "unateproduct", t); Cudd_RecursiveDerefZdd(dd, t);
    t = Cudd_zddWeakDiv(dd, zf, zg); Cudd_Ref(t); zshow(dd, "weakdiv", t); Cudd_RecursiveDerefZdd(dd, t);
    t = Cudd_zddDivide(dd, zf, zg); Cudd_Ref(t); zshow(dd, "divide", t); Cudd_RecursiveDerefZdd(dd, t);
    t = Cudd_zddComplement(dd, zf); Cudd_Ref(t); zshow(dd, "complement", t); Cudd_RecursiveDerefZdd(dd, t);
    t = Cudd_zddSubset1(dd, zf, 0); Cudd_Ref(t); zshow(dd, "subset1", t); Cudd_RecursiveDerefZdd(dd, t);
    t = Cudd_zddSubset0(dd, zf, 0); Cudd_Ref(t); zshow(dd, "subset0", t); Cudd_RecursiveDerefZdd(dd, t);
    t = Cudd_zddChange(dd, zf, 3); Cudd_Ref(t); zshow(dd, "change", t); Cudd_RecursiveDerefZdd(dd, t);
    t = Cudd_zddIte(dd, zf, zg, Cudd_ReadZero(dd)); Cudd_Ref(t); zshow(dd, "ite", t); Cudd_RecursiveDerefZdd(dd, t);
    t = Cudd_MakeBddFromZddCover(dd, zf); Cudd_Ref(t); show(dd, "bddFromCover", t, NB); Cudd_RecursiveDeref(dd, t);

    /* Port. */
    t = Cudd_zddPortFromBdd(dd, g); Cudd_Ref(t); zshow(dd, "portFromBdd(g)", t);
    u = Cudd_zddPortToBdd(dd, t); Cudd_Ref(u); show(dd, "portToBdd", u, NB);
    CHECK(u == g);
    Cudd_RecursiveDeref(dd, u); Cudd_RecursiveDerefZdd(dd, t);

    /* Paths. */
    printf("paths of zf:\n");
    Cudd_zddForeachPath(dd, zf, gen, path) {
        char str[64];
        for (i = 0; i < Cudd_ReadZddSize(dd); i++) printf("%d", path[i]);
        printf("  %s\n", Cudd_zddCoverPathToString(dd, path, str));
    }
    Cudd_zddPrintDebug(dd, zf, Cudd_ReadZddSize(dd), 2);

    Cudd_RecursiveDerefZdd(dd, zf); Cudd_RecursiveDerefZdd(dd, zg);
    Cudd_RecursiveDeref(dd, f); Cudd_RecursiveDeref(dd, g);
    counters(dd, "end");
    quit(dd);
    return 0;
}
