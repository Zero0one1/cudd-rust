#!/usr/bin/env bash
# Runs the bounded Kani harnesses of verif-deduct/kani (ApaIntDivision).
# Usage: run_kani.sh [harness]   (default: all)
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/utils/trans_proj/.temp/scratch-deduct/kani-target}"
export CARGO_BUILD_JOBS=4
ulimit -v 6291456
cd "$HERE/kani"
if [ $# -ge 1 ]; then
  exec timeout 1800 cargo kani --harness "$1"
else
  exec timeout 1800 cargo kani
fi
