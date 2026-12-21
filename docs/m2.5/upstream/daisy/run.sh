#!/bin/sh
set -eu
: "${CHROME:?Set CHROME to Chromium's executable}"
export CARGO_BUILD_JOBS=2
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir public "$CARGO_TARGET_DIR/wasm32-unknown-unknown/debug/picker.wasm"
npm install --no-fund --no-audit --no-save --prefer-offline \
    playwright@1.66.1 daisyui@5.8.3 @tailwindcss/cli@4.3.5 tailwindcss@4.3.5
kit=$(cargo metadata --format-version 1 --filter-platform wasm32-unknown-unknown |
    python3 -c 'import json,sys,pathlib
print(next(pathlib.Path(p["manifest_path"]).parent for p in json.load(sys.stdin)["packages"] if p["name"]=="dioxus-daisyui-components"))')
cat > style.css <<EOF
@import "tailwindcss" source(none);
@plugin "daisyui";
@source "$kit/src/components";
EOF
node_modules/.bin/tailwindcss -i style.css -o public/style.css >&2
node check.mjs
