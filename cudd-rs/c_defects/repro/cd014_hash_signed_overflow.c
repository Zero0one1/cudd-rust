/* CD-014: several hash functions accumulate val = val * 997 + x in signed int; the multiplication
** overflows (UB) on ordinary inputs. In practice the result is reduced modulo the table size and is
** deterministic, so there is no visible effect (except the INT_MIN case, CD-013).
** C locations: src_c/st/st.c:923 (st_strhash), src_c/cudd/cuddGenCof.c:1885 (MarkCacheHash, used by
** Cudd_bddLICompaction), src_c/cudd/cuddGenetic.c:647 (array_hash, genetic reordering).
*/
//@ build: san
//@ expect: CD-014 ran
//@ expect: st\.c:923.*signed integer overflow
//@ expect: cuddGenCof\.c:188[0-9].*signed integer overflow
//@ expect: cuddGenetic\.c:64[0-9].*signed integer overflow
#include "repro.h"
#include "cudd.h"
#include "st.h"
#include "rnd.h"

int main(void) {
    printf("CD-014 ran\n"); fflush(stdout);
    printf("st_strhash(\"a-longer-signal-name\") = %d\n", st_strhash("a-longer-signal-name", 11));
    fflush(stdout);
    int n = 8;
    DdManager *dd = Cudd_Init(n, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    unsigned seed = 3;
    /* MarkCacheHash hashes the low 32 bits of node addresses: allocate enough nodes (a few MB) that
    ** they exceed INT_MAX / 997 under the sanitizer's allocator too. */
    Cudd_DisableGarbageCollection(dd);
    for (int k = 0; k < 300; k++) { DdNode *junk = cd_rnd_bdd(dd, n, &seed, 50); Cudd_RecursiveDeref(dd, junk); }
    DdNode *f = cd_rnd_bdd(dd, n, &seed, 50), *c = cd_rnd_bdd(dd, n, &seed, 70);
    DdNode *r = Cudd_bddLICompaction(dd, f, c);
    if (r) Cudd_Ref(r);
    printf("Cudd_bddLICompaction -> %s\n", r ? "node" : "NULL"); fflush(stdout);
    int ok = Cudd_ReduceHeap(dd, CUDD_REORDER_GENETIC, 0);
    printf("Cudd_ReduceHeap(GENETIC) -> %d\n", ok);
    return 0;
}
