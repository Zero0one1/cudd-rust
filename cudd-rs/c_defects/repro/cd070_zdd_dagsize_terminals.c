/* CD-070: Cudd_zddDagSize is documented as duplicating Cudd_DagSize ("@deprecated This function
** duplicates Cudd_DagSize"), but its recursion returns 0 for constants, so terminals are not
** counted (Cudd_DagSize counts them).
** C location: src_c/cudd/cuddZddMisc.c:93-94 (doc), :224-225 (cuddZddDagInt: constants count 0).
*/
//@ build: plain
//@ expect: CD-070 REPRODUCED
#include "repro.h"
#include "cudd.h"

int main(void) {
    DdManager *dd = Cudd_Init(0, 2, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *e = Cudd_ReadOne(dd);                                /* {{}} */
    DdNode *s = Cudd_zddChange(dd, e, 0); Cudd_Ref(s);          /* {{0}} */
    int z1 = Cudd_zddDagSize(e), d1 = Cudd_DagSize(e);
    int z2 = Cudd_zddDagSize(s), d2 = Cudd_DagSize(s);
    printf("{{}}:  Cudd_zddDagSize %d, Cudd_DagSize %d\n", z1, d1);
    printf("{{0}}: Cudd_zddDagSize %d, Cudd_DagSize %d\n", z2, d2);
    cd_result("CD-070", z1 != d1 && z2 != d2, "Cudd_zddDagSize does not count the terminal nodes");
    return 0;
}
