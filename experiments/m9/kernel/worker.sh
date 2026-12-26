#!/bin/sh
# Run at repository root with an empty private build directory.
set -eu
build=$(realpath "$1")
test -d "$build"
mkdir "$build/cargo"
cp -R target/worker/cargo/registry "$build/cargo/"
export CARGO_NET_OFFLINE=true
. ./scripts/occt.sh
provision_occt wasm32-unknown-unknown
image=$(sed -n 's/^image=//p' scripts/worker.sh)
"${ENGINE:-docker}" run --rm --pull=never --network=none \
    -v "$PWD/experiments/m9/kernel:/work:ro" -w /work -v "$build:/build" \
    -v "$OCCT_ROOT:/occt:ro" -e OCCT_ROOT=/occt -e CADRUM_PREBUILT_URL -e CADRUM_SOURCE_URL \
    -e CARGO_NET_OFFLINE -e CARGO_HOME=/build/cargo -e CARGO_TARGET_DIR=/build/target \
    -e RUSTUP_TOOLCHAIN=stable "$image" \
    cargo build --lib --release --locked --target wasm32-unknown-unknown
wasm-bindgen --target web --remove-name-section --out-dir "$build/web" \
    "$build/target/wasm32-unknown-unknown/release/m9_kernel.wasm"
