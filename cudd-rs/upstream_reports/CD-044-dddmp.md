# CD-044-dddmp: dddmp loader passes a failed `Cudd_bddIte` / `Cudd_addIte` result to `cuddRef` (crash on failure paths)

| | |
|---|---|
| Affects | cuddorg/dddmp `main` 4c9e9e1: `src/dddmpLoad.c:1079-1099` and `:924-926` (`DddmpCuddDdArrayLoad`); also CUDD 3.0.0 (`dddmp/dddmpLoad.c:1088-1108`, `:933-935`) |
| Repository | cuddorg/dddmp (https://github.com/cuddorg/dddmp), branch `main` |
| Upstream status | still present on cuddorg/dddmp `main` 4c9e9e1 (2025-10-11), whose code is the 3.0.0 dddmp code apart from the licence header, the includes and the `DDDMP_ALLOC`/`DDDMP_FREE` macros; no related issue or pull request in cuddorg/dddmp. This is the dddmp part of CD-044; the other six sites of CD-044 are in cuddorg/cudd and are reported there |
| Kind | crash (NULL dereference) on failure paths |
| Severity | medium (the crash needs a failure during the load: node or memory limit, timeout, termination callback, or reordering) |
| Evidence | reproduced on cuddorg/dddmp `main` with cudd 4.0.0 and on CUDD 3.0.0 (plain build, fault injection with a termination callback) |
| Patch tested | yes, on cuddorg/dddmp `main` 4c9e9e1 built against cudd 4.0.0 d1857bf: the reproducer reports 12 loads that return NULL and no crash; dddmp's own test scripts pass 7/7 in a plain and an ASan/UBSan build (built and run by hand, see the end of "Suggested fix") |
| Related | CD-044 (the same kind of missing NULL test in six cudd functions); CD-122 and CD-124 (malformed files that reach the same `cuddRef (pnodes[i])` with NULL); CD-107 (the loader trusts ids from the file) |

## In plain words
[DDDMP](PRIMER.md#dddmp) is the companion library of CUDD that saves BDDs and ADDs to files and loads
them back (bundled with CUDD 3.0.0, now in its own repository cuddorg/dddmp). The loader rebuilds each
node of the file with `Cudd_bddIte` (or `Cudd_addIte` for ADDs) and takes a
[reference](PRIMER.md#reference-counting) on the result. Like almost every CUDD operation, `Cudd_bddIte`
returns NULL when it gives up: out of memory, a node limit, a time limit, a termination callback, or an
interrupting [reordering](PRIMER.md#dynamic-reordering) (see [failure paths](PRIMER.md#failure-paths)).
The loader does not test for NULL and calls `cuddRef` on it, so the program crashes instead of the load
failing with an error. Normal, successful loads are not affected.

**Who is affected:** programs that load DDDMP files while a node, memory or time limit or a
termination callback is active; only when such a failure happens during the load.

## Summary
`DddmpCuddDdArrayLoad` passes the results of `Cudd_bddIthVar`, `Cudd_bddIte`, `Cudd_addIthVar` and
`Cudd_addIte` to `cuddRef` / `Cudd_Ref` without a NULL test. For the types `DDDMP_CNF` and `DDDMP_NONE`
`pnodes[i]` is not set at all before `cuddRef (pnodes[i])`. In the text path, the constant node is
referenced before it is tested for NULL. When node creation fails during a load, the loader therefore
dereferences NULL instead of returning NULL. A fault-injection test (termination callback, free list
used up) crashes the load in 12 of 2100 runs.

## Steps to reproduce
The program creates `n` extra variables to use up the free list of nodes, then registers a
termination callback that answers "stop", so the first node allocation of the load that finds the
free list empty fails. It does this for n = 0 ... 2099 in child processes. A correct load either
succeeds or returns NULL.

```c
#include <stdio.h>
#include <unistd.h>
#include <sys/wait.h>
#include "cudd.h"
#include "dddmp.h"

static int stop = 0;
static int term(const void *arg) { (void) arg; return stop; }

int main(void)
{
    DdManager *dd = Cudd_Init(6, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *x[6];
    for (int i = 0; i < 6; i++) x[i] = Cudd_bddIthVar(dd, i);
    DdNode *a = Cudd_bddAnd(dd, x[0], x[1]); Cudd_Ref(a);
    DdNode *b = Cudd_bddXor(dd, x[2], x[3]); Cudd_Ref(b);
    DdNode *c = Cudd_bddAnd(dd, x[4], Cudd_Not(x[5])); Cudd_Ref(c);
    DdNode *ab = Cudd_bddOr(dd, a, b); Cudd_Ref(ab);
    DdNode *f = Cudd_bddOr(dd, ab, c); Cudd_Ref(f);
    printf("f has %d nodes\n", Cudd_DagSize(f));
    Dddmp_cuddBddStore(dd, "f", f, NULL, NULL, DDDMP_MODE_TEXT, DDDMP_VARIDS, "f.bdd", NULL);
    Cudd_Quit(dd);

    int crashed = 0, failed = 0, ok = 0;
    for (int n = 0; n < 2100; n++) {
        fflush(stdout);
        pid_t pid = fork();
        if (pid == 0) {
            DdManager *m = Cudd_Init(6, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
            for (int j = 0; j < n; j++) Cudd_bddNewVar(m);
            Cudd_RegisterTerminationCallback(m, term, NULL);
            stop = 1;
            fclose(stderr);   /* dddmp's error messages are not needed here */
            DdNode *g = Dddmp_cuddBddLoad(m, DDDMP_VAR_MATCHIDS, NULL, NULL, NULL,
                                          DDDMP_MODE_TEXT, "f.bdd", NULL);
            _exit(g != NULL ? 10 : 0);
        }
        int st;
        waitpid(pid, &st, 0);
        if (WIFSIGNALED(st)) {
            if (crashed++ == 0) printf("n = %d: load crashed (signal %d)\n", n, WTERMSIG(st));
        } else if (WEXITSTATUS(st) == 10) {
            ok++;
        } else {
            if (failed++ == 0) printf("n = %d: load returned NULL\n", n);
        }
    }
    printf("2100 runs: %d loads succeeded, %d returned NULL, %d crashed\n", ok, failed, crashed);
    return 0;
}
```

Build cudd 4.0.0 and dddmp with dddmp's CMake and install both into `$PREFIX`. dddmp's `src/dddmpInt.h`
includes cudd's internal header `cuddInt.h`, which cudd does not install, so dddmp is built with cudd as a
CMake subproject (`FETCHCONTENT_SOURCE_DIR_CUDD` selects the cudd checkout; without it the CMake file fetches
cudd tag `4.0.0-rc2`):
```
git clone https://github.com/cuddorg/cudd.git && git -C cudd checkout d1857bf
git clone https://github.com/cuddorg/dddmp.git     # main, 4c9e9e1
cmake -S dddmp -B build -DFETCHCONTENT_SOURCE_DIR_CUDD=$PWD/cudd \
      -DCMAKE_BUILD_TYPE=None -DCMAKE_C_FLAGS="-O2 -g"
cmake --build build
cmake --install build --prefix $PREFIX
cmake --install build/_deps/cudd-build --prefix $PREFIX
cc -I$PREFIX/include/cudd -I$PREFIX/include repro.c $PREFIX/lib/libdddmp.a $PREFIX/lib/libcudd.a -lm -o repro
./repro
```

With CUDD 3.0.0 (dddmp bundled in the CUDD tree `$SRC`, configured with `--enable-dddmp`), compile with
`cc -I$PREFIX/include -I$BUILD -I$SRC/util repro.c $PREFIX/lib/libcudd.a -lm -o repro`.

Tested on Linux 6.8.0, gcc 13.3.0, with cuddorg/dddmp `main` 4c9e9e1 and cudd 4.0.0 d1857bf. CUDD 3.0.0
gives the same output. The values of `n` that hit the failure depend on the manager's memory layout.

## Expected behaviour
When node creation fails during the load, `Dddmp_cuddBddLoad` returns NULL. No crash.

## Actual behaviour
```
f has 8 nodes
n = 1007: load crashed (signal 11)
2100 runs: 2088 loads succeeded, 0 returned NULL, 12 crashed
```
In a debugger, the crashing child stops at `src/dddmpLoad.c:1099`, `cuddRef (pnodes[i]);`, with
`pnodes[i] == NULL`.

## Analysis
`src/dddmpLoad.c:1079-1099` (`DddmpCuddDdArrayLoad`, the node loop):
```c
    var = convertids[var];
    switch (ddType) {
      case DDDMP_BDD: 
        pnodes[i] = Cudd_bddIte (ddMgr, Cudd_bddIthVar (ddMgr, var),
          T, E);
        break;
      case DDDMP_ADD: 
        { 
        DdNode *tmp = Cudd_addIthVar (ddMgr, var);
        Cudd_Ref (tmp);
        pnodes[i] = Cudd_addIte (ddMgr, tmp, T, E);
        Cudd_RecursiveDeref (ddMgr, tmp);
        break;
        }
      case DDDMP_CNF:
      case DDDMP_NONE:
        Dddmp_Warning (1, "Wrong DD Type.");
        break;
     }

    cuddRef (pnodes[i]);
```
`Cudd_bddIthVar` and `Cudd_addIthVar` return NULL when they must create the variable and that fails;
`Cudd_bddIte` and `Cudd_addIte` return NULL on any failure. None of these results is tested before
`Cudd_Ref` / `cuddRef`. For `DDDMP_CNF` and `DDDMP_NONE`, `pnodes[i]` is not set at all. In the text
path for constant nodes (`:924-926`) the order is reversed:
```c
          Cudd_Ref (pnodes[i]);       
          Dddmp_CheckAndGotoLabel (pnodes[i]==NULL, "NULL pnodes.",
            failure);
```
Note that the `failure` label does not release the nodes already loaded, so a failed load still
leaks references; the patch does not change that.

## Suggested fix
Test every result before referencing it, and make `pnodes[i]` NULL for the types that create no
node:

```diff
--- a/src/dddmpLoad.c
+++ b/src/dddmpLoad.c
@@ -921,9 +921,9 @@ DddmpCuddDdArrayLoad (
 
           /* StQ 11.02.2004:
              Bug fixed --> Reference All Nodes for ADD */
-          Cudd_Ref (pnodes[i]);       
           Dddmp_CheckAndGotoLabel (pnodes[i]==NULL, "NULL pnodes.",
             failure);
+          Cudd_Ref (pnodes[i]);
           continue;
         } else {
 #ifdef DDDMP_DEBUG
@@ -1077,14 +1077,19 @@ DddmpCuddDdArrayLoad (
     }
 
     var = convertids[var];
+    pnodes[i] = NULL;
     switch (ddType) {
       case DDDMP_BDD: 
-        pnodes[i] = Cudd_bddIte (ddMgr, Cudd_bddIthVar (ddMgr, var),
-          T, E);
+        {
+        DdNode *tmp = Cudd_bddIthVar (ddMgr, var);
+        Dddmp_CheckAndGotoLabel (tmp==NULL, "NULL variable.", failure);
+        pnodes[i] = Cudd_bddIte (ddMgr, tmp, T, E);
         break;
+        }
       case DDDMP_ADD: 
         { 
         DdNode *tmp = Cudd_addIthVar (ddMgr, var);
+        Dddmp_CheckAndGotoLabel (tmp==NULL, "NULL variable.", failure);
         Cudd_Ref (tmp);
         pnodes[i] = Cudd_addIte (ddMgr, tmp, T, E);
         Cudd_RecursiveDeref (ddMgr, tmp);
@@ -1096,6 +1101,7 @@ DddmpCuddDdArrayLoad (
         break;
      }
 
+    Dddmp_CheckAndGotoLabel (pnodes[i]==NULL, "NULL pnodes.", failure);
     cuddRef (pnodes[i]);
   }
 
```

With the patch the reproducer prints `n = 1007: load returned NULL` and
`2100 runs: 2088 loads succeeded, 12 returned NULL, 0 crashed`. If the fix of CD-096 is applied too, it adds
`cuddRef (pnodes[i])` / `cuddDeref (pnodes[i])` right after `Cudd_addIte` in the ADD case; those two lines
must then skip a NULL result (`if (pnodes[i] != NULL) ...`), because the NULL test of this patch comes
after the `switch`.

Testing on cuddorg/dddmp: its CMake build has no test target (the option `DDDMP_BUILD_TESTS` is
declared but not used), so `tests/testdddmp.c` was built by hand against the patched library and the seven
scripts `tests/exp/test*.sh.in` were run with `@top_srcdir@` and `@EXEEXT@` filled in. On unmodified `main`
six of them fail only because their expected files still say `.ver DDDMP-2.0` while `DDDMP_VERSION` is now
`"DDDMP-4.0"` (commit 5026c73); with that one line accepted, all seven pass with and without the patch, in a
plain and in an ASan/UBSan build.

Found while porting CUDD 3.0.0 to Rust (cudd-rust).
