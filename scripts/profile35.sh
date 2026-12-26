#!/bin/sh
# Build in a separate directory, inheriting only the matching release worker.
set -eu
dest=${1:?profile destination}
release=${2:-dist}
mkdir "$dest"
cp -r "$release/cad" "$dest/"
case ${3:-all} in
  all) set -- customizer cad-studio ;;
  customizer|cad-studio) set -- "$3" ;;
  *) echo "Use customizer, cad-studio or all" >&2; exit 2 ;;
esac
for app do
  mkdir "$dest/$app"
  for file in index.html app.css engine-worker.js; do
    cp "$release/$app/$file" "$dest/$app/"
  done
  CARGO_PROFILE_RELEASE_OPT_LEVEL=s CARGO_PROFILE_RELEASE_LTO=fat \
    cargo --config profile.release.package.dioxus-viewport-core.opt-level=3 \
      --config profile.release.package.bvh.opt-level=3 \
      --config profile.release.package.glam.opt-level=3 \
      build --locked --release --target wasm32-unknown-unknown -p "$app" --bin "$app" --features "${PROFILE:-profile-memory}"
  wasm-bindgen --target web --out-name "$app" --out-dir "$dest/$app" \
      "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/$app.wasm"
done
