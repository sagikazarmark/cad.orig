#!/bin/sh
# Run serially. Build only in this invocation's fresh working-copy snapshot.
set -eu
base=$PWD
mkdir -p out
dir=$(mktemp -d "$base/out/third.XXXXXXXX")
echo "$dir"
unset RESULTS CAD DIST CARGO_TARGET_DIR
OCCT_CACHE=${OCCT_CACHE:-target/occt-cache}
case "$OCCT_CACHE" in
    /*) ;;
    *) OCCT_CACHE=$base/$OCCT_CACHE ;;
esac
export ACTION=build WASM_NAMES=0 OCCT_CACHE
python3 scripts/extend7.py "$dir"
cd "$dir/source"
ln -s "$base/node_modules" node_modules
mkdir -p target/worker/cargo
for cache in registry git; do
    if [ -d "$base/target/worker/cargo/$cache" ]; then
        cp -R "$base/target/worker/cargo/$cache" target/worker/cargo/
    fi
done
just m5-native m5-cli
cargo test --locked --release -p dioxus-parameters
sh scripts/ui.sh customizer
sh scripts/worker.sh
cp target/release/cad "$dir/cad"
export CAD="$dir/cad" DIST="$PWD/dist"
find dist -type f -print0 | sort -z | xargs -0 sha256sum Cargo.lock ../cad > "$dir/build.sha256"
RESULTS="$dir/create" node scripts/grid5.mjs third dist
node scripts/third7.mjs "$dir/browser"
sha256sum -c "$dir/build.sha256"
cd "$base"
# Use the original frozen ten-entry catalog as the independent reference.
PYTHONDONTWRITEBYTECODE=1 "${PYTHON:-python3}" "$dir/source/scripts/third7.py" "$dir/browser" "$dir/reader"
python3 scripts/extend7.py "$dir" --verify
