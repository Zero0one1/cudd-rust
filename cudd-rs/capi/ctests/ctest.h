/* Helpers for the cudd-capi differential C programs.
 *
 * Every program uses only cudd.h. It is built twice, against libcudd (C) and
 * against libcudd_capi (Rust port), and both outputs are compared
 * (run_diff.sh). Programs print only deterministic data: results of
 * computations, DAG sizes, node counts, minterm listings and variable
 * orders; no addresses or times. */
#ifndef CTEST_H
#define CTEST_H

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "cudd.h"

#define CHECK(x) do { if (!(x)) { printf("CHECK FAILED %s:%d: %s\n", __FILE__, __LINE__, #x); fflush(stdout); exit(2); } } while (0)

/* Unique-table and GC counters that must agree between C and Rust. */
static void counters(DdManager *dd, const char *tag)
{
    printf("[%s] nodes=%ld keys=%u dead=%u size=%d zsize=%d gc=%d reord=%d\n",
           tag, Cudd_ReadNodeCount(dd), Cudd_ReadKeys(dd), Cudd_ReadDead(dd),
           Cudd_ReadSize(dd), Cudd_ReadZddSize(dd),
           Cudd_ReadGarbageCollections(dd), Cudd_ReadReorderings(dd));
}

/* A BDD/ADD summary: DAG size, minterms over n vars, and its cover. */
static void show(DdManager *dd, const char *name, DdNode *f, int n)
{
    CHECK(f != NULL);
    printf("%s: dag=%d minterms=%.0f paths=%.0f leaves=%d\n", name,
           Cudd_DagSize(f), Cudd_CountMinterm(dd, f, n), Cudd_CountPath(f),
           Cudd_CountLeaves(f));
    fflush(stdout);
    Cudd_PrintMinterm(dd, f);
    fflush(stdout);
}

static void order(DdManager *dd, const char *tag)
{
    int i;
    printf("[%s] order:", tag);
    for (i = 0; i < Cudd_ReadSize(dd); i++)
        printf(" %d", Cudd_ReadInvPerm(dd, i));
    printf("\n");
}

static void zorder(DdManager *dd, const char *tag)
{
    int i;
    printf("[%s] zorder:", tag);
    for (i = 0; i < Cudd_ReadZddSize(dd); i++)
        printf(" %d", Cudd_ReadInvPermZdd(dd, i));
    printf("\n");
}

static void quit(DdManager *dd)
{
    int bad = Cudd_CheckZeroRef(dd);
    printf("CheckZeroRef=%d DebugCheck=%d\n", bad, Cudd_DebugCheck(dd));
    fflush(stdout);
    Cudd_Quit(dd);
}

#endif
