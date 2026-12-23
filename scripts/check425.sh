#!/bin/sh
set -eu
root=$PWD
project=projects/dioxus-viewport
case "$1" in
  summary)
    sh scripts/check35.sh summary
    sh scripts/check4.sh summary
    python3 scripts/summary425.py docs/m4.25/evidence
    exec python3 scripts/summary425.py docs/m4.25/evidence/reverse ;;
  standalone|external-consumer|disposable-integration) ;;
  *) exit 2 ;;
esac
stage=$(mktemp -d)
echo "M4.25: $stage"
unset CARGO_TARGET_DIR
case "$1" in
  standalone|external-consumer)
    mkdir "$stage/viewport"
    git ls-files -z -- "$project" | tar --null -T - -cf - | tar -xf - --strip-components=2 -C "$stage/viewport"
    cd "$stage/viewport"
    if [ "$1" = standalone ]; then
      just --list
      exec just check
    fi
    mkdir -p "$stage/consumer/src"
    cp rust-toolchain.toml "$stage/consumer/"
    cp crates/dioxus-viewport/examples/triangle.rs "$stage/consumer/src/main.rs"
    npm ci --ignore-scripts --no-audit --no-fund
    cd "$stage/consumer"
    cat >Cargo.toml <<'EOF'
[workspace]
resolver = "3"
[package]
name = "triangle"
version = "0.0.0"
edition = "2024"
publish = false
[dependencies]
dioxus = { version = "=0.7.10", default-features = false, features = ["minimal", "web"] }
dioxus-viewport = { path = "../viewport/crates/dioxus-viewport" }
EOF
    cargo generate-lockfile
    cargo tree --locked -e normal --target wasm32-unknown-unknown > tree.txt
    cargo build --locked --release --target wasm32-unknown-unknown
    wasm-bindgen --target web --out-dir public target/wasm32-unknown-unknown/release/triangle.wasm
    cat >public/index.html <<'EOF'
<!doctype html><meta charset="utf-8"><div id="main"></div>
<script type="module">import init from './triangle.js';await init();</script>
EOF
    node ../viewport/tests/browser.mjs public triangle ;;
  disposable-integration)
    # Use one warm target in sequence, retaining separate output distributions.
    unset RESULTS DIST SINGLE SMOKE SOFTWARE HEADED COMPOSITOR CHROME_ARGS PROFILE WASM_NAMES ACTION
    export CARGO_TARGET_DIR="$stage/build" SLICER_INFO_ONLY=1
    cargo metadata --format-version 1 --locked > "$stage/original.json"
    for mode in base candidate; do
      python3 scripts/integrate425.py "$stage/$mode" "$mode"
      (
        cd "$stage/$mode"
        npm ci
        sh scripts/ui.sh studio auto webgl webgpu
        sh scripts/worker.sh
        sh scripts/profile35.sh profile dist
        mkdir -p out/quick
        RESULTS=out/quick node scripts/worker4.mjs dist
        if [ "$mode" = candidate ]; then
          SOFTWARE=1 node scripts/test05.mjs
          node scripts/recovery05.mjs
          scripts/verified.sh cargo test --release --locked -p cad-runtime -p generators -p cad-kit --features generators/kernel
          sh scripts/check4.sh smoke
          RESULTS=out/quick node scripts/cancel4.mjs dist
          PROFILE_DIST="$PWD/profile" NO_GPU=1 sh scripts/check35.sh smoke
        fi
        RESULTS=out/quick/soak node scripts/subrack4.mjs soak profile
      )
    done
    sh "$root/scripts/compare425.sh" "$stage/base" "$stage/candidate"
    for mode in base candidate; do
      mv "$stage/$mode/out/paired" "$stage/$mode/out/first"
    done
    sh "$root/scripts/compare425.sh" "$stage/candidate" "$stage/base"
    sh scripts/crossover425.sh "$stage"
    (
      cd "$stage/candidate/projects/dioxus-viewport"
      unset CARGO_TARGET_DIR
      just demo-build
    )
    demo="$stage/candidate/projects/dioxus-viewport/demo/dist/public"
    python3 scripts/evidence425.py "$stage" "$demo" "$stage/evidence" first
    python3 scripts/evidence425.py "$stage" "$demo" "$stage/evidence/reverse"
    python3 scripts/summary425.py "$stage/evidence"
    python3 scripts/summary425.py "$stage/evidence/reverse"
    cargo metadata --format-version 1 --locked > "$stage/after.json"
    cmp "$stage/original.json" "$stage/after.json" ;;
esac
