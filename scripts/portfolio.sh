#!/usr/bin/env bash
set -euo pipefail
dir=target/packing55
opts=(--manifest-path scripts/packing55/Cargo.toml --locked --target-dir "$dir" --release --no-default-features --features portfolio)
cargo run "${opts[@]}" >"$dir/portfolio-native.txt"
cargo build "${opts[@]}" --lib --target wasm32-unknown-unknown
node - <<'JS' >"$dir/portfolio-wasm.txt"
const data=require('fs').readFileSync('target/packing55/wasm32-unknown-unknown/release/packing55.wasm');
const {exports:app}=new WebAssembly.Instance(new WebAssembly.Module(data),{env:{
  clock:()=>performance.now()*1000,
  line:(p,n)=>console.log(Buffer.from(app.memory.buffer,p,n).toString())
}});
app.campaign()
JS
cmp <(cut -f1-8 "$dir/portfolio-native.txt") <(cut -f1-8 "$dir/portfolio-wasm.txt")
cut -f1-8 "$dir/portfolio-native.txt" >"$dir/placements.tsv"
cmp "$dir/placements.tsv" docs/m5-followups/evidence/placements.tsv
sha256sum "$dir/placements.tsv" >&2
echo -e 'case\tname\tmethod\tplates\tmissing\tbounds_mm\tarea_mm2\trisk\tnative_us\tnative_p95_us\twasm_us\twasm_p95_us'
paste "$dir/portfolio-native.txt" <(cut -s -f9-10 "$dir/portfolio-wasm.txt") | grep -v '^pose' | sed 's/[[:space:]]*$//'
