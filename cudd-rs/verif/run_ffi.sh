#!/bin/bash
# Runs one C-vs-Rust harness of this crate: run_ffi.sh <harness> [kani args].
# Preprocesses the C sources with the reference build's config.h (the
# x86_64 build used by the difftests), then links them through Kani's c-ffi.
set -e
here=$(cd "$(dirname "$0")" && pwd)
src=$here/../../src_c
cfg=${CUDD_C_BUILD:-/utils/trans_proj/.temp/cbuild}
out=${VERIF_SCRATCH:-/utils/trans_proj/.temp/scratch-verif}/ffi
mkdir -p "$out"
inc="-I$cfg -I$src/cudd -I$src/st -I$src/mtr -I$src/epd -I$src/util"
gcc -E -P $inc "$here/csrc/c_side.c" -o "$out/c_side.i"
gcc -E -P $inc "$src/cudd/cuddTable.c" -o "$out/cuddTable.i"
h=$1; shift
cd "$here"
cargo kani --target-dir "$out/target" -Z c-ffi \
  --c-lib "$out/c_side.i" --c-lib "$out/cuddTable.i" \
  --exact --harness "harnesses::$h" "$@"
