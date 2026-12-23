#!/usr/bin/env bash
# Parent-only diagnostic: compile a throwaway host without touching either tree.
set -euo pipefail
umask 077
rev=$(git rev-parse --verify "${1:?revision}^{commit}")
echo "Parent harness: $(git rev-parse HEAD); mode: ${REENTRY_MODE:-all}"
git diff --exit-code HEAD -- scripts/{reentry646.sh,reentry646.mjs,reentry646.rs,browser05.mjs}
sha256sum scripts/{reentry646.sh,reentry646.mjs,reentry646.rs,browser05.mjs}
stage=$(realpath -m "${2:?new directory}")
mkdir "$stage"
git archive "$rev:projects/dioxus-viewport" | tar -xf - -C "$stage"
cp scripts/reentry646.rs "$stage/crates/dioxus-viewport/examples/reentry.rs"
cp scripts/{browser05,reentry646}.mjs "$stage/"
cd "$stage"
export CARGO_TARGET_DIR="$stage/target"
echo "$rev"
sha256sum crates/dioxus-viewport/{examples/reentry,src/web}.rs reentry646.mjs browser05.mjs
cargo build --locked --offline --target wasm32-unknown-unknown -p dioxus-viewport --example reentry
wasm-bindgen --target web --out-dir site target/wasm32-unknown-unknown/debug/examples/reentry.wasm
cat >site/index.html <<'HTML'
<!doctype html><meta charset="utf-8"><div id="main"></div>
<script type="module">import init from './reentry.js';await init();</script>
HTML
find site -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum
npm ci --offline --ignore-scripts --no-audit --no-fund
timeout 90 node reentry646.mjs "$stage/site"
