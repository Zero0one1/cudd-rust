/* CD-020: EpdGetExponentDecimal and EpdGetString format a double with "%E"/"%e" and then use
** strstr(str, "E"/"e") without checking for NULL. For a value printed without an exponent
** ("NAN", "INF", "nan", "inf") the NULL pointer is dereferenced. EpdGetString reaches this for
** NaNs other than the one pattern IsNanDouble recognises, and for binary exponents near -1074,
** where EpdPow2Decimal's pow(2, n) underflows to 0 and the decimal mantissa becomes inf/NaN.
** C locations: src_c/epd/epd.c:892-894 (EpdGetExponentDecimal), src_c/epd/epd.c:121-125
** (EpdGetString), src_c/epd/epd.c:1021-1033 (IsNanDouble: only sign=1 quiet NaN with zero payload).
*/
//@ build: plain
//@ expect: CD-020 REPRODUCED: EpdGetExponentDecimal
//@ expect: CD-020 REPRODUCED: EpdGetString
#include <math.h>
#include "repro.h"
#include "epd.h"
#include "epdInt.h"

static void exp_nan(void *arg) {
    (void) arg;
    printf("EpdGetExponentDecimal(NAN) = %d\n", EpdGetExponentDecimal(NAN));
}

static void str_tiny(void *arg) {
    (void) arg;
    EpDouble e; char buf[64];
    e.type.value = 1.0;
    e.exponent = -1074; /* 2^-1074, a valid (subnormal-sized) EpDouble value */
    EpdGetString(&e, buf);
    printf("EpdGetString(2^-1074) = %s\n", buf);
}

int main(void) {
    cd_outcome a = repro_child(exp_nan, NULL, 20);
    printf("EpdGetExponentDecimal(NAN): child %s (expected a defined result)\n", cd_describe(a));
    cd_result("CD-020", a.sig != 0, "EpdGetExponentDecimal: %s", cd_describe(a));
    cd_outcome b = repro_child(str_tiny, NULL, 20);
    printf("EpdGetString(2^-1074): child %s (expected \"4.940656e-324\")\n", cd_describe(b));
    cd_result("CD-020", b.sig != 0, "EpdGetString: %s", cd_describe(b));
    return 0;
}
