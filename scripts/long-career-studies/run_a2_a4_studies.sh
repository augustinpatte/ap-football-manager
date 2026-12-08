#!/bin/zsh
# GAMEPLAY9 A2/A4: copy the study binaries under new names (a release test binary is rebuilt in place
# under the same hash) and run the legacy and corrected variants on the development and evaluation
# seed sets. Usage: run_a2_a4_studies.sh <out_dir> <world_json>
set -u
OUT=$1; export APFM_WORLD_JSON=$2
ROOT=${0:A:h:h:h}/src-tauri
mkdir -p $OUT/bin
STAMP=$(git -C $ROOT rev-parse --short HEAD)
for name in measure_strategy_recruitment measure_calendar8; do
  src=$(ls -t $ROOT/target/release/deps/$name-* | grep -v '\.d$' | head -1)
  cp $src $OUT/bin/${name}_$STAMP
done
S=$OUT/bin/measure_strategy_recruitment_$STAMP
C=$OUT/bin/measure_calendar8_$STAMP
run() { # name seeds env...
  local log=$OUT/$1.log; local seeds=$2; shift 2
  ( env APFM_SEEDS=$seeds APFM_SEASONS=3 "$@" ; ) > $log 2>&1 && echo FINISHED >> $log
}
DEV=1,2,3,4,5,6; EVAL=101,102,103,104,105,106
( env APFM_LEGACY_PROSPECT=1 APFM_SEEDS=$DEV APFM_SEASONS=3 $S --ignored --nocapture > $OUT/strat-dev-legacy.log 2>&1; echo FINISHED >> $OUT/strat-dev-legacy.log ) &
( env APFM_SEEDS=$DEV APFM_SEASONS=3 $S --ignored --nocapture > $OUT/strat-dev-new.log 2>&1; echo FINISHED >> $OUT/strat-dev-new.log ) &
( env APFM_LEGACY_PROSPECT=1 APFM_SEEDS=$EVAL APFM_SEASONS=3 $S --ignored --nocapture > $OUT/strat-eval-legacy.log 2>&1; echo FINISHED >> $OUT/strat-eval-legacy.log ) &
( env APFM_SEEDS=$EVAL APFM_SEASONS=3 $S --ignored --nocapture > $OUT/strat-eval-new.log 2>&1; echo FINISHED >> $OUT/strat-eval-new.log ) &
wait
( env APFM_LEGACY_CUP_PREDICTION=1 APFM_SEEDS=$DEV APFM_SEASONS=3 $C --ignored --nocapture > $OUT/cal-dev-legacy.log 2>&1; echo FINISHED >> $OUT/cal-dev-legacy.log ) &
( env APFM_SEEDS=$DEV APFM_SEASONS=3 $C --ignored --nocapture > $OUT/cal-dev-new.log 2>&1; echo FINISHED >> $OUT/cal-dev-new.log ) &
( env APFM_LEGACY_CUP_PREDICTION=1 APFM_SEEDS=$EVAL APFM_SEASONS=3 $C --ignored --nocapture > $OUT/cal-eval-legacy.log 2>&1; echo FINISHED >> $OUT/cal-eval-legacy.log ) &
( env APFM_SEEDS=$EVAL APFM_SEASONS=3 $C --ignored --nocapture > $OUT/cal-eval-new.log 2>&1; echo FINISHED >> $OUT/cal-eval-new.log ) &
( env APFM_SEEDS=$DEV APFM_SEASONS=3 ~/apfm-scratch/final/measure_calendar8_HEAD --ignored --nocapture > $OUT/cal-dev-calendar8-baseline.log 2>&1; echo FINISHED >> $OUT/cal-dev-calendar8-baseline.log ) &
wait
echo ALL_DONE > $OUT/ALL_DONE
