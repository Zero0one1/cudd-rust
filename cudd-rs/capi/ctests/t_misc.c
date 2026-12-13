/* Everything else: dumps with names, printing, decompositions, counting
 * (APA, EPD), approximation/subsetting, equation solving, random picks,
 * two managers with bddTransfer, streams, callbacks. */
#define _GNU_SOURCE
#include "ctest.h"

#define N 8

static int term_calls = 0;
static int never_terminate(const void *arg)
{
    term_calls++;
    (void) arg;
    return 0;
}

int main(void)
{
    DdManager *dd = Cudd_Init(N, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x[N], *f, *g, *t, **parts;
    const char *inames[N] = {"x0", "x1", "x2", "x3", "x4", "x5", "x6", "x7"};
    const char *onames[2] = {"F", "G"};
    int i, k, n;

    for (i = 0; i < N; i++) x[i] = Cudd_bddIthVar(dd, i);
    Cudd_RegisterTerminationCallback(dd, never_terminate, NULL);
    Cudd_SetApplicationHook(dd, (void *) &term_calls);
    CHECK(Cudd_ReadApplicationHook(dd) == (void *) &term_calls);

    /* f = majority(x0,x1,x2) xor (x3 & (x4 | x5)) | x6 x7 */
    {
        DdNode *m01 = Cudd_bddAnd(dd, x[0], x[1]); Cudd_Ref(m01);
        DdNode *m02 = Cudd_bddAnd(dd, x[0], x[2]); Cudd_Ref(m02);
        DdNode *m12 = Cudd_bddAnd(dd, x[1], x[2]); Cudd_Ref(m12);
        DdNode *a = Cudd_bddOr(dd, m01, m02); Cudd_Ref(a);
        DdNode *maj = Cudd_bddOr(dd, a, m12); Cudd_Ref(maj);
        DdNode *o45 = Cudd_bddOr(dd, x[4], x[5]); Cudd_Ref(o45);
        DdNode *b = Cudd_bddAnd(dd, x[3], o45); Cudd_Ref(b);
        DdNode *c = Cudd_bddXor(dd, maj, b); Cudd_Ref(c);
        DdNode *d = Cudd_bddAnd(dd, x[6], x[7]); Cudd_Ref(d);
        f = Cudd_bddOr(dd, c, d); Cudd_Ref(f);
        g = Cudd_bddAnd(dd, maj, Cudd_Not(d)); Cudd_Ref(g);
        Cudd_RecursiveDeref(dd, m01); Cudd_RecursiveDeref(dd, m02); Cudd_RecursiveDeref(dd, m12);
        Cudd_RecursiveDeref(dd, a); Cudd_RecursiveDeref(dd, maj); Cudd_RecursiveDeref(dd, o45);
        Cudd_RecursiveDeref(dd, b); Cudd_RecursiveDeref(dd, c); Cudd_RecursiveDeref(dd, d);
    }
    show(dd, "f", f, N);
    show(dd, "g", g, N);

    /* Dumps (to stdout, interleaved with printf). */
    {
        DdNode *fg[2] = {f, g};
        char *s;
        printf("--- blif\n"); fflush(stdout);
        CHECK(Cudd_DumpBlif(dd, 2, fg, inames, onames, (char *) "model", stdout, 0));
        printf("--- dot\n"); fflush(stdout);
        CHECK(Cudd_DumpDot(dd, 2, fg, inames, onames, stdout));
        printf("--- factored\n"); fflush(stdout);
        CHECK(Cudd_DumpFactoredForm(dd, 2, fg, inames, onames, stdout));
        printf("\n--- davinci\n"); fflush(stdout);
        CHECK(Cudd_DumpDaVinci(dd, 1, fg, inames, onames, stdout));
        printf("\n--- ddcal\n"); fflush(stdout);
        CHECK(Cudd_DumpDDcal(dd, 1, fg, inames, onames, stdout));
        s = Cudd_FactoredFormString(dd, g, inames);
        printf("--- string: %s\n", s);
        free(s);
        printf("--- debug\n"); fflush(stdout);
        Cudd_PrintDebug(dd, f, N, 3);
        Cudd_PrintSummary(dd, f, N, 0);
        Cudd_bddPrintCover(dd, g, f);
        printf("sharing=%d\n", Cudd_SharingSize(fg, 2));
        /* Name arrays only as long as the support needs (C reads only
         * the names of variables that occur), as cuddObj's testBdd5 does. */
        {
            DdNode *s01 = Cudd_bddAnd(dd, x[0], Cudd_Not(x[1])); Cudd_Ref(s01);
            const char *two[2] = {"p", "q"};
            const char *out1[1] = {"S"};
            char *str;
            printf("--- short names\n"); fflush(stdout);
            CHECK(Cudd_DumpDot(dd, 1, &s01, two, out1, stdout));
            CHECK(Cudd_DumpBlif(dd, 1, &s01, two, out1, (char *) "m2", stdout, 0));
            CHECK(Cudd_DumpFactoredForm(dd, 1, &s01, two, out1, stdout));
            str = Cudd_FactoredFormString(dd, s01, two);
            printf("\nstring: %s\n", str);
            free(str);
            Cudd_RecursiveDeref(dd, s01);
        }

    }

    /* Decompositions. */
    {
        struct { const char *name; int (*fn)(DdManager *, DdNode *, DdNode ***); } dec[] = {
            {"approxconj", Cudd_bddApproxConjDecomp}, {"approxdisj", Cudd_bddApproxDisjDecomp},
            {"iterconj", Cudd_bddIterConjDecomp}, {"iterdisj", Cudd_bddIterDisjDecomp},
            {"genconj", Cudd_bddGenConjDecomp}, {"gendisj", Cudd_bddGenDisjDecomp},
            {"varconj", Cudd_bddVarConjDecomp}, {"vardisj", Cudd_bddVarDisjDecomp},
        };
        for (k = 0; k < 8; k++) {
            n = dec[k].fn(dd, f, &parts);
            printf("%s: %d parts:", dec[k].name, n);
            for (i = 0; i < n; i++) {
                printf(" %d", Cudd_DagSize(parts[i]));
                Cudd_RecursiveDeref(dd, parts[i]);
            }
            printf("\n");
            if (n > 0) free(parts);
        }
    }

    /* Counting. */
    {
        int digits;
        DdApaNumber apa = Cudd_ApaCountMinterm(dd, f, 40, &digits);
        char *s;
        printf("apa digits=%d: ", digits); fflush(stdout);
        Cudd_ApaPrintDecimal(stdout, digits, apa); printf(" / "); fflush(stdout);
        Cudd_ApaPrintHex(stdout, digits, apa); printf(" / "); fflush(stdout);
        Cudd_ApaPrintExponential(stdout, digits, apa, 6); printf("\n"); fflush(stdout);
        s = Cudd_ApaStringDecimal(digits, apa); printf("string=%s\n", s); free(s);
        Cudd_FreeApaNumber(apa);
        Cudd_ApaPrintMinterm(stdout, dd, f, 40);
        Cudd_ApaPrintMintermExp(stdout, dd, f, 40, 6);
        Cudd_ApaPrintDensity(stdout, dd, f, 40);
        fflush(stdout);
        Cudd_EpdPrintMinterm(dd, f, 1200);
        fflush(stdout);
        {
            double *cof = Cudd_CofMinterm(dd, f);
            printf("cofminterm:");
            for (i = 0; i <= N; i++) printf(" %.4f", cof[i]);
            printf("\n");
            free(cof);
        }
        printf("correlation=%g\n", Cudd_bddCorrelation(dd, f, g));
    }

    /* Approximations and subsetting. */
    t = Cudd_SubsetHeavyBranch(dd, f, N, 6); Cudd_Ref(t); show(dd, "subsetHB", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_SupersetHeavyBranch(dd, f, N, 6); Cudd_Ref(t); show(dd, "supersetHB", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_SubsetShortPaths(dd, f, N, 6, 0); Cudd_Ref(t); show(dd, "subsetSP", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_UnderApprox(dd, f, N, 6, 0, 1.0); Cudd_Ref(t); show(dd, "underapprox", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_RemapOverApprox(dd, f, N, 6, 1.0); Cudd_Ref(t); show(dd, "remapover", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_BiasedUnderApprox(dd, f, g, N, 6, 1.0, 0.5); Cudd_Ref(t); show(dd, "biasedunder", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_bddClippingAnd(dd, f, g, 3, 0); Cudd_Ref(t); show(dd, "clipand", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_SubsetCompress(dd, f, N, 5); Cudd_Ref(t); show(dd, "subsetcompress", t, N); Cudd_RecursiveDeref(dd, t);
    t = Cudd_Decreasing(dd, f, 6); printf("decreasing x6: %d\n", t == Cudd_ReadOne(dd));
    t = Cudd_Increasing(dd, f, 6); printf("increasing x6: %d\n", t == Cudd_ReadOne(dd));
    printf("vardependent=%d essential:", Cudd_bddVarIsDependent(dd, f, x[0]));
    t = Cudd_FindEssential(dd, g); Cudd_Ref(t); show(dd, "essential(g)", t, N); Cudd_RecursiveDeref(dd, t);

    /* Equation solving: F(x,y)=0 with y = x6,x7. */
    {
        DdNode *Y = Cudd_bddAnd(dd, x[6], x[7]), *G[2], *sol; Cudd_Ref(Y);
        int *yIndex = NULL;
        DdNode *F = Cudd_bddXor(dd, x[6], x[0]); Cudd_Ref(F);
        sol = Cudd_SolveEqn(dd, F, Y, G, &yIndex, 2); Cudd_Ref(sol);
        show(dd, "consistency", sol, N);
        for (i = 0; i < 2; i++) { printf("yIndex[%d]=%d\n", i, yIndex[i]); show(dd, "G", G[i], N); }
        t = Cudd_VerifySol(dd, F, G, yIndex, 2); Cudd_Ref(t); show(dd, "verify", t, N); Cudd_RecursiveDeref(dd, t);
        for (i = 0; i < 2; i++) Cudd_RecursiveDeref(dd, G[i]);
        /* Cudd_VerifySol frees yIndex. */
        Cudd_RecursiveDeref(dd, sol); Cudd_RecursiveDeref(dd, F); Cudd_RecursiveDeref(dd, Y);
    }

    /* Random picks (Cudd_Random is bit-exact). */
    Cudd_Srandom(dd, 42);
    printf("random:");
    for (i = 0; i < 5; i++) printf(" %d", (int) Cudd_Random(dd));
    printf("\n");
    {
        DdNode **ms = Cudd_bddPickArbitraryMinterms(dd, f, x, N, 4);
        for (i = 0; i < 4; i++) { Cudd_Ref(ms[i]); show(dd, "pick", ms[i], N); Cudd_RecursiveDeref(dd, ms[i]); }
        free(ms);
        t = Cudd_SplitSet(dd, f, x, N, 10.0); Cudd_Ref(t); show(dd, "splitset", t, N); Cudd_RecursiveDeref(dd, t);
    }

    /* Two managers. */
    {
        DdManager *d2 = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
        DdNode *f2;
        for (i = 0; i < N; i++) Cudd_bddNewVarAtLevel(d2, 0);
        f2 = Cudd_bddTransfer(dd, d2, f); Cudd_Ref(f2);
        show(d2, "transferred", f2, N);
        order(d2, "d2");
        Cudd_RecursiveDeref(d2, f2);
        quit(d2);
    }

    /* Streams: redirect the manager's stdout to a memory stream. */
    {
        char *buf = NULL;
        size_t len = 0;
        FILE *fp = open_memstream(&buf, &len);
        FILE *old = Cudd_ReadStdout(dd);
        CHECK(fp != NULL);
        CHECK(old == stdout && Cudd_ReadStderr(dd) == stderr);
        Cudd_SetStdout(dd, fp);
        CHECK(Cudd_ReadStdout(dd) == fp);
        Cudd_PrintMinterm(dd, g);
        Cudd_SetStdout(dd, old);
        fclose(fp);
        printf("captured %zu bytes:\n%s", len, buf);
        free(buf);
    }

    printf("errorcode=%d terminated? calls>0=%d\n", Cudd_ReadErrorCode(dd), term_calls > 0);
    Cudd_UnregisterTerminationCallback(dd);
    Cudd_RecursiveDeref(dd, f);
    Cudd_RecursiveDeref(dd, g);
    counters(dd, "end");
    quit(dd);
    return 0;
}
