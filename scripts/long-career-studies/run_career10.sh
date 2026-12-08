#!/bin/zsh
# CAREER10 matrix. Usage: run_career10.sh <out_dir> <world_json> [binary]
# Copies the example binary under a new name first (a release example is rebuilt in place).
set -u
OUT=$1; export APFM_WORLD_JSON=$2
ROOT=${0:A:h:h:h}/src-tauri
mkdir -p $OUT/bin
BIN=$OUT/bin/career10_$(git -C $ROOT rev-parse --short HEAD)
cp ${3:-$ROOT/target/release/examples/long_career_study} $BIN
run() { local label=$1 spec=$2 seasons=$3 seed=$4; shift 4; ( $BIN $label $spec $seasons $seed $OUT "$@" > $OUT/$label.stdout 2>&1; echo FINISHED >> $OUT/$label.stdout ) & }
# Source-backed: elite, mid-table, financially constrained lower-division (ten seasons)
run src-elite-mancity-delegated   fm24:fm-c-389   10 11 --delegated --reload-mid 5
run src-mid-westbrom-autonomous   fm24:fm-c-439   10 12 --reload-mid 5
run src-low-thionville-autonomous fm24:fm-c-39927 10 13
# Three independent five-season careers
run src-5s-arsenal-autonomous fm24:fm-c-321  5 21
run src-5s-lens-delegated     fm24:fm-c-501  5 22 --delegated
run src-5s-almeria-autonomous fm24:fm-c-1073 5 23
wait
# Generated worlds, ten seasons
run gen-a-autonomous generated 10 31 --reload-mid 5
run gen-b-delegated  generated 10 32 --delegated
run gen-c-autonomous generated 10 33
wait
echo ALL_DONE > $OUT/ALL_DONE
