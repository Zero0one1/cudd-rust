/* CD-128: Cudd_ApaPrintExponential loses the leading digit when rounding carries past it: the
** carry is added to decimal[first - 1] but `first` is not moved back, so the printed mantissa is
** empty and only the exponent remains (9999999 at precision 3 prints "e+06" instead of "1e+07").
** Reachable from Cudd_ApaPrintMintermExp and Cudd_PrintSummary(mode 1) for such minterm counts.
** C location: src_c/cudd/cuddApa.c:713-722 (carry loop), :724-735 (prints from `first`).
** Trigger: Cudd_ApaPrintExponential(fp, 1, {9999999}, p) for p = 1..6.
** Expected: "1e+07" for every p in 1..6 (the value rounds up to 10^7).
*/
//@ build: plain
//@ expect: CD-128 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdApaNumber a = Cudd_NewApaNumber(1);
    Cudd_ApaSetToLiteral(1, a, 9999999);
    int bad = 0;
    for (int p = 1; p <= 6; p++) {
        char *buf = NULL;
        size_t len = 0;
        FILE *fp = open_memstream(&buf, &len);
        int r = Cudd_ApaPrintExponential(fp, 1, a, p);
        fclose(fp);
        printf("precision %d: \"%s\" (returned %d, expected \"1e+07\")\n", p, buf, r);
        if (strcmp(buf, "1e+07") != 0) bad++;
        free(buf);
    }
    cd_result("CD-128", bad == 6, "%d of 6 precisions print a wrong value for 9999999", bad);
    Cudd_FreeApaNumber(a);
    return 0;
}
