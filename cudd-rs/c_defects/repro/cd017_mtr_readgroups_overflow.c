/* CD-017: Mtr_ReadGroups reads the flag token with fscanf("%s") into char attrib[33]: a token longer
** than 32 characters overflows the stack buffer. The later check strlen(attrib) > 32 comes too late
** (and gcc -O2 removes it because a longer string would already be UB, so the plain -O2 build of
** libcudd.a accepts some 33-36 character tokens instead of rejecting them).
** C location: src_c/mtr/mtrGroup.c:742 (fscanf "%d %d %s"), src_c/mtr/mtrGroup.c:751 (length check).
*/
//@ build: san
//@ expect: CD-017 ran
//@ expect: AddressSanitizer: stack-buffer-overflow
//@ expect: Mtr_ReadGroups
#include "repro.h"
#include "mtr.h"

int main(void) {
    char text[] = "0 2 DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD\n"; /* 40-character flag token */
    FILE *fp = fmemopen(text, strlen(text), "r");
    printf("CD-017 ran: Mtr_ReadGroups on \"%s\" (expected NULL, token longer than 32)\n", "0 2 D*40");
    fflush(stdout);
    MtrNode *t = Mtr_ReadGroups(fp, 4);
    printf("Mtr_ReadGroups -> %s\n", t ? "tree" : "NULL");
    return 0;
}
