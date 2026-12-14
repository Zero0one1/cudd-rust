/* CD-152: EpdNormalize treats a subnormal double as if it had the implicit leading 1 bit:
** it overwrites the biased exponent field (0) with EPD_MAX_BIN and adds -1023 to the extended
** exponent, so 0.m * 2^-1022 becomes 1.m * 2^-1023. EpdPow2(n) for n < -1022 and EpdConvert of a
** subnormal therefore return a value that can be off by many orders of magnitude.
** (The zero double, whose exponent field is also 0, is the same bug: CD-021.)
** C location: src_c/epd/epd.c:802-816 (EpdNormalize), reached from EpdConvert (:142-147) and
** EpdPow2 (:758-772, pow(2, n) is subnormal for n < -1022).
** Trigger: EpdPow2(-1030, &e); EpdConvert(DBL_TRUE_MIN, &e).
** Expected: 2^-1030 = 8.691695e-311; 4.940656e-324.
*/
//@ build: plain
//@ expect: CD-152 REPRODUCED
#include "repro.h"
#include <math.h>
#include "epdInt.h"

int main(void) {
    char s1[64], s2[64], w1[64], w2[64];
    EpDouble e;
    double sub = ldexp(1.0, -1074);           /* smallest subnormal */
    EpdPow2(-1030, &e);
    EpdGetString(&e, s1);
    snprintf(w1, sizeof w1, "%e", ldexp(1.0, -1030));
    EpdConvert(sub, &e);
    EpdGetString(&e, s2);
    snprintf(w2, sizeof w2, "%e", sub);
    printf("EpdPow2(-1030) = %s (expected %s)\n", s1, w1);
    printf("EpdConvert(2^-1074) = %s (expected %s)\n", s2, w2);
    /* control: a normal power of two */
    EpdPow2(-1000, &e);
    EpdGetString(&e, s1);
    printf("control EpdPow2(-1000) = %s (expected %e)\n", s1, ldexp(1.0, -1000));
    int bad = strcmp(s2, w2) != 0;
    EpdPow2(-1030, &e);
    EpdGetString(&e, s1);
    bad |= strcmp(s1, w1) != 0;
    cd_result("CD-152", bad, "subnormal values are normalised as 1.m * 2^-1023 (EpdPow2(-1030) = %s, expected %s)", s1, w1);
    return 0;
}
