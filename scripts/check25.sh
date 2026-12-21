#!/bin/sh
# Run in an isolated source tree. Set CHROME and ENGINE as for check2.
set -eu
sh scripts/check2.sh
scripts/verified.sh cargo test --locked --release -p preview -p view-wgpu -p cad-kit
scripts/verified.sh cargo clippy --locked --release -p preview -p view-wgpu -p cad-kit --all-targets -- -D warnings
for f in webgl webgpu webgpu,webgl; do
  cargo clippy --locked --release --target wasm32-unknown-unknown \
    -p view-wgpu --no-default-features --features "$f" -- -D warnings
done
node scripts/adapters25.mjs >out/adapters25.json
node scripts/test05.mjs
