#!/usr/bin/env bash
# Runs Verus on the verif-deduct crate. Extra arguments go to verus
# (e.g. --verify-module apa, --verify-function apa_add, --time).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
TOOLS="${VERUS_TOOLS:-/utils/trans_proj/.temp/tools}"
export RUSTUP_HOME="${RUSTUP_HOME_VERUS:-$TOOLS/rustup}"
VERUS="${VERUS:-$TOOLS/verus-dl/verus-x86-linux/verus}"
ulimit -v 6291456  # 6 GiB
exec "$VERUS" --crate-type=lib --triggers-mode silent "$HERE/src/lib.rs" "$@"
