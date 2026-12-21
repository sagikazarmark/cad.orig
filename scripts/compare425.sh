#!/bin/sh
# Each argument is a built disposable tree. Keep timing runs sequential.
set -eu
unset SMOKE SOFTWARE HEADED SINGLE PACED
export NO_GPU=1
for tree in "$@"; do
  (
    cd "$tree"
    export RESULTS="$PWD/out/paired"
    mkdir "$RESULTS"
    node scripts/pick425.mjs
    node scripts/gestures3.mjs dist
    node scripts/subrack4.mjs bench dist
  )
done
