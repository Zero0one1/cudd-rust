/* CD-154: Cudd_addResidue's sanity check is `if (n < 1 && m < 2) return(NULL);` where the
** documentation ("the modulus must be at least 2, and the number of bits at least 1") needs `||`.
** So an invalid n or m alone is accepted:
**   m = 0 (n >= 1): `residue = (2 * residue) % m` divides by zero (SIGFPE), after reading nothing
**                   from a malloc(0) array;
**   n < 0 odd (m >= 2): no layer is built, and the final loop releases array[0][i], which are
**                   all NULL (Cudd_RecursiveDeref(NULL): SIGSEGV);
**   n = 0 (m >= 2): returns the constant 0 instead of NULL.
** C location: src_c/cudd/cuddAddWalsh.c:154 (sanity check), :236 (`% m`), :243-251 (final layer
** array[(n - 1) & 1]).
** Trigger: Cudd_addResidue(dd, 3, 0, CUDD_RESIDUE_DEFAULT, 0); Cudd_addResidue(dd, -1, 5, ...);
** Cudd_addResidue(dd, 0, 5, ...).
** Expected: NULL for each (invalid arguments), as for n = 0, m = 0.
*/
//@ build: plain
//@ expect: CD-154 REPRODUCED
#include "repro.h"
#include "cudd.h"

static int N, M;
static void call(void *arg) {
    (void) arg;
    DdManager *dd = Cudd_Init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *r = Cudd_addResidue(dd, N, M, CUDD_RESIDUE_DEFAULT, 0);
    if (r == NULL) printf("  Cudd_addResidue(n=%d, m=%d) = NULL\n", N, M);
    else printf("  Cudd_addResidue(n=%d, m=%d) = %s %g\n", N, M,
                Cudd_IsConstant(r) ? "constant" : "non-constant ADD, top value", Cudd_IsConstant(r) ? Cudd_V(r) : 0.0);
    fflush(stdout);
    Cudd_Quit(dd);
    _exit(r == NULL ? 0 : 7);
}

static cd_outcome run(int n, int m) {
    N = n; M = m;
    cd_outcome o = repro_child(call, NULL, 10);
    printf("n = %d, m = %d: %s\n", n, m, cd_describe(o));
    return o;
}

int main(void) {
    cd_outcome c = run(0, 0);            /* control: rejected */
    cd_outcome a = run(3, 0);
    cd_outcome b = run(-1, 5);
    cd_outcome z = run(0, 5);
    int bad = (a.sig != 0) + (b.sig != 0) + (z.exited && z.code == 7);
    cd_result("CD-154", c.exited && c.code == 0 && bad > 0,
              "invalid n or m accepted: m = 0 -> %s; n = -1 -> %s; n = 0 returns a constant: %s",
              a.sig ? strsignal(a.sig) : "no signal", b.sig ? strsignal(b.sig) : "no signal",
              (z.exited && z.code == 7) ? "yes" : "no");
    return 0;
}
