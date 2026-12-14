#!/usr/bin/env bash
# Runs Verus on the verif-deduct crate. Extra arguments go to verus
# (e.g. --verify-module apa, --verify-function apa_add, --time).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
TOOLS="${VERUS_TOOLS:-/utils/trans_proj/.temp/tools}"
export RUSTUP_HOME="${RUSTUP_HOME_VERUS:-$TOOLS/rustup}"
VERUS="${VERUS:-$TOOLS/verus-dl/verus-x86-linux/verus}"
ulimit -v 6291456  # 6 GiB
# 4 threads: with more, thread stacks under the 6 GiB cap make by(compute)
# fail to spawn threads (EAGAIN panics in the interpreter).
exec "$VERUS" --crate-type=lib --triggers-mode silent --num-threads 4 "$HERE/src/lib.rs" "$@"
