/* Build and run (from a scratch dir; config.h is a stub with
   USE_SYSTEM_QSORT undefined, as in the reference build, and
   HAVE_{ASSERT,INTTYPES,STDLIB,STRING,UNISTD}_H, SIZEOF_VOID_P 8,
   SIZEOF_INT 4, SIZEOF_LONG 8 defined to satisfy util.h):
     gcc -O2 -I. -I$SRC_C/util -o driver qsort_diff_driver.c $SRC_C/util/ucbqsort.c
     ./driver > c_out.txt
     (cd kani && QSORT_C_OUT=$PWD/../c_out.txt cargo test --release tie_order -- --ignored)
   Output: 49524 lines, sha256 1fd2b8dddce3e6074be5dff7ab329dbd878dbd847501f08d82f6187ca999c14c. */
/* Differential driver: prints the index order util_qsort leaves for each
   input. Records are (key, idx); the comparator looks at key only, so the
   idx order exposes the tie order. */
#include <stdio.h>
#include <stdint.h>
#include "util.h"
typedef struct { int key; int idx; } rec;
static int cmp(void const *a, void const *b) {
    int x = ((rec const *)a)->key, y = ((rec const *)b)->key;
    return x < y ? -1 : (x > y ? 1 : 0);
}
static void run(int *keys, int n) {
    rec r[256];
    for (int i = 0; i < n; i++) { r[i].key = keys[i]; r[i].idx = i; }
    util_qsort(r, n, sizeof(rec), cmp);
    for (int i = 0; i < n; i++) printf("%d ", r[i].idx);
    printf("\n");
}
int main(void) {
    int keys[256];
    for (int n = 0; n <= 9; n++) {
        long total = 1; for (int i = 0; i < n; i++) total *= 3;
        for (long c = 0; c < total; c++) {
            long x = c;
            for (int i = 0; i < n; i++) { keys[i] = (int)(x % 3); x /= 3; }
            run(keys, n);
        }
    }
    uint64_t s = 12345;
    for (int t = 0; t < 20000; t++) {
        s = s * 6364136223846793005ULL + 1442695040888963407ULL;
        int n = (int)((s >> 33) % 200);
        int m = 1 + (int)((s >> 20) % 6);
        for (int i = 0; i < n; i++) {
            s = s * 6364136223846793005ULL + 1442695040888963407ULL;
            keys[i] = (int)((s >> 33) % (uint64_t)m);
        }
        run(keys, n);
    }
    return 0;
}
