/* CD-107: the dddmp loaders index their node table with ids taken from the file without range
** checks: a then/else id that is not a node read before (here 7 in a 2-node file) reads
** pnodes[7] past the array (and the result is used as a DdNode *). Similar unchecked reads:
** negative ids, short or missing .ids/.permids/.auxids/.rootids lists, out-of-range variable
** positions (convertids[var]), root ids beyond .nnodes.
** C location: src_c/dddmp/dddmpLoad.c:941-950 (T = pnodes[idT], E = pnodes[idE], text mode),
**             src_c/dddmp/dddmpLoad.c:1088 (convertids[var]), :1146-1153 (rootids).
** Expected: the load fails with an error message for a malformed file.
*/
//@ build: san
//@ expect: CD-107 ran
//@ expect: AddressSanitizer: (heap-buffer-overflow|SEGV)
//@ expect: dddmpLoad\.c:9[0-9][0-9]
#include "repro.h"
#include "cudd.h"
#include "dddmp.h"

static const char *text =
    ".ver DDDMP-2.0\n.mode A\n.varinfo 0\n.nnodes 2\n.nvars 1\n.nsuppvars 1\n"
    ".ids 0\n.permids 0\n.nroots 1\n.rootids 2\n"
    ".nodes\n1 T 1 0 0\n2 0 0 7 1\n.end\n";

int main(void) {
    DdManager *dd = Cudd_Init(1, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    FILE *fp = fmemopen((void *) text, strlen(text), "r");
    printf("CD-107 ran: Dddmp_cuddBddLoad of a file whose node 2 has then-child id 7\n");
    fflush(stdout);
    DdNode *f = Dddmp_cuddBddLoad(dd, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL, DDDMP_MODE_TEXT, NULL, fp);
    printf("load -> %s\n", f ? "a BDD" : "NULL");
    return 0;
}
