#!/bin/sh
# Memory check of the C ABI layer: each C program of this directory is built
# against libcudd_capi (the Rust port) and run under valgrind memcheck. Any
# invalid read/write, use of uninitialised memory, or definitely lost block
# fails the program. (run_diff.sh compares outputs only, so a heap overflow
# that leaves the output unchanged passes there: see the vars_out fix.)
#
# Usage: run_valgrind.sh [program.c ...]   (default: all t_*.c)
# Env:   as run_diff.sh (CUDD_C_PREFIX, CAPI_LIB, CUDD_SRC, OUT).
# Exit status: number of failing programs. A run counts as clean only if the program
# exits as it does without valgrind and prints as many lines: valgrind itself
# exits with 1 when it cannot start (for example without the libc6-dbg symbols).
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
command -v valgrind > /dev/null || { echo "SKIP: valgrind not installed"; exit 0; }

if [ $# -eq 0 ]; then set -- "$here"/t_*.c; fi
fail=0
for prog in "$@"; do
    name=$(basename "$prog" .c)
    if ! $cc -O1 -g -I"$prefix/include" -I"$src/mtr" -I"$here" "$prog" "$capi" $syslibs -o "$out/$name.vg.bin" 2> "$out/$name.vg.cc.log"; then
        echo "FAIL $name: build (see $out/$name.vg.cc.log)"; fail=$((fail+1)); continue
    fi
    valgrind -q --error-exitcode=99 --leak-check=full --errors-for-leak-kinds=definite \
        "$out/$name.vg.bin" > "$out/$name.vg.out" 2> "$out/$name.vg.err"
    st=$?
    "$out/$name.vg.bin" > "$out/$name.plain.out" 2> /dev/null
    plain=$?
    if [ $st -eq 99 ]; then
        echo "FAIL $name: valgrind errors (see $out/$name.vg.err)"; fail=$((fail+1))
    elif [ $st -ne $plain ] || grep -q '^valgrind: ' "$out/$name.vg.err" \
        || [ "$(wc -l < "$out/$name.vg.out")" -ne "$(wc -l < "$out/$name.plain.out")" ]; then
        echo "FAIL $name: not a valid valgrind run (exit $st, without valgrind $plain; see $out/$name.vg.err)"
        fail=$((fail+1))
    else
        echo "ok   $name: no valgrind errors (exit $st)"
    fi
done
exit $fail
