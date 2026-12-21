#!/bin/sh
set -eu
# Run serially. Only the two temporary generator files differ.
base=$PWD
export OCCT_CACHE=${OCCT_CACHE:-$base/target/occt-cache}
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$base/target}
dir=$(mktemp -d "$base/out/third.XXXXXXXX")
git archive HEAD | tar xf - -C "$dir"
cd "$dir"
cp examples/third.rs crates/generators/src/third.rs
sed -i '/^mod gauge;/a mod third;
/^fn entries()/,/^}/s/entry::<rack::Rack>(),/entry::<rack::Rack>(),entry::<third::Stand>().family("Lab").layout(third::expand),/' crates/generators/src/lib.rs
just m5-native m5-cli
cad=$CARGO_TARGET_DIR/release/cad
"$cad" list --json | grep -q test-stand
"$cad" defaults test-stand >stand.json
"$cad" materialize stand.json >assembly.json
"$cad" validate assembly.json
"$cad" generate stand.json --out demo --format step,zip
test -s demo/bom.json
sed 's/"lift": 0/"lift": 21/' stand.json >invalid.json
if "$cad" validate invalid.json; then exit 1; fi
ln -s "$base/node_modules" node_modules
mkdir -p target
ln -s "$base/target/worker" target/worker
sh scripts/ui.sh studio
sh scripts/worker.sh
node scripts/grid5.mjs third dist
