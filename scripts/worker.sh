#!/bin/sh
set -eu
# cadrum's SDK image rebuilds the WASI EH sysroot with legacy exception encoding.
image=ghcr.io/lzpel/cross-wasm32-unknown-unknown@sha256:8bc32f6a81d6e5dfef37d46c8f5a74b315fa528604a7aa140d073eeef4330a2a
mkdir -p target/worker dist/cad
"${ENGINE:-docker}" run --rm -v "$PWD:/work:ro" -v "$PWD/target/worker:/build" -w /work \
  -e CARGO_HOME=/build/cargo -e CARGO_TARGET_DIR=/build/target -e RUSTUP_TOOLCHAIN=stable \
  "$image" sh -ec '
    # Clippy interprets the C sysroot variable as a Rust sysroot.
    if [ "$1" = clippy ]; then rustup component add clippy; unset SYSROOT; fi
    cargo "$1" --release --locked -p cad-worker --target wasm32-unknown-unknown
  ' sh "${ACTION:-build}"
if [ "${ACTION:-build}" = build ]; then
  wasm-bindgen --target web --out-dir dist/cad target/worker/target/wasm32-unknown-unknown/release/cad_worker.wasm
fi
