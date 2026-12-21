#!/bin/sh
# Reuse downloads produced by check2 + replay every design in a fresh CLI process.
set -eu
cad="${CARGO_TARGET_DIR:-target}/release/cad"
assembly="${ASSEMBLY:-out/assembly-browser}"
run=$(mktemp -d out/geometry25.XXXXXXXX)
for id in rack enclosure washer nuc-gauge nuc8; do
  "$cad" generate "docs/m1/evidence/$id-config.json" --format zip --out "$run/$id"
done
"$cad" generate examples/mount.json --format zip --out "$run/sample"
"$cad" generate "$assembly/edited.json" --format zip --out "$run/edited"
# Keep the CLI sample at v1. The checker verifies Studio's free v2 migration.
RESULTS="${RESULTS:-$run/reports}" sh scripts/geometry2.sh "$run" "${STUDIO:-out/studio}" \
    "$run/sample/bundle.zip" "$assembly/mount.zip" \
    "$run/edited/bundle.zip" "$assembly/edited.zip"
echo "Seven-case reports: ${RESULTS:-$run/reports}"
