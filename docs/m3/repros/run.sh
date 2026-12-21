#!/usr/bin/env bash
# From the checkout root: CHROME=... devenv shell -- bash docs/m3/repros/run.sh [output]
set -euo pipefail
: "${CHROME:?Set CHROME to the Chromium executable}"
here=$(realpath "$(dirname "$0")")
archive=$(realpath "$here/../../m2.5/upstream")
out=$(realpath -m "${1:-$(mktemp -d)}")
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export CARGO_TARGET_DIR="${REPRO_TARGET:-$work/target}" CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
target=wasm32-unknown-unknown
cp package.json package-lock.json "$work"
cp "$here/browser.mjs" "$work"
cd "$work"
npm ci --no-fund --no-audit --prefer-offline
{
    rustc --version
    cargo --version
    wasm-bindgen --version
    node --version
    npm --version
    node -e 'for (const name of ["playwright", "tailwindcss", "daisyui"]) console.log(name, require("./node_modules/"+name+"/package.json").version)'
} > "$out/tools.txt"

build() {
    cargo build --locked -q --target "$target" --bin "$1" "${features[@]}"
    wasm-bindgen --target web --out-dir web "$CARGO_TARGET_DIR/$target/debug/$1.wasm"
}

for mode in old new; do
    echo "Testing $mode consumers"
    mkdir "$work/$mode"
    cd "$work/$mode"
    cp -R "$archive"/{dioform,schemaform,daisy} .
    cp "$here/point.rs" dioform/
    cp "$here/schema.rs" schemaform/
    cat >> dioform/Cargo.toml <<'TOML'

[features]
upgraded = []

[[bin]]
name = "draft"
path = "point.rs"
TOML
    sed -i '/^\[features\]/a upgraded = []' schemaform/Cargo.toml
    cat >> schemaform/Cargo.toml <<'TOML'

[target.'cfg(target_arch = "wasm32")'.dependencies]
dioxus = { version = "=0.7.10", default-features = false, features = ["minimal", "web"] }
wasm-bindgen = "=0.2.130"
web-sys = { version = "0.3", features = ["Location"] }

[[bin]]
name = "schema"
path = "schema.rs"
TOML
    features=()
    if [[ $mode == new ]]; then
        features=(--features upgraded)
        sed -i 's/=0.10.0/=0.11.0/' dioform/Cargo.toml
        sed -i 's/=0.9.0/=0.10.0/g' schemaform/Cargo.toml
        sed -i 's/bc4656cef841c87b4483c05aa407de0e34aecf64/c96d8371c1b8e63e4f001d82fb1f7bd1a4ec5615/' daisy/Cargo.toml
        patch -s -p1 < "$here/upgraded.patch"
    fi
    for crate in dioform schemaform daisy; do
        (
            cd "$crate"
            cargo generate-lockfile -q
            echo "$crate"
            cargo tree --locked --target "$target" --prefix none --format '{p}' |
                grep -E '^(dioform(-core|-derive)?|schemaform(-dioxus)?|dioxus(-field|-primitives|-daisyui-components)?|wasm-bindgen|serde_json|ahash|jsonschema) v' |
                sed 's/ (\*)$//' | LC_ALL=C sort -u
        )
    done > "$out/$mode-tree.txt"
    (
        cd dioform
        cargo run -q --locked --bin point
        build point
        node check.cjs
    ) > "$out/$mode-point.txt"
    (
        cd dioform
        build draft
        node "$work/browser.mjs" "$mode" draft "$out"
    ) > "$out/$mode-draft.txt"
    (
        cd schemaform
        for bin in live containers wire; do
            echo "$bin"
            cargo run -q --locked --bin "$bin"
        done
        echo "wire without forms"
        cargo run -q --locked --bin wire --no-default-features
        echo "wire with precision only"
        cargo run -q --locked --bin wire --no-default-features --features precision
    ) > "$out/$mode-native.txt"
    (
        cd schemaform
        build schema
        node "$work/browser.mjs" "$mode" schema "$out"
    ) > "$out/$mode-schema.txt"
    (
        cd daisy
        # Use the archived Tailwind scan and browser test with the locked npm install.
        ln -s "$work/node_modules" node_modules
        sed -i '/^npm install/,+1d; s/cargo build /cargo build --locked /; s/cargo metadata /cargo metadata --locked /' run.sh
        sed -i '/console.log("fixed model/a\  await page.screenshot({path: process.env.PICKER_SHOT, clip: {x: 0, y: 0, width: 800, height: 350}});' check.mjs
        PICKER_SHOT="$out/$mode-picker.png" sh run.sh
    ) > "$out/$mode-picker.txt"
done
diff -u "$out/old-point.txt" "$out/new-point.txt"
echo "Passed. Evidence: $out"
