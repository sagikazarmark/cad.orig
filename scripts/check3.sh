#!/bin/sh
# Full release replay. See docs/m3/testing.md for optional external readers.
set -eu
unset RESULTS
sh scripts/check25.sh
cargo test --locked --release -p dioxus-viewport
cargo clippy --locked --release -p dioxus-viewport --all-targets -- -D warnings
cargo clippy --locked --release --target wasm32-unknown-unknown -p dioxus-viewport -- -D warnings
node scripts/findings3.mjs
node scripts/assembly3.mjs
node scripts/reference3.mjs
node scripts/payload3.mjs >out/payload3.json
cad="${CARGO_TARGET_DIR:-target}/release/cad"
"$cad" interference examples/attached.json --json >out/interference.json
run=$(mktemp -d out/reference3.XXXXXXXX)
"$cad" generate out/reference3/reference.json --format step --out "$run/edited"
"$cad" inspect "$run/edited/assembly.step" --json >out/reference3/inspect.json
python3 - "$run/edited" <<'PY'
import json
from pathlib import Path
import sys
from zipfile import ZipFile

root = Path("out/reference3")
native = json.loads((Path(sys.argv[1]) / "manifest.json").read_text())
with ZipFile(root / "reference.zip") as archive:
    worker = json.loads(archive.read("manifest.json"))
    for key in ["configuration", "instances"]:
        assert worker[key] == native[key], key
    for part in worker["parts"]:
        assert any(p.startswith(f'parts/{part["id"]}.') for p in archive.namelist()) != part["reference"]
assert native["parts"][-1]["reference"]
assert json.loads((root / "inspect.json").read_text())["solids"] == 3
print("Matching embedded reference, poses and manufactured solid count")
PY
node scripts/gestures3.mjs
