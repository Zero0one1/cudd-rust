/* CD-125: cuddInitTable allocates the DdManager with malloc and never initialises the
** application-hook field dd->hooks, so Cudd_ReadApplicationHook on a fresh manager returns
** whatever the heap held (uninitialised read).
** C location: src_c/cudd/cuddTable.c:348 (unique = ALLOC(DdManager,1); hooks never set),
**             src_c/cudd/cuddAPI.c:3945 (Cudd_ReadApplicationHook returns dd->hooks).
** Trigger: fill a freed heap block of sizeof(DdManager) bytes with 0xA5, then Cudd_Init (glibc
** hands the same block back) and read the hook.
** Expected: NULL (no hook was set). valgrind also reports the uninitialised read on a plain
** Cudd_Init + Cudd_ReadApplicationHook.
*/
//@ build: plain
//@ expect: CD-125 REPRODUCED
#include "repro.h"
#include "cuddInt.h"

int main(void) {
    size_t sz = sizeof(DdManager);
    void *junk = malloc(sz);
    memset(junk, 0xA5, sz);
    __asm__ volatile("" : : "r"(junk) : "memory"); /* keep the stores (no dead-store elimination) */
    free(junk);
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    void *h = Cudd_ReadApplicationHook(dd);
    printf("sizeof(DdManager) = %zu, manager %s the dirtied block\n", sz, (void *) dd == junk ? "reuses" : "does not reuse");
    printf("Cudd_ReadApplicationHook(fresh manager) = %p (expected (nil))\n", h);
    cd_result("CD-125", h != NULL, "dd->hooks is not initialised by Cudd_Init");
    Cudd_Quit(dd);
    return 0;
}
