#!/bin/zsh
# BALANCE11 career launcher. Usage: run_career.sh <out_dir> <binary> <label> <spec> <seasons> <seed> [long_career_study flags]
# The binary is COPIED to <out_dir>/bin first: a release example is rebuilt in place, and a copy that
# is not renamed silently becomes the new code. The .stdout file is authoritative; FINISHED is its last line.
set -u
OUT=$1; BIN_SRC=$2; LABEL=$3; SPEC=$4; SEASONS=$5; SEED=$6; shift 6
export APFM_WORLD_JSON=${APFM_WORLD_JSON:-$HOME/apfm-scratch/alpha6-world/apfm-fm24-2026.json}
mkdir -p $OUT/bin
BIN=$OUT/bin/${LABEL}_$(basename $BIN_SRC)
cp $BIN_SRC $BIN
( $BIN $LABEL $SPEC $SEASONS $SEED $OUT "$@" > $OUT/$LABEL.stdout 2>&1; echo FINISHED >> $OUT/$LABEL.stdout ) &
