/* V-gaps fault injection on the C side (mirror of cudd/src/cudd/fault.rs).
**
** cuddAllocNode checks its limits only when the free list is empty. Cutting
** the free list after `keep` nodes and calling Cudd_SetMaxLive(dd, 0) makes
** allocation number keep + 1 fail with CUDD_TOO_MANY_NODES. The cut-off nodes
** have ref == 0 and stay in their memory chunk; cuddGarbageCollect rebuilds
** the free list from all such nodes, as the Rust port does. Needs cuddInt.h
** (compiled with the config.h of the C build tree). */
#include <stddef.h>
#include "cuddInt.h"

size_t
fault_free_list_len(DdManager const *dd)
{
    size_t n = 0;
    DdNode *p;
    for (p = dd->nextFree; p != NULL; p = p->next) n++;
    return n;
}

size_t
fault_truncate_free_list(DdManager *dd, size_t keep)
{
    size_t k = 0;
    DdNode *p;
    if (keep == 0) {
        dd->nextFree = NULL;
        return 0;
    }
    for (p = dd->nextFree; p != NULL; p = p->next) {
        k++;
        if (k == keep) {
            p->next = NULL;
            break;
        }
    }
    return k;
}

/* sizeof(DdCache): the computed table's share of Cudd_ReadMemoryInUse is
** (Cudd_ReadCacheSlots + 1) * sizeof(DdCache). */
size_t
fault_sizeof_ddcache(void)
{
    return sizeof(DdCache);
}
