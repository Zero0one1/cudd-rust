# CUDD4-LIBM: the exported CMake target of a static cudd does not name the math library, so C programs fail to link

| | |
|---|---|
| Affects | CUDD 4.0.0 only (cuddorg/cudd branch `4.0.0` at d1857bf), `CMakeLists.txt:180-186` (definition of the target `cudd`; the link to libm is missing). Not affected: CUDD 3.0.0 (built with autotools, no CMake package) and the tag `4.0.0-rc2`, which still links libm |
| Upstream status | present on 4.0.0 d1857bf. The link was commented out in db0e672 (2025-11-05), and the commented lines were removed in 99ed7ee (2025-11-07), the commit that made the installed package usable for `find_package`. The open pull request #22 ("Windows cmake build") would link libm again in a new file `cmake/unix.cmake`, as part of a larger change (read, not tested) |
| Kind | build and packaging: link error in projects that use cudd |
| Severity | medium (the default build, a static library, cannot be linked by a CMake project that uses only C; the workaround is one line) |
| Evidence | reproduced on 4.0.0 with cmake 3.28.3 and gcc 13.3.0: installed cudd with `find_package`, and cudd as a subproject |
| Patch tested | yes, on 4.0.0 d1857bf: the C project below builds and runs against a static and a shared install and with cudd as a subproject, and upstream's Catch2 suite passes (`ctest`: 1955/1955) |
| Related | `DDDMP-BUILD.md`: its cudd diff (option A of item 2) contains the same change to `CMakeLists.txt`, so apply it only once |

## In plain words
CUDD uses mathematical functions such as `exp`, `log` and `pow`. On Linux and most Unix systems these are in a separate
library, libm, and a C program must be linked with it (`-lm`). Projects built with CMake should not have to know this.
When CUDD is installed, it also installs a small description file which says what else a program must link, and CMake
adds it. In CUDD 4.0.0 this description does not mention libm. A C project that follows the instructions
therefore fails at the last step, linking, with "undefined reference to `exp'". Programs linked with the C++
compiler do not have the problem, because it always adds libm. This is also why CUDD's own tests do not notice it.

**Who is affected:** CMake projects that enable only the language C and use a static CUDD (the default), whether
installed or as a subproject. Projects that enable C++ too are affected only if CUDD was built without its C++
interface (`CUDD_BUILD_CPP_API=OFF`).

## Summary
`libcudd.a` needs `exp`, `log`, `pow` and `powl`, but the CMake target `cudd` has no link dependency on libm, so the
exported target `cudd::cudd` has no `INTERFACE_LINK_LIBRARIES`. A consumer that CMake links with the C compiler gets
undefined references. If the consumer enables C++, CMake links with the C++ compiler, because the exported target lists
`C;CXX` as its link languages, and that adds libm.

## Steps to reproduce
A minimal project with two files. `app/CMakeLists.txt`:
```cmake
cmake_minimum_required(VERSION 3.18)
project(app C)
find_package(cudd 4 REQUIRED)
add_executable(app main.c)
target_link_libraries(app PRIVATE cudd::cudd)
```
`app/main.c`:
```c
#include <stdio.h>
#include <cudd/cudd.h>

int main(void)
{
    DdManager *dd = Cudd_Init(2, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0);
    DdNode *f = Cudd_bddAnd(dd, Cudd_bddIthVar(dd, 0), Cudd_bddIthVar(dd, 1));
    Cudd_Ref(f);
    printf("minterms of x0 & x1: %g\n", Cudd_CountMinterm(dd, f, 2));
    Cudd_RecursiveDeref(dd, f);
    Cudd_Quit(dd);
    return 0;
}
```

Install cudd with the default options and build the project:

```
git clone https://github.com/cuddorg/cudd.git && git -C cudd checkout d1857bf    # branch 4.0.0
cmake -S cudd -B build-cudd -DCMAKE_INSTALL_PREFIX=$PWD/prefix
cmake --build build-cudd && cmake --install build-cudd
cmake -S app -B build-app -DCMAKE_PREFIX_PATH=$PWD/prefix
cmake --build build-app && ./build-app/app
```

Tested on Linux 6.12, gcc 13.3.0, x86-64, cmake 3.28.3.

## Expected behaviour
The project builds, and `app` prints
```
minterms of x0 & x1: 1
```

