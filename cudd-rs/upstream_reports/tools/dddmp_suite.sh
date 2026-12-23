#!/bin/bash
# dddmp_suite.sh DDDMP_SRC PREFIX WORKDIR CUDD4_SRC
# Builds tests/testdddmp.c against PREFIX (an install from build_dddmp.sh) and runs dddmp's 7 test scripts from
# tests/exp. They are autoconf templates, so @top_srcdir@ and @EXEEXT@ are substituted here, and their trailing
# "rm -f" of the .tmp outputs is disabled. Output is TAP, like tests/test_dddmp.test.in.
# NORMVER=1: the expected files say ".ver DDDMP-2.0", but DDDMP_VERSION is "DDDMP-4.0" since 5026c73
# (DDDMP-BUILD.md item 3); this accepts that line.
src=${1:?}; P=${2:?}; W=${3:?}; CUDD4=${4:?}
mkdir -p "$W/dddmp/exp"
cp "$src"/tests/exp/* "$W/dddmp/exp/"
[ "$NORMVER" = 1 ] && sed -i "s/^\(c \)\{0,1\}\.ver DDDMP-2\.0\$/\1.ver DDDMP-4.0/" "$W"/dddmp/exp/*.bdd "$W"/dddmp/exp/*.add "$W"/dddmp/exp/*.bis* "$W"/dddmp/exp/*.max* "$W"/dddmp/exp/*.cnf
for n in 1 2 3 4 5 6 7; do
  sed -e "s|@top_srcdir@|../..|" -e 's|@EXEEXT@||' -e 's|^rm -f|: rm -f|' "$W/dddmp/exp/test$n.sh.in" > "$W/dddmp/exp/test$n.sh"
  chmod +x "$W/dddmp/exp/test$n.sh"
done
SAN=""; case "$P" in *san*) SAN="-fsanitize=address,undefined";; esac
cc -O2 -g $SAN -I"$P/include/cudd" -I"$P/include" -I"$src/src" -I"$CUDD4/src" "$src/tests/testdddmp.c" "$P/lib/libdddmp.a" "$P/lib/libcudd.a" -lm -o "$W/dddmp/testdddmp" > "$W/cc.log" 2>&1 || { echo "COMPILE FAIL"; cat "$W/cc.log"; exit 2; }
cd "$W/dddmp/exp"; unset LD_PRELOAD; export ASAN_OPTIONS=${ASAN_OPTIONS:-detect_leaks=0:halt_on_error=0} UBSAN_OPTIONS=print_stacktrace=1
fail=0
echo 1..7
for n in 1 2 3 4 5 6 7; do
  timeout 300 ./test$n.sh > "test$n.log" 2>&1
  if [ $? = 0 ]; then echo "ok $n"; else echo "not ok $n"; fail=1; fi
done
exit $fail
