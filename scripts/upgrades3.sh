#!/bin/sh
# After npm ci, ui.sh forms customizer cad-studio auto and worker.sh, from the project root.
set -eu
dir=${RESULTS:-out/upgrade3}
mkdir -p "$dir"
python3 scripts/graphs2.py >"$dir/graphs.json"
cargo test --locked --release -p dioxus-parameters -p forms -p generators -p cad-documents -p parameters -p cad-runtime
cargo clippy --locked --release --target wasm32-unknown-unknown -p cad-workspace -p cad-studio -p customizer -p dioxus-parameters -p forms -- -D warnings
for test in forms1 slices2 assembly2; do
    RESULTS="$dir/$test" node "scripts/$test.mjs"
done
node scripts/adapters25.mjs >"$dir/adapters.json"
node scripts/findings3.mjs
node --input-type=module <<'JS'
import {mkdtempSync, symlinkSync, rmSync} from 'node:fs';
import {resolve} from 'node:path';
import {serve} from './scripts/browser05.mjs';
import {spawn} from 'node:child_process';
import {once} from 'node:events';
const dir = mkdtempSync('out/subpath-');
symlinkSync(resolve('dist'), dir+'/studio3');
const server = await serve(dir);
try {
  const child = spawn(process.execPath,['scripts/routes1.mjs'],{
    env:{...process.env,ROOT:server.root+'/studio3'}, stdio:'inherit'
  });
  const [code] = await once(child, 'exit');
  if (code !== 0) throw Error(`Prefix check failed: ${code}`);
} finally {
  server.close();
  rmSync(dir,{recursive:true});
}
JS
