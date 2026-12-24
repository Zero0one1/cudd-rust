#!/bin/bash
# build_dddmp.sh OUT NAME DDDMP_SRC CUDD4_SRC [san]
# Builds cuddorg/dddmp (main, tested at 4c9e9e1) with cudd 4.0.0 (d1857bf) as its CMake subproject, taken from
# CUDD4_SRC instead of being fetched, into OUT/b-NAME and installs into OUT/i-NAME.
O=${1:?out dir}; name=${2:?name}; src=${3:?dddmp src}; cudd=${4:?cudd 4.0.0 src}; san=$5
F="-O2 -g"; L=""
if [ "$san" = san ]; then F="-O1 -g -fsanitize=address,undefined,float-cast-overflow -fsanitize-recover=all -fno-omit-frame-pointer"; L="-fsanitize=address,undefined"; fi
cmake -S "$src" -B "$O/b-$name" -DCMAKE_BUILD_TYPE=None -DCMAKE_C_FLAGS="$F" -DCMAKE_CXX_FLAGS="$F" -DCMAKE_EXE_LINKER_FLAGS="$L" \
  -DFETCHCONTENT_SOURCE_DIR_CUDD="$cudd" -DFETCHCONTENT_FULLY_DISCONNECTED=ON -DCMAKE_INSTALL_PREFIX="$O/i-$name" > "$O/b-$name.log" 2>&1 || { echo CONFIGFAIL; exit 1; }
cmake --build "$O/b-$name" -j8 >> "$O/b-$name.log" 2>&1 || { echo BUILDFAIL; exit 1; }
cmake --install "$O/b-$name" >> "$O/b-$name.log" 2>&1 || { echo INSTALLFAIL; exit 1; }
# The cudd subproject has its own install step; dddmp.h includes <cudd/cudd.h>.
cmake --install "$O/b-$name/_deps/cudd-build" --prefix "$O/i-$name" >> "$O/b-$name.log" 2>&1 || { echo INSTALLFAIL cudd; exit 1; }
echo OK
