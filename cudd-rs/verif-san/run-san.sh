#!/bin/bash
# Run the C side of the CUDD test harnesses against the ASan+UBSan build
# (see build-c-san.sh). The full stdout/stderr of every process is kept as $LOGS/<tag>.stderr and
# all sanitizer reports go to stderr: gcc's separate libubsan ignores log_path, and with ASan's
# log_path a non-fatal ASan report written before a UBSan report and a later fatal ASan report was
# lost from the log file (seen with Cudd_zddIthVar). dedup-san.py groups the reports by kind and
# top frames.
#
# Usage: run-san.sh <what> [args]
#   ctests                 upstream `make check` in the sanitized build tree (testcudd, testextra,
#                          testst, testmtr, testdddmp, testobj, testmulti, nanotrav on 13 .blif runs)
#   build                  build difftest, spec-vs-c, support-difftest tests/bins against cinstall-san
#   difftest <bin> <salt> <scale> [extra args]   run a difftest binary
#   known [cases]          minimal unguarded triggers of the known C defects (known-defects.c)
#   conformance <seed> [categories]   spec-vs-c C-side conformance (SPEC_SEED=<seed>)
#   test <pkg> <target|all> <salt> <scale> [libtest args]  run test executables of a package
#                          (target = test file name, or the crate name for its unit tests)
#
# Env: LOGS (default .temp/scratch-san/logs), CARGO_TARGET_DIR (default .temp/scratch-san/target),
#      VMEM_KB (ulimit -v, default unlimited: ASan reserves 20 TB of virtual shadow; use RSS_MB).
set -u
ROOT=/utils/trans_proj/.temp
WT=${WT:-$ROOT/wt/san/cudd-rs}
LOGS=${LOGS:-$ROOT/scratch-san/logs2}
PREFIX=${PREFIX:-$ROOT/cinstall-san}
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$ROOT/scratch-san/target}
export CARGO_BUILD_JOBS=4
export CUDD_C_PREFIX=$PREFIX
# Link the gcc sanitizer runtimes into the Rust binaries. rustc links through cc with
# -nodefaultlibs, so -fsanitize=... does not pull them in: name them explicitly. They come after
# libc in the DT_NEEDED order, so the binaries must be run with libasan preloaded (ASan has to
# interpose malloc first); --as-needed keeps them out of build scripts.
export RUSTFLAGS="-C link-arg=-lasan -C link-arg=-lubsan"
ASAN_SO=$(readlink -f "$(gcc -print-file-name=libasan.so)")
unset LD_PRELOAD   # coreutils' libstdbuf.so would precede the ASan runtime
# List the test executables of a package (built with the flags above).
test_exes() {
  cargo test --release -p "$1" --no-run --message-format=json 2>/dev/null |
    python3 -c 'import sys,json
for l in sys.stdin:
    try: m=json.loads(l)
    except Exception: continue
    if m.get("reason")=="compiler-artifact" and m.get("executable") and m["profile"]["test"]:
        print(m["target"]["name"], m["executable"])'
}
mkdir -p "$LOGS"
san_env() {
  local tag=$1
  # RSS limit keeps ASan below ~3 GB per process; leaks are intentional in CUDD (freed by Cudd_Quit,
  # and harness managers are often dropped without it), so LeakSanitizer is off.
  export ASAN_OPTIONS="detect_leaks=0:halt_on_error=0:hard_rss_limit_mb=${RSS_MB:-3000}:allocator_may_return_null=1:detect_odr_violation=0"
  export UBSAN_OPTIONS="print_stacktrace=1:halt_on_error=0"
}
what=${1:-}
shift || true
case "$what" in
  ctests)
    san_env ctests
    cd $ROOT/cbuild-san
    make -j3 ACLOCAL=true AUTOCONF=true AUTOMAKE=true AUTOHEADER=true check > check.log 2>&1
    grep -E '^# (TOTAL|PASS|FAIL|ERROR)' check.log
    for f in */test_*.log; do cp "$f" "$LOGS/ctests-$(basename "$f" .log).stderr"; done
    ;;
  build)
    cd "$WT"
    cargo build --release -p difftest --bins --tests 2>&1 | tail -3
    cargo build --release -p spec-vs-c --tests 2>&1 | tail -3
    cargo build --release -p support-difftest --bins --tests 2>&1 | tail -3
    ;;
  difftest)
    bin=$1; salt=$2; scale=$3; shift 3
    san_env "difftest-$bin-s$salt"
    export CUDD_DIFFTEST_SALT=$salt CUDD_DIFFTEST_SCALE=$scale
    LD_PRELOAD=$ASAN_SO timeout ${TMO:-3600} "$CARGO_TARGET_DIR/release/$bin" "$@" > "$LOGS/difftest-$bin-s$salt.stderr" 2>&1
    echo "exit=$?"; tail -n 3 "$LOGS/difftest-$bin-s$salt.stderr"
    ;;
  test)
    pkg=$1; t=$2; salt=$3; scale=$4; shift 4
    export CUDD_DIFFTEST_SALT=$salt CUDD_DIFFTEST_SCALE=$scale
    cd "$WT"
    test_exes "$pkg" | while read -r name exe; do
      if [ "$t" != all ] && [ "$t" != "$name" ]; then continue; fi
      echo "== $pkg/$name"
      san_env "test-$pkg-$name-s$salt"
      LD_PRELOAD=$ASAN_SO timeout ${TMO:-3600} "$exe" --test-threads=${THREADS:-1} "$@" > "$LOGS/test-$pkg-$name-s$salt.stderr" 2>&1
      echo "exit=$?"
      grep -E "^test result|FAILED|panicked" "$LOGS/test-$pkg-$name-s$salt.stderr" | head -20
    done
    ;;
  known)
    # Unguarded minimal triggers of the known C defects, one process per case.
    out=$ROOT/scratch-san/known
    mkdir -p "$out" "$ROOT/scratch-san/tmp"
    export TMPDIR=$ROOT/scratch-san/tmp
    gcc -g -O1 -fsanitize=address,undefined,float-cast-overflow -fsanitize-recover=all -fno-omit-frame-pointer \
      -I"$PREFIX/include" -I"${SRC:-/utils/trans_proj/cudd/src_c}/util" -I"${SRC:-/utils/trans_proj/cudd/src_c}/mtr" -I"$ROOT/cbuild-san" "$WT/verif-san/known-defects.c" "$PREFIX/lib/libcudd.a" -lm -o "$out/known-defects" || exit 1
    cd "$out"
    for c in ${*:-$(./known-defects)}; do
      san_env "known-$c"
      timeout ${TMO:-20} ./known-defects "$c" > "$LOGS/known-$c.stderr" 2>&1
      echo "$c: exit=$? $(grep -c 'ERROR: AddressSanitizer' "$LOGS/known-$c.stderr") asan, $(grep -c 'runtime error' "$LOGS/known-$c.stderr") ubsan reports"
    done
    ;;
  conformance)
    salt=$1; shift
    san_env "conformance-s$salt"
    SPEC_SEED=$salt LD_PRELOAD=$ASAN_SO timeout ${TMO:-3600} "$CARGO_TARGET_DIR/release/conformance" --c-only "$@" > "$LOGS/conformance-s$salt.stderr" 2>&1
    echo "exit=$?"; grep "TOTAL C" "$LOGS/conformance-s$salt.stderr"
    ;;
  *) sed -n '2,15p' "$0"; exit 2;;
esac
