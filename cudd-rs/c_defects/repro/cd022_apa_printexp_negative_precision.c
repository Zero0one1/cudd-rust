/* CD-022: Cudd_ApaPrintExponential with precision <= 0 computes last = min(first + precision,
** decimalDigits) and reads decimal[last] (and the digit before it), which for a negative enough
** precision lie before the start of the heap array (out-of-bounds read).
** C location: src_c/cudd/cuddApa.c:673 (last), src_c/cudd/cuddApa.c:691-693 (decimal[last]).
*/
//@ build: san
//@ expect: CD-022 ran
//@ expect: AddressSanitizer: heap-buffer-overflow
//@ expect: Cudd_ApaPrintExponential
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdApaNumber a = Cudd_NewApaNumber(2);
    Cudd_ApaSetToLiteral(2, a, 12345);
    printf("CD-022 ran: Cudd_ApaPrintExponential(12345, precision -40)\n"); fflush(stdout);
    int r = Cudd_ApaPrintExponential(stdout, 2, a, -40);
    printf("\n-> %d\n", r);
    return 0;
}
