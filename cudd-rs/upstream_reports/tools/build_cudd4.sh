#!/bin/bash
# build_cudd4.sh SRC OUT : build and install cuddorg/cudd (branch 4.0.0, tested at d1857bf) twice:
#   OUT/i4     plain (-O2 -g)
#   OUT/i4san  ASan + UBSan
# Then run upstream's own suite with: ctest --test-dir OUT/b4 -j4   (Catch2 is fetched by CMake)
# Reproducers link e.g.: cc -I$OUT/i4/include repro.c $OUT/i4/lib/libcudd.a -lm
set -e
S=${1:?cudd 4.0.0 source dir}; B=${2:?output dir}
cmake -S "$S" -B "$B/b4" -DCMAKE_BUILD_TYPE=None -DCMAKE_C_FLAGS="-O2 -g" -DCMAKE_CXX_FLAGS="-O2 -g" -DCMAKE_INSTALL_PREFIX="$B/i4" > "$B/b4.log" 2>&1
cmake --build "$B/b4" -j4 >> "$B/b4.log" 2>&1
cmake --install "$B/b4" >> "$B/b4.log" 2>&1
SF="-O1 -g -fsanitize=address,undefined,float-cast-overflow -fsanitize-recover=all -fno-omit-frame-pointer"
cmake -S "$S" -B "$B/b4san" -DCMAKE_BUILD_TYPE=None -DCMAKE_C_FLAGS="$SF" -DCMAKE_CXX_FLAGS="$SF" -DCMAKE_EXE_LINKER_FLAGS="-fsanitize=address,undefined" -DCMAKE_INSTALL_PREFIX="$B/i4san" > "$B/b4san.log" 2>&1
cmake --build "$B/b4san" -j4 >> "$B/b4san.log" 2>&1
cmake --install "$B/b4san" >> "$B/b4san.log" 2>&1
echo DONE
