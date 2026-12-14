/* CD-114: the C++ wrapper Cudd::Read(FILE*, vector<BDD>& x, vector<BDD>& y, ...) copies y into
** its C array with the loop bound of x (for (j = 0; j < nx; ++j) ya[j] = y.at(j).node): with
** more x than y variables y.at() throws std::out_of_range (valid input rejected, xa/ya leaked);
** with fewer x than y variables, ya[nx..ny-1] stay uninitialised and are handed to Cudd_bddRead.
** C location: src_c/cplusplus/cuddObj.cc:4968-4969 (BDD overload of Cudd::Read).
** Trigger: x = (x0, x1), y = (x2), a 4x2 matrix file.
** Expected: the BDD of the matrix built on x0, x1 and x2, no exception.
*/
//@ build: cxx
//@ expect: CD-114 REPRODUCED
#include <cstdio>
#include <cstring>
#include <stdexcept>
#include "cuddObj.hh"

int main() {
    Cudd mgr(3, 0);
    std::vector<BDD> x{mgr.bddVar(0), mgr.bddVar(1)}, y{mgr.bddVar(2)};
    char text[] = "4 2\n0 0\n3 1\n";
    FILE *fp = fmemopen(text, std::strlen(text), "r");
    int m = 0, n = 0;
    bool threw = false;
    try {
        BDD e = mgr.Read(fp, x, y, &m, &n, 0, 1, 2, 1);
        std::printf("Cudd::Read returned a BDD with %d nodes (m = %d, n = %d)\n", e.nodeCount(), m, n);
    } catch (const std::out_of_range &ex) {
        threw = true;
        std::printf("Cudd::Read threw std::out_of_range: %s (expected: no exception)\n", ex.what());
    }
    // The C function itself accepts these arrays.
    DdNode *xa[2] = {x[0].getNode(), x[1].getNode()}, *ya[1] = {y[0].getNode()};
    DdNode **px = (DdNode **) malloc(2 * sizeof(DdNode *)), **py = (DdNode **) malloc(sizeof(DdNode *));
    std::memcpy(px, xa, sizeof xa); std::memcpy(py, ya, sizeof ya);
    int nx = 2, ny = 1;
    DdNode *E;
    char text2[] = "4 2\n0 0\n3 1\n";
    FILE *fp2 = fmemopen(text2, std::strlen(text2), "r");
    int r = Cudd_bddRead(fp2, mgr.getManager(), &E, &px, &py, &nx, &ny, &m, &n, 0, 1, 2, 1);
    std::printf("Cudd_bddRead with the same arrays -> %d (nx = %d, ny = %d)\n", r, nx, ny);
    std::printf("CD-114 %s: the vector<BDD> wrapper bounds y by x's size\n", (threw && r == 1) ? "REPRODUCED" : "NOT REPRODUCED");
    return 0;
}
