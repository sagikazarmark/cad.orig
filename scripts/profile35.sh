#!/bin/sh
# Build in a separate directory, inheriting only the matching release worker.
set -eu
dest=${1:?profile destination}
release=${2:-dist}
mkdir "$dest"
cp -r "$release/cad" "$dest/"
mkdir "$dest/studio"
for file in index.html app.css engine-worker.js; do
  cp "$release/studio/$file" "$dest/studio/"
done
CARGO_PROFILE_RELEASE_OPT_LEVEL=s CARGO_PROFILE_RELEASE_LTO=fat \
  cargo --config profile.release.package.dioxus-viewport-core.opt-level=3 \
    --config profile.release.package.bvh.opt-level=3 \
    --config profile.release.package.glam.opt-level=3 \
    build --locked --release --target wasm32-unknown-unknown -p studio --features "${PROFILE:-profile-memory}"
wasm-bindgen --target web --out-dir "$dest/studio" \
    "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/studio.wasm"
