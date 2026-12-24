#!/bin/bash
# build_cudd4.sh SRC OUT : build and install cuddorg/cudd (branch 4.0.0, tested at d1857bf) twice, in parallel:
#   OUT/i4     plain (-O2 -g)
#   OUT/i4san  ASan + UBSan
# With CATCH2=<Catch2 3.4.0 install prefix>, also build upstream's test suite with upstream's CI flags in OUT/t4.
# Run it with: ctest --test-dir OUT/t4 -j8
# Reproducers link e.g.: cc -I$OUT/i4/include/cudd repro.c $OUT/i4/lib/libcudd.a -lm
set -u
S=${1:?cudd 4.0.0 source dir}; B=${2:?output dir}
mkdir -p "$B" || exit 1

one() { # NAME INSTALL_PREFIX CMAKE_ARGS...
  local n=$1 p=$2; shift 2
  { cmake -S "$S" -B "$B/$n" -DCMAKE_INSTALL_PREFIX="$p" "$@" && cmake --build "$B/$n" -j8 &&
    cmake --install "$B/$n"; } > "$B/$n.log" 2>&1
}
SF="-O1 -g -fsanitize=address,undefined,float-cast-overflow -fsanitize-recover=all -fno-omit-frame-pointer"
one b4 "$B/i4" -DCMAKE_BUILD_TYPE=None -DCMAKE_C_FLAGS="-O2 -g" -DCMAKE_CXX_FLAGS="-O2 -g" & p1=$!
one b4san "$B/i4san" -DCMAKE_BUILD_TYPE=None -DCMAKE_C_FLAGS="$SF" -DCMAKE_CXX_FLAGS="$SF" \
  -DCMAKE_EXE_LINKER_FLAGS="-fsanitize=address,undefined" & p2=$!
p3=
if [ -n "${CATCH2:-}" ]; then
  one t4 "$B/it4" -DCUDD_BUILD_WITH_STATS=ON -DCUDD_BUILD_TESTS=ON -DCMAKE_PREFIX_PATH="$CATCH2" & p3=$!
fi
rc=0
wait $p1 || { echo "plain build failed: $B/b4.log"; rc=1; }
wait $p2 || { echo "sanitizer build failed: $B/b4san.log"; rc=1; }
if [ -n "$p3" ]; then wait $p3 || { echo "test build failed: $B/t4.log"; rc=1; }; fi
[ $rc = 0 ] && echo DONE
exit $rc
