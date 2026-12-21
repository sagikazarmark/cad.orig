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
