/* CD-129: Mtr_MakeGroup for a group that already exists nests a duplicate group inside it
** instead of returning the existing one, contrary to its documentation.
** C location: src_c/mtr/mtrGroup.c:203-207 (contained-in-first case recurses into first, which
** then gets a child with the same low/size), :164-175 (leaf case allocates the duplicate).
** Doc (mtrGroup.c:128-129): "If the group already exists, the pointer to its root is returned."
*/
//@ build: plain
//@ expect: CD-129 REPRODUCED
#include "repro.h"
#include <stdint.h>
#include "mtr.h"
#include "mtrInt.h"

int main(void) {
    MtrNode *t = Mtr_InitGroupTree(0, 8);
    MtrNode *g1 = Mtr_MakeGroup(t, 2, 3, MTR_DEFAULT);
    MtrNode *g2 = Mtr_MakeGroup(t, 2, 3, MTR_DEFAULT);
    printf("first call  -> %p (low %d size %d)\n", (void *) g1, g1->low, g1->size);
    printf("second call -> %p (low %d size %d), parent %s first group (expected: same pointer)\n",
           (void *) g2, g2->low, g2->size, g2->parent == g1 ? "is the" : "is not the");
    printf("tree: "); fflush(stdout);
    Mtr_PrintGroups(t, 0);
    printf("\n");
    cd_result("CD-129", g1 != g2 && g2->parent == g1 && g2->low == g1->low && g2->size == g1->size,
              "a second identical Mtr_MakeGroup nests a duplicate group (2,3) inside the existing one");
    Mtr_FreeTree(t);
    return 0;
}
