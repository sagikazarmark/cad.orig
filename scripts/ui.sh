#!/bin/sh
set -eu
for build in "$@"; do
  dir=dist/$build
  case $build in
    a|b) features=$build;;
    shell) features='';;
    *) exit 2;;
  esac
  cargo build --locked --release --target wasm32-unknown-unknown -p demo --features "$features"
  mkdir -p "$dir"
  wasm-bindgen --target web --out-dir "$dir" target/wasm32-unknown-unknown/release/demo.wasm
  cp web/index.html "$dir"
  if [ "$build" != shell ]; then cp web/*.js "$dir"; fi
done
