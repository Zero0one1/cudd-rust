/* V-gaps repro: Cudd_addApply crashes when cuddUniqueConst fails inside the
** operator's terminal case (both operands constant). The NULL is read as
** "not a terminal case" and cuddAddApplyRecur recurses into the constants.
** Build: cc -O0 -g -DHAVE_CONFIG_H -I$CBUILD -I$SRC/cudd -I$SRC/st -I$SRC/mtr -I$SRC/epd -I$SRC/util \
**        apply_const_oom.c $PREFIX/lib/libcudd.a -lm */
#include <stdio.h>
#include "cuddInt.h"

static void cut(DdManager *dd, int keep) {
    DdNode *p; int k = 0;
    if (keep == 0) { dd->nextFree = NULL; return; }
    for (p = dd->nextFree; p != NULL; p = p->next) if (++k == keep) { p->next = NULL; break; }
}

int main(int argc, char **argv) {
    int keep;
    for (keep = 0; keep < 40; keep++) {
        DdManager *dd = Cudd_Init(2, 0, 256, 4096, 0);
        DdNode *x = Cudd_addIthVar(dd, 0); Cudd_Ref(x);
        DdNode *y = Cudd_addIthVar(dd, 1); Cudd_Ref(y);
        DdNode *two = Cudd_addConst(dd, 2.0); Cudd_Ref(two);
        DdNode *f = Cudd_addApply(dd, Cudd_addPlus, x, two); Cudd_Ref(f);   /* leaves 2, 3 */
        DdNode *g = Cudd_addApply(dd, Cudd_addTimes, y, two); Cudd_Ref(g);  /* leaves 0, 2 */
        cut(dd, keep);
        Cudd_SetMaxLive(dd, 0);
        printf("keep %d: ", keep); fflush(stdout);
        DdNode *r = Cudd_addApply(dd, Cudd_addPlus, f, g);
        printf("%s error %d\n", r ? "ok" : "NULL", Cudd_ReadErrorCode(dd)); fflush(stdout);
        if (r) break;
        Cudd_Quit(dd);
    }
    return 0;
}
