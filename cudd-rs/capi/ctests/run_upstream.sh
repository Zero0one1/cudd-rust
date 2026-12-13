#!/bin/sh
# Upstream test programs that need only the public headers, built against
# libcudd (C) and against libcudd_capi (Rust port):
#  * cudd/testextra.c (cudd.h, util.h macros), golden cudd/extra.out with the
#    filter of cudd/test_cudd.test.in;
#  * the C++ wrapper (src_c/cplusplus: cuddObj.cc, testobj.cc, testmulti.cc). Each output is compared with the golden test.out / multi.out using
# the upstream filter of test_obj.test.in, and the C and Rust outputs with
# each other (after the same filter, which drops times and the PrintInfo
# statistics, and normalize.py --sort-dot).
#
# cuddObj.cc includes cuddInt.h and reads node->ref only in verbose mode
# (verbosity > 2); the tests run with verbosity 2, as upstream.
#
# Env: CUDD_SRC (default <repo>/src_c), CUDD_CBUILD, CUDD_C_PREFIX, CAPI_LIB, OUT.
set -u
here=$(cd "$(dirname "$0")" && pwd)
ws=$(cd "$here/../.." && pwd)
src=${CUDD_SRC:-$(cd "$ws/../src_c" && pwd)}
cbuild=${CUDD_CBUILD:-/utils/trans_proj/.temp/cbuild}
prefix=${CUDD_C_PREFIX:-/utils/trans_proj/.temp/cinstall}
capi=${CAPI_LIB:-$ws/target/debug/libcudd_capi.a}
out=${OUT:-/utils/trans_proj/.temp/scratch-capi/cpp}
mkdir -p "$out"
cxx=${CXX:-c++}
inc="-DHAVE_CONFIG_H -I$cbuild -I$src/cplusplus -I$src/cudd -I$src/epd -I$src/mtr -I$src/st -I$src/util"
syslibs="-lm -lpthread -ldl -lgcc_s -lc"
fail=0

# testobj without testZdd2, which needs Cudd_zddShuffleHeap (G4b, not
# ported): the rest of testobj is still compared C vs Rust.
sed 's/^    testZdd2(mgr,verbosity);/    \/\/ testZdd2 skipped (needs G4b)/' "$src/cplusplus/testobj.cc" > "$out/testobj_noz2.cc"
grep -q 'testZdd2 skipped' "$out/testobj_noz2.cc" || { echo "FAIL: could not patch testobj.cc"; exit 1; }

for t in testobj testmulti testobj_noz2; do
    for side in c rs; do
        if [ $side = c ]; then lib="$prefix/lib/libcudd.a -lm -lpthread"; else lib="$capi $syslibs"; fi
        tsrc="$src/cplusplus/$t.cc"; [ -f "$tsrc" ] || tsrc="$out/$t.cc"
        if ! $cxx -O1 -g -std=c++11 $inc "$tsrc" "$src/cplusplus/cuddObj.cc" $lib -o "$out/$t.$side.bin" 2> "$out/$t.$side.cc.log"; then
            echo "FAIL $t ($side): build, see $out/$t.$side.cc.log"; fail=$((fail+1)); continue 2
        fi
    done
done

filter() {
    sed -r -e 's/0x[0-9a-f][0-9a-f]*//g' -e 's/dashed//' -e 's/dotted//' \
        -e 's/[0-9][0-9]*.bytes//' -e 's/[0-9][0-9]* ms//' -e '/modifiable/,$d' "$1"
}

run() { # name arg golden
    t=$1; arg=$2; gold=$3
    for side in c rs; do
        [ -x "$out/$t.$side.bin" ] || return
        "$out/$t.$side.bin" $arg > "$out/$t.$side.tst" 2>&1; echo $? > "$out/$t.$side.status"
        [ -n "$gold" ] || continue
        filter "$out/$t.$side.tst" > "$out/$t.$side.flt"
        if diff -b "$out/$t.$side.flt" "$out/$gold.flt" > "$out/$t.$side.golden.diff"; then
            echo "ok   $t ($side) vs golden $gold.out (exit $(cat "$out/$t.$side.status"))"
        else
            echo "FAIL $t ($side) vs golden: $(grep -c '^[<>]' "$out/$t.$side.golden.diff") lines, see $out/$t.$side.golden.diff"
            fail=$((fail+1))
        fi
    done
    filter "$out/$t.c.tst" | python3 -I "$here/normalize.py" --sort-dot > "$out/$t.c.nrm"
    filter "$out/$t.rs.tst" | python3 -I "$here/normalize.py" --sort-dot > "$out/$t.rs.nrm"
    if [ "$(cat "$out/$t.c.status")" != "$(cat "$out/$t.rs.status")" ]; then
        echo "FAIL $t: exit status C=$(cat "$out/$t.c.status") Rust=$(cat "$out/$t.rs.status")"
    fi
    if diff "$out/$t.c.nrm" "$out/$t.rs.nrm" > "$out/$t.c-rs.diff"; then
        echo "ok   $t: C and Rust outputs identical ($(wc -l < "$out/$t.c.nrm") lines)"
    else
        echo "FAIL $t: C vs Rust differ ($(grep -c '^[<>]' "$out/$t.c-rs.diff") lines, see $out/$t.c-rs.diff)"
        fail=$((fail+1))
    fi
}

# testextra (C): its own filter (cudd/test_cudd.test.in).
xfilter() {
    sed -r -e '2,3d' -e '/Cache used slots/d' -e '/Average distance/d' -e '/modifiable/,$d' \
        -e 's/[0-9][0-9]*\.?[0-9]* sec//' -e '/so far/d' "$1"
}
for side in c rs; do
    if [ $side = c ]; then lib="$prefix/lib/libcudd.a -lm"; else lib="$capi $syslibs"; fi
    ${CC:-cc} -O1 -g $inc "$src/cudd/testextra.c" $lib -o "$out/testextra.$side.bin" 2> "$out/testextra.$side.cc.log" \
        || { echo "FAIL testextra ($side): build, see $out/testextra.$side.cc.log"; fail=$((fail+1)); }
done
xfilter "$src/cudd/extra.out" > "$out/extra.flt"
for side in c rs; do
    [ -x "$out/testextra.$side.bin" ] || continue
    "$out/testextra.$side.bin" 2 > "$out/testextra.$side.tst" 2>&1; st=$?
    xfilter "$out/testextra.$side.tst" > "$out/testextra.$side.flt"
    if [ $st -eq 0 ] && diff -b "$out/testextra.$side.flt" "$out/extra.flt" > "$out/testextra.$side.golden.diff"; then
        echo "ok   testextra ($side) vs golden extra.out ($(wc -l < "$out/extra.flt") lines)"
    else
        echo "FAIL testextra ($side) vs golden (exit $st), see $out/testextra.$side.golden.diff"; fail=$((fail+1))
    fi
done

filter "$src/cplusplus/test.out" > "$out/test.flt"
filter "$src/cplusplus/multi.out" > "$out/multi.flt"
run testobj 2 test
run testmulti 4 multi
run testobj_noz2 2 ""
exit $fail
