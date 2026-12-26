#!/bin/sh
set -eu
root=$PWD
stage=$(mktemp -d)
echo "Probe: $stage"
mkdir "$stage/src"
cp scripts/probe425.rs "$stage/src/main.rs"
cp crates/cad-workspace/src/memory.rs "$stage/src/"
cp Cargo.lock "$stage/"
unset CARGO_TARGET_DIR
cd "$stage"
cat > Cargo.toml <<'EOF'
[workspace]
[package]
name="probe"
version="0.0.0"
edition="2024"
publish=false
[features]
internal=[]
profile-stacks=[]
stats=["dep:stats_alloc"]
[dependencies]
dioxus={version="=0.7.10",default-features=false,features=["minimal","web"]}
wasm-bindgen="=0.2.130"
stats_alloc={version="=0.1.10",optional=true}
EOF
for f in internal stats plain; do
  flags=""
  if [ "$f" != plain ]; then flags="--features=$f"; fi
  cargo build --release --target wasm32-unknown-unknown $flags
  wasm-bindgen --target web --out-dir "dist/$f" target/wasm32-unknown-unknown/release/probe.wasm
  cat > "dist/$f/index.html" <<'EOF'
<!doctype html><div id="main"></div>
<script type=module>
import init,* as api from './probe.js';
await init();
window.meter = {...api,snapshot:()=>({bytes:api.live_bytes?.(),blocks:api.live_count?.()})};
</script>
EOF
done
node "$root/scripts/probe425.mjs" "$stage/dist"
