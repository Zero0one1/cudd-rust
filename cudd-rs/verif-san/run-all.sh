#!/bin/bash
# Full sanitizer campaign (at most 3 sanitized processes at a time). Results in $LOGS
# (default .temp/scratch-san/logs2); summarise with dedup-san.py.
#   build-c-san.sh && run-san.sh build && run-all.sh && dedup-san.py
set -u
R="$(dirname "$0")/run-san.sh"
ROOT=/utils/trans_proj/.temp
OUT=${OUT:-$ROOT/scratch-san/campaign}
mkdir -p "$OUT"
"$R" ctests > "$OUT/ctests.out" 2>&1            # make -j3: three processes on its own
"$R" known > "$OUT/known.out" 2>&1
( for s in 1 2 3; do "$R" test difftest all $s 1; done ) > "$OUT/lane1.out" 2>&1 &
# The difftest binary has no salt: the second run uses other seeds (the tag still says s2).
( "$R" difftest difftest 1 1 1 3000 100
  "$R" difftest difftest 2 1 5001 3000 100
  "$R" difftest difftest_g3 1 1 1 1000 200
  "$R" difftest difftest_g4a 1 1 1 2000 50 200 ) > "$OUT/lane2.out" 2>&1 &
( "$R" conformance 1; "$R" conformance 2
  "$R" test spec-vs-c all 1 1 --include-ignored
  "$R" test support-difftest all 1 2; "$R" test support-difftest all 3 2 ) > "$OUT/lane3.out" 2>&1 &
wait
echo done
