/* CD-121: the C++ test script compares filtered outputs, but its sed filter contains the invalid
** expression "-e /[0-9][0-9]* ms//" (no command after the address): sed rejects the whole
** command line and prints nothing, so both filtered streams are empty, diff succeeds and
** "ok 1 BDD ADD ZDD basic test" is reported whatever testobj prints. (The intended filter shows
** that cplusplus/test.out is stale, e.g. at line 82 where EpdPrintMinterm prints no newline.)
** C location: src_c/cplusplus/test_obj.test.in:11 (sed_command), :24-28 (pipeline).
** This reproducer runs the script's own comparison (same sed_command, IFS=: expansion) on two
** different files.
** Expected: the comparison fails (exit status 1) for different files.
*/
//@ build: plain
//@ expect: CD-121 REPRODUCED
#include "repro.h"

int main(void) {
    FILE *a = fopen("a.tst", "w"), *b = fopen("b.out", "w");
    fputs("result 1\n", a);
    fputs("result 2 (different)\n", b);
    fclose(a);
    fclose(b);
    FILE *sh = fopen("cmp.sh", "w");
    fputs("sed_command='-r:-e:s/0x[0-9a-f][0-9a-f]*//g:-e:s/dashed//:-e:s/dotted//:-e:s/[0-9][0-9]*.bytes//:-e:/[0-9][0-9]* ms//:-e:/modifiable/,$d'\n"
          "OIFS=$IFS\nIFS=:\n"
          "sed ${sed_command} a.tst > a.f; s1=$?\n"
          "sed ${sed_command} b.out > b.f\n"
          "IFS=$OIFS\n"
          "diff -b a.f b.f > differences; d=$?\n"
          "echo \"sed status $s1, filtered sizes $(wc -c < a.f) $(wc -c < b.f), diff status $d\"\n"
          "exit $d\n", sh);
    fclose(sh);
    int st = system("sh cmp.sh");
    int d = WIFEXITED(st) ? WEXITSTATUS(st) : -1;
    printf("the test's comparison of two different files: diff status %d (expected 1)\n", d);
    cd_result("CD-121", d == 0, "the invalid sed filter makes the testobj comparison pass vacuously");
    return 0;
}
