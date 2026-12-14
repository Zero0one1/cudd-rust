/* CD-153: the epd NaN tests recognise only one NaN bit pattern, the negative quiet NaN with a zero
** payload (x86's "default NaN", 0xfff8000000000000). Any other NaN, e.g. the positive quiet NaN of
** the C NAN macro, strtod("nan") or a NaN with a payload, is treated as a finite number:
** EpdConvert(+NaN) normalises it to 1.5 * 2^1024 and EpdGetString prints "2.696540e+308";
** EpdIsNan returns 0. An EpDouble holding a raw +NaN makes EpdGetString fail its assertion.
** C location: src_c/epd/epd.c:1021-1034 (IsNanDouble: `sign == 1`), :1041-1053 (IsNanOrInfDouble),
** :802-816 (EpdNormalize), :104-118 (EpdGetString).
** Trigger: EpdConvert(NAN, &e); EpdGetString(&e, s); EpdIsNan(&e).
** Expected: "NaN", EpdIsNan = 1 (as for -NaN).
*/
//@ build: plain
//@ expect: CD-153 REPRODUCED
#include "repro.h"
#include <math.h>
#include "epdInt.h"

static void raw_nan(void *arg) {
    (void) arg;
    char s[64];
    EpDouble e;
    e.type.value = NAN;
    e.exponent = 0;
    EpdGetString(&e, s);
    printf("raw +NaN: EpdGetString = %s\n", s);
}

int main(void) {
    char sp[64], sn[64];
    EpDouble e;
    EpdConvert(-NAN, &e);
    EpdGetString(&e, sn);
    printf("control EpdConvert(-NaN): %s, EpdIsNan = %d\n", sn, EpdIsNan(&e));
    EpdConvert(NAN, &e);
    EpdGetString(&e, sp);
    int isnan_p = EpdIsNan(&e);
    printf("EpdConvert(+NaN): %s, EpdIsNan = %d (expected NaN, 1)\n", sp, isnan_p);
    cd_outcome o = repro_child(raw_nan, NULL, 10);
    printf("EpdGetString of a raw +NaN: %s\n", cd_describe(o));
    cd_result("CD-153", strcmp(sp, "NaN") != 0 && !isnan_p,
              "+NaN is not recognised as NaN: EpdConvert(+NaN) prints %s, EpdIsNan = %d", sp, isnan_p);
    return 0;
}
