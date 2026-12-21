#!/bin/sh
# Run inside devenv at the repository root. Always start with empty dist/.
set -eu
dest=${1:-out/m25-base}
mkdir -p "$(dirname "$dest")"
mkdir "$dest"
git archive 78309fcdea99e786a17674e8d791828deab48ed8 | tar -xf - -C "$dest"
export OCCT_CACHE="${OCCT_CACHE:-$PWD/target/occt-cache}"
cd "$dest"
unset CARGO_TARGET_DIR CARGO_PROFILE_RELEASE_LTO CARGO_PROFILE_RELEASE_OPT_LEVEL
npm ci --no-audit
sh scripts/ui.sh studio forms auto
sh scripts/worker.sh
node <<'JS'
const fs = require('node:fs'), assert = require('node:assert/strict');
const expected = require('./docs/m2/evidence/perf/final.json').payload;
for (const [file,ref] of Object.entries(expected)) {
  const b = fs.readFileSync(`dist/${file}`);
  assert.equal(require('node:crypto').createHash('sha256').update(b).digest('hex'),ref.sha256,file);
  assert.equal(require('node:zlib').gzipSync(b,{level:9}).length,ref.gzip9,file);
}
console.log('Verified',Object.keys(expected).length,'M2 release assets');
JS
