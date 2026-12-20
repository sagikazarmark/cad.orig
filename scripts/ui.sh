#!/bin/sh
set -eu
wasm=${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release
for build in "$@"; do
  dir=dist/$build
  case $build in
    studio|forms)
      if [ -z "${css_built:-}" ]; then python3 scripts/css.py; css_built=1; fi
      pkg=$build
      if [ "$build" = forms ]; then pkg=dioxus-parameters; fi
      cargo build --locked --release --target wasm32-unknown-unknown -p "$pkg" --bin "$build"
      mkdir -p "$dir"
      wasm-bindgen --target web --out-dir "$dir" "$wasm/$build.wasm"
      cp "web/$build.html" "$dir/index.html"
      cp target/app.css "$dir/"
      if [ "$build" = studio ]; then cp web/engine-worker.js "$dir/"; fi
      continue;;
    webgpu|webgl|auto)
      features=$build
      if [ "$build" = auto ]; then features=webgpu,webgl; fi
      cargo build --locked --release --target wasm32-unknown-unknown -p lab --no-default-features --features "$features"
      mkdir -p "$dir"
      wasm-bindgen --target web --out-dir "$dir" "$wasm/lab.wasm"
      cp web/lab.html "$dir/index.html"
      cp web/engine-worker.js "$dir/"
      continue;;
    a|b) features=$build;;
    shell) features='';;
    *) exit 2;;
  esac
  cargo build --locked --release --target wasm32-unknown-unknown -p demo --features "$features"
  mkdir -p "$dir"
  wasm-bindgen --target web --out-dir "$dir" "$wasm/demo.wasm"
  cp web/index.html "$dir"
  if [ "$build" != shell ]; then cp web/canvas.js web/controls.js web/worker.js "$dir"; fi
done
