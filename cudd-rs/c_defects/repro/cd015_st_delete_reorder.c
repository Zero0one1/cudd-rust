/* CD-015: in a table created with reorder_flag != 0, FIND_ENTRY moves the found entry to the
** front of its collision list but leaves `last` pointing at the old predecessor link. st_delete
** then executes *last = ptr->next (now the old list head) and frees ptr while bins[] still points
** to it: the chain gets a cycle and a dangling head (use after free).
** CUDD itself never creates such tables (all its tables use ST_DEFAULT_REORDER_FLAG = 0).
** C location: src_c/st/st.c:192-202 (FIND_ENTRY move-to-front), src_c/st/st.c:784-793 (st_delete).
*/
//@ build: san
//@ expect: CD-015 ran
//@ expect: AddressSanitizer: heap-use-after-free
#include "repro.h"
#include "st.h"

int main(void) {
    /* One bin, so all keys collide; reorder flag set. */
    st_table *t = st_init_table_with_params(st_numcmp, st_numhash, 1, 100, 2.0, 1);
    for (long k = 1; k <= 3; k++) st_insert(t, (void *) k, (void *) (10 * k));
    printf("CD-015 ran: 3 keys in one bin, deleting a key that is not first in the chain\n");
    fflush(stdout);
    void *key = (void *) 1L, *val = NULL;
    int d = st_delete(t, &key, &val);
    printf("st_delete -> %d\n", d); fflush(stdout);
    void *v = NULL;
    int found = st_lookup(t, (void *) 2L, &v); /* walks the corrupted chain */
    printf("st_lookup(2) -> %d (expected 1)\n", found);
    return 0;
}
