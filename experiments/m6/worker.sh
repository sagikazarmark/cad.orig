#!/bin/sh
set -eu
. ./scripts/occt.sh
provision_occt wasm32-unknown-unknown
image=$(sed -n 's/^image=//p' scripts/worker.sh)
dir="$PWD/experiments/m6"
build="$dir/target/worker"
mkdir -p "$build/cargo/registry"
if [ -d target/worker/cargo/registry/cache ] && [ ! -d "$build/cargo/registry/cache" ]; then
    cp -R target/worker/cargo/registry/cache target/worker/cargo/registry/index "$build/cargo/registry/"
fi
set --
if [ "${CARGO_NET_OFFLINE:-false}" = true ]; then set -- --pull=never --network=none; fi
"${ENGINE:-docker}" run --rm "$@" -v "$dir:/work:ro" -w /work -v "$build:/build" \
    -v "$OCCT_ROOT:/occt:ro" -e OCCT_ROOT=/occt -e CADRUM_PREBUILT_URL -e CADRUM_SOURCE_URL \
    -e CARGO_NET_OFFLINE="${CARGO_NET_OFFLINE:-false}" -e CARGO_HOME=/build/cargo \
    -e CARGO_TARGET_DIR=/build/target -e RUSTUP_TOOLCHAIN=stable "$image" \
    cargo build --lib --release --locked --target wasm32-unknown-unknown
set -- --remove-name-section
if [ "${WASM_NAMES:-0}" = 1 ]; then set --; fi
wasm-bindgen --target web "$@" --out-dir "$dir/target/web" \
    "$build/target/wasm32-unknown-unknown/release/m6.wasm"
