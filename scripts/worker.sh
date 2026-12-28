#!/bin/sh
set -eu
# cadrum's SDK image rebuilds the WASI EH sysroot with legacy exception encoding.
image=ghcr.io/lzpel/cross-wasm32-unknown-unknown@sha256:8bc32f6a81d6e5dfef37d46c8f5a74b315fa528604a7aa140d073eeef4330a2a
. ./scripts/occt.sh
provision_occt wasm32-unknown-unknown
mkdir -p target/worker dist/cad
set --
if [ "${CARGO_NET_OFFLINE:-false}" = true ]; then
  set -- --pull=never --network=none
fi
# The inner shell expands $1 inside the pinned container.
# shellcheck disable=SC2016
"${ENGINE:-docker}" run --rm "$@" -v "$PWD:/work:ro" -v "$PWD/target/worker:/build" -w /work \
  -v "$OCCT_ROOT:/occt:ro" -e OCCT_ROOT=/occt -e CADRUM_PREBUILT_URL -e CADRUM_SOURCE_URL \
  -e CARGO_NET_OFFLINE="${CARGO_NET_OFFLINE:-false}" \
  -e CARGO_HOME=/build/cargo -e CARGO_TARGET_DIR=/build/target -e RUSTUP_TOOLCHAIN=stable \
  "$image" sh -ec '
    # Clippy interprets the C sysroot variable as a Rust sysroot.
    if [ "$1" = clippy ]; then rustup component add clippy; unset SYSROOT; fi
    cargo "$1" --release --locked -p cad-worker --target wasm32-unknown-unknown
  ' sh "${ACTION:-build}"
if [ "${ACTION:-build}" = build ]; then
  # Leave the SDK's legacy EH code intact. Omit only the optional name section.
  set -- --remove-name-section
  if [ "${WASM_NAMES:-0}" = 1 ]; then set --; fi
  wasm-bindgen --target web "$@" --out-dir dist/cad target/worker/target/wasm32-unknown-unknown/release/cad_worker.wasm
  gzip -n -9 -c dist/cad/cad_worker_bg.wasm > dist/cad/cad_worker_bg.wasm.gz
fi
