/* CD-170: the dddmp loaders read words with fscanf("%s") into buffers of 500 (CNF clauses: 1000) characters on
** the stack. A longer word in the file overflows the buffer. The store functions write names of any length, so
** files written by dddmp itself can have this effect.
** C location: src_c/dddmp/dddmpUtil.c:237 (DddmpStrArrayRead), src_c/dddmp/dddmpLoad.c:1275, :1290, :1312, :1331,
** src_c/dddmp/dddmpLoadCnf.c:560, :574, :588, :600, :814.
** Trigger: store x0 & x1 with a name of 5000 letters for x1 (Dddmp_cuddBddStore, text mode) and load the file by
** names, in a child process; and load a file that is one word of 5000 letters.
** Expected: the first file loads and gives the same function; the second is rejected.
** Control: a name of 400 letters.
*/
//@ build: plain
//@ timeout: 60
//@ expect: name of 400 letters: exited with status 0
//@ expect: CD-170 REPRODUCED
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

/* n > 0: store and load with a name of n letters; n < 0: load a file with one word of -n letters. */
static void run(void *arg) {
    int n = *(int *) arg, len = n < 0 ? -n : n;
    char *name = malloc(len + 1), *names[2] = {"a", name};
    memset(name, 'b', len);
    name[len] = 0;
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *f = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1));
    Cudd_Ref(f);
    if (n > 0) {
        if (!Dddmp_cuddBddStore(dd, "f", f, names, NULL, DDDMP_MODE_TEXT, DDDMP_VARNAMES, "cd170.bdd", NULL)) _exit(3);
    } else {
        FILE *fp = fopen("cd170.bdd", "w");
        fputs(name, fp);
        fclose(fp);
    }
    DdNode *g = Dddmp_cuddBddLoad(dd, DDDMP_VAR_MATCHNAMES, names, NULL, NULL, DDDMP_MODE_TEXT, "cd170.bdd", NULL);
    _exit(n > 0 ? g != f : g != NULL);
}

int main(void) {
    int n[] = {400, 5000, -5000}, crashed = 0;
    const char *what[] = {"name of 400 letters", "name of 5000 letters", "file with one word of 5000 letters"};
    for (int i = 0; i < 3; i++) {
        cd_outcome o = repro_child(run, &n[i], 15);
        printf("%s: %s\n", what[i], cd_describe(o));
        if (i > 0) crashed += !o.exited;
    }
    if (crashed == 2)
        printf("CD-170 REPRODUCED: a word of 5000 letters crashes the loader, also in a file written by dddmp\n");
    else
        printf("CD-170 NOT REPRODUCED\n");
    return 0;
}
