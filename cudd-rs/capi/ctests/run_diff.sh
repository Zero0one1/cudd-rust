#!/bin/sh
# Differential run of the C programs in this directory: each one is built
# against the C libcudd and against libcudd_capi (the Rust port), run, and
# the two outputs are compared after normalize.py (the upstream address
# filter s/0x[0-9a-f]+//g, plus renaming of address-named BLIF nodes).
#
# Usage: run_diff.sh [program.c ...]       (default: all t_*.c)
# Env:   CUDD_C_PREFIX (default /utils/trans_proj/.temp/cinstall)
#        CAPI_LIB      (default <workspace>/target/debug/libcudd_capi.a)
#        CUDD_SRC      (default <repo>/src_c; for the mtr.h header only)
#        OUT           (default /utils/trans_proj/.temp/scratch-capi/ctests)
# Exit status: number of programs whose outputs differ or that failed.
set -u
here=$(cd "$(dirname "$0")" && pwd)
ws=$(cd "$here/../.." && pwd)
prefix=${CUDD_C_PREFIX:-/utils/trans_proj/.temp/cinstall}
capi=${CAPI_LIB:-$ws/target/debug/libcudd_capi.a}
out=${OUT:-/utils/trans_proj/.temp/scratch-capi/ctests}
mkdir -p "$out"
src=${CUDD_SRC:-$(cd "$ws/../src_c" && pwd)}
cc=${CC:-cc}
syslibs="-lm -lpthread -ldl -lgcc_s -lc"

if [ $# -eq 0 ]; then set -- "$here"/t_*.c; fi
fail=0
for prog in "$@"; do
    name=$(basename "$prog" .c)
    if ! $cc -O1 -g -I"$prefix/include" -I"$src/mtr" -I"$here" "$prog" "$prefix/lib/libcudd.a" -lm -o "$out/$name.c.bin" 2> "$out/$name.c.cc.log"; then
        echo "FAIL $name: C build (see $out/$name.c.cc.log)"; fail=$((fail+1)); continue
    fi
    if ! $cc -O1 -g -I"$prefix/include" -I"$src/mtr" -I"$here" "$prog" "$capi" $syslibs -o "$out/$name.rs.bin" 2> "$out/$name.rs.cc.log"; then
        echo "FAIL $name: Rust build (see $out/$name.rs.cc.log)"; fail=$((fail+1)); continue
    fi
    "$out/$name.c.bin" > "$out/$name.c.out" 2>&1; cs=$?
    "$out/$name.rs.bin" > "$out/$name.rs.out" 2>&1; rs=$?
    python3 -I "$here/normalize.py" < "$out/$name.c.out" > "$out/$name.c.flt"
    python3 -I "$here/normalize.py" < "$out/$name.rs.out" > "$out/$name.rs.flt"
    lines=$(wc -l < "$out/$name.c.flt")
    if [ $cs -ne $rs ]; then
        echo "FAIL $name: exit status C=$cs Rust=$rs"; fail=$((fail+1))
    elif ! diff "$out/$name.c.flt" "$out/$name.rs.flt" > "$out/$name.diff"; then
        echo "FAIL $name: outputs differ ($(grep -c '^[<>]' "$out/$name.diff") lines, see $out/$name.diff)"; fail=$((fail+1))
    else
        echo "ok   $name: identical ($lines lines, exit $cs)"
    fi
done
exit $fail
