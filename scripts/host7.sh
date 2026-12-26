#!/bin/sh
set -eu
dir=${1:?Provide a new output directory}
mkdir "$dir"
python3 scripts/css.py --out "$dir/site"
cargo build --locked --release --target wasm32-unknown-unknown -p dioxus-prepare --example host
wasm-bindgen --target web --out-dir "$dir/site" \
  "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/examples/host.wasm"
cat >"$dir/site/index.html" <<'HTML'
<!doctype html>
<html lang="en"><meta charset="utf-8"><title>Prepare fixture</title>
<link rel="icon" href="data:,"><link rel="stylesheet" href="app.css">
<div id="main"></div><script type="module">import init from './host.js'; await init();</script>
</html>
HTML
node scripts/host7.mjs "$dir/site" "$dir/results"
