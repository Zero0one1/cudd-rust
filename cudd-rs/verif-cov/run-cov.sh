#!/bin/sh
# V-cov: source-based coverage of cudd/src by the whole test system.
#
# Usage: verif-cov/run-cov.sh NAME        (from anywhere; NAME = report name)
# Env:   S   scratch dir (default /utils/trans_proj/.temp/scratch-cov); the
#            instrumented target dir, the profraw files (one fresh subdir per
#            suite: $S/prof/NAME-*), the C/C++ program outputs and the reports
#            ($S/reports/NAME) go there. Nothing is written in the repository.
#        CUDD_DIFFTEST_SCALE / CUDD_DIFFTEST_SALT as for the difftests.
#
# Steps: instrumented `cargo test --workspace`; the capi C programs
# (run_diff.sh) and the upstream C/C++ programs (run_upstream.sh) linked to
# the instrumented libcudd_capi.a; the nanotrav golden tests with the
# instrumented debug nanotrav; the difftest binaries at modest scale; then
# merge + report (report.py) + classification of the uncovered lines
# (classify.py) + an HTML report in $S/reports/NAME/html.
set -u
here=$(cd "$(dirname "$0")" && pwd)
WS=$(cd "$here/.." && pwd)
name=${1:?usage: run-cov.sh NAME}
S=${S:-/utils/trans_proj/.temp/scratch-cov}
LLVM_BIN=${LLVM_BIN:-$(ls -d "$HOME"/.rustup/toolchains/stable-*/lib/rustlib/*/bin | head -1)}
export S WS LLVM_BIN
export CARGO_TARGET_DIR="$S/target" CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4}
export RUSTFLAGS="-C instrument-coverage"
mkdir -p "$S/prof" "$S/logs"
prof() { export LLVM_PROFILE_FILE="$S/prof/$name-$1/%4m.profraw"; }
cd "$WS" || exit 1

prof build
cargo test --workspace --no-run --message-format=json 2>/dev/null | python3 -I -c '
import sys, json
for l in sys.stdin:
    try: m = json.loads(l)
    except ValueError: continue
    if m.get("reason") == "compiler-artifact" and m.get("executable"): print(m["executable"])
' > "$S/objects-tests.txt"
cargo build -p cudd-capi -p nanotrav -p difftest --bins 2>&1 | tail -1

prof test
cargo test --workspace > "$S/logs/$name-test.log" 2>&1
grep "^test result" "$S/logs/$name-test.log" | awk '{p+=$4; f+=$6; i+=$8} END {print "cargo test: passed", p, "failed", f, "ignored", i}'

# The capi staticlib has no reference to the profiler runtime's registration
# object; force it in, or the C programs write no profile.
prof capi
CC="cc -Wl,-u,__llvm_profile_runtime" CAPI_LIB="$S/target/debug/libcudd_capi.a" OUT="$S/capi_out/ctests" \
    sh capi/ctests/run_diff.sh
CC="cc -Wl,-u,__llvm_profile_runtime" CXX="c++ -Wl,-u,__llvm_profile_runtime" \
    CAPI_LIB="$S/target/debug/libcudd_capi.a" OUT="$S/capi_out/cpp" sh capi/ctests/run_upstream.sh

prof ntr
python3 -I nanotrav/golden.py --exe "$S/target/debug/nanotrav" --out "$S/ntr_golden" | grep -v "^# exec"

prof dbins
B="$S/target/debug"
"$B/difftest" 1001 3000 8 | tail -1
"$B/difftest" 2001 3000 4 14 64 64 4096 | tail -1
"$B/difftest_g3" 1001 1500 8 | tail -1
"$B/difftest_g4a" 1001 2000 6 20 | tail -1
"$B/difftest_g4b" 1001 8 600 | tail -1

python3 -I "$here/report.py" "$name" "$name-test" "$name-capi" "$name-ntr" "$name-dbins"
python3 -I "$here/classify.py" "$name"
"$LLVM_BIN/llvm-cov" show -format=html -output-dir="$S/reports/$name/html" \
    -instr-profile "$S/reports/$name/all.profdata" "$S/target/debug/libcudd_capi.so" \
    $(sed 's/^/-object /' "$S/objects-tests.txt") \
    -ignore-filename-regex='(/rustc/|\.cargo/|/(difftest|capi|nanotrav|ctests|spec|spec-vs-c|bench|support-difftest)/|/tests/)' \
    > /dev/null 2>&1 && echo "html: $S/reports/$name/html/index.html"
