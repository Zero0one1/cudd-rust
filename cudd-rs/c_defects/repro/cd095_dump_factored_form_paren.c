/* CD-095: Cudd_DumpFactoredForm closes a parenthesised ELSE factor with "(" instead of ")", so
** the output is not a valid expression (unbalanced parentheses). Cudd_FactoredFormString, the
** string version of the same routine, writes ")".
** C location: src_c/cudd/cuddExport.c:1387 (ddDoDumpFactoredForm); compare :1478
** (ddDoFactoredFormString).
*/
//@ build: plain
//@ expect: CD-095 REPRODUCED
#include "repro.h"
#include "cudd.h"

static int balance(const char *s) {
    int d = 0;
    for (; *s; s++) d += (*s == '(') - (*s == ')');
    return d;
}

int main(void) {
    DdManager *dd = Cudd_Init(3, 0, 256, 4096, 0);
    DdNode *a = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 1), Cudd_bddIthVar(dd, 2)); Cudd_Ref(a);
    DdNode *f = Cudd_bddXnor(dd, Cudd_bddIthVar(dd, 0), a); Cudd_Ref(f); /* x0 ? x1x2 : !(x1x2) */
    char buf[512] = {0};
    FILE *fp = fmemopen(buf, sizeof buf - 1, "w");
    Cudd_DumpFactoredForm(dd, 1, &f, NULL, NULL, fp);
    fclose(fp);
    char *s = Cudd_FactoredFormString(dd, f, NULL);
    printf("Cudd_DumpFactoredForm:   %s\n", buf);
    printf("Cudd_FactoredFormString: %s\n", s);
    printf("parenthesis balance: dump %d, string %d (expected 0 and 0)\n", balance(buf), balance(s));
    cd_result("CD-095", balance(buf) != 0 && balance(s) == 0, "the dump closes a factor with '('");
    return 0;
}
