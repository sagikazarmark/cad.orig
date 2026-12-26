#!/bin/sh
# Standalone private build. Keep the upstream graph, lock and output outside
# both the application workspace and the deployable dist tree.
set -eu
root="$PWD/target/mucad-0.7.1"
crate=mucad-wasm-0.7.1
archive="$root/$crate.crate"
mkdir -p "$root"
cargo run --locked --manifest-path scripts/mucad-catalog/Cargo.toml \
    --target-dir "$root/catalog" > "$root/catalog.mjs"
if [ ! -f "$archive" ]; then
    curl -fsSL "https://static.crates.io/crates/mucad-wasm/$crate.crate" -o "$archive.tmp"
    mv "$archive.tmp" "$archive"
fi
echo "c1c2f2b7ac09b984b142c71ff37f8adbae7c315f49b4ab460bd428cad0e2b98f  $archive" | sha256sum -c -
tar -xzf "$archive" -C "$root"
# Cargo otherwise finds the parent CAD workspace for this extracted package.
printf '\n[workspace]\n' >> "$root/$crate/Cargo.toml"
cargo build --locked --release --target wasm32-unknown-unknown \
    --manifest-path "$root/$crate/Cargo.toml" --target-dir "$root/wasm"
site="$root/site"
mkdir -p "$site"
# Remove the standalone fixture left by pre-catalog builds.
rm -f "$site/mount.mu"
wasm-bindgen --target web --remove-name-section --out-dir "$site" \
    "$root/wasm/wasm32-unknown-unknown/release/mucad_wasm.wasm"
cp -R dist/model-forms-m5/snippets "$site/"
cp dist/model-forms-m5/app.css dist/model-forms-m5/model-forms-m5.js \
    dist/model-forms-m5/model-forms-m5_bg.wasm web/mucad/index.html \
    web/mucad/*.mjs "$root/catalog.mjs" "$site/"
node scripts/mucad-offline.mjs
