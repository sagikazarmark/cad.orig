#!/usr/bin/env bash
set -eu
opts=(--manifest-path scripts/packing55/Cargo.toml --locked --target-dir target/packing55 --release)
cargo run "${opts[@]}"
for features in none max atlas both; do
    flags=(--no-default-features)
    case "$features" in
        both) flags=() ;;
        none) ;;
        *) flags+=(--features "$features") ;;
    esac
    cargo build "${opts[@]}" --lib --target wasm32-unknown-unknown "${flags[@]}"
    node - "$features" <<'JS'
const b=require('fs').readFileSync('target/packing55/wasm32-unknown-unknown/release/packing55.wasm');
const count=new WebAssembly.Instance(new WebAssembly.Module(b)).exports.replay();
require('node:assert/strict').equal(count,{none:34,max:51,atlas:51,both:68}[process.argv[2]]);
console.error(process.argv[2],b.length,require('zlib').gzipSync(b).length,count);
JS
done
cargo run "${opts[@]}" --features trace >target/packing55/native.txt
cargo build "${opts[@]}" --lib --target wasm32-unknown-unknown --features trace
node - <<'JS'
const fs=require('fs');
const bytes=fs.readFileSync('target/packing55/wasm32-unknown-unknown/release/packing55.wasm');
const rows=[];
const {exports:trace}=new WebAssembly.Instance(new WebAssembly.Module(bytes),{
  env:{emit:(...args)=>rows.push(args.join(' '))}
});
require('node:assert/strict').equal(trace.replay(),68);
fs.writeFileSync('target/packing55/wasm.txt',rows.join('\n')+'\n');
JS
cmp target/packing55/native.txt target/packing55/wasm.txt
sha256sum target/packing55/{native,wasm}.txt >&2
