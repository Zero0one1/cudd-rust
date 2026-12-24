/* CD-167: when an entry of the caller's `varnames` array is NULL, the BDD and ADD stores generate
** the name "DUMMY%d" in a 10-byte allocation. (a) "DUMMY10000" needs 11 bytes, so a variable (or
** level) number of 10000 or more overflows the block, by up to 6 bytes. (b) .suppvarnames is
** written first and numbers the names by variable index, .orderedvarnames numbers the remaining
** ones by level: when the order is not 0, 1, 2, ... two variables can get the same name. The names
** stay in the caller's array, and a later DDDMP_VAR_MATCHNAMES load returns another variable's BDD.
** C location: src_c/dddmp/dddmpStoreBdd.c:437-440 (index) and :465-468 (level),
** src_c/dddmp/dddmpStoreAdd.c:430-433 and :458-461.
** Trigger: (a) a manager with 10001 variables, the last one without a name; malloc is replaced so
** that each 10-byte block ends at an inaccessible page, and the store runs in a child process;
** (b) two unnamed variables, order x1 < x0; store x0, load it back by name with the same array.
** Expected: (a) the store returns 1; (b) two different names, and the load returns x0.
** Control: (a) with 10000 variables ("DUMMY9999" fits) the store returns 1.
*/
//@ build: plain
//@ timeout: 60
//@ expect: 10000 variables, BDD store: exited with status 0
//@ expect: 10000 variables, ADD store: exited with status 0
//@ expect: CD-167 REPRODUCED
#include "repro.h"
#include <sys/mman.h>
#include "cudd.h"
#include "dddmp.h"

extern void *__libc_malloc(size_t);
static int guard = 0;

void *malloc(size_t n) {
    if (!guard || n != 10) return __libc_malloc(n);
    size_t pg = (size_t) sysconf(_SC_PAGESIZE);
    char *p = mmap(NULL, 2 * pg, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p == MAP_FAILED || mprotect(p + pg, pg, PROT_NONE) != 0) _exit(4);
    return p + pg - n; /* never freed: the name stays in varnames[] */
}

typedef struct { int nvars, add; } job;

static void store(void *arg) {
    job *j = arg;
    int n = j->nvars;
    DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    char **names = calloc(n, sizeof(char *));
    for (int i = 0; i < n - 1; i++) names[i] = "v";
    DdNode *f = j->add ? Cudd_addIthVar(dd, n - 1) : Cudd_bddIthVar(dd, n - 1);
    Cudd_Ref(f);
    guard = 1;
    int r = (j->add ? Dddmp_cuddAddStore : Dddmp_cuddBddStore)(
        dd, NULL, f, names, NULL, DDDMP_MODE_TEXT, DDDMP_VARIDS, "cd167.dd", NULL);
    guard = 0;
    _exit(r == 1 ? 0 : 5);
}

int main(void) {
    int bad = 0, good = 0;
    for (int n = 10000; n <= 10001; n++) {
        for (int add = 0; add <= 1; add++) {
            job j = {n, add};
            cd_outcome o = repro_child(store, &j, 30);
            printf("%d variables, %s store: %s\n", n, add ? "ADD" : "BDD", cd_describe(o));
            if (n == 10000) good += o.exited && o.code == 0;
            else bad += o.sig == SIGSEGV;
        }
    }

    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    int order[2] = {1, 0};
    Cudd_ShuffleHeap(dd, order);
    char *names[2] = {NULL, NULL};
    DdNode *x0 = Cudd_bddIthVar(dd, 0), *x1 = Cudd_bddIthVar(dd, 1);
    Dddmp_cuddBddStore(dd, NULL, x0, names, NULL, DDDMP_MODE_TEXT, DDDMP_VARIDS, "cd167_x0.bdd", NULL);
    DdNode *g = Dddmp_cuddBddLoad(dd, DDDMP_VAR_MATCHNAMES, names, NULL, NULL, DDDMP_MODE_TEXT,
                                  "cd167_x0.bdd", NULL);
    int dup = strcmp(names[0], names[1]) == 0;
    printf("order x1 < x0: names \"%s\" and \"%s\"; x0 stored, loaded by name: %s\n", names[0], names[1],
           g == x0 ? "x0" : g == x1 ? "x1" : "something else");
    cd_result("CD-167", good == 2 && bad == 2 && dup && g == x1,
              "generated names overflow their 10-byte block from number 10000 on (%d of 2 stores), "
              "and two variables get the same name (%s)", bad, dup ? names[0] : "no");
    return 0;
}
