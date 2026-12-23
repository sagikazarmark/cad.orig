#!/bin/sh
set -eu
wasm=${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release
build_app() {
  # Scope size optimization to these two application builds. Leave lab,
  # worker SDK (including its legacy EH sysroot) and native CLI independent.
  # Speed matters for packet decode and building the picking index.
  set --
  if [ "$build" = studio ]; then
    set -- --config profile.release.package.dioxus-viewport-core.opt-level=3 \
      --config profile.release.package.bvh.opt-level=3 \
      --config profile.release.package.glam.opt-level=3
  fi
  CARGO_PROFILE_RELEASE_OPT_LEVEL=s CARGO_PROFILE_RELEASE_LTO=fat \
    cargo "$@" build --locked --release --target wasm32-unknown-unknown -p "$pkg" --bin "$build"
  mkdir -p "$dir"
  set -- --remove-name-section
  if [ "${WASM_NAMES:-0}" = 1 ]; then set --; fi
  wasm-bindgen --target web "$@" --out-dir "$dir" "$wasm/$build.wasm"
}
for build in "$@"; do
  dir=dist/$build
  case $build in
    studio|forms)
      if [ -z "${css_built:-}" ]; then python3 scripts/css.py; css_built=1; fi
      pkg=$build
      if [ "$build" = forms ]; then pkg=dioxus-parameters; fi
      build_app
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
