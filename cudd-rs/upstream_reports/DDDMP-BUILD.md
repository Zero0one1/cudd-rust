# DDDMP-BUILD: dddmp's CMake build: wrong install export, needs cudd's uninstalled `cuddInt.h`, stale test expectations, `DDDMP_BUILD_TESTS` unused

| | |
|---|---|
| Affects | cuddorg/dddmp `main` 4c9e9e1: `CMakeLists.txt:146-150` (`install(EXPORT cuddTargets ...)`), `CMakeLists.txt:79` (cudd pinned to `4.0.0-rc2`), `src/dddmpInt.h:31` (`#include "cuddInt.h"`), `tests/exp/*` (21 expected files), `CMakeLists.txt:30` (`DDDMP_BUILD_TESTS`). CUDD 3.0.0 is not affected (dddmp was built inside the CUDD tree by autotools) |
| Repository | cuddorg/dddmp (https://github.com/cuddorg/dddmp), branch `main` |
| Upstream status | present on cuddorg/dddmp `main` 4c9e9e1 (2025-10-11), checked with fresh clones on 2026-12-14; no related issue or pull request (the repository's only issue, #1, is about malformed input files) |
| Kind | build and packaging: install, CMake package export, shared library link, test suite |
| Severity | medium for items 1 and 2 (an installed dddmp cannot be used from CMake; dddmp cannot be built against an installed cudd; a shared `libdddmp.so` cannot be linked); low for items 3 and 4 (test suite only) |
| Evidence | reproduced with fresh clones of cuddorg/dddmp `main` 4c9e9e1 and cuddorg/cudd (tag `4.0.0-rc2` 0e7d4d4, which dddmp pins, and branch `4.0.0` d1857bf); cmake 3.28.3, gcc 13.3.0, Linux 6.8.0 |
| Patch tested | yes for items 1, 3 and 4, and for option A of item 2 (a cudd change plus a one-line dddmp change). With all four applied, dddmp's 7 test scripts pass under `ctest` in 5 builds: cudd as a subproject (static, shared, ASan/UBSan) and cudd installed (static, shared), with no sanitizer messages. A separate CMake project that uses `find_package(dddmp)` builds and runs, static and shared. The patched cudd passes its own Catch2 suite (1955/1955). Item 2 is a design question; the other options are described but not implemented |
| Related | CD-107 and the other dddmp reports had to build and run `tests/testdddmp.c` by hand because of items 2 to 4. CD-158 (CUDD 3.0.0's `make install` also leaves out headers that dddmp needs) and CD-160 (testdddmp's 80-byte file name buffer, which item 4's test setup works around) are in the defect catalogue but have no report yet. In cuddorg/cudd: `4.0.0-rc2` does not install the `cuddTargets.cmake` that its own `cuddConfig.cmake` includes, and branch `4.0.0` no longer links libm (see "Notes on cudd") |

## In plain words
[DDDMP](PRIMER.md#dddmp) is the companion library of CUDD that saves decision diagrams to files and loads
them back. Since 4.0 it lives in its own repository and is built with CMake. Building a library is only half
the job. It must also be *installed* (library file, headers and a small description file that tells CMake
which targets exist), so that other projects can find it with `find_package`. dddmp's install writes the
wrong description: it describes cudd, not dddmp, and points to a cudd library file it does not install. So
another project cannot use the installed dddmp, and dddmp cannot even be configured against a cudd that was
installed. A second problem is that dddmp reads CUDD's private header `cuddInt.h`, which describes
the internal layout of nodes and of the [manager](PRIMER.md#manager). cudd does not install that header. It
also hides its internal [st](PRIMER.md#st) hash-table functions in the shared library, so a shared
`libdddmp.so` cannot be linked. The other two items are about the test suite (the library's own
[`make check`](PRIMER.md#make-check)). Six of its seven scripts fail on unmodified `main` only because
their expected files carry an old version string, and the CMake option that should build the tests does
nothing. The library code itself is not affected. Files are written and read correctly.

**Who is affected:** anyone who installs dddmp and uses it from another CMake project, builds it against
an installed cudd, or builds it as a shared library. Only dddmp's developers are affected by the test items.
Building dddmp as a static library with cudd fetched as a subproject (the README's steps) works.

## Summary
1. `CMakeLists.txt` installs the export set `cuddTargets` (cudd's) under the file name `dddmpTargets.cmake`,
   instead of dddmp's own export set `dddmpTargets`, and installs no `dddmpConfig.cmake`. Against an
   installed cudd 4.0.0, configuring fails (`INSTALL(EXPORT) given unknown export "cuddTargets"`). With the
   README's steps, the installed `dddmpTargets.cmake` defines `cudd::cudd` (not dddmp) and points to a
   `lib/libcudd.a` that is not installed.
2. `src/dddmpInt.h` includes `cuddInt.h`, which cudd does not install, so dddmp builds only when cudd is a
   CMake subproject. dddmp uses cudd's internal structures (`DdNode` and `DdManager` fields, the unique
   table's subtables) and the `st_*` functions. libcudd is built with hidden visibility, so a shared
   `libdddmp.so` has 6 undefined `st_*` symbols and programs cannot be linked against it.
3. Commit 5026c73 changed `DDDMP_VERSION` to `"DDDMP-4.0"`. The 21 files in `tests/exp/` still say
   `.ver DDDMP-2.0`, so 6 of the 7 test scripts fail on unmodified `main`. The version line is their only
   difference.
4. The option `DDDMP_BUILD_TESTS` (marked `# TODO`) is declared but not used, so there is no way to build or
   run the test suite from CMake.

## Steps to reproduce
Common setup:

```
git clone https://github.com/cuddorg/dddmp.git                 # main, 4c9e9e1
git clone https://github.com/cuddorg/cudd.git && git -C cudd checkout d1857bf   # branch 4.0.0
```

`hello.c`, a minimal user of dddmp:

```c
#include <stdio.h>
#include <cudd/cudd.h>
#include <cudd/dddmp.h>

int main(void)
{
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *f = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1));
    Cudd_Ref(f);
    int ok = Dddmp_cuddBddStore(dd, NULL, f, NULL, NULL, DDDMP_MODE_TEXT,
                                DDDMP_VARIDS, NULL, stdout);
    printf("store returned %d\n", ok);
    Cudd_RecursiveDeref(dd, f);
    Cudd_Quit(dd);
    return 0;
}
```

`consumer/CMakeLists.txt` (with `hello.c` next to it), a project that uses an installed dddmp:

```cmake
cmake_minimum_required(VERSION 3.28)
project(hello C)
find_package(dddmp 4 REQUIRED)
add_executable(hello hello.c)
target_link_libraries(hello PRIVATE cudd::dddmp)
```

### 1. Install export
(a) Against an installed cudd:

```
cmake -S cudd -B build-cudd -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=$PWD/prefix-cudd
cmake --build build-cudd --target cudd && cmake --install build-cudd
cmake -S dddmp -B build-a -DCMAKE_PREFIX_PATH=$PWD/prefix-cudd
```

(b) The README's steps (cudd `4.0.0-rc2` is fetched as a subproject), then the consumer:

```
cmake -S dddmp -B build-b && cmake --build build-b
cmake --install build-b --prefix $PWD/prefix-b
find prefix-b -type f | sort
cmake -S consumer -B build-consumer -DCMAKE_PREFIX_PATH="$PWD/prefix-b;$PWD/prefix-cudd"
```

### 2. `cuddInt.h` and the shared library
(a) Against an installed cudd, with item 1's fix applied (otherwise configuring already fails):

```
cmake -S dddmp -B build-c -DCMAKE_PREFIX_PATH=$PWD/prefix-cudd && cmake --build build-c
```

(b) Shared libraries, cudd as a subproject:

```
cmake -S dddmp -B build-d -DBUILD_SHARED_LIBS=ON && cmake --build build-d
nm -D --undefined-only build-d/libdddmp.so | grep st_
cc -Idddmp/include -Ibuild-d/_deps/cudd-src/include hello.c \
   -Lbuild-d -Lbuild-d/_deps/cudd-build -ldddmp -lcudd -lm -o hello
```

### 3. Test expectations
`tests/` has no CMake support (item 4), so the program and the 7 scripts are built and run by hand, using
the build of step 1(b). The scripts are autoconf templates. They run `../testdddmp` and read their files from
`@top_srcdir@/dddmp/exp`.

```
mkdir -p t/dddmp/exp && cp dddmp/tests/exp/* t/dddmp/exp/
cc -Idddmp/include -Idddmp/src -Ibuild-b/_deps/cudd-src/include -Ibuild-b/_deps/cudd-src/src \
   dddmp/tests/testdddmp.c build-b/libdddmp.a build-b/_deps/cudd-build/libcudd.a -lm -o t/dddmp/testdddmp
cd t/dddmp/exp
for n in 1 2 3 4 5 6 7; do
  sed -e 's|@top_srcdir@|../..|' -e 's|@EXEEXT@||' test$n.sh.in > test$n.sh
  sh ./test$n.sh > test$n.log 2>&1 && echo "ok $n" || echo "not ok $n"
done
```

To see the difference, run a script without its final `rm -f` and compare, e.g.
`diff ../../dddmp/exp/0or1.bdd 0or1.bdd.tmp`.

### 4. `DDDMP_BUILD_TESTS`
```
cmake -S dddmp -B build-e -DDDDMP_BUILD_TESTS=ON && cmake --build build-e
(cd build-e && ctest)
```

## Expected behaviour
1. dddmp configures against an installed cudd. The install contains `dddmpConfig.cmake` and a
   `dddmpTargets.cmake` that defines `cudd::dddmp`, so `find_package(dddmp)` works.
2. dddmp builds against an installed cudd, and a shared `libdddmp.so` links.
3. All 7 scripts pass on unmodified `main`.
4. `-DDDDMP_BUILD_TESTS=ON` builds `testdddmp`, and `ctest` runs the 7 scripts.

## Actual behaviour
1(a):

```
-- Found CUDD version 4.0.0.
-- CUDD provides the imported target 'cudd::cudd'.
-- Configuring done (0.1s)
CMake Error: INSTALL(EXPORT) given unknown export "cuddTargets"
-- Generating done (0.0s)
CMake Generate step failed.  Build files cannot be regenerated correctly.
```

1(b): the install contains

```
prefix-b/include/cudd/dddmp.h
prefix-b/lib/cmake/cudd/dddmpTargets-release.cmake
prefix-b/lib/cmake/cudd/dddmpTargets.cmake
prefix-b/lib/libdddmp.a
```

`dddmpTargets.cmake` defines only cudd's target, and `dddmpTargets-release.cmake` points it to a file that
was not installed (cudd is fetched with `EXCLUDE_FROM_ALL`):

```
foreach(_cmake_expected_target IN ITEMS cudd::cudd)
...
add_library(cudd::cudd STATIC IMPORTED)
...
  IMPORTED_LOCATION_RELEASE "${_IMPORT_PREFIX}/lib/libcudd.a"
```

The consumer fails:

```
CMake Error at CMakeLists.txt:3 (find_package):
  By not providing "Finddddmp.cmake" in CMAKE_MODULE_PATH this project has
  asked CMake to find a package configuration file provided by "dddmp", but
  CMake did not find one.

  Could not find a package configuration file provided by "dddmp" (requested
  version 4) with any of the following names:

    dddmpConfig.cmake
    dddmp-config.cmake
```

Against an installed cudd `4.0.0-rc2` (the version dddmp pins), configuring fails earlier, in cudd's own
package file: `include could not find requested file: .../lib/cmake/cudd/cuddTargets.cmake`
(`4.0.0-rc2` does not install its export; branch `4.0.0` does).

2(a):

```
In file included from dddmp/src/dddmpLoad.c:30:
dddmp/src/dddmpInt.h:31:10: fatal error: cuddInt.h: No such file or directory
   31 | #include "cuddInt.h"
      |          ^~~~~~~~~~~
```

2(b): the build succeeds, but `libdddmp.so` needs six functions that `libcudd.so` does not export
(`nm` shows them as local `t` symbols in `libcudd.so`), and linking a program fails:

```
/usr/bin/ld: build-d/libdddmp.so: undefined reference to `st_insert'
/usr/bin/ld: build-d/libdddmp.so: undefined reference to `st_lookup'
/usr/bin/ld: build-d/libdddmp.so: undefined reference to `st_ptrcmp'
/usr/bin/ld: build-d/libdddmp.so: undefined reference to `st_ptrhash'
/usr/bin/ld: build-d/libdddmp.so: undefined reference to `st_init_table'
/usr/bin/ld: build-d/libdddmp.so: undefined reference to `st_free_table'
collect2: error: ld returned 1 exit status
```

The same happens with cudd d1857bf as the subproject.

3:

```
ok 1
not ok 2
not ok 3
not ok 4
not ok 5
not ok 6
not ok 7
```

Each failing script reports `Files ... differ` (15 comparisons in all), and in every case the only
difference is the version line, e.g.

```
$ diff ../../dddmp/exp/0or1.bdd 0or1.bdd.tmp
1c1
< .ver DDDMP-2.0
---
> .ver DDDMP-4.0
$ diff ../../dddmp/exp/4.cnf.bis 4.cnf.tmp
5c5
< c .ver DDDMP-2.0
---
> c .ver DDDMP-4.0
```

4: nothing is built, and `ctest` prints

```
*********************************
No test configuration file found!
*********************************
```

## Analysis
**1.** `CMakeLists.txt:137-150`:

```cmake
install(TARGETS dddmp
  EXPORT dddmpTargets
  ...
install(EXPORT cuddTargets
  FILE dddmpTargets.cmake
  NAMESPACE cudd::
  DESTINATION ${CMAKE_INSTALL_LIBDIR}/cmake/cudd
)
```

The target `dddmp` is put in the export set `dddmpTargets`, but the set that is installed is `cuddTargets`.
That set exists only when cudd is a subproject, and then it holds cudd's target. Switching to
`install(EXPORT dddmpTargets)` alone fails with the pinned `4.0.0-rc2`:
`install(EXPORT "dddmpTargets" ...) includes target "dddmp" which requires target "cudd" that is not in any
export set`, because `4.0.0-rc2` never installs its export set. cudd's branch `4.0.0` does (`cmake/install.cmake`),
so the fix also moves the pin. There is no `dddmpConfig.cmake`, so `find_package(dddmp)` cannot work
in any case.

**2.** `src/dddmpInt.h:30-31` includes `"cudd/dddmp.h"` and `"cuddInt.h"`. Commit 5026c73 ("Remove Cudd
internal header dependency") removed `util.h` from the public header `dddmp.h`. The private header
still depends on `cuddInt.h`, and the README's sentence "now compiles only with the public `cudd/cudd.h`
header" is true only for users of dddmp, not for building it. With cudd as a subproject the build works
because cudd's target exports its source directory to its users (`$<BUILD_INTERFACE:.../src>`). An
installed cudd has only `include/cudd/cudd.h` (and the C++ headers). Removing the include shows what dddmp
uses from cudd's internals:
- `DdNode` fields: `next` (about 50 uses: visited marks and node numbering while storing), `index` (about
  46), and the macros `cuddT`, `cuddE`, `cuddRef`, `cuddIsConstant`, `DD_ONE`;
- `DdManager` fields `size`, `perm`, `invperm`, `one`, `errorCode`, and in `dddmpNode{Add,Bdd,Cnf}.c` the
  unique table itself (`subtables[].nodelist`, `shift`, `sentinel`, `ddHash`), whose nodes are unlinked
  and relinked during a store;
- the functions `st_init_table`, `st_free_table`, `st_insert`, `st_lookup`, `st_ptrcmp`, `st_ptrhash`
  (`dddmpStoreMisc.c`, visited sets of the BLIF / prefix / SMV writers).

The macros and fields are resolved at compile time. The `st_*` functions are real symbols, and cudd's
target sets `C_VISIBILITY_PRESET hidden`, so `libcudd.so` keeps them local. Only `CUDD_SYMBOL_EXPORT`
functions from `cudd.h` are exported. So the shared build of item 2(b) fails even as a subproject.

Note that the layout of `DdManager` depends on cudd's build options (`DD_STATS`, set by
`CUDD_BUILD_WITH_STATS`, and `DD_COUNT`, `DD_DEBUG`, `DD_UNIQUE_PROFILE`, `DD_NO_DEATH_ROW` change its
fields). So dddmp must be compiled with the same `cuddInt.h` and the same definitions as the libcudd it
is linked with.

**3.** `include/cudd/dddmp.h:49` is `#define DDDMP_VERSION "DDDMP-4.0"` since 5026c73. The stores write it as
the first header line (`dddmpStoreBdd.c:381`, `dddmpStoreAdd.c:370`, `dddmpStoreCnf.c:500`). The scripts
compare the written files with `tests/exp/*` using `diff --strip-trailing-cr --brief`, and those files
still say `DDDMP-2.0`. The loaders only store the version string (`dddmpLoad.c:1279-1289`). Apart from
that, they test it only for `"DDDMP-1.0"` (`dddmpLoad.c:1366`), so old and new files load the same. The
comment above the macro calls it the "Dddmp format version", and the file format did not change.

**4.** `CMakeLists.txt:30` declares `option(DDDMP_BUILD_TESTS ... OFF) # TODO`, and nothing reads it. The test
files are still the autotools ones from the CUDD 3.0.0 tree: `tests/test_dddmp.test.in` (a TAP driver that
`cd`s to `dddmp/exp`) and `tests/exp/test*.sh.in`, which use `@top_srcdir@` and `@EXEEXT@`. One more
constraint matters: `testdddmp` reads file names with `fgets` into 80-byte buffers
(`DDDMPTEST_MAX_STRING_LENGTH`), so absolute paths into a build tree are often too long. The CMake version
below therefore keeps the relative layout the scripts expect.

## Suggested fix
The four diffs are against cuddorg/dddmp `main` 4c9e9e1. They apply in the order 1, 2, 3, 4 with
`git apply`. Item 2 has one more diff, for cuddorg/cudd branch `4.0.0` d1857bf.

### 1. Export dddmp's own targets and install a package config file
The pin moves to a cudd commit that installs its export. d1857bf is the current head of branch `4.0.0`, and
there is no tag after `4.0.0-rc2`. A new cudd tag would be better. If option A of item 2 is chosen, the
pin must name a cudd commit that contains that change.

```diff
--- a/CMakeLists.txt
+++ b/CMakeLists.txt
@@ -76,7 +76,7 @@ if (NOT TARGET cudd)
   FetchContent_Declare(
     cudd
     GIT_REPOSITORY https://github.com/cuddorg/cudd.git
-    GIT_TAG        4.0.0-rc2
+    GIT_TAG        d1857bfc59f4b09d0aafbdc408221a5a0ac8995e # 4.0.0 branch; 4.0.0-rc2 does not install cuddTargets
     SYSTEM
     EXCLUDE_FROM_ALL
     FIND_PACKAGE_ARGS
@@ -143,8 +143,26 @@ install(TARGETS dddmp
 # ------------------------------------------------------------------------------
 # Export configuration
 # ------------------------------------------------------------------------------
-install(EXPORT cuddTargets
+include(CMakePackageConfigHelpers)
+
+install(EXPORT dddmpTargets
   FILE dddmpTargets.cmake
   NAMESPACE cudd::
-  DESTINATION ${CMAKE_INSTALL_LIBDIR}/cmake/cudd
+  DESTINATION ${CMAKE_INSTALL_LIBDIR}/cmake/dddmp
+)
+
+configure_package_config_file(
+  "${CMAKE_CURRENT_SOURCE_DIR}/cmake/dddmpConfig.cmake.in"
+  "${CMAKE_CURRENT_BINARY_DIR}/dddmpConfig.cmake"
+  INSTALL_DESTINATION ${CMAKE_INSTALL_LIBDIR}/cmake/dddmp
+)
+write_basic_package_version_file(
+  "${CMAKE_CURRENT_BINARY_DIR}/dddmpConfigVersion.cmake"
+  VERSION ${PROJECT_VERSION}
+  COMPATIBILITY SameMajorVersion
+)
+install(FILES
+  "${CMAKE_CURRENT_BINARY_DIR}/dddmpConfig.cmake"
+  "${CMAKE_CURRENT_BINARY_DIR}/dddmpConfigVersion.cmake"
+  DESTINATION ${CMAKE_INSTALL_LIBDIR}/cmake/dddmp
 )
--- /dev/null
+++ b/cmake/dddmpConfig.cmake.in
@@ -0,0 +1,7 @@
+@PACKAGE_INIT@
+
+include(CMakeFindDependencyMacro)
+find_dependency(cudd 4)
+
+include("${CMAKE_CURRENT_LIST_DIR}/dddmpTargets.cmake")
+check_required_components(dddmp)
```

Tested alone, with the README's steps (cudd fetched from GitHub at the new pin): it configures, builds and
installs `lib/cmake/dddmp/{dddmpConfig,dddmpConfigVersion,dddmpTargets,dddmpTargets-release}.cmake`. The
consumer above then finds dddmp, and cudd through `find_dependency`, from the dddmp install plus a separate
install of the same cudd commit. It builds, and `hello` prints the stored BDD and `store returned 1`. The
consumer needed one extra line, because cudd d1857bf does not record libm (see "Notes on cudd"):
`set_property(TARGET cudd::cudd APPEND PROPERTY INTERFACE_LINK_LIBRARIES m)`. With
cudd as a subproject, `cmake --install build` installs only dddmp (cudd is `EXCLUDE_FROM_ALL`), so cudd has
to be installed from the same sources and options, e.g. with `cmake --install build/_deps/cudd-build`.

### 2. `cuddInt.h`: options (design decision)
**Option A (tested): cudd installs its internal headers as a separate target and exports `st`.** cudd
adds a header-only target `cudd::internal`. In the build tree it points to `src/`. Installed, it points to
`include/cudd/internal/`, which receives `cuddInt.h` and the headers it includes. The target is not on
the include path of ordinary cudd users, so names like `config.h` and `st.h` cannot clash with theirs.
`st.h` exports its functions from the shared library. The same diff restores the libm link (see "Notes on
cudd"). For cuddorg/cudd, branch `4.0.0` d1857bf:

```diff
--- a/CMakeLists.txt
+++ b/CMakeLists.txt
@@ -185,6 +185,12 @@ else()
 endif()
 add_library(cudd::cudd ALIAS cudd)
 
+# Link the math library (libm): cudd uses exp, log, pow, ...
+find_library(MATH_LIBRARY m)
+if(MATH_LIBRARY)
+  target_link_libraries(cudd PUBLIC m)
+endif()
+
 target_compile_options(cudd PRIVATE
   $<$<BOOL:${CUDD_BUILD_COVERAGE}>:-O0>
   $<$<BOOL:${CUDD_BUILD_COVERAGE}>:--coverage>
@@ -211,6 +217,17 @@ set_target_properties(cudd PROPERTIES
   PUBLIC_HEADER "${CUDD_PUBLIC_HEADERS}"
 )
 
+# Internal headers (cuddInt.h and the headers it includes), for packages such
+# as dddmp that use CUDD's internal data structures. Not part of the public API.
+add_library(cudd_internal INTERFACE)
+add_library(cudd::internal ALIAS cudd_internal)
+set_target_properties(cudd_internal PROPERTIES EXPORT_NAME internal)
+target_include_directories(cudd_internal INTERFACE
+  $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/src>
+  $<INSTALL_INTERFACE:${CMAKE_INSTALL_INCLUDEDIR}/cudd/internal>
+)
+target_link_libraries(cudd_internal INTERFACE cudd)
+
 # Optional compilation flags
 if(CUDD_BUILD_WITH_STATS)
   target_compile_definitions(cudd PUBLIC DD_STATS)
--- a/cmake/install.cmake
+++ b/cmake/install.cmake
@@ -14,6 +14,20 @@ install(
   INCLUDES DESTINATION ${CMAKE_INSTALL_INCLUDEDIR}
 )
 
+install(
+  TARGETS cudd_internal
+  EXPORT cuddTargets
+)
+install(
+  FILES
+    ${CMAKE_CURRENT_SOURCE_DIR}/src/cuddInt.h
+    ${CMAKE_CURRENT_SOURCE_DIR}/src/config.h
+    ${CMAKE_CURRENT_SOURCE_DIR}/src/st.h
+    ${CMAKE_CURRENT_SOURCE_DIR}/src/mtr.h
+    ${CMAKE_CURRENT_SOURCE_DIR}/src/epd.h
+  DESTINATION ${CMAKE_INSTALL_INCLUDEDIR}/cudd/internal
+)
+
 # -------------------------------
 # Exported target file
 # -------------------------------
--- a/src/st.h
+++ b/src/st.h
@@ -236,6 +236,12 @@ typedef int (*st_hash_arg_t)(void const *, int, void const *);
 extern "C" {
 #endif
 
+/* libcudd is built with hidden symbol visibility; st is used by other
+   packages (dddmp), so its functions are exported. */
+#if defined(__GNUC__)
+#pragma GCC visibility push(default)
+#endif
+
 st_table *st_init_table_with_params (st_compare_t, st_hash_t, int, int, double, int);
 st_table *st_init_table (st_compare_t, st_hash_t);
 st_table *st_init_table_with_params_and_arg (st_compare_arg_t, st_hash_arg_t, void const *, int, int, double, int);
@@ -262,6 +268,10 @@ int st_gen (st_generator *, void **, void **);
 int st_gen_int (st_generator *, void **, int *);
 void st_free_gen (st_generator *);
 
+#if defined(__GNUC__)
+#pragma GCC visibility pop
+#endif
+
 #ifdef __cplusplus
 } /* end of extern "C" */
 #endif
```

and for cuddorg/dddmp (after item 1). `$<BUILD_INTERFACE:...>` keeps the internal headers out of the
installed `dddmpTargets.cmake`, so users of an installed dddmp still see only the public headers:

```diff
--- a/CMakeLists.txt
+++ b/CMakeLists.txt
@@ -105,6 +105,10 @@ target_include_directories(dddmp
     $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/src>
 )
 
+# src/dddmpInt.h includes cuddInt.h: dddmp uses CUDD's internal node and
+# manager structures. Needed only to build dddmp, not by its users.
+target_link_libraries(dddmp PUBLIC $<BUILD_INTERFACE:cudd::internal>)
+
 target_compile_definitions(dddmp
   PUBLIC
     DDDMP_EXPORTS
```

Tested: dddmp configures, builds and installs against the installed patched cudd, static and shared. The
consumer builds and runs against both installs, and `hello` links with `libdddmp.so.4` and `libcudd.so.4`.
`libcudd.so` now exports the 25 `st_*` functions. As a subproject, static and shared, the patched cudd works
too. The patched cudd passes its own Catch2 suite (`ctest`: 1955/1955, configured as in its CI with
`-DCUDD_BUILD_WITH_STATS=ON -DCUDD_BUILD_TESTS=ON`, Catch2 3.4.0) and adds no compiler warnings. Two
caveats. If cuddorg/cudd PR #22 (open) is merged, `src/config.h` becomes a generated file and the
install list must take it from the build tree. Not tested on Windows; there `#pragma GCC visibility`
has no effect, and shared builds would need `__declspec(dllexport)`.

**Option B (not implemented): make dddmp use only cudd's public API.** This removes the dependency
for good and makes the README's statement true. `Cudd_T`, `Cudd_E`, `Cudd_NodeReadIndex`, `Cudd_IsConstant`,
`Cudd_Ref`, `Cudd_ReadSize`, `Cudd_ReadPerm`, `Cudd_ReadInvPerm`, `Cudd_ReadOne` and `Cudd_ReadErrorCode`
cover most uses. dddmp's own hash table from node to number would replace the `next`-field marks and the
unlinking of nodes from the unique table, and would also replace `st`. It is a substantial change to
`dddmpNode{Add,Bdd,Cnf}.c` and the store functions, and those would need careful testing.

**Option C (not recommended): copy the needed declarations into dddmp.** `DdNode`, `DdSubtable`,
`DdManager` and the macros would be copied. The copy must match the exact cudd build. `DdManager`'s
layout changes with `DD_STATS` and the other options listed in the analysis, and with every cudd change,
and a mismatch corrupts memory silently. `st_*` would still be hidden in a shared libcudd.

**Option D (documentation only): support only the subproject build.** Remove `FIND_PACKAGE_ARGS`, so that an
installed cudd is never used, and document it. Shared builds still fail on `st_*`, and the installed dddmp
must be used with a cudd built from the same sources and options.

### 3. Test expectations: options
(a) Update the expected files (tested). Run from the repository root:

```
sed -i 's/^\(c \)\{0,1\}\.ver DDDMP-2\.0\(\r\{0,1\}\)$/\1.ver DDDMP-4.0\2/' $(grep -l 'DDDMP-2\.0' tests/exp/*)
```

This changes the first line of 17 files and line 5 of `4.cnf`, `4.cnf.bis`, `4.max1` and `4.max2` (CNF files
write the version as a comment). `1.bdd` and `2.bdd` have CRLF line endings, which the command keeps. That
makes 21 files with one changed line each. The diff has 21 hunks of this form:

```diff
--- a/tests/exp/0or1.bdd
+++ b/tests/exp/0or1.bdd
@@ -1,4 +1,4 @@
-.ver DDDMP-2.0
+.ver DDDMP-4.0
 .mode A
 .varinfo 0
 .nnodes 104
```

(b) Keep `"DDDMP-2.0"`, since the macro is documented as the file *format* version and the format did not
change (tested). Files written by 4.0 then stay byte-identical to those of 3.0.0:

```diff
--- a/include/cudd/dddmp.h
+++ b/include/cudd/dddmp.h
@@ -46,7 +46,7 @@ extern "C" {
  *  Dddmp format version 
  */
 
-#define DDDMP_VERSION           "DDDMP-4.0"
+#define DDDMP_VERSION           "DDDMP-2.0"
 
 /* 
  *  Returned values (for theorically ALL the function of the package)
```

With either option all 7 scripts pass (procedure of step 3, cudd `4.0.0-rc2`).

### 4. Build and run the test suite with `DDDMP_BUILD_TESTS`
```diff
--- a/CMakeLists.txt
+++ b/CMakeLists.txt
@@ -27,7 +27,7 @@ endif()
 
 option(BUILD_SHARED_LIBS "Build shared libraries" OFF)
 option(DDDMP_BUILD_SHARED_LIBS "Build shared library for the DDDMP library" ${BUILD_SHARED_LIBS})
-option(DDDMP_BUILD_TESTS "Build tests for the DDDMP library" OFF) # TODO
+option(DDDMP_BUILD_TESTS "Build tests for the DDDMP library" OFF)
 
 # ------------------------------------------------------------------------------
 # Compiler settings
@@ -126,6 +126,14 @@ target_link_libraries(dddmp
     cudd::cudd
 )
 
+# ------------------------------------------------------------------------------
+# Tests
+# ------------------------------------------------------------------------------
+if(DDDMP_BUILD_TESTS)
+  enable_testing()
+  add_subdirectory(tests)
+endif()
+
 # ------------------------------------------------------------------------------
 # Install rules
 # ------------------------------------------------------------------------------
--- /dev/null
+++ b/tests/CMakeLists.txt
@@ -0,0 +1,29 @@
+# dddmp test suite: tests/exp/test1.sh.in ... test7.sh.in drive the interactive
+# program testdddmp. Each script runs "../testdddmp" from <dir>/dddmp/exp, reads
+# its input and expected files from ${top_srcdir}/dddmp/exp, and writes *.tmp
+# files to its working directory. testdddmp reads file names into 80-byte
+# buffers, so the data files are copied next to the scripts and the scripts get
+# the short relative top_srcdir "../..".
+
+set(DDDMP_TEST_DIR ${CMAKE_CURRENT_BINARY_DIR}/dddmp)
+
+add_executable(testdddmp testdddmp.c)
+target_include_directories(testdddmp PRIVATE ${PROJECT_SOURCE_DIR}/src)
+target_link_libraries(testdddmp PRIVATE dddmp)
+set_target_properties(testdddmp PROPERTIES
+  RUNTIME_OUTPUT_DIRECTORY ${DDDMP_TEST_DIR}
+)
+
+file(GLOB DDDMP_TEST_DATA ${CMAKE_CURRENT_SOURCE_DIR}/exp/*)
+list(FILTER DDDMP_TEST_DATA EXCLUDE REGEX "\\.sh\\.in$")
+file(COPY ${DDDMP_TEST_DATA} DESTINATION ${DDDMP_TEST_DIR}/exp)
+
+set(top_srcdir "../..")
+set(EXEEXT "${CMAKE_EXECUTABLE_SUFFIX}")
+foreach(n RANGE 1 7)
+  configure_file(exp/test${n}.sh.in ${DDDMP_TEST_DIR}/exp/test${n}.sh @ONLY)
+  add_test(NAME dddmp_test${n}
+    COMMAND sh ./test${n}.sh
+    WORKING_DIRECTORY ${DDDMP_TEST_DIR}/exp
+  )
+endforeach()
```

`tests/test_dddmp.test.in` (the autotools driver) is then unused and can be removed. Tested alone (cudd
`4.0.0-rc2` as subproject): `testdddmp` builds with no new warnings, and `ctest` runs the 7 scripts. Test 1
passes and tests 2-7 fail, as item 3 predicts. With item 3 as well, 7/7 pass.

### All four together
With items 1, 2 (option A, with the patched cudd) and 3(a) and 4 applied, `-DDDDMP_BUILD_TESTS=ON` gives
`100% tests passed, 0 tests failed out of 7` in each of these builds: cudd as a subproject (static; shared;
ASan/UBSan with `-fsanitize=address,undefined`, no sanitizer messages) and cudd installed (static; shared).

## Notes on cudd
These are not dddmp defects, but they affect dddmp's build:
- cudd `4.0.0-rc2`, the tag dddmp pins, installs a `cuddConfig.cmake` that includes `cuddTargets.cmake`
  but does not install that file. So `find_package(cudd)` fails against an installed `4.0.0-rc2`. Branch
  `4.0.0` fixes this (`cmake/install.cmake`).
- cudd branch `4.0.0` no longer links libm. The `find_library(MATH_LIBRARY m)` /
  `target_link_libraries(cudd PUBLIC ...)` lines of `4.0.0-rc2` were commented out in db0e672 and removed in 99ed7ee
  ([CUDD4-LIBM](CUDD4-LIBM.md) reports this). A static libcudd
  then leaves `exp`, `log` and `pow` undefined for its users, e.g. `testdddmp` and the consumer above. Shared
  builds happen to work because the C++ runtime pulls in libm. The cudd diff of option A restores the
  link. cuddorg/cudd PR #22 (open) also changes how the math library is linked.

Found while porting CUDD 3.0.0 to Rust (cudd-rust).
