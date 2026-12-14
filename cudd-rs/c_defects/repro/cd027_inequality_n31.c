/* CD-027: Cudd_Inequality with N = 31 evaluates `1 << N` (signed overflow, UB). On x86-64 the
** value is INT_MIN, so the terminal-case range test is wrong: x - y >= INT_MIN holds for all
** 31-bit x, y, but C returns the constant 0.
** C location: src_c/cudd/cuddPriority.c:737-738 (Inequality; also 925 in Disequality and the
** loop bounds at 761 / 948).
** Note: PROGRESS (V-panic) also lists c - 1 / c + 1 overflow for INT_MIN / INT_MAX; in C the
** terminal case returns before that arithmetic for N <= 30 (UBSan clean), so that part was a
** port-only issue.
*/
//@ build: plain
//@ expect: CD-027 REPRODUCED
#include <limits.h>
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x[31], *y[31];
    for (int i = 0; i < 31; i++) { x[i] = Cudd_bddNewVar(dd); y[i] = Cudd_bddNewVar(dd); }
    DdNode *one = Cudd_ReadOne(dd), *zero = Cudd_Not(one);
    DdNode *a = Cudd_Inequality(dd, 31, INT_MIN, x, y);
    DdNode *b = Cudd_Inequality(dd, 30, INT_MIN, x, y);
    const char *sa = a == one ? "1" : a == zero ? "0" : a ? "non-constant" : "NULL";
    const char *sb = b == one ? "1" : b == zero ? "0" : b ? "non-constant" : "NULL";
    printf("Inequality(N=30, c=INT_MIN) = %s (expected 1)\n", sb);
    printf("Inequality(N=31, c=INT_MIN) = %s (expected 1)\n", sa);
    cd_result("CD-027", b == one && a == zero, "N = 31 gives the constant 0 for x - y >= INT_MIN");
    Cudd_Quit(dd);
    return 0;
}
