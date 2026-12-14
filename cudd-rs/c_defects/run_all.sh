#!/usr/bin/env bash
# Builds and runs every C defect reproducer in c_defects/repro/ against the reference CUDD 3.0
# build and checks the expected markers. See cudd-rs/C_DEFECTS.md.
#
# Usage: c_defects/run_all.sh [-v] [NAME_SUBSTRING...]
#   -v    print the output of every reproducer
#   NAME  run only reproducers whose file name contains one of the substrings (e.g. cd013)
#
# Header directives of a reproducer (lines starting with "//@ "):
#   build: plain | san | cxx | debug   plain: libcudd.a (-O1); san: ASan+UBSan build of libcudd.a and
#                                  of the reproducer; cxx: C++ (cuddObj) against libcudd.a; debug: the -DDD_DEBUG
#                                  library of build-c-debug.sh (CUDD_DEBUG_PREFIX; SKIP when unset)
#   args: ...                      command-line arguments
#   env: VAR=value                 extra environment (repeatable)
#   timeout: N                     seconds (default 120)
#   expect: ERE                    must match the combined stdout+stderr (repeatable, all required)
#   skip: reason                   listed as SKIP, not built
#
# Environment (defaults in parentheses):
#   CUDD_PREFIX      reference install (/utils/trans_proj/.temp/cinstall)
#   CUDD_SAN_PREFIX  sanitizer install (/utils/trans_proj/.temp/cinstall-san)
#   CUDD_CBUILD      configured build tree, for config.h (/utils/trans_proj/.temp/cbuild)
#   CUDD_SRC         C sources, for internal headers (<repo>/src_c)
#   CUDD_DEBUG_PREFIX  -DDD_DEBUG install from build-c-debug.sh (unset: debug reproducers are skipped)
#   CD_OUT           build and run directory (/utils/trans_proj/.temp/scratch-defects/run)
set -u

HERE=$(cd "$(dirname "$0")" && pwd)
PREFIX=${CUDD_PREFIX:-/utils/trans_proj/.temp/cinstall}
SAN_PREFIX=${CUDD_SAN_PREFIX:-/utils/trans_proj/.temp/cinstall-san}
CBUILD=${CUDD_CBUILD:-/utils/trans_proj/.temp/cbuild}
SRC=${CUDD_SRC:-$(cd "$HERE/../.." && pwd)/src_c}
OUT=${CD_OUT:-/utils/trans_proj/.temp/scratch-defects/run}
CC=${CC:-gcc}
CXX=${CXX:-g++}

VERBOSE=0
FILTERS=()
for a in "$@"; do
  case "$a" in
    -v) VERBOSE=1 ;;
    *) FILTERS+=("$a") ;;
  esac
done

mkdir -p "$OUT"
INC=(-I"$HERE/repro" -DHAVE_CONFIG_H -I"$CBUILD" -I"$SRC/cudd" -I"$SRC/st" -I"$SRC/mtr" -I"$SRC/epd"
     -I"$SRC/util" -I"$SRC/dddmp" -I"$SRC/cplusplus")
SANFLAGS=(-fsanitize=address,undefined,float-cast-overflow -fsanitize-recover=all -fno-omit-frame-pointer)