## Actual behaviour
Configuring succeeds (`Found CUDD version 4.0.0.`), but linking fails:
```
[100%] Linking C executable app
/usr/bin/ld: prefix/lib/libcudd.a(cuddCache.c.o): in function `cuddCacheProfile':
cuddCache.c:(.text+0x37b): undefined reference to `exp'
/usr/bin/ld: prefix/lib/libcudd.a(cuddUtil.c.o): in function `Cudd_CountMinterm':
cuddUtil.c:(.text+0x400b): undefined reference to `pow'
/usr/bin/ld: prefix/lib/libcudd.a(cuddUtil.c.o): in function `Cudd_LdblCountMinterm':
cuddUtil.c:(.text+0x4566): undefined reference to `powl'
...
/usr/bin/ld: prefix/lib/libcudd.a(cuddAnneal.c.o): in function `cuddAnnealing':
cuddAnneal.c:(.text+0xc84): undefined reference to `log'
/usr/bin/ld: cuddAnneal.c:(.text+0xc98): undefined reference to `log'
collect2: error: ld returned 1 exit status
```

The same `main.c` in other setups:

| cudd | `project(app C)` | `project(app C CXX)` |
|---|---|---|
| installed, static (default) | link error | works |
| installed, shared | works | works |
| installed, static, `CUDD_BUILD_CPP_API=OFF` | link error | link error |
| installed, shared, `CUDD_BUILD_CPP_API=OFF` | link error | link error |
| static, as a subproject (`add_subdirectory`) | link error | works |
| `4.0.0-rc2`, static, as a subproject | works | works |

An installed `4.0.0-rc2` cannot be used at all: its `cuddConfig.cmake` includes a `cuddTargets.cmake` that is not
installed.

A workaround for users, after `find_package`:
`set_property(TARGET cudd::cudd APPEND PROPERTY INTERFACE_LINK_LIBRARIES m)`.

## Analysis
The tag `4.0.0-rc2` had these lines (`CMakeLists.txt:185-187`):
```cmake
# Link the math library (libm)
find_library(MATH_LIBRARY m REQUIRED)
target_link_libraries(cudd PUBLIC ${MATH_LIBRARY})
```
db0e672 ("Update build script") commented the two commands out, and 99ed7ee ("Fix cmake target config logic for
downstream find_package usage") removed them. On d1857bf there is no `target_link_libraries` for `cudd`. The installed
`cuddTargets.cmake` sets only the include directories:
```cmake
set_target_properties(cudd::cudd PROPERTIES
  INTERFACE_INCLUDE_DIRECTORIES "${_IMPORT_PREFIX}/include;${_IMPORT_PREFIX}/include"
)
```
A shared libcudd works when the C++ interface is part of it, because the library is then linked with the C++
compiler and records libm itself. Without the C++ interface, `libcudd.so` has undefined references to `exp`, `log`,
`pow` and `powl`.

CI has a check for the installed package: `.github/workflows/test_cmake.yml` builds `extras/simple`, whose program is
in C. But `extras/simple/CMakeLists.txt` says `project(cudd_simple)` without a language, which enables C *and* C++, so
the program is linked with the C++ compiler and the check passes.

One possible reason for the removal (a guess; the commit messages do not give one): with
`${MATH_LIBRARY}`, the export contains the absolute path of the build machine, for example
`/usr/lib/x86_64-linux-gnu/libm.so`. An installed package should not contain such a path. The fix below uses the plain
name `m`.

## Suggested fix
Link libm by name where it exists (there is none with MSVC), and let the CI example enable only C, so that CI covers this
case:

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
--- a/extras/simple/CMakeLists.txt
+++ b/extras/simple/CMakeLists.txt
@@ -1,6 +1,6 @@
 cmake_minimum_required(VERSION 3.10)
 
-project(cudd_simple)
+project(cudd_simple C)
 
 find_package(cudd 4.0.0 REQUIRED)
 
```

The diff is against 4.0.0 d1857bf (`git apply --check` passes). With it, the installed `cuddTargets.cmake` contains
`INTERFACE_LINK_LIBRARIES "m"`, and CMake adds `-lm` to the link command. The C project above then builds and runs
with cudd installed (static, shared, and both with `CUDD_BUILD_CPP_API=OFF`) and as a static subproject. The changed
`extras/simple` fails to link against an unpatched static install and builds against a patched one. Upstream's
Catch2 suite passes (`ctest`: 1955/1955, Catch2 3.4.0, `-DCUDD_BUILD_WITH_STATS=ON -DCUDD_BUILD_TESTS=ON`). Not
tested on macOS or Windows.

Found while porting CUDD 3.0.0 to Rust (cudd-rust).
