#!/bin/sh
# Run from a fresh source directory in the project's developer shell.
set -eu
mkdir -p out
cargo fmt --all --check
npm ci
scripts/verified.sh cargo test --locked --release -p cad-cli -p cad-kit \
    -p parameters -p generators -p cad-documents -p model -p dioxus-parameters -p forms -p cad-runtime \
    --features cad-runtime/native
scripts/verified.sh cargo clippy --locked --release -p cad-cli -p cad-kit \
    -p parameters -p generators -p cad-documents -p model -p dioxus-parameters -p forms -p cad-runtime \
    --features cad-runtime/native --all-targets -- -D warnings
sh scripts/cli1.sh
cargo clippy --locked --release --target wasm32-unknown-unknown \
    -p cad-workspace -p cad-studio -p customizer \
    -p dioxus-parameters -p forms -p lab -- -D warnings
sh scripts/ui.sh forms customizer cad-studio auto webgpu webgl
sh scripts/worker.sh
ACTION=clippy sh scripts/worker.sh
node scripts/forms1.mjs
node scripts/routes1.mjs
node scripts/test1.mjs
node scripts/recovery05.mjs
