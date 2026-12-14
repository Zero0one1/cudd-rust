#!/usr/bin/env bash
# Builds a -DDD_DEBUG variant of the reference CUDD 3.0 library (same sources and config.h as the
# reference build) for the reproducers that need C's DD_DEBUG assertions (C_DEFECTS_R2.md, CD-136).
# Usage: c_defects/build-c-debug.sh [OUTDIR]   (default /utils/trans_proj/.temp/scratch-defects2/cdebug)
# Result: OUTDIR/lib/libcudd.a; reproducers with "//@ build: debug" are linked against it by
# run_all.sh when CUDD_DEBUG_PREFIX=OUTDIR is set (otherwise they are listed as SKIP).
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
SRC=${CUDD_SRC:-$(cd "$HERE/../.." && pwd)/src_c}
CBUILD=${CUDD_CBUILD:-/utils/trans_proj/.temp/cbuild}
OUT=${1:-/utils/trans_proj/.temp/scratch-defects2/cdebug}
CC=${CC:-gcc}
mkdir -p "$OUT/obj" "$OUT/lib"
INC=(-DHAVE_CONFIG_H -DDD_DEBUG -I"$CBUILD" -I"$SRC/cudd" -I"$SRC/st" -I"$SRC/mtr" -I"$SRC/epd" -I"$SRC/util" -I"$SRC/dddmp")
objs=()
for d in cudd mtr st epd util dddmp; do
  for f in "$SRC/$d"/*.c; do
    case "$(basename "$f")" in test*.c) continue ;; esac
    o="$OUT/obj/${d}_$(basename "${f%.c}").o"
    "$CC" -std=gnu11 -O1 -g -w "${INC[@]}" -c "$f" -o "$o"
    objs+=("$o")
  done
done
ar rcs "$OUT/lib/libcudd.a" "${objs[@]}"
echo "built $OUT/lib/libcudd.a (${#objs[@]} objects, -DDD_DEBUG)"
