#!/bin/sh
# Reuse downloads produced by check2 + replay every design in a fresh CLI process.
set -eu
cad="${CARGO_TARGET_DIR:-target}/release/cad"
run=$(mktemp -d out/geometry25.XXXXXXXX)
for id in rack enclosure washer nuc-gauge nuc8; do
  "$cad" generate "docs/m1/evidence/$id-config.json" --format zip --out "$run/$id"
done
"$cad" generate examples/mount.json --format zip --out "$run/sample"
"$cad" generate out/assembly-browser/edited.json --format zip --out "$run/edited"
RESULTS="${RESULTS:-$run/reports}" sh scripts/geometry2.sh "$run" out/studio \
    "$run/sample/bundle.zip" out/assembly-browser/mount.zip \
    "$run/edited/bundle.zip" out/assembly-browser/edited.zip
