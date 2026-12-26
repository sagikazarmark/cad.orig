#!/bin/sh
# From the project root, inside devenv shell. See docs/m2/testing.md.
set -eu
unset RESULTS
sh scripts/check1.sh
python3 scripts/graphs2.py >out/graphs.json
cargo test --locked --release -p generators -p cad-documents -p parameters -p cad-runtime -p dioxus-parameters -p forms
cargo clippy --locked --release -p generators -p cad-documents -p forms -p parameters -p cad-runtime \
    -p dioxus-parameters --all-targets -- -D warnings
node scripts/slices2.mjs
node scripts/parts1.mjs
node scripts/assembly2.mjs
cad="${CARGO_TARGET_DIR:-target}/release/cad"
"$cad" validate out/assembly-browser/edited.json --json
run=$(mktemp -d out/roundtrip.XXXXXXXX)
"$cad" generate out/assembly-browser/edited.json --out "$run/edited"
"$cad" inspect "$run/edited/assembly.step" --json
python3 - "$run/edited/manifest.json" <<'PY'
import json
import math
from pathlib import Path
import sys
from zipfile import ZipFile

native = json.loads(Path(sys.argv[1]).read_text())
with ZipFile("out/assembly-browser/edited.zip") as archive:
    browser = json.loads(archive.read("manifest.json"))
for key in ["configuration", "instances"]:
    assert browser[key] == native[key], key
for left, right in zip(browser["parts"], native["parts"], strict=True):
    assert left["id"] == right["id"] and left["reference"] == right["reference"]
    assert math.isclose(left["volume_mm3"], right["volume_mm3"], rel_tol=1e-7)
assert browser["cache"]["solid_builds"] == 0
assert native["cache"]["solid_builds"] == 3
print("Matching occurrence IDs and poses, reference flags and exact volumes")
PY
echo "Native reproduction: $run/edited"
