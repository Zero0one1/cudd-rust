/* CD-019: Mtr_MakeGroup advances `last` over the children that end inside the new group, but never
** checks whether the next child starts inside it. A new group that partially overlaps a later
** sibling is therefore accepted, and the tree has overlapping groups.
** C location: src_c/mtr/mtrGroup.c:241-245 (Mtr_MakeGroup, missing cut test after the loop).
*/
//@ build: plain
//@ expect: CD-019 REPRODUCED
#include "repro.h"
#include "mtr.h"

int main(void) {
    MtrNode *root = Mtr_InitGroupTree(0, 8);
    MtrNode *a = Mtr_MakeGroup(root, 0, 3, MTR_DEFAULT); /* [0,3) */
    MtrNode *b = Mtr_MakeGroup(root, 3, 3, MTR_DEFAULT); /* [3,6) */
    MtrNode *c = Mtr_MakeGroup(root, 0, 5, MTR_DEFAULT); /* [0,5): cuts [3,6), must be rejected */
    printf("[0,3): %s, [3,6): %s, [0,5): %s (expected NULL)\n", a ? "ok" : "NULL", b ? "ok" : "NULL", c ? "accepted" : "NULL");
    printf("tree: "); fflush(stdout);
    Mtr_PrintGroups(root, 0);
    printf("\n");
    cd_result("CD-019", c != NULL, "a group overlapping a later sibling is accepted");
    return 0;
}
