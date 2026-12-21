#!/bin/sh
set -eu
# Run serially. Only the two temporary generator files differ.
base=$PWD
mkdir -p out
export OCCT_CACHE=${OCCT_CACHE:-$base/target/occt-cache}
dir=$(mktemp -d "$base/out/third.XXXXXXXX")
export CARGO_TARGET_DIR=${THIRD_TARGET:-$dir/target}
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
"$cad" quantities stand.json --json >counts.json
python3 -c 'import json; assert json.load(open("demo/bom.json")) == json.load(open("counts.json"))'
sed 's/"lift": 0/"lift": 21/' stand.json >invalid.json
if "$cad" validate invalid.json; then exit 1; fi
ln -s "$base/node_modules" node_modules
mkdir -p target/worker
# Reuse the SDK downloads. Keep the exercise's worker target separate:
# the build container always sees the crate paths under /work.
if [ -d "$base/target/worker/cargo" ]; then
    cp -r "$base/target/worker/cargo" target/worker/
fi
sh scripts/ui.sh studio
sh scripts/worker.sh
node scripts/grid5.mjs third dist
