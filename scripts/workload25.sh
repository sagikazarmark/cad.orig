#!/bin/sh
# Link-only measurement. Keep the public Workload API in the real worker.
set -eu
run=$(mktemp -d out/workload25.XXXXXXXX)
echo "Comparison directory: $run" >&2
export OCCT_CACHE="${OCCT_CACHE:-$PWD/target/occt-cache}"
git archive 8233176 | tar -xf - -C "$run"
mkdir "$run/target"
if [ -d target/worker ]; then cp -a target/worker "$run/target/"; fi
cd "$run"
find crates -type f -exec touch {} +
sh scripts/worker.sh >&2
mv dist/cad dist/control
python3 - <<'PY'
from pathlib import Path
path = Path("crates/cad-worker/src/lib.rs")
s = path.read_text()
path.write_text(s[:s.index("/// Standalone measurement")] + s[s.index("#[wasm_bindgen]\npub struct Job"):])
PY
sh scripts/worker.sh >&2
node <<'JS'
const fs = require('node:fs');
const rows = {};
for (const name of ['control','cad']) {
  const b = fs.readFileSync(`dist/${name}/cad_worker_bg.wasm`);
  const exports = WebAssembly.Module.exports(new WebAssembly.Module(b)).map(x=>x.name);
  rows[name] = {bytes:b.length,gzip9:require('node:zlib').gzipSync(b,{level:9}).length,
    sha256:require('node:crypto').createHash('sha256').update(b).digest('hex'),
    workload:exports.filter(x=>x.includes('workload'))};
}
require('node:assert')(rows.control.workload.length && !rows.cad.workload.length);
console.log(JSON.stringify(rows,null,2));
JS
