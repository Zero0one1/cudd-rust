#!/bin/sh
# Builds two nanotrav binaries (and two testextra binaries) from the same C
# sources: one linked with the C library, one with the Rust drop-in library.
#   OUT=dir [CUDD_C_BUILD=src_c] [CUDD_C_PREFIX=cinstall] [CAPI_LIB=.../libcudd_capi.a] sh build.sh
# Build the drop-in library first: cargo build -p cudd-capi --profile perf
set -eu
here=$(cd "$(dirname "$0")" && pwd)
ws=$(cd "$here/../.." && pwd)
root=$(cd "$ws/.." && pwd)
src=${CUDD_SRC:-$root/src_c}
cb=${CUDD_C_BUILD:-$root/src_c}
prefix=${CUDD_C_PREFIX:-$root/cinstall}
capi=${CAPI_LIB:-$ws/target/perf/libcudd_capi.a}
out=${OUT:?set OUT to a scratch directory}
mkdir -p "$out/src" "$out/obj"
python3 -I "$here/patch_nt.py" "$src/nanotrav" "$out/src"
inc="-DHAVE_CONFIG_H -I$cb -I$out/src -I$src/cudd -I$src/epd -I$src/mtr -I$src/st -I$src/util -I$src/dddmp"
objs=""
for f in "$out"/src/*.c "$here/dddmp_stubs.c" "$src/cudd/testextra.c"; do
    o="$out/obj/$(basename "$f" .c).o"
    ${CC:-cc} -O2 -g -Werror=implicit-function-declaration $inc -c "$f" -o "$o"
    case "$o" in */testextra.o) ;; *) objs="$objs $o" ;; esac
done
# st, util and mtr come from the C build on both sides: the drop-in library
# exports only cudd.h (and the few Epd functions it needs). Only their objects
# are given to the Rust link, so no Cudd_* function can come from the C library.
support=$(ls "$cb"/st/cudd_libcudd_la-*.o "$cb"/util/cudd_libcudd_la-*.o "$cb"/mtr/cudd_libcudd_la-*.o)
rs="$capi -lm -lpthread -ldl -lgcc_s -lc"
${CC:-cc} $objs "$prefix/lib/libcudd.a" -lm -o "$out/nanotrav.c.bin"
${CC:-cc} $objs $support $rs -o "$out/nanotrav.rs.bin"
${CC:-cc} "$out/obj/testextra.o" "$prefix/lib/libcudd.a" -lm -o "$out/testextra.c.bin"
${CC:-cc} "$out/obj/testextra.o" $support $rs -o "$out/testextra.rs.bin"
${CC:-cc} -O2 "$here/runt.c" -o "$out/runt"
echo "built in $out"