pass=0; fail=0; skip=0; failed=()
for src in "$HERE"/repro/cd*.c "$HERE"/repro/cd*.cc; do
  [ -e "$src" ] || continue
  base=$(basename "$src"); name=${base%.*}
  if [ ${#FILTERS[@]} -gt 0 ]; then
    hit=0; for f in "${FILTERS[@]}"; do case "$name" in *"$f"*) hit=1 ;; esac; done
    [ $hit = 1 ] || continue
  fi
  build=$(sed -n 's|^//@ build: *||p' "$src" | head -1); build=${build:-plain}
  args=$(sed -n 's|^//@ args: *||p' "$src" | head -1)
  tmo=$(sed -n 's|^//@ timeout: *||p' "$src" | head -1); tmo=${tmo:-120}
  skipr=$(sed -n 's|^//@ skip: *||p' "$src" | head -1)
  mapfile -t envs < <(sed -n 's|^//@ env: *||p' "$src")
  mapfile -t expects < <(sed -n 's|^//@ expect: *||p' "$src")
  if [ -n "$skipr" ]; then
    echo "SKIP  $name ($skipr)"; skip=$((skip+1)); continue
  fi
  if [ "$build" = debug ] && [ -z "${CUDD_DEBUG_PREFIX:-}" ]; then
    echo "SKIP  $name (needs CUDD_DEBUG_PREFIX: a -DDD_DEBUG libcudd from c_defects/build-c-debug.sh)"; skip=$((skip+1)); continue
  fi
  dir="$OUT/$name"; mkdir -p "$dir"; bin="$dir/$name"; log="$dir/output.txt"
  case "$build" in
    plain) cmd=("$CC" -std=gnu11 -O1 -g -w -Werror=implicit-function-declaration "${INC[@]}" "$src" "$PREFIX/lib/libcudd.a" -lm -o "$bin") ;;
    san)   cmd=("$CC" -std=gnu11 -O1 -g -w -Werror=implicit-function-declaration "${SANFLAGS[@]}" "${INC[@]}" "$src" "$SAN_PREFIX/lib/libcudd.a" -lm -o "$bin") ;;
    debug) cmd=("$CC" -std=gnu11 -O1 -g -w -Werror=implicit-function-declaration -DDD_DEBUG "${INC[@]}" "$src" "${CUDD_DEBUG_PREFIX:-}/lib/libcudd.a" -lm -o "$bin") ;;
    cxx)   cmd=("$CXX" -O1 -g -w -Werror=implicit-function-declaration "${INC[@]}" "$src" "$PREFIX/lib/libcudd.a" -lm -o "$bin") ;;
    *) echo "FAIL  $name (unknown build '$build')"; fail=$((fail+1)); failed+=("$name"); continue ;;
  esac
  if ! "${cmd[@]}" > "$dir/build.txt" 2>&1; then
    echo "FAIL  $name (build failed, see $dir/build.txt)"; fail=$((fail+1)); failed+=("$name"); continue
  fi
  runenv=(env)
  if [ "$build" = san ]; then
    # ASan must be the first preloaded runtime: drop any LD_PRELOAD (e.g. libstdbuf).
    runenv+=(-u LD_PRELOAD ASAN_OPTIONS=${ASAN_OPTIONS:-detect_leaks=0:halt_on_error=0} UBSAN_OPTIONS=print_stacktrace=1)
  fi
  for e in "${envs[@]}"; do [ -n "$e" ] && runenv+=("$e"); done
  # shellcheck disable=SC2086
  (cd "$dir" && "${runenv[@]}" timeout -k 5 "$tmo" "$bin" $args) > "$log" 2>&1
  status=$?
  echo "[exit status $status]" >> "$log"
  ok=1; missing=""
  for pat in "${expects[@]}"; do
    [ -n "$pat" ] || continue
    if ! grep -E -q -- "$pat" "$log"; then ok=0; missing="$missing [$pat]"; fi
  done
  [ ${#expects[@]} -gt 0 ] || { ok=0; missing=" (no expect directive)"; }
  if [ $ok = 1 ]; then
    echo "PASS  $name"; pass=$((pass+1))
  else
    echo "FAIL  $name (missing:$missing; output in $log)"; fail=$((fail+1)); failed+=("$name")
  fi
  if [ $VERBOSE = 1 ]; then sed 's/^/      | /' "$log" | head -60; fi
done

echo "----"
echo "run_all: $pass passed, $fail failed, $skip skipped (outputs in $OUT)"
[ $fail = 0 ] || { echo "failed: ${failed[*]}"; exit 1; }
exit 0
