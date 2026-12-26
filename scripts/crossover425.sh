#!/bin/sh
# Diagnostic only: this pair of builds shares the exact same protocol.
set -eu
unset SOFTWARE HEADED
stage=$(realpath "$1")
cd "$stage/candidate"
mkdir "$stage/cross"
for pair in base-candidate candidate-base candidate-candidate base-base; do
  export RESULTS="$stage/cross/$pair"
  mkdir "$RESULTS"
  ln -s "$stage/${pair%-*}/dist/customizer" "$RESULTS/customizer"
  ln -s "$stage/${pair#*-}/dist/cad" "$RESULTS/cad"
  PICK_COUNT=100 node scripts/pick425.mjs "$RESULTS"
  node scripts/subrack4.mjs bench "$RESULTS"
done
