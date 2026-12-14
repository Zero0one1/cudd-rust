#!/bin/bash
# Runs ONE Kani harness of cudd/src/verif_kani.rs with the settings used in
# REPORT.md: 20-minute timeout, 8 GiB address-space cap, unlimited stack
# (CBMC recurses deeply), the util_cpu_time stub (-Z stubbing), and CBMC
# field sensitivity for heap arrays up to 4096 elements (without it, Vec
# contents are not constant-propagated and even Cudd_Init does not finish).
#
#   verif/run_kani.sh unique::canonicity_2vars_1step [extra kani args]
#
# Logs: $VERIF_SCRATCH/logs/<harness>.log and .log.time (wall time, peak RSS).
h="$1"; shift
here=$(cd "$(dirname "$0")" && pwd)
scratch=${VERIF_SCRATCH:-/utils/trans_proj/.temp/scratch-verif}
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4}
ulimit -s unlimited
ulimit -v 8388608
mkdir -p "$scratch/logs"
log=$scratch/logs/$(echo "$h" | tr ':' '_').log
cd "$here/.." || exit 1
/usr/bin/time -f "WALL=%e s MAXRSS=%M KB EXIT=%x" -o "$log.time" \
  timeout 1200 cargo kani -p cudd-rs --target-dir "$scratch/target" \
  -Z stubbing --exact --harness "verif_kani::$h" "$@" \
  -Z unstable-options --cbmc-args --max-field-sensitivity-array-size 4096 \
  > "$log" 2>&1
grep -E "^VERIFICATION|Verification Time|^ \*\* |Complete -" "$log" | tail -6
cat "$log.time"
