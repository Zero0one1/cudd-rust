/* CD-016: Mtr_FindGroup walks root's children with `node = node->younger` while
** low >= node->low + node->size, without checking for the end of the list. A range that lies
** after the last child (but inside root) dereferences NULL.
** C location: src_c/mtr/mtrGroup.c:410-413 (Mtr_FindGroup).
*/
//@ build: plain
//@ expect: CD-016 REPRODUCED
#include "repro.h"
#include "mtr.h"

static void run(void *arg) {
    (void) arg;
    MtrNode *root = Mtr_InitGroupTree(0, 10);
    Mtr_MakeGroup(root, 0, 2, MTR_DEFAULT); /* one child [0, 2) */
    MtrNode *g = Mtr_FindGroup(root, 5, 2); /* [5, 7): inside root, after the last child */
    printf("Mtr_FindGroup(root, 5, 2) = %p\n", (void *) g);
}

int main(void) {
    cd_outcome o = repro_child(run, NULL, 20);
    printf("child %s (expected: normal exit, Mtr_FindGroup returns NULL)\n", cd_describe(o));
    cd_result("CD-016", o.sig == SIGSEGV || o.sig == SIGBUS, "Mtr_FindGroup dereferences NULL: %s", cd_describe(o));
    return 0;
}
