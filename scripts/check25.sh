#!/bin/sh
# Run in an isolated source tree. Set CHROME and ENGINE as for check2.
set -eu
sh scripts/check2.sh
scripts/verified.sh cargo test --locked --release -p view-wgpu -p cad-kit
scripts/verified.sh cargo clippy --locked --release -p view-wgpu -p cad-kit --all-targets -- -D warnings
fixtures=M0-rust-cad-dioxus/fixtures/nuc-v2
if [ -f "$fixtures/NUC7-v2-gauge.stl" ] && [ -f "$fixtures/NUC8-v2-gauge.stl" ]; then
  cargo test --locked --release -p preview
  cargo clippy --locked --release -p preview --all-targets -- -D warnings
else
  echo "Private STL fixtures absent; running synthetic preview suite without legacy unit tests and picking example"
  cargo test --locked --release -p preview --test geometry
  cargo clippy --locked --release -p preview --lib --test geometry -- -D warnings
fi
for f in webgl webgpu webgpu,webgl; do
  cargo clippy --locked --release --target wasm32-unknown-unknown \
    -p view-wgpu --no-default-features --features "$f" -- -D warnings
done
node scripts/adapters25.mjs >out/adapters25.json
node --input-type=module <<'JS'
import {execFile} from 'node:child_process';
import {promisify} from 'node:util';
import {mkdtempSync, symlinkSync, rmSync} from 'node:fs';
import {resolve} from 'node:path';
import {serve} from './scripts/browser05.mjs';
const dir = mkdtempSync('out/prefix-');
symlinkSync(resolve('dist'), dir+'/parts');
const server = await serve(dir);
try {
  const {stdout} = await promisify(execFile)(process.execPath,['scripts/routes1.mjs'],{
    env:{...process.env,ROOT:server.root+'/parts'}
  });
  console.log('Prefix /parts:',stdout);
} finally {
  server.close();
  rmSync(dir,{recursive:true});
}
JS
node scripts/test05.mjs
