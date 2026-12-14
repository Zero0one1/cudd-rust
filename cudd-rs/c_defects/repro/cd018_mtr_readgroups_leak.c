/* CD-018: Mtr_ReadGroups returns NULL on an unknown flag letter without freeing the tree it has
** built so far (every other error path calls Mtr_FreeTree(root)).
** C location: src_c/mtr/mtrGroup.c:778-779 (default: return NULL).
*/
//@ build: san
//@ env: ASAN_OPTIONS=detect_leaks=1
//@ expect: CD-018 ran
//@ expect: LeakSanitizer: detected memory leaks
//@ expect: Mtr_(InitGroupTree|AllocNode)
#include "repro.h"
#include "mtr.h"

int main(void) {
    char text[] = "0 2 D\n2 2 X\n"; /* second group has the unknown flag 'X' */
    FILE *fp = fmemopen(text, strlen(text), "r");
    MtrNode *t = Mtr_ReadGroups(fp, 4);
    printf("CD-018 ran: Mtr_ReadGroups -> %s (expected NULL, with the partial tree freed)\n", t ? "tree" : "NULL");
    fflush(stdout);
    fclose(fp);
    return 0;
}
